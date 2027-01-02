<script lang="ts">
  import { untrack } from 'svelte';
  import WaveformScrubber from '$lib/ui/WaveformScrubber.svelte';
  import {
    formatDuration,
    getAudioStreamUrl,
    getTrackWaveform,
    type WaveformData,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    trackId: string;
    durationHint: number | null;
    autoPlayRequested: boolean;
    onPlaybackStateChange?: (playing: boolean) => void;
    onSkipRequested?: () => void;
  }

  const EXCERPT_SECS = 20;

  let { trackId, durationHint, autoPlayRequested, onPlaybackStateChange, onSkipRequested }: Props =
    $props();

  let audioEl = $state<HTMLAudioElement | null>(null);
  let currentStreamUrl: string | null = null;
  let waveform = $state<WaveformData | null>(null);
  let waveformUnavailable = $state(false);
  let isPlaying = $state(false);
  let isLoadingWaveform = $state(false);
  let audioError = $state('');
  let currentTime = $state(0);
  let totalDuration = $state(0);
  let excerptStart = $state(0);
  let sectionIndex = $state(0);
  let volume = $state(0.85);
  let isScrubbing = $state(false);
  let activeToken = 0;

  const effectiveDuration = $derived(
    totalDuration > 0 ? totalDuration : (waveform?.durationSecs ?? durationHint ?? 0),
  );
  const excerptEnd = $derived(Math.min(effectiveDuration, excerptStart + EXCERPT_SECS));

  function computeExcerptStart(duration: number, idx: number): number {
    if (!Number.isFinite(duration) || duration <= EXCERPT_SECS) {
      return 0;
    }
    const maxStart = Math.max(0, duration - EXCERPT_SECS);
    const ratios = [0.5, 0.25, 0.72, 0.1, 0.85];
    const ratio = ratios[idx % ratios.length] ?? 0.5;
    return Math.max(0, Math.min(maxStart, duration * ratio));
  }

  function stopAudioInternal() {
    if (audioEl) {
      audioEl.pause();
    }
    isPlaying = false;
    onPlaybackStateChange?.(false);
  }

  async function ensureStreamUrl(token: number, id: string): Promise<string | null> {
    if (token !== activeToken) return null;
    if (currentStreamUrl) return currentStreamUrl;
    try {
      const url = await getAudioStreamUrl(id);
      if (token !== activeToken || !audioEl) return null;
      currentStreamUrl = url;
      audioEl.src = url;
      audioEl.volume = volume;
      audioEl.load();
      return url;
    } catch {
      if (token !== activeToken) return null;
      audioError = 'Audio stream could not be prepared. Click Retry or Skip to continue.';
      return null;
    }
  }

  // Load real waveform asynchronously & attach instant loopback HTTP Range stream.
  $effect(() => {
    const currentId = trackId;
    const shouldAutoPlay = untrack(() => autoPlayRequested);
    const token = ++activeToken;

    untrack(() => stopAudioInternal());
    currentStreamUrl = null;
    if (audioEl) {
      audioEl.removeAttribute('src');
      audioEl.load();
    }

    waveform = null;
    waveformUnavailable = false;
    audioError = '';
    currentTime = 0;
    totalDuration = 0;
    excerptStart = 0;
    sectionIndex = 0;

    isLoadingWaveform = true;
    void getTrackWaveform(currentId, 80)
      .then((data) => {
        if (token !== activeToken) return;
        waveform = data;
        if (totalDuration <= 0 && data.durationSecs > 0) {
          totalDuration = data.durationSecs;
          excerptStart = computeExcerptStart(data.durationSecs, 0);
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

    void ensureStreamUrl(token, currentId).then((url) => {
      if (url && shouldAutoPlay && token === activeToken) {
        void startExcerpt(token, true);
      }
    });

    return () => {
      if (token === activeToken) {
        activeToken++;
      }
      if (audioEl) {
        audioEl.pause();
      }
    };
  });

  $effect(() => {
    if (audioEl) {
      audioEl.volume = volume;
    }
  });

  async function startExcerpt(token: number, forceStart: boolean) {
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
        // Metadata may not be loaded yet; loadedmetadata handler will clamp.
      }
    }
    try {
      await audioEl.play();
      if (token !== activeToken) {
        audioEl.pause();
        return;
      }
      isPlaying = true;
      onPlaybackStateChange?.(true);
    } catch {
      if (token !== activeToken) return;
      isPlaying = false;
      onPlaybackStateChange?.(false);
      audioError = 'Audio preview could not start. Click Retry or Skip to continue.';
    }
  }

  export async function togglePlay() {
    if (!audioEl) return;
    if (isPlaying) {
      stopAudioInternal();
    } else {
      await startExcerpt(activeToken, false);
    }
  }

  export async function replayExcerpt() {
    await startExcerpt(activeToken, true);
  }

  export async function jumpToAnotherSection() {
    sectionIndex += 1;
    await startExcerpt(activeToken, true);
  }

  function retryLoad() {
    audioError = '';
    currentStreamUrl = null;
    void startExcerpt(activeToken, true);
  }

  function handleLoadedMetadata() {
    if (!audioEl) return;
    if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
      totalDuration = audioEl.duration;
      excerptStart = computeExcerptStart(audioEl.duration, sectionIndex);
      if (currentTime === 0 && excerptStart > 0) {
        audioEl.currentTime = excerptStart;
        currentTime = excerptStart;
      }
    }
  }

  function handleTimeUpdate() {
    if (!audioEl || isScrubbing) return;
    currentTime = audioEl.currentTime;
    if (effectiveDuration > EXCERPT_SECS && currentTime >= excerptEnd) {
      stopAudioInternal();
    }
  }

  function handleEnded() {
    stopAudioInternal();
  }

  function handleAudioError() {
    if (!currentStreamUrl) return;
    isPlaying = false;
    onPlaybackStateChange?.(false);
    audioError = 'Audio file could not be decoded or played.';
  }

  function handleSeek(targetTime: number) {
    currentTime = targetTime;
    excerptStart = Math.max(0, Math.min(Math.max(0, effectiveDuration - EXCERPT_SECS), targetTime));
    if (audioEl && currentStreamUrl) {
      audioEl.currentTime = targetTime;
    }
  }
