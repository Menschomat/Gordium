import { invoke } from '@tauri-apps/api/core';
import type { RekordboxSettings, WorkspaceSnapshot } from '$lib/features/workspace/api/workspace';

export interface RekordboxFieldDiff {
  field: string;
  gordiumValue: string | null;
  rekordboxValue: string | null;
}

export interface RekordboxTrackDiff {
  trackId: string;
  filename: string;
  format: string;
  convertedFromFormat: string | null;
  id3Locked: boolean;
  canonicalPath: string;
  diffs: RekordboxFieldDiff[];
}

export interface RekordboxNewTrack {
  trackId: string;
  filename: string;
  format: string;
  genre: string | null;
}

export interface RekordboxScanReport {
  xmlPath: string;
  rekordboxTrackCount: number;
  matchedCount: number;
  formatConvertedCount: number;
  inSyncCount: number;
  diffTracks: RekordboxTrackDiff[];
  gordiumOnlyTracks: RekordboxNewTrack[];
  rekordboxOnlyCount: number;
  gordiumOnlyCount: number;
}

export interface RekordboxPullEntry {
  trackId: string;
  fields: string[];
}

export interface RekordboxPullReport {
  updatedCount: number;
  skippedLockedCount: number;
  failed: string[];
}

export interface RekordboxExportReport {
  outputPath: string;
  exportedTracks: number;
  preservedCuesTracks: number;
  relinkedTracks: number;
  passthroughTracks: number;
  preservedPlaylists: boolean;
}

export function updateRekordboxSettings(settings: RekordboxSettings): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('update_rekordbox_settings', { settings });
}

export function scanRekordboxDiff(): Promise<RekordboxScanReport> {
  return invoke<RekordboxScanReport>('scan_rekordbox_diff');
}

export function applyRekordboxPull(
  entries: RekordboxPullEntry[],
): Promise<[RekordboxPullReport, WorkspaceSnapshot]> {
  return invoke<[RekordboxPullReport, WorkspaceSnapshot]>('apply_rekordbox_pull', { entries });
}

export function exportRekordboxXml(outputPath: string | null): Promise<RekordboxExportReport> {
  return invoke<RekordboxExportReport>('export_rekordbox_xml', { outputPath });
}
