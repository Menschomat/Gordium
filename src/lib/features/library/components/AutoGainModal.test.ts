import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ResolvedTrackView } from '$lib/features/workspace/api/workspace';
import AutoGainModal from './AutoGainModal.svelte';

function makeTrack(overrides: Partial<ResolvedTrackView> = {}): ResolvedTrackView {
  return {
    id: 't-1',
    canonicalPath: '/music/track.aiff',
    rootId: 'r-1',
    filename: 'track.aiff',
    folderPath: '/music',
    title: 'Acid Groove',
    artist: 'DJ Test',
    mix: null,
    releaseAlbum: null,
    label: null,
    year: null,
    bpm: 140,
    musicalKey: '8A',
    sourceLinks: [],
    playbackReports: [],
    durationSecs: 300,
    format: 'AIFF',
    detectedContainer: 'AIFF',
    extensionMismatch: false,
    codec: 'PCM',
    sampleRateHz: 44100,
    bitDepth: 16,
    bitrateKbps: 1411,
    bitrateKind: 'pcm_calculated',
    channels: 2,
    hasArtwork: false,
    integratedLufs: -12.0,
    truePeakDbtp: -0.5,
    replayGainDb: null,
    originalGenres: ['Techno'],
    previousOriginalGenres: null,
    sourceTagsChanged: false,
    approvedGenreId: null,
    swipeDeferred: false,
    availability: { status: 'available' },
    fileSize: 50_000_000,
    id3Locked: false,
    resolution: { kind: 'missing' },
    ...overrides,
  };
}

describe('AutoGainModal', () => {
  it('caps gain when Prevent clipping is enabled and passes target to onApply', async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const onAnalyze = vi.fn().mockResolvedValue(undefined);

    render(AutoGainModal, {
      tracks: [
        makeTrack({
          id: 't-hot',
          title: 'Hot Track',
          integratedLufs: -12.0,
          truePeakDbtp: -0.5,
        }),
        makeTrack({
          id: 't-new',
          title: 'Unanalyzed Track',
          integratedLufs: null,
          truePeakDbtp: null,
        }),
        makeTrack({
          id: 't-wav',
          title: 'Locked WAV',
          format: 'WAV',
          id3Locked: true,
          integratedLufs: -11.0,
          truePeakDbtp: -2.0,
        }),
      ],
      targetLufs: -9.0,
      isBusy: false,
      onAnalyze,
      onApply,
      onClose: vi.fn(),
    });

    // With Prevent clipping ON (default), -12 LUFS / -0.5 dBTP targeting -9.0 LUFS caps at -0.50 dB.
    expect(screen.getByText('-9.0 LUFS')).toBeInTheDocument();
    expect(screen.getByText('-0.50 dB')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Analyze loudness (1)' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Analyze loudness (1)' }));
    expect(onAnalyze).toHaveBeenCalledWith(['t-new']);

    // Unchecking Prevent clipping removes the cap -> +3.00 dB.
    await user.click(screen.getByLabelText('Prevent clipping (-1.0 dBTP ceiling)'));
    expect(screen.getByText('+3.00 dB')).toBeInTheDocument();

    // Preset button changes target to -14 LUFS.
    await user.click(screen.getByRole('button', { name: '-14 LUFS (Streaming)' }));
    expect(screen.getByText('-14.0 LUFS')).toBeInTheDocument();
    expect(screen.getByText('-2.00 dB')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Write ReplayGain tags (1)' }));
    expect(onApply).toHaveBeenCalledWith(['t-hot'], -14, false);
  });
});
