import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ImpactPreview, WorkspaceSnapshot } from '$lib/features/workspace/api/workspace';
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
        canonicalPath: '/music/deep.wav',
        rootId: 'r-1',
        filename: 'deep.wav',
        folderPath: '/music',
        title: 'Deep Cut',
        artist: 'DJ A',
        durationSecs: 180,
        format: 'WAV',
        artworkDataUrl: null,
        originalGenres: ['House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-house',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 100,
        resolution: { kind: 'approved', genreId: 'g-house' },
      },
      {
        id: 't-afro',
        canonicalPath: '/music/afro.aiff',
        rootId: 'r-1',
        filename: 'afro.aiff',
        folderPath: '/music',
        title: 'Drum Call',
        artist: 'DJ B',
        durationSecs: 200,
        format: 'AIFF',
        artworkDataUrl: null,
        originalGenres: ['Afro House'],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-afro',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 100,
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
      unavailable: 0,
      offline: 0,
      unreadable: 0,
    },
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
});