</script>

<div class="space-y-3" data-no-swipe="true">
  <audio
    bind:this={audioEl}
    preload="metadata"
    onloadedmetadata={handleLoadedMetadata}
    ontimeupdate={handleTimeUpdate}
    onended={handleEnded}
    onerror={handleAudioError}
  ></audio>

  <WaveformScrubber
    {waveform}
    isLoading={isLoadingWaveform}
    unavailable={waveformUnavailable}
    {currentTime}
    duration={effectiveDuration}
    onSeek={handleSeek}
    onScrubStateChange={(scrubbing) => (isScrubbing = scrubbing)}
  />

  <!-- Time & controls -->
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
    <span class="font-medium text-neutral-600 tabular-nums dark:text-neutral-300">
      {formatDuration(currentTime)} / {formatDuration(effectiveDuration)}
    </span>

    <div class="flex items-center gap-1.5">
      <button
        type="button"
        onclick={() => void togglePlay()}
        class="rounded-lg bg-neutral-900 px-3.5 py-1.5 font-medium text-white hover:bg-neutral-800 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
      >
        {isPlaying ? 'Pause' : 'Play excerpt'}
      </button>
      <button
        type="button"
        onclick={() => void replayExcerpt()}
        title="Replay excerpt (R)"
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Replay
      </button>
      <button
        type="button"
        onclick={() => void jumpToAnotherSection()}
        title="Jump to another section (N)"
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Another section
      </button>
    </div>

    <label class="flex items-center gap-1.5 text-neutral-500 dark:text-neutral-400">
      <span>Vol</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        bind:value={volume}
        aria-label="Volume"
        class="w-16 accent-amber-600"
      />
    </label>
  </div>

  {#if audioError}
    <div
      role="alert"
      class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
    >
      <span>{audioError}</span>
      <div class="flex items-center gap-2">
        <button type="button" onclick={retryLoad} class="font-medium underline">Retry</button>
        {#if onSkipRequested}
          <button type="button" onclick={onSkipRequested} class="font-medium underline">
            Skip (Later)
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>
