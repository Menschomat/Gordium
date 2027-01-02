import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type {
  ConversionPreview,
  ConversionReport,
  ImpactPreview,
  WorkspaceSnapshot,
} from '$lib/features/workspace/api/workspace';
import { emptySnapshot } from '$lib/features/workspace/state/helpers';
import LibraryView from './LibraryView.svelte';

function makeLibrarySnapshot(): WorkspaceSnapshot {
  const base = emptySnapshot();
  return {
    ...base,
    roots: [{ id: 'r-1', path: '/music', addedAtMs: 1 }],
    genres: [
      {
        id: 'g-house',
        name: 'House',
        parentId: null,
        sortOrder: 0,
        fullPath: 'House',
        hasNameCollision: false,
        directCount: 1,
        inclusiveCount: 2,
      },
      {
        id: 'g-afro',
        name: 'Afro House',
        parentId: 'g-house',
        sortOrder: 0,
        fullPath: 'House / Afro House',
        hasNameCollision: false,
        directCount: 1,
        inclusiveCount: 1,
      },
    ],
    tracks: [
      {
        id: 't-house',
        canonicalPath: '/music/deep.aiff',
        rootId: 'r-1',
        filename: 'deep.aiff',
        folderPath: '/music',
        title: 'Deep Cut',
        artist: 'DJ A',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 180,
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
        originalGenres: ['House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-house',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 100,
        id3Locked: false,
        resolution: { kind: 'approved', genreId: 'g-house' },
      },
      {
        id: 't-afro',
        canonicalPath: '/music/crate/afro.mp3',
        rootId: 'r-1',
        filename: 'afro.mp3',
        folderPath: '/music/crate',
        title: 'Drum Call',
        artist: 'DJ B',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 200,
        format: 'MP3',
        detectedContainer: 'MP3',
        extensionMismatch: false,
        codec: 'MP3',
        sampleRateHz: 44100,
        bitDepth: null,
        bitrateKbps: 320,
        bitrateKind: 'average',
        channels: 2,
        hasArtwork: false,
        integratedLufs: null,
        truePeakDbtp: null,
        replayGainDb: null,
        originalGenres: ['Afro House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-afro',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 100,
        id3Locked: false,
        resolution: { kind: 'approved', genreId: 'g-afro' },
      },
    ],
    counts: {
      total: 2,
      assigned: 2,
      missingFresh: 0,
      missingLater: 0,
      unrecognized: 0,
      conflict: 0,
      lockedFormat: 0,
      unavailable: 0,
      offline: 0,
      unreadable: 0,
      duplicates: 0,
    },
  };
}

function defaultConvertProps() {
  return {
    onPreviewConvert: vi.fn().mockResolvedValue(null),
    onRunConvert: vi.fn().mockResolvedValue(null),
    onCancelConvert: vi.fn().mockResolvedValue(undefined),
    onSuggestMetadata: vi.fn().mockResolvedValue(null),
    onSaveMetadata: vi.fn().mockResolvedValue(true),
    onAddSourceLink: vi.fn().mockResolvedValue(true),
    onRemoveSourceLink: vi.fn().mockResolvedValue(undefined),
    onLookupMusicBrainz: vi.fn().mockResolvedValue([]),
    onRunBatchLookup: vi.fn().mockResolvedValue(null),
    onCancelBatchLookup: vi.fn().mockResolvedValue(undefined),
    onApplyBatchMatches: vi.fn().mockResolvedValue(true),
    activePlayerProfile: null,
    compatibilityReports: [],
    onRecordPlaybackReport: vi.fn().mockResolvedValue(undefined),
  };
}

describe('LibraryView', () => {
  it('shows child tracks when filtering parent inclusively and hides them with directOnly', () => {
    const props = {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: '',
      selectedGenreId: 'g-house',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
    };

    const { rerender } = render(LibraryView, props);
    expect(screen.getByText('Deep Cut')).toBeInTheDocument();
    expect(screen.getByText('Drum Call')).toBeInTheDocument();

    void rerender({ ...props, directOnly: true });
    expect(screen.getByText('Deep Cut')).toBeInTheDocument();
    expect(screen.queryByText('Drum Call')).not.toBeInTheDocument();
  });

  it('opens Folder Manager modal, previews removal, and removes the folder', async () => {
    const user = userEvent.setup();
    const preview: ImpactPreview = {
      title: 'Remove folder "music" from Gordium',
      affectedTrackCount: 2,
      affectedTrackNames: ['Deep Cut', 'Drum Call'],
      affectedChildCount: 0,
      affectedRuleCount: 0,
      affectedPinCount: 0,
      newlyMatchedTrackCount: 0,
      conflictWarnings: [],
    };
    const onPreviewRemoveRoot = vi.fn().mockResolvedValue(preview);
    const onRemoveRoot = vi.fn().mockResolvedValue(undefined);
    const onSelectRoot = vi.fn();

    render(LibraryView, {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: 'r-1',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot,
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot,
      onRemoveRoot,
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
    });

    await user.click(screen.getByRole('button', { name: 'Folders (1)' }));
    expect(screen.getByRole('dialog', { name: 'Folder Manager' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Remove' }));
    expect(onPreviewRemoveRoot).toHaveBeenCalledWith('r-1');
    expect(await screen.findByText('Remove folder "music" from Gordium')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Remove folder' }));
    expect(onRemoveRoot).toHaveBeenCalledWith('r-1');
    expect(onSelectRoot).toHaveBeenCalledWith('');
  });

  it('displays locked WAV non-standard tags read-only, Inspector caution, and converts via modal', async () => {
    const user = userEvent.setup();
    const base = makeLibrarySnapshot();
    const snapshot: WorkspaceSnapshot = {
      ...base,
      tracks: [
        ...base.tracks,
        {
          id: 't-wav',
          canonicalPath: '/music/legacy.wav',
          rootId: 'r-1',
          filename: 'legacy.wav',
          folderPath: '/music',
          title: 'Legacy Track',
          artist: 'Old Rig',
          mix: null,
          releaseAlbum: null,
          label: null,
          year: null,
          bpm: null,
          musicalKey: null,
          sourceLinks: [],
          playbackReports: [],
          durationSecs: 150,
          format: 'WAV',
          detectedContainer: 'WAV',
          extensionMismatch: false,
          codec: 'PCM',
          sampleRateHz: 44100,
          bitDepth: null,
          bitrateKbps: null,
          bitrateKind: null,
          channels: 2,
          hasArtwork: false,
          integratedLufs: null,
          truePeakDbtp: null,
          replayGainDb: null,
          originalGenres: ['Deep House'],
          previousOriginalGenres: null,
          sourceTagsChanged: false,
          approvedGenreId: null,
          swipeDeferred: false,
          availability: { status: 'available' },
          fileSize: 5000,
          id3Locked: true,
          resolution: {
            kind: 'locked_format',
            rawValues: ['Deep House'],
            reason: 'WAV does not support standard ID3 tags.',
          },
        },
      ],
      counts: {
        ...base.counts,
        total: 3,
        lockedFormat: 1,
      },
    };

    const preview: ConversionPreview = {
      targetFormat: 'aiff',
      convertCount: 1,
      skipAlreadyStandardCount: 0,
      skipUnavailableCount: 0,
      estimatedTotalBytes: 26_000_000,
      lossyWarningCount: 0,
      items: [
        {
          trackId: 't-wav',
          sourceFilename: 'legacy.wav',
          sourceFormat: 'WAV',
          targetFormat: 'AIFF',
          outputPath: '/music/legacy.aiff',
          nonStandardGenres: ['Deep House'],
          action: 'convert',
          estimatedBytes: 26_000_000,
          warnings: [],
        },
      ],
    };
    const report: ConversionReport = {
      verifiedCount: 1,
      failedCount: 0,
      canceledCount: 0,
      skippedCount: 0,
      wasCanceled: false,
      items: [
        {
          trackId: 't-wav',
          sourceFilename: 'legacy.wav',
          outputPath: '/music/legacy.aiff',
          status: 'verified',
          preservedGenres: ['Deep House'],
          sourceDurationSecs: 150,
          outputDurationSecs: 150,
          sampleRate: 44100,
          channels: 2,
          message: 'Converted to AIFF and verified.',
          warnings: [],
        },
      ],
    };

    const onPreviewConvert = vi.fn().mockResolvedValue(preview);
    const onRunConvert = vi.fn().mockResolvedValue(report);

    render(LibraryView, {
      snapshot,
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      onPreviewConvert,
      onRunConvert,
      onCancelConvert: vi.fn().mockResolvedValue(undefined),
      onSuggestMetadata: vi.fn().mockResolvedValue(null),
      onSaveMetadata: vi.fn().mockResolvedValue(true),
      onAddSourceLink: vi.fn().mockResolvedValue(true),
      onRemoveSourceLink: vi.fn().mockResolvedValue(undefined),
      onLookupMusicBrainz: vi.fn().mockResolvedValue([]),
      onRunBatchLookup: vi.fn().mockResolvedValue(null),
      onCancelBatchLookup: vi.fn().mockResolvedValue(undefined),
      onApplyBatchMatches: vi.fn().mockResolvedValue(true),
      activePlayerProfile: null,
      compatibilityReports: [],
      onRecordPlaybackReport: vi.fn().mockResolvedValue(undefined),
    });

    // Click the WAV row to open its details in the right Inspector
    await user.click(screen.getByText('Legacy Track'));
    expect(screen.getByText('Metadata caution (WAV)')).toBeInTheDocument();
    expect(screen.getAllByText('Unknown').length).toBeGreaterThan(0);

    // Multi-select checkbox surfaces contextual batch button
    await user.click(screen.getByLabelText('Select Legacy Track'));
    expect(screen.getByRole('button', { name: 'Convert 1 to AIFF' })).toBeInTheDocument();

    // Open Convert modal via row Convert button
    await user.click(screen.getByRole('button', { name: 'Convert' }));
    expect(onPreviewConvert).toHaveBeenCalledWith(['t-wav'], 'aiff', null);
    expect(await screen.findByRole('dialog')).toBeInTheDocument();
    expect(screen.getByText(/Preserves non-standard tag: Deep House/)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Convert 1 file' }));
    expect(onRunConvert).toHaveBeenCalledWith(['t-wav'], 'aiff', null);
    expect(await screen.findByText('Conversion complete')).toBeInTheDocument();
  });

  it('toggles configurable columns and filters by nested subfolder', async () => {
    const user = userEvent.setup();
    render(LibraryView, {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
    });

    // Enable Codec column via Columns popover
    await user.click(screen.getByRole('button', { name: 'Columns' }));
    await user.click(screen.getByLabelText('Codec'));
    expect(screen.getByRole('button', { name: /^Codec/ })).toBeInTheDocument();

    // Filter to nested subfolder "crate"
    await user.click(screen.getByRole('button', { name: /crate/i }));
    expect(screen.getByText('Drum Call')).toBeInTheDocument();
    expect(screen.queryByText('Deep Cut')).not.toBeInTheDocument();
  });

  it('opens Metadata Workbench from Inspector, applies suggestions, and saves selected fields', async () => {
    const user = userEvent.setup();
    const onSuggestMetadata = vi.fn().mockResolvedValue({
      artist: 'DJ A',
      title: 'Deep Cut',
      mix: 'Extended Edit',
      cleanedItems: ['Removed promo marker [PREMIERE]'],
      searchQuery: 'DJ A Deep Cut Extended Edit',
    });
    const onSaveMetadata = vi.fn().mockResolvedValue(true);

    render(LibraryView, {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
      onSuggestMetadata,
      onSaveMetadata,
    });

    await user.click(screen.getByText('Deep Cut'));
    await user.click(screen.getByRole('button', { name: 'Edit metadata' }));
    expect(await screen.findByRole('dialog', { name: 'Metadata Workbench' })).toBeInTheDocument();
    expect(onSuggestMetadata).toHaveBeenCalledWith('t-house');
    expect(await screen.findByText(/Removed promo marker/)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Save selected fields' }));
    expect(onSaveMetadata).toHaveBeenCalledWith('t-house', {
      mix: 'Extended Edit',
    });
  });

  it('opens Batch MusicBrainz Lookup and pre-checks only High confidence matches', async () => {
    const user = userEvent.setup();
    const onRunBatchLookup = vi.fn().mockResolvedValue({
      totalRequested: 2,
      processed: 2,
      highCount: 1,
      mediumCount: 0,
      lowCount: 1,
      noMatchCount: 0,
      errorCount: 0,
      wasCanceled: false,
      items: [
        {
          trackId: 't-house',
          filename: 'deep.aiff',
          query: 'DJ A Deep Cut',
          candidates: [
            {
              mbid: 'mbid-1',
              url: 'https://musicbrainz.org/recording/mbid-1',
              title: 'Deep Cut',
              artist: 'DJ A',
              releaseAlbum: 'House EP',
              year: 2024,
              durationSecs: 180,
              mbScore: 99,
              confidenceScore: 92,
              confidence: 'high',
              reasons: ['Title exact match', 'Duration ±0.2s'],
              warnings: [],
              genreTags: ['house'],
            },
          ],
          error: null,
          canceled: false,
        },
        {
          trackId: 't-afro',
          filename: 'afro.mp3',
          query: 'DJ B Drum Call',
          candidates: [
            {
              mbid: 'mbid-2',
              url: 'https://musicbrainz.org/recording/mbid-2',
              title: 'Drum Call (Radio Edit)',
              artist: 'DJ B',
              releaseAlbum: null,
              year: null,
              durationSecs: 120,
              mbScore: 70,
              confidenceScore: 30,
              confidence: 'low',
              reasons: [],
              warnings: ['Duration mismatch (±80s)'],
              genreTags: [],
            },
          ],
          error: null,
          canceled: false,
        },
      ],
    });
    const onApplyBatchMatches = vi.fn().mockResolvedValue(true);

    render(LibraryView, {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
      onRunBatchLookup,
      onApplyBatchMatches,
    });

    await user.click(screen.getByLabelText('Select all visible tracks'));
    await user.click(screen.getByRole('button', { name: 'Match 2 on MusicBrainz' }));
    expect(
      await screen.findByRole('dialog', { name: 'Batch MusicBrainz Lookup' }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Start lookup (2 tracks)' }));
    expect(onRunBatchLookup).toHaveBeenCalledWith(['t-house', 't-afro']);

    // Only the High confidence row is pre-checked!
    expect(await screen.findByRole('button', { name: 'Apply 1 match' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Apply 1 match' }));
    expect(onApplyBatchMatches).toHaveBeenCalledWith([
      expect.objectContaining({
        trackId: 't-house',
        mbid: 'mbid-1',
        fillBlanksOnly: true,
      }),
    ]);
  });

  it('filters duplicate tracks and displays peer copies in the inspector', async () => {
    const user = userEvent.setup();
    const base = makeLibrarySnapshot();
    const snap: WorkspaceSnapshot = {
      ...base,
      duplicateGroups: [
        {
          id: 'track:house anthem:0',
          kind: 'same_track',
          label: 'Artist — House Anthem',
          reason: 'Matching artist/title and duration (different format or copy)',
          trackIds: ['t-house', 't-afro'],
          recommendedKeepId: 't-house',
        },
      ],
      counts: {
        ...base.counts,
        duplicates: 2,
      },
    };

    render(LibraryView, {
      snapshot: snap,
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
    });

    const dupPill = screen.getByRole('button', { name: /Duplicates\s+1 groups \(2\)/i });
    await user.click(dupPill);

    await user.click(screen.getByText('Deep Cut'));
    expect(screen.getByText('Duplicate (same track)')).toBeInTheDocument();
    expect(screen.getByText('Recommended keep')).toBeInTheDocument();
    expect(
      screen.getByText('Matching artist/title and duration (different format or copy)'),
    ).toBeInTheDocument();
  });

  it('triggers playback from table button, row double-click, and inspector', async () => {
    const user = userEvent.setup();
    const onPlayTrack = vi.fn();

    render(LibraryView, {
      snapshot: makeLibrarySnapshot(),
      selectedRootId: '',
      selectedGenreId: '',
      directOnly: false,
      searchQuery: '',
      isBusy: false,
      onSelectRoot: vi.fn(),
      onSelectGenre: vi.fn(),
      onToggleDirectOnly: vi.fn(),
      onSearchChange: vi.fn(),
      onImportDialog: vi.fn(),
      onImportPath: vi.fn(),
      onRescan: vi.fn(),
      onPreviewRemoveRoot: vi.fn().mockResolvedValue(null),
      onRemoveRoot: vi.fn().mockResolvedValue(undefined),
      onRetryTrack: vi.fn(),
      onGoToSwipe: vi.fn(),
      onGoToReview: vi.fn(),
      ...defaultConvertProps(),
      playingTrackId: 't-house',
      isPlayerPlaying: true,
      onPlayTrack,
    });

    await user.click(screen.getByRole('button', { name: 'Pause Deep Cut' }));
    expect(onPlayTrack).toHaveBeenCalledWith('t-house', ['t-house', 't-afro'], 180);

    await user.dblClick(screen.getByText('Drum Call'));
    expect(onPlayTrack).toHaveBeenCalledWith('t-afro', ['t-house', 't-afro'], 200);

    await user.click(screen.getByText('Deep Cut'));
    await user.click(screen.getByRole('button', { name: 'Pause track' }));
    expect(onPlayTrack).toHaveBeenLastCalledWith('t-house', ['t-house', 't-afro'], 180);
  });
});
