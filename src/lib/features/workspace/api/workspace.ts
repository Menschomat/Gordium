import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';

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
    }
  | {
      kind: 'locked_format';
      rawValues: string[];
      reason: string;
    };

export type SourceLinkKind = 'search' | 'exact_recording' | 'related_version';

export interface SourceLink {
  id: string;
  provider: string;
  url: string;
  kind: SourceLinkKind;
  label: string | null;
}

export interface ParsedMetadataSuggestion {
  artist: string | null;
  title: string | null;
  mix: string | null;
  cleanedItems: string[];
  searchQuery: string;
}

export interface TrackMetadataUpdate {
  title?: string | null;
  artist?: string | null;
  mix?: string | null;
  releaseAlbum?: string | null;
  label?: string | null;
  year?: number | null;
  bpm?: number | null;
  musicalKey?: string | null;
}

export type PlaybackReportStatus = 'not_tested' | 'played_ok' | 'failed_to_load' | 'playback_issue';

export interface PlaybackReport {
  playerId: string;
  status: PlaybackReportStatus;
  firmware: string | null;
  date: string;
  notes: string | null;
  fileSize: number;
  modifiedMs: number | null;
}

export interface PlayerProfile {
  id: string;
  name: string;
  manufacturer: string;
  sourceTitle: string;
  sourceUrl: string;
  checkedDate: string;
  notes: string;
}

export type CompatibilityVerdict = 'meets_specs' | 'needs_review' | 'unknown' | 'incompatible';
export type CheckStatus = 'pass' | 'review' | 'unknown' | 'fail';

export interface RuleCheckResult {
  field: string;
  status: CheckStatus;
  observed: string;
  requirement: string;
  nextAction: string | null;
}

export interface TrackCompatibilityReport {
  trackId: string;
  playerId: string;
  verdict: CompatibilityVerdict;
  summary: string;
  checks: RuleCheckResult[];
  sourceTitle: string;
  sourceUrl: string;
  checkedDate: string;
}

