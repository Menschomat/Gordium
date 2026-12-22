import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ImpactPreview, WorkspaceSnapshot } from '$lib/features/workspace/api/workspace';
import { emptySnapshot } from '$lib/features/workspace/state/helpers';
import GenreManagerView from './GenreManagerView.svelte';

function makeAfroHouseSnapshot(): WorkspaceSnapshot {
  const base = emptySnapshot();
  return {
    ...base,
    genres: [
      {
        id: 'g-house',
        name: 'House',
        parentId: null,
        sortOrder: 0,
        fullPath: 'House',
        hasNameCollision: false,
        directCount: 2,
        inclusiveCount: 2,
      },
    ],
    tracks: [
      {
        id: 't-1',
        canonicalPath: '/music/afro_1.aiff',
        rootId: 'r-1',
        filename: 'afro_1.aiff',
        folderPath: '/music',
        title: 'Sunset Drums',
        artist: 'Koa',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 210,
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
        originalGenres: ['Afro House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: null,
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 1000,
        id3Locked: false,
        resolution: {
          kind: 'unrecognized',
          rawValues: ['Afro House'],
          unrecognizedValues: ['Afro House'],
          suggestedParentIds: ['g-house'],
        },
      },
      {
        id: 't-2',
        canonicalPath: '/music/afro_2.wav',
        rootId: 'r-1',
        filename: 'afro_2.wav',
        folderPath: '/music',
        title: 'Savanna',
        artist: 'Koa',
        mix: null,
        releaseAlbum: null,
        label: null,
        year: null,
        bpm: null,
        musicalKey: null,
        sourceLinks: [],
        playbackReports: [],
        durationSecs: 185,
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
        originalGenres: ['Afro House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: null,
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 1000,
        id3Locked: false,
        resolution: {
          kind: 'unrecognized',
          rawValues: ['Afro House'],
          unrecognizedValues: ['Afro House'],
          suggestedParentIds: ['g-house'],
        },
      },
    ],
    reviewGroups: [
      {
        key: 'afro house',
        displayValue: 'Afro House',
        rawVariants: ['Afro House'],
        trackIds: ['t-1', 't-2'],
        count: 2,
        kind: 'unrecognized',
        suggestedParentIds: ['g-house'],
        candidateGenreIds: [],
        conflictReason: null,
      },
    ],
    counts: {
      total: 2,
      assigned: 0,
      missingFresh: 0,
      missingLater: 0,
      unrecognized: 2,
      conflict: 0,
      lockedFormat: 0,
      unavailable: 0,
      offline: 0,
      unreadable: 0,
      duplicates: 0,
    },
  };
}

describe('GenreManagerView', () => {
  it('shows empty taxonomy state with add first genre and optional examples', async () => {
    const user = userEvent.setup();
    const onSeedExamples = vi.fn();
    const onCreateGenre = vi.fn().mockResolvedValue(undefined);

    render(GenreManagerView, {
      snapshot: emptySnapshot(),
      isBusy: false,
      onSeedExamples,
      onCreateGenre,
      onRenameGenre: vi.fn().mockResolvedValue(undefined),
      onMoveGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewMerge: vi.fn().mockResolvedValue(null),
      onMergeGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewDelete: vi.fn().mockResolvedValue(null),
      onDeleteGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewResolution: vi.fn().mockResolvedValue(null),
      onApplyResolution: vi.fn().mockResolvedValue(undefined),
      onUpdateRule: vi.fn().mockResolvedValue(undefined),
      onDeleteRule: vi.fn().mockResolvedValue(undefined),
      onInspectGenreInLibrary: vi.fn(),
      onGoToSwipe: vi.fn(),
    });

    expect(screen.getByText('Your genre tree is empty')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /Add examples/i }));
    expect(onSeedExamples).toHaveBeenCalledTimes(1);

    await user.type(screen.getByLabelText('New genre name'), 'House');
    await user.click(screen.getByRole('button', { name: 'Add first genre' }));
    expect(onCreateGenre).toHaveBeenCalledWith('House', null);
  });

  it('previews and applies Afro House resolution under House', async () => {
    const user = userEvent.setup();
    const preview: ImpactPreview = {
      title: 'Add "Afro House" under "House" and assign',
      affectedTrackCount: 2,
      affectedTrackNames: ['Sunset Drums', 'Savanna'],
      affectedChildCount: 0,
      affectedRuleCount: 0,
      affectedPinCount: 0,
      newlyMatchedTrackCount: 0,
      conflictWarnings: [],
    };
    const onPreviewResolution = vi.fn().mockResolvedValue(preview);
    const onApplyResolution = vi.fn().mockResolvedValue(undefined);

    render(GenreManagerView, {
      snapshot: makeAfroHouseSnapshot(),
      isBusy: false,
      onSeedExamples: vi.fn(),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRenameGenre: vi.fn().mockResolvedValue(undefined),
      onMoveGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewMerge: vi.fn().mockResolvedValue(null),
      onMergeGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewDelete: vi.fn().mockResolvedValue(null),
      onDeleteGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewResolution,
      onApplyResolution,
      onUpdateRule: vi.fn().mockResolvedValue(undefined),
      onDeleteRule: vi.fn().mockResolvedValue(undefined),
      onInspectGenreInLibrary: vi.fn(),
      onGoToSwipe: vi.fn(),
    });

    await user.click(screen.getByRole('tab', { name: /Review queue/i }));
    expect(screen.getByText('“Afro House” is not in your genres.')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Preview & add' }));
    expect(onPreviewResolution).toHaveBeenCalledWith({
      groupKey: 'afro house',
      trackIds: ['t-1', 't-2'],
      decision: {
        action: 'add_genre',
        name: 'Afro House',
        parentId: 'g-house',
      },
    });

    expect(await screen.findByRole('dialog')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Add & assign' }));
    expect(onApplyResolution).toHaveBeenCalledTimes(1);
  });

  it('renders impact preview modal cleanly when affected tracks share duplicate titles', async () => {
    const user = userEvent.setup();
    const preview: ImpactPreview = {
      title: 'Add "Techno" as top-level genre and assign',
      affectedTrackCount: 2,
      affectedTrackNames: ['My Body Rocks The Rhythm', 'My Body Rocks The Rhythm'],
      affectedChildCount: 0,
      affectedRuleCount: 0,
      affectedPinCount: 0,
      newlyMatchedTrackCount: 0,
      conflictWarnings: [],
    };
    const onPreviewResolution = vi.fn().mockResolvedValue(preview);

    render(GenreManagerView, {
      snapshot: makeAfroHouseSnapshot(),
      isBusy: false,
      onSeedExamples: vi.fn(),
      onCreateGenre: vi.fn().mockResolvedValue(undefined),
      onRenameGenre: vi.fn().mockResolvedValue(undefined),
      onMoveGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewMerge: vi.fn().mockResolvedValue(null),
      onMergeGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewDelete: vi.fn().mockResolvedValue(null),
      onDeleteGenre: vi.fn().mockResolvedValue(undefined),
      onPreviewResolution,
      onApplyResolution: vi.fn().mockResolvedValue(undefined),
      onUpdateRule: vi.fn().mockResolvedValue(undefined),
      onDeleteRule: vi.fn().mockResolvedValue(undefined),
      onInspectGenreInLibrary: vi.fn(),
      onGoToSwipe: vi.fn(),
    });

    await user.click(screen.getByRole('tab', { name: /Review queue/i }));
    await user.click(screen.getByRole('button', { name: 'Preview & add' }));

    expect(await screen.findByRole('dialog')).toBeInTheDocument();
    expect(screen.getAllByText('My Body Rocks The Rhythm')).toHaveLength(2);
  });
});
