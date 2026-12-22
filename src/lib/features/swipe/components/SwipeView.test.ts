import { fireEvent, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { openExternalUrl, type WorkspaceSnapshot } from '$lib/features/workspace/api/workspace';
import { emptySnapshot } from '$lib/features/workspace/state/helpers';
import SwipeView from './SwipeView.svelte';

vi.mock('$lib/features/workspace/api/workspace', async () => {
  const actual = await vi.importActual<typeof import('$lib/features/workspace/api/workspace')>(
    '$lib/features/workspace/api/workspace',
  );
  return {
    ...actual,
    getTrackWaveform: vi.fn().mockRejectedValue(new Error('waveform unavailable in jsdom')),
    getAudioStreamUrl: vi.fn().mockRejectedValue(new Error('audio unavailable in jsdom')),
    openExternalUrl: vi.fn().mockResolvedValue(undefined),
  };
});

function makeSwipeSnapshot(deferredB = false): WorkspaceSnapshot {
  const base = emptySnapshot();
  return {
    ...base,
    roots: [{ id: 'r-1', path: '/music', addedAtMs: 1 }],
    genres: [
      {
        id: 'g-afro',
        name: 'Afro House',
        parentId: null,
        sortOrder: 0,
        fullPath: 'Afro House',
        hasNameCollision: false,
        directCount: 0,
        inclusiveCount: 0,
      },
      {
        id: 'g-house',
        name: 'House',
        parentId: null,
        sortOrder: 1,
        fullPath: 'House',
        hasNameCollision: false,
        directCount: 0,
        inclusiveCount: 0,
      },
    ],
    pinnedGenreIds: ['g-afro', 'g-house'],
    tracks: [
      {
        id: 't-a',
        canonicalPath: '/music/a.wav',
        rootId: 'r-1',
        filename: 'a.wav',
        folderPath: '/music',
        title: 'Track A',
        artist: 'Artist A',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 45,
        format: 'WAV',
        detectedContainer: 'WAV',
        extensionMismatch: false,
        codec: 'PCM',
        sampleRateHz: 44100,
        bitDepth: 16,
        bitrateKbps: 1411,
        bitrateKind: 'pcm_calculated',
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
        fileSize: 100,
        id3Locked: false,
        resolution: { kind: 'missing' },
      },
      {
        id: 't-b',
        canonicalPath: '/music/b.aiff',
        rootId: 'r-1',
        filename: 'b.aiff',
        folderPath: '/music',
        title: 'Track B',
        artist: 'Artist B',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 30,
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
        integratedLufs: null,
        truePeakDbtp: null,
        replayGainDb: null,
        originalGenres: [],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: null,
        swipeDeferred: deferredB,
        availability: { status: 'available' },
        fileSize: 100,
        id3Locked: false,
        resolution: { kind: 'missing' },
      },
    ],
    counts: {
      total: 2,
      assigned: 0,
      missingFresh: deferredB ? 1 : 2,
      missingLater: deferredB ? 1 : 0,
      unrecognized: 0,
      conflict: 0,
      lockedFormat: 0,
      unavailable: 0,
      offline: 0,
      unreadable: 0,
      duplicates: 0,
    },
    undoLabel: 'Previous action',
    undoCount: 1,
  };
}

describe('SwipeView', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('shows empty taxonomy recovery when no genres exist', async () => {
    const user = userEvent.setup();
    const onCreateGenre = vi.fn().mockResolvedValue(undefined);
    render(SwipeView, {
      snapshot: emptySnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack: vi.fn().mockResolvedValue(true),
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre,
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    expect(screen.getByText('Add a genre first')).toBeInTheDocument();
    await user.type(screen.getByLabelText('First genre name'), 'House');
    await user.click(screen.getByRole('button', { name: 'Add' }));
    expect(onCreateGenre).toHaveBeenCalledWith('House', null);
  });

  it('assigns via digit key, defers via ArrowRight, and ignores digits while searching genres', async () => {
    const user = userEvent.setup();
    const onAssignTrack = vi.fn().mockResolvedValue(true);
    const onDeferTrack = vi.fn().mockResolvedValue(true);

    render(SwipeView, {
      snapshot: makeSwipeSnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack,
      onDeferTrack,
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    expect(screen.getByText('Track A')).toBeInTheDocument();

    // Open All genres picker and type "1" — must NOT trigger assignment shortcut.
    await user.click(screen.getByRole('button', { name: /All genres/i }));
    const searchInput = screen.getByLabelText('Search genres');
    await user.type(searchInput, '1');
    expect(onAssignTrack).not.toHaveBeenCalled();

    await user.click(screen.getByRole('button', { name: 'Close' }));

    // Keyboard shortcut "1" assigns Track A to Afro House.
    await fireEvent.keyDown(window, { key: '1' });
    expect(onAssignTrack).toHaveBeenCalledWith('t-a', 'g-afro');

    // Keyboard shortcut ArrowRight defers Track B without assigning.
    expect(await screen.findByText('Track B')).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: 'ArrowRight' });
    expect(onDeferTrack).toHaveBeenCalledWith('t-b');

    // Pass completes without recycling deferred Track B.
    expect(await screen.findByText('Pass complete')).toBeInTheDocument();
  });

  it('retains the current card when assignment save fails', async () => {
    const user = userEvent.setup();
    const onAssignTrack = vi.fn().mockResolvedValue(false);
    render(SwipeView, {
      snapshot: makeSwipeSnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack,
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    await user.click(screen.getByRole('button', { name: /Afro House/i }));
    expect(onAssignTrack).toHaveBeenCalledWith('t-a', 'g-afro');
    expect(screen.getByText('Track A')).toBeInTheDocument();
  });

  it('requires warning confirmation before moving a track to Trash', async () => {
    const user = userEvent.setup();
    const onTrashTrack = vi.fn().mockResolvedValue(true);

    render(SwipeView, {
      snapshot: makeSwipeSnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack: vi.fn().mockResolvedValue(true),
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack,
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    await user.click(screen.getByRole('button', { name: 'Move to Trash' }));
    expect(screen.getByRole('dialog', { name: 'Move song to Trash?' })).toBeInTheDocument();
    expect(screen.getByText('/music/a.wav')).toBeInTheDocument();

    // Cancel keeps the track.
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onTrashTrack).not.toHaveBeenCalled();

    // Confirm moves to Trash and advances.
    await user.click(screen.getByRole('button', { name: 'Move to Trash' }));
    const dialogButtons = screen.getAllByRole('button', { name: 'Move to Trash' });
    const confirmBtn = dialogButtons[dialogButtons.length - 1];
    expect(confirmBtn).toBeDefined();
    if (confirmBtn) {
      await user.click(confirmBtn);
    }
    expect(onTrashTrack).toHaveBeenCalledWith('t-a');
    expect(await screen.findByText('Track B')).toBeInTheDocument();
  });

  it('locks unpinned genres at 12 pins without checkboxes and assigns 10th pin via 0 key', async () => {
    const user = userEvent.setup();
    const onSetPinnedGenres = vi.fn().mockResolvedValue(undefined);
    const onAssignTrack = vi.fn().mockResolvedValue(true);

    const genres = Array.from({ length: 13 }, (_, idx) => ({
      id: `g-${idx + 1}`,
      name: `Genre ${idx + 1}`,
      parentId: null,
      sortOrder: idx,
      fullPath: `Genre ${idx + 1}`,
      hasNameCollision: false,
      directCount: 0,
      inclusiveCount: 0,
    }));
    const pinnedGenreIds = genres.slice(0, 12).map((g) => g.id);

    render(SwipeView, {
      snapshot: {
        ...makeSwipeSnapshot(),
        genres,
        pinnedGenreIds,
      },
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack,
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres,
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    // Pressing "0" assigns the 10th pinned genre.
    await fireEvent.keyDown(window, { key: '0' });
    expect(onAssignTrack).toHaveBeenCalledWith('t-a', 'g-10');

    // Open the pin editor modal.
    await user.click(screen.getByRole('button', { name: 'Pins' }));
    expect(screen.getByRole('dialog', { name: 'Pinned genre buttons' })).toBeInTheDocument();
    expect(screen.queryAllByRole('checkbox')).toHaveLength(0);
    expect(screen.getByText('12 / 12 pinned')).toBeInTheDocument();

    // 13th unpinned genre is locked (disabled).
    const genre13Btn = screen.getByRole('button', { name: /Genre 13/i });
    expect(genre13Btn).toBeDisabled();

    // Digits inside the pin modal must not trigger track assignment.
    onAssignTrack.mockClear();
    await fireEvent.keyDown(window, { key: '1' });
    expect(onAssignTrack).not.toHaveBeenCalled();

    // Unpin Genre 1, which unlocks Genre 13.
    await user.click(screen.getByRole('button', { name: 'Unpin Genre 1' }));
    expect(screen.getByText('11 / 12 pinned')).toBeInTheDocument();
    expect(genre13Btn).not.toBeDisabled();

    // Pin Genre 13 and save once.
    await user.click(genre13Btn);
    expect(screen.getByText('12 / 12 pinned')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Save pins' }));

    expect(onSetPinnedGenres).toHaveBeenCalledTimes(1);
    expect(onSetPinnedGenres).toHaveBeenCalledWith([
      'g-2',
      'g-3',
      'g-4',
      'g-5',
      'g-6',
      'g-7',
      'g-8',
      'g-9',
      'g-10',
      'g-11',
      'g-12',
      'g-13',
    ]);
  });

  it('opens SoundCloud search in browser and opens MusicBrainz auto-lookup modal', async () => {
    const user = userEvent.setup();
    const onAssignTrack = vi.fn().mockResolvedValue(true);
    const onSuggestMetadata = vi.fn().mockResolvedValue({
      title: 'Track A',
      artist: 'Artist A',
      mix: null,
      searchQuery: 'Artist A Track A',
      cleanedItems: [],
    });
    const onLookupMusicBrainz = vi.fn().mockResolvedValue([]);

    render(SwipeView, {
      snapshot: makeSwipeSnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack,
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onSuggestMetadata,
      onSaveMetadata: vi.fn().mockResolvedValue(true),
      onAddSourceLink: vi.fn().mockResolvedValue(true),
      onRemoveSourceLink: vi.fn().mockResolvedValue(undefined),
      onLookupMusicBrainz,
      onReturnToLibrary: vi.fn(),
    });

    await user.click(screen.getByRole('button', { name: 'SoundCloud' }));
    expect(openExternalUrl).toHaveBeenCalledWith(
      'https://soundcloud.com/search?q=Artist%20A%20Track%20A',
    );
    expect(await screen.findByText('Opened SoundCloud search in browser')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'MusicBrainz' }));
    expect(await screen.findByRole('dialog', { name: 'Metadata Workbench' })).toBeInTheDocument();
    expect(onSuggestMetadata).toHaveBeenCalledWith('t-a');
    expect(onLookupMusicBrainz).toHaveBeenCalledWith(
      'Artist A Track A',
      'Artist A',
      'Track A',
      null,
      45,
    );

    // Swipe digit shortcuts must be blocked while the modal is open.
    await fireEvent.keyDown(window, { key: '1' });
    expect(onAssignTrack).not.toHaveBeenCalled();
  });

  it('sanitizes brackets, catalog codes, and duplicate artists in SoundCloud queries', async () => {
    const user = userEvent.setup();
    const base = makeSwipeSnapshot();
    const first = base.tracks[0];
    expect(first).toBeDefined();
    if (!first) return;

    const { rerender } = render(SwipeView, {
      snapshot: {
        ...base,
        tracks: [
          {
            ...first,
            artist: 'DJ Dreckisch',
            title: 'Alarm [Master v3] (-1dB)',
          },
        ],
      },
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack: vi.fn().mockResolvedValue(true),
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onReturnToLibrary: vi.fn(),
    });

    await user.click(screen.getByRole('button', { name: 'SoundCloud' }));
    expect(openExternalUrl).toHaveBeenCalledWith(
      'https://soundcloud.com/search?q=DJ%20Dreckisch%20Alarm',
    );

    vi.mocked(openExternalUrl).mockClear();
    await rerender({
      snapshot: {
        ...base,
        tracks: [
          {
            ...first,
            artist: 'KALTE LIEBE',
            title: 'Kalte Liebe - Rosen Sind Rot VNR053',
          },
        ],
      },
    });
    await user.click(screen.getByRole('button', { name: 'SoundCloud' }));
    expect(openExternalUrl).toHaveBeenCalledWith(
      'https://soundcloud.com/search?q=Kalte%20Liebe%20Rosen%20Sind%20Rot',
    );
  });

  it('syncs track metadata and cover art from pasted SoundCloud link', async () => {
    const user = userEvent.setup();
    const onSyncSoundCloud = vi.fn().mockResolvedValue(true);

    render(SwipeView, {
      snapshot: makeSwipeSnapshot(),
      mode: 'fresh',
      isBusy: false,
      onModeChange: vi.fn(),
      onAssignTrack: vi.fn().mockResolvedValue(true),
      onDeferTrack: vi.fn().mockResolvedValue(true),
      onTrashTrack: vi.fn().mockResolvedValue(true),
      onUndo: vi.fn().mockResolvedValue(undefined),
      onSetPinnedGenres: vi.fn().mockResolvedValue(undefined),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn().mockResolvedValue(undefined),
      onSyncSoundCloud,
      onReturnToLibrary: vi.fn(),
    });

    const input = screen.getByLabelText('SoundCloud track URL');
    await user.type(input, 'https://soundcloud.com/kalte-liebe/rosen-sind-rot');
    await user.click(screen.getByRole('button', { name: 'Sync' }));

    expect(onSyncSoundCloud).toHaveBeenCalledWith(
      't-a',
      'https://soundcloud.com/kalte-liebe/rosen-sind-rot',
    );
    expect(input).toHaveValue('');
  });
});
