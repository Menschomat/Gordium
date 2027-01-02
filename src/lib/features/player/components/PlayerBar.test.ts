import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { AudioPlayer } from '$lib/features/player/state/player.svelte';
import type { ResolvedTrackView } from '$lib/features/workspace/api/workspace';
import PlayerBar from './PlayerBar.svelte';

function makeTrack(overrides: Partial<ResolvedTrackView> = {}): ResolvedTrackView {
  return {
    id: 't-1',
    canonicalPath: '/music/one.mp3',
    rootId: 'r-1',
    filename: 'one.mp3',
    folderPath: '/music',
    title: 'Solar Drift',
    artist: 'DJ Nova',
    mix: null,
    releaseAlbum: null,
    label: null,
    year: null,
    bpm: null,
    musicalKey: null,
    sourceLinks: [],
    playbackReports: [],
    durationSecs: 210,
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

function makeMockPlayer(overrides: Partial<AudioPlayer> = {}): AudioPlayer {
  return {
    mode: 'full',
    currentTrackId: 't-1',
    queueIds: ['t-1', 't-2'],
    queueIndex: 0,
    repeatMode: 'off',
    isPlaying: false,
    isLoadingWaveform: false,
    waveform: { durationSecs: 210, peaks: [0.3, 0.7, 0.5] },
    waveformUnavailable: false,
    audioError: '',
    currentTime: 30,
    totalDuration: 210,
    durationHint: 210,
    effectiveDuration: 210,
    excerptStart: 0,
    excerptEnd: 20,
    sectionIndex: 0,
    volume: 0.85,
    muted: false,
    isScrubbing: false,
    canPrevious: true,
    canNext: true,
    attachAudioElement: vi.fn(),
    setScrubbing: vi.fn(),
    handleLoadedMetadata: vi.fn(),
    handleTimeUpdate: vi.fn(),
    handleEnded: vi.fn(),
    handleAudioError: vi.fn(),
    playTrack: vi.fn().mockResolvedValue(undefined),
    loadExcerpt: vi.fn(),
    togglePlay: vi.fn().mockResolvedValue(undefined),
    pause: vi.fn(),
    seek: vi.fn(),
    replayExcerpt: vi.fn().mockResolvedValue(undefined),
    jumpToAnotherSection: vi.fn().mockResolvedValue(undefined),
    retryLoad: vi.fn().mockResolvedValue(undefined),
    next: vi.fn().mockResolvedValue(undefined),
    previous: vi.fn().mockResolvedValue(undefined),
    setVolume: vi.fn(),
    toggleMute: vi.fn(),
    cycleRepeat: vi.fn(),
    close: vi.fn(),
    reconcileSnapshot: vi.fn(),
    ...overrides,
  };
}

describe('PlayerBar', () => {
  it('renders track metadata and triggers transport, repeat, volume, reveal, and close actions', async () => {
    const player = makeMockPlayer();
    const onRevealTrack = vi.fn();

    render(PlayerBar, {
      player,
      track: makeTrack(),
      onRevealTrack,
    });

    expect(screen.getByRole('contentinfo', { name: 'Audio player' })).toBeInTheDocument();
    expect(screen.getByText('Solar Drift')).toBeInTheDocument();
    expect(screen.getByText('DJ Nova')).toBeInTheDocument();
    expect(screen.getByTestId('waveform-playhead')).toHaveStyle({
      left: `${(30 / 210) * 100}%`,
    });

    await fireEvent.click(screen.getByRole('button', { name: /Solar Drift/ }));
    expect(onRevealTrack).toHaveBeenCalledWith('t-1');

    await fireEvent.click(screen.getByRole('button', { name: 'Play' }));
    expect(player.togglePlay).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Previous track' }));
    expect(player.previous).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Next track' }));
    expect(player.next).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: /Repeat off/ }));
    expect(player.cycleRepeat).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Mute' }));
    expect(player.toggleMute).toHaveBeenCalledTimes(1);

    await fireEvent.input(screen.getByLabelText('Volume'), { target: { value: '0.5' } });
    expect(player.setVolume).toHaveBeenCalledWith(0.5);

    await fireEvent.keyDown(screen.getByRole('slider', { name: 'Audio playback position' }), {
      key: 'ArrowRight',
    });
    expect(player.seek).toHaveBeenCalledWith(35);

    await fireEvent.click(screen.getByRole('button', { name: 'Close player' }));
    expect(player.close).toHaveBeenCalledTimes(1);
  });

  it('shows inline error alert with Retry and Next actions when audioError is set', async () => {
    const player = makeMockPlayer({
      audioError: 'Audio file could not be decoded or played.',
      canNext: true,
    });

    render(PlayerBar, {
      player,
      track: makeTrack(),
      onRevealTrack: vi.fn(),
    });

    expect(screen.getByRole('alert')).toHaveTextContent(
      'Audio file could not be decoded or played.',
    );

    await fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(player.retryLoad).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: 'Next' }));
    expect(player.next).toHaveBeenCalledTimes(1);
  });
});
