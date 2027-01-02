import { SvelteMap } from 'svelte/reactivity';
import {
  getAudioStreamUrl,
  getTrackWaveform,
  type ResolvedTrackView,
  type WaveformData,
} from '$lib/features/workspace/api/workspace';

export type PlayerMode = 'full' | 'excerpt';
export type RepeatMode = 'off' | 'all' | 'one';

export const EXCERPT_SECS = 20;
const EXCERPT_RATIOS = [0.5, 0.25, 0.72, 0.1, 0.85] as const;
export const FULL_WAVEFORM_BUCKETS = 300;
export const EXCERPT_WAVEFORM_BUCKETS = 160;
export const PREVIOUS_RESTART_THRESHOLD_SECS = 3;
export const STORAGE_VOLUME_KEY = 'gordium.playerVolume';
export const STORAGE_MUTED_KEY = 'gordium.playerMuted';
const DEFAULT_VOLUME = 0.85;

function clampVolume(value: number): number {
  if (!Number.isFinite(value)) return DEFAULT_VOLUME;
  return Math.min(1, Math.max(0, value));
}

function readStoredVolume(): number {
  if (typeof localStorage === 'undefined') return DEFAULT_VOLUME;
  try {
    const raw = localStorage.getItem(STORAGE_VOLUME_KEY);
    if (raw === null) return DEFAULT_VOLUME;
    const parsed = Number.parseFloat(raw);
    return Number.isFinite(parsed) ? clampVolume(parsed) : DEFAULT_VOLUME;
  } catch {
    return DEFAULT_VOLUME;
  }
}

function readStoredMuted(): boolean {
  if (typeof localStorage === 'undefined') return false;
  try {
    return localStorage.getItem(STORAGE_MUTED_KEY) === 'true';
  } catch {
    return false;
  }
}

function persistVolume(volume: number): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(STORAGE_VOLUME_KEY, String(volume));
  } catch {
    // Ignore storage quota or access errors.
  }
}

function persistMuted(muted: boolean): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(STORAGE_MUTED_KEY, String(muted));
  } catch {
    // Ignore storage quota or access errors.
  }
}

export function computeExcerptStart(duration: number, sectionIndex: number): number {
  if (!Number.isFinite(duration) || duration <= EXCERPT_SECS) {
    return 0;
  }
  const maxStart = Math.max(0, duration - EXCERPT_SECS);
  const ratio = EXCERPT_RATIOS[sectionIndex % EXCERPT_RATIOS.length] ?? 0.5;
  return Math.max(0, Math.min(maxStart, duration * ratio));
}

function trackFingerprint(track: ResolvedTrackView): string {
  return `${track.canonicalPath}:${track.fileSize}`;
}

export interface PlayTrackOptions {
  queueIds?: string[] | undefined;
  durationHint?: number | null | undefined;
}

export interface LoadExcerptOptions {
  durationHint: number | null;
  autoPlay: boolean;
  buckets?: number | undefined;
}

export interface AudioPlayer {
  readonly mode: PlayerMode;
  readonly currentTrackId: string | null;
  readonly queueIds: string[];
  readonly queueIndex: number;
  readonly repeatMode: RepeatMode;
  readonly isPlaying: boolean;
  readonly isLoadingWaveform: boolean;
  readonly waveform: WaveformData | null;
  readonly waveformUnavailable: boolean;
  readonly audioError: string;
  readonly currentTime: number;
  readonly totalDuration: number;
  readonly durationHint: number | null;
  readonly effectiveDuration: number;
  readonly excerptStart: number;
  readonly excerptEnd: number;
  readonly sectionIndex: number;
  readonly volume: number;
  readonly muted: boolean;
  readonly isScrubbing: boolean;
  readonly canPrevious: boolean;
  readonly canNext: boolean;

  attachAudioElement(el: HTMLAudioElement | null): void;
  setScrubbing(scrubbing: boolean): void;
  handleLoadedMetadata(): void;
  handleTimeUpdate(): void;
  handleEnded(): void;
  handleAudioError(): void;

  playTrack(trackId: string, opts?: PlayTrackOptions): Promise<void>;
  loadExcerpt(trackId: string, opts: LoadExcerptOptions): void;
  togglePlay(): Promise<void>;
  pause(): void;
  seek(targetSeconds: number): void;
  replayExcerpt(): Promise<void>;
  jumpToAnotherSection(): Promise<void>;
  retryLoad(): Promise<void>;
  next(): Promise<void>;
  previous(): Promise<void>;
  setVolume(value: number): void;
  toggleMute(): void;
  cycleRepeat(): void;
  close(): void;
  reconcileSnapshot(tracks: ResolvedTrackView[]): void;
}