export interface ResolvedTrackView {
  id: string;
  canonicalPath: string;
  rootId: string;
  filename: string;
  folderPath: string;
  title: string | null;
  artist: string | null;
  mix: string | null;
  releaseAlbum: string | null;
  label: string | null;
  year: number | null;
  bpm: number | null;
  musicalKey: string | null;
  sourceLinks: SourceLink[];
  playbackReports: PlaybackReport[];
  durationSecs: number | null;
  format: string;
  detectedContainer: string | null;
  extensionMismatch: boolean;
  codec: string | null;
  sampleRateHz: number | null;
  bitDepth: number | null;
  bitrateKbps: number | null;
  bitrateKind: string | null;
  channels: number | null;
  hasArtwork: boolean;
  integratedLufs: number | null;
  truePeakDbtp: number | null;
  replayGainDb: number | null;
  modifiedMs?: number | null;
  originalGenres: string[];
  previousOriginalGenres: string[] | null;
  sourceTagsChanged: boolean;
  approvedGenreId: string | null;
  swipeDeferred: boolean;
  availability: TrackAvailability;
  fileSize: number;
  id3Locked: boolean;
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

export type DuplicateMatchKind = 'exact_file' | 'same_track';

export interface DuplicateGroupView {
  id: string;
  kind: DuplicateMatchKind;
  label: string;
  reason: string;
  trackIds: string[];
  recommendedKeepId: string;
}

export interface WorkspaceCounts {
  total: number;
  assigned: number;
  missingFresh: number;
  missingLater: number;
  unrecognized: number;
  conflict: number;
  lockedFormat: number;
  unavailable: number;
  offline: number;
  unreadable: number;
  duplicates: number;
}

export interface RekordboxSettings {
  enabled: boolean;
  xmlPath: string | null;
  exportXmlPath: string | null;
}

export interface LoudnessSettings {
  targetLufs: number;
}

export interface LoudnessAnalysisReport {
  analyzedCount: number;
  skippedCount: number;
  failed: string[];
  wasCanceled: boolean;
}

export interface ReplayGainApplyReport {
  updatedCount: number;
  skippedLockedCount: number;
  skippedUnanalyzedCount: number;
  failed: string[];
}

export interface WorkspaceSnapshot {
  roots: ImportRoot[];
  tracks: ResolvedTrackView[];
  genres: GenreView[];
  rules: GenreRule[];
  reviewGroups: ReviewGroupView[];
  duplicateGroups: DuplicateGroupView[];
  pinnedGenreIds: string[];
  rekordbox: RekordboxSettings;
  loudness: LoudnessSettings;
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
  duplicateGroups: number;
}

export interface RescanSummary {
  updated: number;
  newlyAdded: number;
  markedOffline: number;
  tagsChanged: number;
  unreadable: number;
  duplicateGroups: number;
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

export function getArtworkBaseUrl(): Promise<string> {
  return invoke<string>('get_artwork_base_url');
}

export function trackArtworkUrl(
  baseUrl: string,
  track: { id: string; hasArtwork: boolean; modifiedMs?: number | null },
): string | null {
  if (!baseUrl || !track.hasArtwork) return null;
  const ver = track.modifiedMs ?? 0;
  return `${baseUrl}/${encodeURIComponent(track.id)}?v=${ver}`;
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

export async function pickXmlFileDialog(): Promise<string | null> {
  const selected = await open({
    directory: false,
    multiple: false,
    title: 'Select Rekordbox XML export file',
    filters: [{ name: 'Rekordbox XML', extensions: ['xml'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function saveXmlFileDialog(): Promise<string | null> {
  const selected = await save({
    title: 'Choose export path for gordium-rekordbox.xml',
    defaultPath: 'gordium-rekordbox.xml',
    filters: [{ name: 'Rekordbox XML', extensions: ['xml'] }],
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

export type ConversionTargetFormat = 'aiff';

export type ConversionPreviewAction = 'convert' | 'skip_already_standard' | 'skip_unavailable';

export interface ConversionPreviewItem {
  trackId: string;
  sourceFilename: string;
  sourceFormat: string;
  targetFormat: string;
  outputPath: string | null;
  nonStandardGenres: string[];
  action: ConversionPreviewAction;
  estimatedBytes: number;
  warnings: string[];
}

export interface ConversionPreview {
  targetFormat: ConversionTargetFormat;
  convertCount: number;
  skipAlreadyStandardCount: number;
  skipUnavailableCount: number;
  estimatedTotalBytes: number;
  lossyWarningCount: number;
  items: ConversionPreviewItem[];
}

export type ConversionItemStatus = 'verified' | 'failed' | 'canceled' | 'skipped';

export interface ConversionItemResult {
  trackId: string;
  sourceFilename: string;
  outputPath: string | null;
  status: ConversionItemStatus;
  preservedGenres: string[];
  sourceDurationSecs: number | null;
  outputDurationSecs: number | null;
  sampleRate: number | null;
  channels: number | null;
  message: string;
  warnings: string[];
}

export interface ConversionReport {
  verifiedCount: number;
  failedCount: number;
  canceledCount: number;
  skippedCount: number;
  wasCanceled: boolean;
  items: ConversionItemResult[];
}

export function previewConvertTracks(
  trackIds: string[],
  targetFormat: ConversionTargetFormat,
  forPlayerId?: string | null,
): Promise<ConversionPreview> {
  return invoke<ConversionPreview>('preview_convert_tracks', {
    trackIds,
    targetFormat,
    forPlayerId: forPlayerId ?? null,
  });
}

export function convertTracksInPlace(
  trackIds: string[],
  targetFormat: ConversionTargetFormat,
  forPlayerId?: string | null,
): Promise<[ConversionReport, WorkspaceSnapshot]> {
  return invoke<[ConversionReport, WorkspaceSnapshot]>('convert_tracks_in_place', {
    trackIds,
    targetFormat,
    forPlayerId: forPlayerId ?? null,
  });
}

export function cancelConversion(): Promise<void> {
  return invoke<void>('cancel_conversion');
}

export function suggestTrackMetadata(trackId: string): Promise<ParsedMetadataSuggestion> {
  return invoke<ParsedMetadataSuggestion>('suggest_track_metadata', { trackId });
}

export function updateTrackMetadata(
  trackId: string,
  update: TrackMetadataUpdate,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('update_track_metadata', { trackId, update });
}

export function addTrackSourceLink(
  trackId: string,
  provider: string,
  url: string,
  kind: SourceLinkKind,
  label: string | null,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('add_track_source_link', {
    trackId,
    provider,
    url,
    kind,
    label,
  });
}

export function removeTrackSourceLink(trackId: string, linkId: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('remove_track_source_link', { trackId, linkId });
}

export function getPlayerProfiles(): Promise<PlayerProfile[]> {
  return invoke<PlayerProfile[]>('get_player_profiles');
}

export function evaluatePlayerCompatibility(playerId: string): Promise<TrackCompatibilityReport[]> {
  return invoke<TrackCompatibilityReport[]>('evaluate_player_compatibility', { playerId });
}

export function recordPlaybackReport(
  trackId: string,
  playerId: string,
  status: PlaybackReportStatus,
  firmware: string | null,
  date: string,
  notes: string | null,
): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('record_playback_report', {
    trackId,
    playerId,
    status,
    firmware,
    date,
    notes,
  });
}

export type ConfidenceTier = 'high' | 'medium' | 'low';

export interface MusicBrainzCandidate {
  mbid: string;
  url: string;
  title: string;
  artist: string;
  releaseAlbum: string | null;
  year: number | null;
  durationSecs: number | null;
  mbScore: number;
  confidenceScore: number;
  confidence: ConfidenceTier;
  reasons: string[];
  warnings: string[];
  genreTags: string[];
}

export interface BatchLookupItem {
  trackId: string;
  filename: string;
  query: string;
  candidates: MusicBrainzCandidate[];
  error: string | null;
  canceled: boolean;
}

export interface BatchLookupReport {
  totalRequested: number;
  processed: number;
  highCount: number;
  mediumCount: number;
  lowCount: number;
  noMatchCount: number;
  errorCount: number;
  wasCanceled: boolean;
  items: BatchLookupItem[];
}

export interface BatchApplyCandidate {
  trackId: string;
  mbid: string;
  title: string;
  artist: string;
  releaseAlbum: string | null;
  year: number | null;
  url: string;
  fillBlanksOnly: boolean;
}

export function lookupMusicBrainzTrack(
  query: string,
  localArtist: string | null,
  localTitle: string | null,
  localMix: string | null,
  localDurationSecs: number | null,
): Promise<MusicBrainzCandidate[]> {
  return invoke<MusicBrainzCandidate[]>('lookup_musicbrainz_track', {
    query,
    localArtist,
    localTitle,
    localMix,
    localDurationSecs,
  });
}

export function batchLookupMusicBrainz(trackIds: string[]): Promise<BatchLookupReport> {
  return invoke<BatchLookupReport>('batch_lookup_musicbrainz', { trackIds });
}

export function cancelMusicBrainzLookup(): Promise<void> {
  return invoke<void>('cancel_musicbrainz_lookup');
}

export function batchApplyMusicBrainz(entries: BatchApplyCandidate[]): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('batch_apply_musicbrainz', { entries });
}

export function openExternalUrl(url: string): Promise<void> {
  return invoke<void>('open_external_url', { url });
}

export function syncTrackFromSoundCloud(trackId: string, url: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('sync_track_from_soundcloud', { trackId, url });
}

export function updateLoudnessSettings(settings: LoudnessSettings): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>('update_loudness_settings', { settings });
}

export function analyzeTrackLoudness(
  trackIds: string[],
): Promise<[LoudnessAnalysisReport, WorkspaceSnapshot]> {
  return invoke<[LoudnessAnalysisReport, WorkspaceSnapshot]>('analyze_track_loudness', {
    trackIds,
  });
}

export function cancelLoudnessAnalysis(): Promise<void> {
  return invoke<void>('cancel_loudness_analysis');
}

export function applyReplaygainTags(
  trackIds: string[],
  targetLufs: number,
  preventClipping: boolean,
): Promise<[ReplayGainApplyReport, WorkspaceSnapshot]> {
  return invoke<[ReplayGainApplyReport, WorkspaceSnapshot]>('apply_replaygain_tags', {
    trackIds,
    targetLufs,
    preventClipping,
  });
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatSampleRate(hz: number | null | undefined): string {
  if (hz === null || hz === undefined || !Number.isFinite(hz) || hz <= 0) return 'Unknown';
  const khz = hz / 1000;
  return `${Number.isInteger(khz) ? khz.toFixed(0) : khz.toFixed(1)} kHz`;
}

export function formatBitrate(
  kbps: number | null | undefined,
  kind: string | null | undefined,
): string {
  if (kbps === null || kbps === undefined || !Number.isFinite(kbps) || kbps <= 0) return 'Unknown';
  const formatted = kbps >= 1000 ? kbps.toLocaleString('en-US') : `${kbps}`;
  if (kind === 'pcm_calculated') return `${formatted} kbps (PCM)`;
  if (kind === 'average') return `${formatted} kbps (avg)`;
  if (kind === 'measured') return `${formatted} kbps (measured)`;
  return `${formatted} kbps`;
}

export function formatChannels(channels: number | null | undefined): string {
  if (channels === null || channels === undefined || !Number.isFinite(channels) || channels <= 0) {
    return 'Unknown';
  }
  if (channels === 1) return 'Mono (1)';
  if (channels === 2) return 'Stereo (2)';
  return `${channels} ch`;
}
