import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

export interface ImportRoot {
  id: string;
  path: string;
  addedAtMs: number;
}

export type TrackAvailability =
  { status: 'available' } | { status: 'offline' } | { status: 'unreadable'; reason: string };

export type MatchVia = 'exact_tag' | 'alias' | 'broad_mapping';

export type EffectiveResolution =
  | { kind: 'approved'; genreId: string }
  | { kind: 'matched'; genreId: string; via: MatchVia }
  | { kind: 'missing' }
  | {
      kind: 'unrecognized';
      rawValues: string[];
      unrecognizedValues: string[];
      suggestedParentIds: string[];
    }
  | {
      kind: 'conflict';
      rawValues: string[];
      candidateGenreIds: string[];
      reason: string;
    };

export interface ResolvedTrackView {
  id: string;
  canonicalPath: string;
  rootId: string;
  filename: string;
  folderPath: string;
  title: string | null;
  artist: string | null;
  durationSecs: number | null;
  format: string;
  artworkDataUrl: string | null;
  originalGenres: string[];
  previousOriginalGenres: string[] | null;
  sourceTagsChanged: boolean;
  approvedGenreId: string | null;
  swipeDeferred: boolean;
  availability: TrackAvailability;
  fileSize: number;
  resolution: EffectiveResolution;
}

export interface GenreView {
  id: string;
  name: string;
  parentId: string | null;
  sortOrder: number;
  fullPath: string;
  hasNameCollision: boolean;
  directCount: number;
  inclusiveCount: number;
}

export interface GenreNode {
  id: string;
  name: string;
  parentId: string | null;
  sortOrder: number;
}

export type RuleKind = 'alias' | 'broad_mapping';

export interface GenreRule {
  id: string;
  sourceValue: string;
  normalizedSource: string;
  targetGenreId: string;
  kind: RuleKind;
}

export interface ReviewGroupView {
  key: string;
  displayValue: string;
  rawVariants: string[];
  trackIds: string[];
  count: number;
  kind: 'unrecognized' | 'conflict';
  suggestedParentIds: string[];
  candidateGenreIds: string[];
  conflictReason: string | null;
}

export interface WorkspaceCounts {
  total: number;
  assigned: number;
  missingFresh: number;
  missingLater: number;
  unrecognized: number;
  conflict: number;
  unavailable: number;
  offline: number;
  unreadable: number;
}

export interface WorkspaceSnapshot {
  roots: ImportRoot[];
  tracks: ResolvedTrackView[];
  genres: GenreView[];
  rules: GenreRule[];
  reviewGroups: ReviewGroupView[];
  pinnedGenreIds: string[];
  counts: WorkspaceCounts;
  undoLabel: string | null;
  undoCount: number;
}

export interface ImportSummary {
  root: ImportRoot;
  added: number;
  updated: number;
  duplicatesSkipped: number;
  unreadable: number;
}

export interface RescanSummary {
  updated: number;
  newlyAdded: number;
  markedOffline: number;
  tagsChanged: number;
  unreadable: number;
}

export interface ImpactPreview {
  title: string;
  affectedTrackCount: number;
  affectedTrackNames: string[];
  affectedChildCount: number;
  affectedRuleCount: number;
  affectedPinCount: number;
  newlyMatchedTrackCount: number;
  conflictWarnings: string[];
}

export type ResolutionAction =
  | { action: 'add_genre'; name: string; parentId: string | null }
  | { action: 'assign_existing'; genreId: string; rememberRule: RuleKind | null };

export interface ResolutionRequest {
  groupKey: string;
  trackIds: string[];
  decision: ResolutionAction;
}

export interface WaveformData {
  durationSecs: number;
  peaks: number[];
}

export interface UndoResult {
  undoneLabel: string;
  preservedGenreNames: string[];
  snapshot: WorkspaceSnapshot;
}

export function getAudioStreamUrl(trackId: string): Promise<string> {
  return invoke<string>('get_audio_stream_url', { trackId });
}

export function formatError(err: unknown): string {
  if (typeof err === 'string' && err.trim().length > 0) {
    return err;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  return 'An unexpected error occurred. Please try again.';
}

export function formatDuration(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds < 0) {
    return '—';
  }
  const total = Math.floor(seconds);
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export async function pickFolderDialog(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: 'Select music folder to import (read-only)',
  });
  return typeof selected === 'string' ? selected : null;
}

export function getWorkspaceSnapshot(): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('get_workspace_snapshot');
}

export function importFolder(path: string): Promise<[ImportSummary, WorkspaceSnapshot]> {
  return invoke<[ImportSummary, WorkspaceSnapshot]>('import_folder', { path });
}

export function previewRemoveRoot(rootId: string): Promise<ImpactPreview> {
  return invoke<ImpactPreview>('preview_remove_root', { rootId });
}

export function removeRoot(rootId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('remove_root', { rootId });
}

export function rescanLibrary(): Promise<[RescanSummary, WorkspaceSnapshot]> {
  return invoke<[RescanSummary, WorkspaceSnapshot]>('rescan_library');
}

