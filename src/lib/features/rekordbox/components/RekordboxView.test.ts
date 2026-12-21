import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import RekordboxView from './RekordboxView.svelte';

describe('RekordboxView', () => {
  it('shows setup prompt when XML path is not configured', async () => {
    const user = userEvent.setup();
    const onOpenSettings = vi.fn();

    render(RekordboxView, {
      settings: { enabled: true, xmlPath: null, exportXmlPath: null },
      isBusy: false,
      onScan: vi.fn().mockResolvedValue(null),
      onApplyPull: vi.fn().mockResolvedValue(null),
      onExportXml: vi.fn().mockResolvedValue(null),
      onOpenSettings,
    });

    expect(screen.getByText('Configure Rekordbox XML')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Open Settings' }));
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it('scans XML diffs, pulls selected unlocked tracks, and exports XML', async () => {
    const user = userEvent.setup();
    const onScan = vi.fn().mockResolvedValue({
      xmlPath: '/music/rekordbox.xml',
      rekordboxTrackCount: 2,
      matchedCount: 2,
      formatConvertedCount: 1,
      inSyncCount: 0,
      rekordboxOnlyCount: 3,
      gordiumOnlyCount: 1,
      gordiumOnlyTracks: [
        {
          trackId: 't-new',
          filename: 'fresh.aiff',
          format: 'AIFF',
          genre: 'Hard Groove',
        },
      ],
      diffTracks: [
        {
          trackId: 't-1',
          filename: 'track.aiff',
          format: 'AIFF',
          convertedFromFormat: 'WAV',
          id3Locked: false,
          canonicalPath: '/music/track.aiff',
          diffs: [
            { field: 'genre', gordiumValue: 'Techno', rekordboxValue: 'Hard Techno' },
            { field: 'artist', gordiumValue: 'DJ Gordium', rekordboxValue: null },
          ],
        },
        {
          trackId: 't-wav',
          filename: 'locked.wav',
          format: 'WAV',
          convertedFromFormat: null,
          id3Locked: true,
          canonicalPath: '/music/locked.wav',
          diffs: [{ field: 'artist', gordiumValue: null, rekordboxValue: 'DJ Test' }],
        },
      ],
    });
    const onApplyPull = vi
      .fn()
      .mockResolvedValue({ updatedCount: 1, skippedLockedCount: 0, failed: [] });
    const onExportXml = vi.fn().mockResolvedValue({
      outputPath: '/music/gordium-rekordbox.xml',
      exportedTracks: 2,
      preservedCuesTracks: 1,
      relinkedTracks: 1,
      passthroughTracks: 3,
      preservedPlaylists: true,
    });

    render(RekordboxView, {
      settings: { enabled: true, xmlPath: '/music/rekordbox.xml', exportXmlPath: null },
      isBusy: false,
      onScan,
      onApplyPull,
      onExportXml,
      onOpenSettings: vi.fn(),
    });

    // Fill blanks only defaults to on, so only blank fills are shown (no "→ Empty").
    expect(await screen.findByText('locked.wav')).toBeInTheDocument();
    expect(screen.queryByText('track.aiff')).not.toBeInTheDocument();
    expect(screen.getByLabelText('Select locked.wav')).toBeDisabled();

    // Unchecking Fill blanks only reveals non-empty overwrite diffs (still hiding "→ Empty").
    await user.click(screen.getByLabelText('Fill blanks only'));
    expect(screen.getByText('track.aiff')).toBeInTheDocument();
    expect(screen.getByText('1 format changed')).toBeInTheDocument();
    expect(screen.getByText('WAV → AIFF')).toBeInTheDocument();
    expect(screen.queryByText('DJ Gordium')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Select all' }));
    await user.click(screen.getByRole('button', { name: 'Write selected to files (1)' }));
    expect(onApplyPull).toHaveBeenCalledWith([{ trackId: 't-1', fields: ['genre'] }]);

    await user.click(screen.getByRole('button', { name: 'Push to Rekordbox' }));
    expect(screen.getByText('Outgoing changes')).toBeInTheDocument();
    expect(screen.getByText('fresh.aiff')).toBeInTheDocument();
    expect(screen.getByText('New')).toBeInTheDocument();
    expect(screen.getByText('+ 3 RB-only kept untouched')).toBeInTheDocument();
    expect(screen.getByText('DJ Gordium')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Export Rekordbox XML' }));
    expect(onExportXml).toHaveBeenCalledWith(null);
    expect(
      await screen.findByText(
        /Exported 2 tracks \(1 relinked, 1 with preserved cues, 3 RB-only kept, playlists preserved\)/i,
      ),
    ).toBeInTheDocument();
  });
});
