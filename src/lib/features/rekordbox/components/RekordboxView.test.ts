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
    await user.click(await screen.findByLabelText('Fill blanks only'));
    expect(screen.getByText('track.aiff')).toBeInTheDocument();
    expect(screen.getByText('1 format changed')).toBeInTheDocument();
    expect(screen.getByText('WAV → AIFF')).toBeInTheDocument();
    expect(screen.queryByText('DJ Gordium')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Select all' }));
    await user.click(screen.getByRole('button', { name: 'Apply to audio files (1)' }));
    expect(onApplyPull).toHaveBeenCalledWith([{ trackId: 't-1', fields: ['genre'] }]);

    await user.click(screen.getByRole('button', { name: 'Push to Rekordbox' }));
    expect(screen.getByText('Outgoing changes')).toBeInTheDocument();
    expect(screen.queryByText('Option A — Reload Tag (fastest)')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'How to sync' }));
    expect(screen.getByText('Option A — Reload Tag (fastest)')).toBeInTheDocument();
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

  it('filters Pull and Push views by changed tag field and scopes Pull apply to the filtered tag', async () => {
    const user = userEvent.setup();
    const onScan = vi.fn().mockResolvedValue({
      xmlPath: '/music/rekordbox.xml',
      rekordboxTrackCount: 2,
      matchedCount: 2,
      formatConvertedCount: 0,
      inSyncCount: 0,
      rekordboxOnlyCount: 0,
      gordiumOnlyCount: 1,
      gordiumOnlyTracks: [
        {
          trackId: 't-new',
          filename: 'new-track.aiff',
          format: 'AIFF',
          genre: 'Trance',
        },
      ],
      diffTracks: [
        {
          trackId: 't-genre',
          filename: 'genre-change.aiff',
          format: 'AIFF',
          convertedFromFormat: null,
          id3Locked: false,
          canonicalPath: '/music/genre-change.aiff',
          diffs: [
            { field: 'genre', gordiumValue: 'Techno', rekordboxValue: 'Hard Groove' },
            { field: 'bpm', gordiumValue: '140', rekordboxValue: '142' },
            { field: 'artist', gordiumValue: 'DJ Alpha', rekordboxValue: null },
          ],
        },
        {
          trackId: 't-bpm',
          filename: 'bpm-only.aiff',
          format: 'AIFF',
          convertedFromFormat: null,
          id3Locked: false,
          canonicalPath: '/music/bpm-only.aiff',
          diffs: [{ field: 'bpm', gordiumValue: '138', rekordboxValue: '139' }],
        },
      ],
    });
    const onApplyPull = vi
      .fn()
      .mockResolvedValue({ updatedCount: 1, skippedLockedCount: 0, failed: [] });

    render(RekordboxView, {
      settings: { enabled: true, xmlPath: '/music/rekordbox.xml', exportXmlPath: null },
      isBusy: false,
      onScan,
      onApplyPull,
      onExportXml: vi.fn().mockResolvedValue(null),
      onOpenSettings: vi.fn(),
    });

    await user.click(await screen.findByLabelText('Fill blanks only'));
    expect(await screen.findByRole('button', { name: 'Genre (1)' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'BPM (2)' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Genre (1)' }));
    expect(screen.getByText('genre-change.aiff')).toBeInTheDocument();
    expect(screen.queryByText('bpm-only.aiff')).not.toBeInTheDocument();
    expect(screen.queryByText('BPM:')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Apply Genre to audio files (0)' })).toBeDisabled();

    await user.click(screen.getByRole('button', { name: 'Select all' }));
    await user.click(screen.getByRole('button', { name: 'Apply Genre to audio files (1)' }));
    expect(onApplyPull).toHaveBeenCalledWith([{ trackId: 't-genre', fields: ['genre'] }]);

    await user.click(screen.getByRole('button', { name: 'Push to Rekordbox' }));
    expect(screen.getByText('new-track.aiff')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Artist (1)' }));
    expect(screen.getByText('genre-change.aiff')).toBeInTheDocument();
    expect(screen.queryByText('bpm-only.aiff')).not.toBeInTheDocument();
    expect(screen.queryByText('Genre:')).not.toBeInTheDocument();
    expect(screen.queryByText('new-track.aiff')).not.toBeInTheDocument();
  });
});
