import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { GenreView, ResolvedTrackView } from '$lib/features/workspace/api/workspace';
import TrackTable from './TrackTable.svelte';

function makeTracks(count: number): ResolvedTrackView[] {
  return Array.from({ length: count }, (_, idx) => ({
    id: `t-${idx}`,
    canonicalPath: `/music/track-${idx}.mp3`,
    rootId: 'r-1',
    filename: `track-${idx}.mp3`,
    folderPath: '/music',
    title: `Track ${idx}`,
    artist: `Artist ${idx}`,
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
  }));
}

function baseProps(tracks: ResolvedTrackView[], activeTrackId: string | null = null) {
  return {
    tracks,
    genreById: new Map<string, GenreView>(),
    compatibilityByTrackId: new Map(),
    activePlayerProfile: null,
    selectedIds: new Set<string>(),
    allVisibleSelected: false,
    activeTrackId,
    sortKey: 'title' as const,
    sortDir: 'asc' as const,
    isBusy: false,
    colArtist: true,
    colCodec: false,
    colSampleRate: false,
    colBitrate: false,
    colSize: false,
    onToggleSort: vi.fn(),
    onToggleSelectAll: vi.fn(),
    onToggleSelectOne: vi.fn(),
    onSelectActiveTrack: vi.fn(),
    onTableKeydown: vi.fn(),
    onConvertTrack: vi.fn(),
    onRetryTrack: vi.fn(),
  };
}

describe('TrackTable virtualization', () => {
  it('renders all rows without spacers for small libraries', () => {
    render(TrackTable, baseProps(makeTracks(5)));

    expect(screen.getByText('Track 0')).toBeInTheDocument();
    expect(screen.getByText('Track 4')).toBeInTheDocument();
    expect(screen.queryByTestId('virtual-spacer-top')).not.toBeInTheDocument();
    expect(screen.queryByTestId('virtual-spacer-bottom')).not.toBeInTheDocument();
  });

  it('windows rows for large libraries and updates on scroll', async () => {
    render(TrackTable, baseProps(makeTracks(500)));

    const table = screen.getByRole('table');
    expect(table).toHaveAttribute('aria-rowcount', '500');
    expect(screen.getByText('Track 0')).toBeInTheDocument();
    expect(screen.queryByText('Track 499')).not.toBeInTheDocument();
    expect(screen.queryByTestId('virtual-spacer-top')).not.toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-bottom')).toBeInTheDocument();

    const dataRows = table.querySelectorAll('tbody tr[aria-rowindex]');
    expect(dataRows.length).toBeLessThan(80);

    const scroller = screen.getByRole('region', { name: 'Tracks table' });
    scroller.scrollTop = 36 * 200;
    await fireEvent.scroll(scroller);

    expect(screen.queryByText('Track 0')).not.toBeInTheDocument();
    expect(screen.getByText('Track 200')).toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-top')).toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-bottom')).toBeInTheDocument();
  });

  it('scrolls a distant activeTrackId into view', async () => {
    const tracks = makeTracks(500);
    const { rerender } = render(TrackTable, baseProps(tracks, null));
    expect(screen.queryByText('Track 350')).not.toBeInTheDocument();

    await rerender(baseProps(tracks, 't-350'));
    expect(await screen.findByText('Track 350')).toBeInTheDocument();
  });
});
