import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  getAudioStreamUrl,
  getTrackWaveform,
  type ResolvedTrackView,
  type WaveformData,
} from '$lib/features/workspace/api/workspace';
import {
  createAudioPlayer,
  EXCERPT_SECS,
  FULL_WAVEFORM_BUCKETS,
  STORAGE_MUTED_KEY,
  STORAGE_VOLUME_KEY,
} from './player.svelte';

vi.mock('$lib/features/workspace/api/workspace', async () => {
  const actual = await vi.importActual<typeof import('$lib/features/workspace/api/workspace')>(
    '$lib/features/workspace/api/workspace',
  );
  return {
    ...actual,
    getAudioStreamUrl: vi.fn(),
    getTrackWaveform: vi.fn(),
  };
});

const mockedGetAudioStreamUrl = vi.mocked(getAudioStreamUrl);
const mockedGetTrackWaveform = vi.mocked(getTrackWaveform);

function makeTrack(id: string, overrides: Partial<ResolvedTrackView> = {}): ResolvedTrackView {
  return {
    id,
    canonicalPath: `/music/${id}.mp3`,
    rootId: 'r-1',
    filename: `${id}.mp3`,
    folderPath: '/music',
    title: `Track ${id}`,
    artist: 'Artist',
    mix: null,
    releaseAlbum: null,
    label: null,
    year: null,
    bpm: null,
    musicalKey: null,
    sourceLinks: [],
    playbackReports: [],
    durationSecs: 180,
    format: 'MP3',
    detectedContainer: 'MP3',
    extensionMismatch: false,
    codec: 'MP3',
    sampleRateHz: 44100,
    bitDepth: null,
    bitrateKbps: 320,
    bitrateKind: 'cbr',
    channels: 2,
    hasArtwork: false,
    integratedLufs: null,
    truePeakDbtp: null,
    replayGainDb: null,
    originalGenres: [],
    previousOriginalGenres: null,
    sourceTagsChanged: false,
    approvedGenreId: null,
    swipeDeferred: false,
    availability: { status: 'available' },
    fileSize: 1024,
    id3Locked: false,
    resolution: { kind: 'missing' },
    ...overrides,
  };
}

function makeFakeAudio(duration = 180) {
  const attrs = new Map<string, string>();
  const fake = {
    src: '',
    currentTime: 0,
    duration,
    volume: 1,
    muted: false,
    play: vi.fn().mockResolvedValue(undefined),
    pause: vi.fn(),
    load: vi.fn(),
    removeAttribute: vi.fn((name: string) => {
      attrs.delete(name);
      if (name === 'src') fake.src = '';
    }),
  };
  return fake as unknown as HTMLAudioElement & {
    play: ReturnType<typeof vi.fn>;
    pause: ReturnType<typeof vi.fn>;
    load: ReturnType<typeof vi.fn>;
    removeAttribute: ReturnType<typeof vi.fn>;
  };
}

function makeWaveform(durationSecs = 180): WaveformData {
  return {
    durationSecs,
    peaks: [0.2, 0.6, 0.9, 0.4],
  };
}

async function flushMicrotasks(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await Promise.resolve();
  }
}