export function retryTrackAvailability(trackId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('retry_track_availability', { trackId });
}

export function undoLastAction(): Promise<UndoResult> {
  return invoke<UndoResult>('undo_last_action');
}

export function seedExampleGenres(): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('seed_example_genres');
}

export function createGenre(
  name: string,
  parentId: string | null,
): Promise<[GenreNode, WorkspaceSnapshot]> {
  return invoke<[GenreNode, WorkspaceSnapshot]>('create_genre', { name, parentId });
}

export function renameGenre(genreId: string, newName: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('rename_genre', { genreId, newName });
}

export function moveGenre(
  genreId: string,
  newParentId: string | null,
  newIndex: number | null,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('move_genre', { genreId, newParentId, newIndex });
}

export function previewMergeGenre(sourceId: string, targetId: string): Promise<ImpactPreview> {
  return invoke<ImpactPreview>('preview_merge_genre', { sourceId, targetId });
}

export function mergeGenre(sourceId: string, targetId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('merge_genre', { sourceId, targetId });
}

export function previewDeleteGenre(
  genreId: string,
  reassignTo: string | null,
): Promise<ImpactPreview> {
  return invoke<ImpactPreview>('preview_delete_genre', { genreId, reassignTo });
}

export function deleteGenre(
  genreId: string,
  reassignTo: string | null,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('delete_genre', { genreId, reassignTo });
}

export function previewResolution(request: ResolutionRequest): Promise<ImpactPreview> {
  return invoke<ImpactPreview>('preview_resolution', { request });
}

export function applyResolution(request: ResolutionRequest): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('apply_resolution', { request });
}

export function createRule(
  sourceValue: string,
  targetGenreId: string,
  kind: RuleKind,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('create_rule', { sourceValue, targetGenreId, kind });
}

export function updateRule(
  ruleId: string,
  sourceValue: string,
  targetGenreId: string,
  kind: RuleKind,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('update_rule', { ruleId, sourceValue, targetGenreId, kind });
}

export function deleteRule(ruleId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('delete_rule', { ruleId });
}

export function assignTrackGenre(trackId: string, genreId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('assign_track_genre', { trackId, genreId });
}

export function deferTrack(trackId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('defer_track', { trackId });
}

export function trashTrack(trackId: string): Promise<[string, WorkspaceSnapshot]> {
  return invoke<[string, WorkspaceSnapshot]>('trash_track', { trackId });
}

export function setPinnedGenres(genreIds: string[]): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('set_pinned_genres', { genreIds });
}

export function getTrackWaveform(trackId: string, buckets = 120): Promise<WaveformData> {
  return invoke<WaveformData>('get_track_waveform', { trackId, buckets });
}

export type ExportTargetFormat = 'aiff';
export type CollisionPolicy = 'skip' | 'unique_name';

export interface ExportJobRequest {
  trackIds: string[];
  destinationDir: string;
  targetFormat: ExportTargetFormat;
  includeCompressed: boolean;
  collisionPolicy: CollisionPolicy;
}

export type ExportPreviewAction =
  | 'convert'
  | 'skip_compressed'
  | 'skip_unavailable'
  | 'skip_already_exported'
  | 'skip_collision'
  | 'error_source_target';

export interface ExportPreviewItem {
  trackId: string;
  sourceFilename: string;
  sourceFormat: string;
  targetFormat: string;
  outputPath: string | null;
  proposedGenre: string | null;
  action: ExportPreviewAction;
  estimatedBytes: number;
  warnings: string[];
}

export interface ExportPreview {
  destinationDir: string;
  targetFormat: ExportTargetFormat;
  convertCount: number;
  skipCompressedCount: number;
  skipUnavailableCount: number;
  skipAlreadyExportedCount: number;
  skipCollisionCount: number;
  errorCount: number;
  estimatedTotalBytes: number;
  lossyWarningCount: number;
  items: ExportPreviewItem[];
}

export type ExportItemStatus = 'verified' | 'needs_review' | 'failed' | 'canceled' | 'skipped';

export interface ExportItemResult {
  trackId: string;
  sourceFilename: string;
  outputPath: string | null;
  status: ExportItemStatus;
  writtenGenre: string | null;
  verifiedGenre: string | null;
  sourceDurationSecs: number | null;
  outputDurationSecs: number | null;
  sampleRate: number | null;
  channels: number | null;
  message: string;
  warnings: string[];
}

export interface ExportJobReport {
  destinationDir: string;
  verifiedCount: number;
  needsReviewCount: number;
  failedCount: number;
  canceledCount: number;
  skippedCount: number;
  wasCanceled: boolean;
  items: ExportItemResult[];
}

export function previewExport(request: ExportJobRequest): Promise<ExportPreview> {
  return invoke<ExportPreview>('preview_export', { request });
}

export function runExport(request: ExportJobRequest): Promise<ExportJobReport> {
  return invoke<ExportJobReport>('run_export', { request });
}

export function cancelExport(): Promise<void> {
  return invoke<void>('cancel_export');
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}
