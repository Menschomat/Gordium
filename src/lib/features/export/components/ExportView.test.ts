import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ExportPreview, WorkspaceSnapshot } from '$lib/features/workspace/api/workspace';
import { emptySnapshot } from '$lib/features/workspace/state/helpers';
import ExportView from './ExportView.svelte';

function makeExportSnapshot(): WorkspaceSnapshot {
  const base = emptySnapshot();
  return {
    ...base,
    genres: [
      {
        id: 'g-afro',
        name: 'Afro House',
        parentId: null,
        sortOrder: 0,
        fullPath: 'Afro House',
        hasNameCollision: false,
        directCount: 2,
        inclusiveCount: 2,
      },
    ],
    tracks: [
      {
        id: 't-wav',
        canonicalPath: '/music/a.wav',
        rootId: 'r-1',
        filename: 'a.wav',
        folderPath: '/music',
        title: 'Wave Cut',
        artist: 'DJ A',
        durationSecs: 180,
        format: 'WAV',
        artworkDataUrl: null,
        originalGenres: [],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-afro',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 1000,
        resolution: { kind: 'approved', genreId: 'g-afro' },
      },
      {
        id: 't-mp3',
        canonicalPath: '/music/b.mp3',
        rootId: 'r-1',
        filename: 'b.mp3',
        folderPath: '/music',
        title: 'MP3 Cut',
        artist: 'DJ B',
        durationSecs: 180,
        format: 'MP3',
        artworkDataUrl: null,
        originalGenres: [],
        previousOriginalGenres: null,
        sourceTagsChanged: false,
        approvedGenreId: 'g-afro',
        swipeDeferred: false,
        availability: { status: 'available' },
        fileSize: 1000,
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

describe('ExportView', () => {
  it('defaults to leaving compressed formats untouched and shows lossy warning when enabled', async () => {
    const user = userEvent.setup();
    const preview: ExportPreview = {
      destinationDir: '/out',
      targetFormat: 'aiff',
      convertCount: 1,
      skipCompressedCount: 1,
      skipUnavailableCount: 0,
      skipAlreadyExportedCount: 0,
      skipCollisionCount: 0,
      errorCount: 0,
      estimatedTotalBytes: 31752000,
      lossyWarningCount: 0,
      items: [
        {
          trackId: 't-wav',
          sourceFilename: 'a.wav',
          sourceFormat: 'WAV',
          targetFormat: 'AIFF',
          outputPath: '/out/a.aiff',
          proposedGenre: 'Afro House',
          action: 'convert',
          estimatedBytes: 31752000,
          warnings: [],
        },
        {
          trackId: 't-mp3',
          sourceFilename: 'b.mp3',
          sourceFormat: 'MP3',
          targetFormat: 'AIFF',
          outputPath: null,
          proposedGenre: 'Afro House',
          action: 'skip_compressed',
          estimatedBytes: 0,
          warnings: ['MP3 already supports embedded tags — left untouched by default.'],
        },
      ],
    };
    const onPreviewExport = vi.fn().mockResolvedValue(preview);

    render(ExportView, {
      snapshot: makeExportSnapshot(),
      isBusy: false,
      onPickDestination: vi.fn().mockResolvedValue(null),
      onPreviewExport,
      onRunExport: vi.fn().mockResolvedValue(null),
      onCancelExport: vi.fn().mockResolvedValue(undefined),
    });

    await user.type(screen.getByLabelText(/Destination folder/i), '/out');
    await user.click(screen.getByRole('button', { name: 'Preview export' }));

    expect(onPreviewExport).toHaveBeenCalledWith({
      trackIds: ['t-wav', 't-mp3'],
      destinationDir: '/out',
      targetFormat: 'aiff',
      includeCompressed: false,
      collisionPolicy: 'unique_name',
    });
    expect(await screen.findByText('Convert → AIFF')).toBeInTheDocument();
    expect(screen.getByText('Untouched (compressed)')).toBeInTheDocument();

    // Opting in shows explicit lossy warning.
    await user.click(screen.getByRole('checkbox', { name: /Include compressed/i }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/does not restore/i);
  });
});