describe('createAudioPlayer', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    mockedGetAudioStreamUrl.mockImplementation((id) =>
      Promise.resolve(`http://127.0.0.1:9999/tok/${id}`),
    );
    mockedGetTrackWaveform.mockImplementation(() => Promise.resolve(makeWaveform(180)));
  });

  it('plays full tracks and navigates queue with next/previous and 3s restart', async () => {
    const player = createAudioPlayer();
    const audio = makeFakeAudio();
    player.attachAudioElement(audio);
    player.reconcileSnapshot([makeTrack('a'), makeTrack('b'), makeTrack('c')]);

    await player.playTrack('a', { queueIds: ['a', 'b', 'c'], durationHint: 180 });
    expect(player.mode).toBe('full');
    expect(player.currentTrackId).toBe('a');
    expect(player.isPlaying).toBe(true);
    expect(player.queueIndex).toBe(0);
    expect(player.canNext).toBe(true);
    expect(audio.play).toHaveBeenCalledTimes(1);
    expect(mockedGetTrackWaveform).toHaveBeenCalledWith('a', FULL_WAVEFORM_BUCKETS);

    await player.next();
    expect(player.currentTrackId).toBe('b');
    expect(player.queueIndex).toBe(1);

    // Past 3s threshold, previous restarts the current track instead of going back
    audio.currentTime = 12;
    player.handleTimeUpdate();
    await player.previous();
    expect(player.currentTrackId).toBe('b');
    expect(player.currentTime).toBe(0);
    expect(audio.currentTime).toBe(0);

    // At <= 3s, previous navigates to the prior track
    await player.previous();
    expect(player.currentTrackId).toBe('a');
  });

  it('respects repeat modes (off, all, one) on handleEnded', async () => {
    const player = createAudioPlayer();
    const audio = makeFakeAudio();
    player.attachAudioElement(audio);
    player.reconcileSnapshot([makeTrack('a'), makeTrack('b')]);

    await player.playTrack('b', { queueIds: ['a', 'b'] });
    expect(player.repeatMode).toBe('off');
    player.handleEnded();
    expect(player.isPlaying).toBe(false);
    expect(player.currentTrackId).toBe('b');

    player.cycleRepeat();
    expect(player.repeatMode).toBe('all');
    player.handleEnded();
    await flushMicrotasks();
    expect(player.currentTrackId).toBe('a');

    player.cycleRepeat();
    expect(player.repeatMode).toBe('one');
    audio.currentTime = 90;
    player.handleTimeUpdate();
    player.handleEnded();
    await flushMicrotasks();
    expect(player.currentTrackId).toBe('a');
    expect(player.currentTime).toBe(0);

    player.cycleRepeat();
    expect(player.repeatMode).toBe('off');
  });

  it('loads excerpts, jumps sections, and auto-stops at excerptEnd', async () => {
    mockedGetTrackWaveform.mockImplementationOnce(() => Promise.resolve(makeWaveform(200)));
    const player = createAudioPlayer();
    const audio = makeFakeAudio(200);
    player.attachAudioElement(audio);

    player.loadExcerpt('s1', { durationHint: 200, autoPlay: true, buckets: 80 });
    await flushMicrotasks();

    expect(player.mode).toBe('excerpt');
    expect(player.currentTrackId).toBe('s1');
    expect(player.isPlaying).toBe(true);
    expect(player.excerptStart).toBe(100); // 200 * 0.5
    expect(player.excerptEnd).toBe(100 + EXCERPT_SECS);

    audio.currentTime = 121;
    player.handleTimeUpdate();
    expect(player.isPlaying).toBe(false);

    await player.jumpToAnotherSection();
    expect(player.sectionIndex).toBe(1);
    expect(player.excerptStart).toBe(50); // 200 * 0.25
    expect(player.isPlaying).toBe(true);
  });

  it('handles mode handoff and cancels stale stream responses', async () => {
    let resolveSlowUrl!: (url: string) => void;
    mockedGetAudioStreamUrl.mockImplementationOnce(
      () => new Promise<string>((resolve) => (resolveSlowUrl = resolve)),
    );
    mockedGetAudioStreamUrl.mockImplementationOnce(() =>
      Promise.resolve('http://127.0.0.1:9999/tok/fast'),
    );

    const player = createAudioPlayer();
    const audio = makeFakeAudio();
    player.attachAudioElement(audio);

    const slowPromise = player.playTrack('slow');
    player.loadExcerpt('fast', { durationHint: 120, autoPlay: true });
    await flushMicrotasks();

    resolveSlowUrl('http://127.0.0.1:9999/tok/slow');
    await slowPromise;
    await flushMicrotasks();

    expect(player.mode).toBe('excerpt');
    expect(player.currentTrackId).toBe('fast');
    expect(audio.src).toBe('http://127.0.0.1:9999/tok/fast');
  });

  it('reconciles snapshot deletions and in-place conversions', async () => {
    const player = createAudioPlayer();
    const audio = makeFakeAudio();
    player.attachAudioElement(audio);

    const original = makeTrack('t1', {
      canonicalPath: '/music/t1.wav',
      fileSize: 5000,
    });
    const other = makeTrack('t2');
    player.reconcileSnapshot([original, other]);

    await player.playTrack('t1', { queueIds: ['t1', 't2'] });
    expect(player.isPlaying).toBe(true);

    // Simulate in-place WAV -> AIFF conversion (same id, new path & size)
    const converted = makeTrack('t1', {
      canonicalPath: '/music/t1.aiff',
      format: 'AIFF',
      fileSize: 4800,
    });
    player.reconcileSnapshot([converted, other]);
    await flushMicrotasks();
    expect(mockedGetAudioStreamUrl).toHaveBeenCalledTimes(2);
    expect(player.currentTrackId).toBe('t1');

    // Simulate track deleted/trashed
    player.reconcileSnapshot([other]);
    expect(player.currentTrackId).toBeNull();
    expect(player.isPlaying).toBe(false);
    expect(player.queueIds).toEqual([]);
  });

  it('persists volume and mute settings to localStorage', () => {
    const player = createAudioPlayer();
    const audio = makeFakeAudio();
    player.attachAudioElement(audio);

    player.setVolume(0.4);
    expect(player.volume).toBe(0.4);
    expect(audio.volume).toBe(0.4);
    expect(localStorage.getItem(STORAGE_VOLUME_KEY)).toBe('0.4');

    player.toggleMute();
    expect(player.muted).toBe(true);
    expect(audio.muted).toBe(true);
    expect(localStorage.getItem(STORAGE_MUTED_KEY)).toBe('true');

    // Increasing volume clears mute
    player.setVolume(0.6);
    expect(player.muted).toBe(false);
    expect(localStorage.getItem(STORAGE_MUTED_KEY)).toBe('false');

    const restored = createAudioPlayer();
    expect(restored.volume).toBe(0.6);
    expect(restored.muted).toBe(false);
  });

  it('syncs currentTime smoothly via requestAnimationFrame while playing', async () => {
    const callbacks: FrameRequestCallback[] = [];
    const rafSpy = vi
      .spyOn(globalThis, 'requestAnimationFrame')
      .mockImplementation((cb: FrameRequestCallback) => {
        callbacks.push(cb);
        return callbacks.length;
      });
    const cancelSpy = vi.spyOn(globalThis, 'cancelAnimationFrame').mockImplementation(() => {});

    try {
      const player = createAudioPlayer();
      const audio = makeFakeAudio(180);
      player.attachAudioElement(audio);
      player.reconcileSnapshot([makeTrack('a')]);

      await player.playTrack('a');
      expect(rafSpy).toHaveBeenCalled();

      audio.currentTime = 42.5;
      const frame = callbacks.shift();
      expect(frame).toBeDefined();
      frame?.(16);
      expect(player.currentTime).toBe(42.5);

      player.pause();
      expect(cancelSpy).toHaveBeenCalled();
    } finally {
      rafSpy.mockRestore();
      cancelSpy.mockRestore();
    }
  });
});