export function createAudioPlayer(): AudioPlayer {
  let audioEl: HTMLAudioElement | null = null;
  let currentStreamUrl: string | null = null;
  let currentTrackFingerprint: string | null = null;
  let lastKnownFingerprints = new SvelteMap<string, string>();
  let lastKnownDurations = new SvelteMap<string, number | null>();
  let activeToken = 0;
  let rafId: number | null = null;

  let mode = $state<PlayerMode>('full');
  let currentTrackId = $state<string | null>(null);
  let queueIds = $state<string[]>([]);
  let repeatMode = $state<RepeatMode>('off');
  let isPlaying = $state(false);
  let isLoadingWaveform = $state(false);
  let waveform = $state<WaveformData | null>(null);
  let waveformUnavailable = $state(false);
  let audioError = $state('');
  let currentTime = $state(0);
  let totalDuration = $state(0);
  let durationHint = $state<number | null>(null);
  let excerptStart = $state(0);
  let sectionIndex = $state(0);
  let volume = $state(readStoredVolume());
  let muted = $state(readStoredMuted());
  let isScrubbing = $state(false);

  const effectiveDuration = $derived(
    totalDuration > 0 ? totalDuration : (waveform?.durationSecs ?? durationHint ?? 0),
  );
  const excerptEnd = $derived(Math.min(effectiveDuration, excerptStart + EXCERPT_SECS));
  const queueIndex = $derived(currentTrackId !== null ? queueIds.indexOf(currentTrackId) : -1);
  const canPrevious = $derived(
    mode === 'full' &&
      currentTrackId !== null &&
      (currentTime > PREVIOUS_RESTART_THRESHOLD_SECS ||
        queueIndex > 0 ||
        (repeatMode === 'all' && queueIds.length > 1)),
  );
  const canNext = $derived(
    mode === 'full' &&
      queueIndex >= 0 &&
      (queueIndex < queueIds.length - 1 || (repeatMode === 'all' && queueIds.length > 1)),
  );

  function syncAudioVolume(): void {
    if (!audioEl) return;
    audioEl.volume = volume;
    audioEl.muted = muted;
  }

  function resetAudioSource(): void {
    currentStreamUrl = null;
    if (!audioEl) return;
    audioEl.pause();
    audioEl.removeAttribute('src');
    if (typeof audioEl.load === 'function') {
      audioEl.load();
    }
  }

  function stopProgressLoop(): void {
    if (rafId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(rafId);
    }
    rafId = null;
  }

  function startProgressLoop(): void {
    if (rafId !== null || typeof requestAnimationFrame !== 'function') return;
    const tick = () => {
      rafId = null;
      if (!isPlaying || !audioEl) return;
      if (!isScrubbing) {
        currentTime = audioEl.currentTime;
        if (mode === 'excerpt' && effectiveDuration > EXCERPT_SECS && currentTime >= excerptEnd) {
          stopPlayback();
          return;
        }
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  }

  function stopPlayback(): void {
    stopProgressLoop();
    if (audioEl) {
      audioEl.pause();
    }
    isPlaying = false;
  }

  function loadWaveformAsync(token: number, trackId: string, buckets: number): void {
    waveform = null;
    waveformUnavailable = false;
    isLoadingWaveform = true;
    void getTrackWaveform(trackId, buckets)
      .then((data) => {
        if (token !== activeToken) return;
        waveform = data;
        if (totalDuration <= 0 && data.durationSecs > 0) {
          totalDuration = data.durationSecs;
          if (mode === 'excerpt') {
            excerptStart = computeExcerptStart(data.durationSecs, sectionIndex);
          }
        }
      })
      .catch(() => {
        if (token !== activeToken) return;
        waveformUnavailable = true;
      })
      .finally(() => {
        if (token !== activeToken) return;
        isLoadingWaveform = false;
      });
  }

  async function ensureStreamUrl(token: number, trackId: string): Promise<string | null> {
    if (token !== activeToken) return null;
    if (currentStreamUrl) return currentStreamUrl;
    try {
      const url = await getAudioStreamUrl(trackId);
      if (token !== activeToken || !audioEl) return null;
      currentStreamUrl = url;
      audioEl.src = url;
      syncAudioVolume();
      if (typeof audioEl.load === 'function') {
        audioEl.load();
      }
      return url;
    } catch {
      if (token !== activeToken) return null;
      audioError =
        mode === 'excerpt'
          ? 'Audio stream could not be prepared. Click Retry or Skip to continue.'
          : 'Audio stream could not be prepared.';
      return null;
    }
  }

  async function startFull(token: number, trackId: string): Promise<void> {
    if (!audioEl || token !== activeToken) return;
    audioError = '';
    const url = await ensureStreamUrl(token, trackId);
    if (!url || token !== activeToken || !audioEl) return;
    try {
      await audioEl.play();
      if (token !== activeToken) {
        audioEl.pause();
        return;
      }
      isPlaying = true;
      startProgressLoop();
    } catch {
      if (token !== activeToken) return;
      stopProgressLoop();
      isPlaying = false;
      audioError = 'Audio playback could not start.';
    }
  }

  async function startExcerpt(token: number, trackId: string, forceStart: boolean): Promise<void> {
    if (!audioEl || token !== activeToken) return;
    audioError = '';
    const url = await ensureStreamUrl(token, trackId);
    if (!url || token !== activeToken || !audioEl) return;

    const dur = effectiveDuration;
    if (forceStart || currentTime < excerptStart || currentTime >= excerptEnd - 0.1) {
      const start = computeExcerptStart(dur, sectionIndex);
      excerptStart = start;
      try {
        audioEl.currentTime = start;
        currentTime = start;
      } catch {
        // Metadata may not be loaded yet; handleLoadedMetadata will clamp.
      }
    }
    try {
      await audioEl.play();
      if (token !== activeToken) {
        audioEl.pause();
        return;
      }
      isPlaying = true;
      startProgressLoop();
    } catch {
      if (token !== activeToken) return;
      stopProgressLoop();
      isPlaying = false;
      audioError = 'Audio preview could not start. Click Retry or Skip to continue.';
    }
  }

  function loadAndPlayFullTrack(
    trackId: string,
    nextQueueIds: string[] | undefined,
    hint: number | null | undefined,
  ): Promise<void> {
    const token = ++activeToken;
    stopPlayback();
    resetAudioSource();

    mode = 'full';
    currentTrackId = trackId;
    currentTrackFingerprint = lastKnownFingerprints.get(trackId) ?? null;
    if (nextQueueIds !== undefined) {
      queueIds = [...nextQueueIds];
    } else if (!queueIds.includes(trackId)) {
      queueIds = [trackId];
    }
    audioError = '';
    currentTime = 0;
    totalDuration = 0;
    durationHint = hint ?? lastKnownDurations.get(trackId) ?? null;
    excerptStart = 0;
    sectionIndex = 0;

    loadWaveformAsync(token, trackId, FULL_WAVEFORM_BUCKETS);
    return startFull(token, trackId);
  }

  function attachAudioElement(el: HTMLAudioElement | null): void {
    audioEl = el;
    if (!el) {
      stopProgressLoop();
      return;
    }
    syncAudioVolume();
    if (isPlaying) {
      startProgressLoop();
    }
  }

  function setScrubbing(scrubbing: boolean): void {
    isScrubbing = scrubbing;
  }

  function handleLoadedMetadata(): void {
    if (!audioEl) return;
    if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
      totalDuration = audioEl.duration;
      if (mode === 'excerpt') {
        excerptStart = computeExcerptStart(audioEl.duration, sectionIndex);
        if (currentTime === 0 && excerptStart > 0) {
          audioEl.currentTime = excerptStart;
          currentTime = excerptStart;
        }
      }
    }
  }

  function handleTimeUpdate(): void {
    if (!audioEl || isScrubbing) return;
    currentTime = audioEl.currentTime;
    if (mode === 'excerpt' && effectiveDuration > EXCERPT_SECS && currentTime >= excerptEnd) {
      stopPlayback();
    }
  }

  function handleEnded(): void {
    if (mode === 'excerpt') {
      stopPlayback();
      return;
    }
    if (repeatMode === 'one' && audioEl && currentTrackId) {
      currentTime = 0;
      audioEl.currentTime = 0;
      void startFull(activeToken, currentTrackId);
      return;
    }
    if (canNext) {
      void next();
      return;
    }
    stopPlayback();
  }

  function handleAudioError(): void {
    if (!currentStreamUrl) return;
    isPlaying = false;
    audioError = 'Audio file could not be decoded or played.';
  }

  async function playTrack(trackId: string, opts?: PlayTrackOptions): Promise<void> {
    if (mode === 'full' && currentTrackId === trackId && !audioError) {
      if (opts?.queueIds !== undefined) {
        queueIds = [...opts.queueIds];
      }
      await togglePlay();
      return;
    }
    await loadAndPlayFullTrack(trackId, opts?.queueIds, opts?.durationHint);
  }

  function loadExcerpt(trackId: string, opts: LoadExcerptOptions): void {
    const token = ++activeToken;
    stopPlayback();
    resetAudioSource();

    mode = 'excerpt';
    currentTrackId = trackId;
    currentTrackFingerprint = lastKnownFingerprints.get(trackId) ?? null;
    audioError = '';
    currentTime = 0;
    totalDuration = 0;
    durationHint = opts.durationHint;
    excerptStart = 0;
    sectionIndex = 0;

    loadWaveformAsync(token, trackId, opts.buckets ?? EXCERPT_WAVEFORM_BUCKETS);

    void ensureStreamUrl(token, trackId).then((url) => {
      if (url && opts.autoPlay && token === activeToken) {
        void startExcerpt(token, trackId, true);
      }
    });
  }

  async function togglePlay(): Promise<void> {
    if (!currentTrackId) return;
    if (isPlaying) {
      stopPlayback();
      return;
    }
    if (mode === 'excerpt') {
      await startExcerpt(activeToken, currentTrackId, false);
    } else {
      await startFull(activeToken, currentTrackId);
    }
  }

  function pause(): void {
    stopPlayback();
  }

  function seek(targetSeconds: number): void {
    const dur = effectiveDuration;
    const clamped =
      dur > 0 ? Math.min(dur, Math.max(0, targetSeconds)) : Math.max(0, targetSeconds);
    currentTime = clamped;
    if (mode === 'excerpt') {
      excerptStart = Math.max(0, Math.min(Math.max(0, dur - EXCERPT_SECS), clamped));
    }
    if (audioEl && currentStreamUrl) {
      audioEl.currentTime = clamped;
    }
  }

  async function replayExcerpt(): Promise<void> {
    if (!currentTrackId) return;
    await startExcerpt(activeToken, currentTrackId, true);
  }

  async function jumpToAnotherSection(): Promise<void> {
    if (!currentTrackId) return;
    sectionIndex += 1;
    await startExcerpt(activeToken, currentTrackId, true);
  }

  async function retryLoad(): Promise<void> {
    if (!currentTrackId) return;
    audioError = '';
    currentStreamUrl = null;
    if (mode === 'excerpt') {
      await startExcerpt(activeToken, currentTrackId, true);
    } else {
      await startFull(activeToken, currentTrackId);
    }
  }

  async function next(): Promise<void> {
    if (mode !== 'full' || queueIds.length === 0) return;
    const idx = currentTrackId !== null ? queueIds.indexOf(currentTrackId) : -1;
    let targetIdx = idx + 1;
    if (targetIdx >= queueIds.length) {
      if (repeatMode === 'all') {
        targetIdx = 0;
      } else {
        stopPlayback();
        return;
      }
    }
    const targetId = queueIds[targetIdx];
    if (!targetId) return;
    await loadAndPlayFullTrack(targetId, undefined, lastKnownDurations.get(targetId));
  }

  async function previous(): Promise<void> {
    if (mode !== 'full' || !currentTrackId) return;
    if (currentTime > PREVIOUS_RESTART_THRESHOLD_SECS) {
      seek(0);
      return;
    }
    if (queueIds.length === 0) return;
    const idx = queueIds.indexOf(currentTrackId);
    let targetIdx = idx - 1;
    if (targetIdx < 0) {
      if (repeatMode === 'all' && queueIds.length > 0) {
        targetIdx = queueIds.length - 1;
      } else {
        seek(0);
        return;
      }
    }
    const targetId = queueIds[targetIdx];
    if (!targetId) return;
    await loadAndPlayFullTrack(targetId, undefined, lastKnownDurations.get(targetId));
  }

  function setVolume(value: number): void {
    const clamped = clampVolume(value);
    volume = clamped;
    if (clamped > 0 && muted) {
      muted = false;
      persistMuted(false);
    }
    persistVolume(clamped);
    syncAudioVolume();
  }

  function toggleMute(): void {
    muted = !muted;
    persistMuted(muted);
    syncAudioVolume();
  }

  function cycleRepeat(): void {
    if (repeatMode === 'off') {
      repeatMode = 'all';
    } else if (repeatMode === 'all') {
      repeatMode = 'one';
    } else {
      repeatMode = 'off';
    }
  }

  function close(): void {
    activeToken += 1;
    stopPlayback();
    resetAudioSource();
    currentTrackId = null;
    currentTrackFingerprint = null;
    queueIds = [];
    waveform = null;
    waveformUnavailable = false;
    isLoadingWaveform = false;
    audioError = '';
    currentTime = 0;
    totalDuration = 0;
    durationHint = null;
    excerptStart = 0;
    sectionIndex = 0;
  }

  function reconcileSnapshot(tracks: ResolvedTrackView[]): void {
    const byId = new SvelteMap<string, ResolvedTrackView>();
    const nextFingerprints = new SvelteMap<string, string>();
    const nextDurations = new SvelteMap<string, number | null>();
    for (const track of tracks) {
      byId.set(track.id, track);
      nextFingerprints.set(track.id, trackFingerprint(track));
      nextDurations.set(track.id, track.durationSecs);
    }
    lastKnownFingerprints = nextFingerprints;
    lastKnownDurations = nextDurations;

    if (queueIds.length > 0) {
      const filtered = queueIds.filter((id) => {
        const track = byId.get(id);
        return track !== undefined && track.availability.status === 'available';
      });
      if (filtered.length !== queueIds.length) {
        queueIds = filtered;
      }
    }

    if (currentTrackId === null) return;
    const current = byId.get(currentTrackId);
    if (!current || current.availability.status !== 'available') {
      close();
      return;
    }

    const nextFingerprint = trackFingerprint(current);
    if (currentTrackFingerprint !== null && currentTrackFingerprint !== nextFingerprint) {
      currentTrackFingerprint = nextFingerprint;
      const wasPlaying = isPlaying;
      const token = ++activeToken;
      resetAudioSource();
      isPlaying = false;
      currentTime = 0;
      totalDuration = 0;
      durationHint = current.durationSecs;
      loadWaveformAsync(
        token,
        current.id,
        mode === 'excerpt' ? EXCERPT_WAVEFORM_BUCKETS : FULL_WAVEFORM_BUCKETS,
      );
      if (wasPlaying) {
        if (mode === 'excerpt') {
          void startExcerpt(token, current.id, true);
        } else {
          void startFull(token, current.id);
        }
      }
    } else if (currentTrackFingerprint === null) {
      currentTrackFingerprint = nextFingerprint;
    }
  }

  return {
    get mode() {
      return mode;
    },
    get currentTrackId() {
      return currentTrackId;
    },
    get queueIds() {
      return queueIds;
    },
    get queueIndex() {
      return queueIndex;
    },
    get repeatMode() {
      return repeatMode;
    },
    get isPlaying() {
      return isPlaying;
    },
    get isLoadingWaveform() {
      return isLoadingWaveform;
    },
    get waveform() {
      return waveform;
    },
    get waveformUnavailable() {
      return waveformUnavailable;
    },
    get audioError() {
      return audioError;
    },
    get currentTime() {
      return currentTime;
    },
    get totalDuration() {
      return totalDuration;
    },
    get durationHint() {
      return durationHint;
    },
    get effectiveDuration() {
      return effectiveDuration;
    },
    get excerptStart() {
      return excerptStart;
    },
    get excerptEnd() {
      return excerptEnd;
    },
    get sectionIndex() {
      return sectionIndex;
    },
    get volume() {
      return volume;
    },
    get muted() {
      return muted;
    },
    get isScrubbing() {
      return isScrubbing;
    },
    get canPrevious() {
      return canPrevious;
    },
    get canNext() {
      return canNext;
    },
    attachAudioElement,
    setScrubbing,
    handleLoadedMetadata,
    handleTimeUpdate,
    handleEnded,
    handleAudioError,
    playTrack,
    loadExcerpt,
    togglePlay,
    pause,
    seek,
    replayExcerpt,
    jumpToAnotherSection,
    retryLoad,
    next,
    previous,
    setVolume,
    toggleMute,
    cycleRepeat,
    close,
    reconcileSnapshot,
  };
}
