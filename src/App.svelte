<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import ArrowCounterClockwise from 'phosphor-svelte/lib/ArrowCounterClockwise';
  import Gear from 'phosphor-svelte/lib/Gear';
  import {
    analyzeTrackLoudness,
    applyReplaygainTags,
    applyResolution,
    addTrackSourceLink,
    assignTrackGenre,
    batchApplyMusicBrainz,
    batchLookupMusicBrainz,
    cancelConversion,
    cancelLoudnessAnalysis,
    cancelMusicBrainzLookup,
    convertTracksInPlace,
    createGenre,
    deferTrack,
    deleteGenre,
    deleteRule,
    evaluatePlayerCompatibility,
    formatError,
    getArtworkBaseUrl,
    getPlayerProfiles,
    getWorkspaceSnapshot,
    importFolder,
    lookupMusicBrainzTrack,
    mergeGenre,
    moveGenre,
    pickFolderDialog,
    previewConvertTracks,
    previewDeleteGenre,
    previewMergeGenre,
    previewRemoveRoot,
    previewResolution,
    recordPlaybackReport,
    removeRoot,
    removeTrackSourceLink,
    renameGenre,
    rescanLibrary,
    retryTrackAvailability,
    seedExampleGenres,
    setPinnedGenres,
    suggestTrackMetadata,
    syncTrackFromSoundCloud,
    trashTrack,
    undoLastAction,
    updateLoudnessSettings,
    updateRule,
    updateTrackMetadata,
    type BatchApplyCandidate,
    type BatchLookupReport,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
    type ImpactPreview,
    type LoudnessSettings,
    type MusicBrainzCandidate,
    type ParsedMetadataSuggestion,
    type PlaybackReportStatus,
    type PlayerProfile,
    type RekordboxSettings,
    type ResolutionRequest,
    type RuleKind,
    type SourceLinkKind,
    type TrackCompatibilityReport,
    type TrackMetadataUpdate,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import {
    emptySnapshot,
    type AppTab,
    type SwipeMode,
  } from '$lib/features/workspace/state/helpers';
  import LibraryView from '$lib/features/library/components/LibraryView.svelte';
  import GenreManagerView from '$lib/features/genres/components/GenreManagerView.svelte';
  import SwipeView from '$lib/features/swipe/components/SwipeView.svelte';
  import RekordboxView from '$lib/features/rekordbox/components/RekordboxView.svelte';
  import {
    applyRekordboxPull,
    exportRekordboxXml,
    scanRekordboxDiff,
    updateRekordboxSettings,
    type RekordboxExportReport,
    type RekordboxPullEntry,
    type RekordboxPullReport,
    type RekordboxScanReport,
  } from '$lib/features/rekordbox/api/rekordbox';
  import SettingsModal from '$lib/features/workspace/components/SettingsModal.svelte';
  import PlayerBar from '$lib/features/player/components/PlayerBar.svelte';
  import { createAudioPlayer } from '$lib/features/player/state/player.svelte';
  import ToastStack, { type ToastItem } from '$lib/ui/ToastStack.svelte';
  import TaskProgressBanner from '$lib/ui/TaskProgressBanner.svelte';
  import { listenTaskProgress, type TaskProgressEvent } from '$lib/features/workspace/api/progress';

  const TOAST_TIMEOUT_MS = 7000;
  const MAX_TOASTS = 5;

  const player = createAudioPlayer();
  let audioEl = $state<HTMLAudioElement | null>(null);

  let snapshot = $state<WorkspaceSnapshot>(emptySnapshot());
  let activeTab = $state<AppTab>('library');
  let isLoading = $state(true);
  let isBusy = $state(false);
  let toasts = $state<ToastItem[]>([]);
  let activeTasks = $state<TaskProgressEvent[]>([]);
  let unlistenProgress: (() => void) | null = null;
  let nextToastId = 1;
  const toastTimers: Record<number, ReturnType<typeof setTimeout>> = {};

  // Persisted filter/selection state across tab switches
  let libraryRootId = $state('');
  let libraryGenreId = $state('');
  let libraryDirectOnly = $state(false);
  let librarySearch = $state('');
  let swipeMode = $state<SwipeMode>('fresh');
  let playerProfiles = $state<PlayerProfile[]>([]);
  let artworkBaseUrl = $state('');
  let selectedPlayerId = $state(
    (typeof localStorage !== 'undefined' && localStorage.getItem('gordium.playerProfile')) ||
      'xdj-700',
  );
  let compatibilityReports = $state<TrackCompatibilityReport[]>([]);
  let showSettings = $state(false);
  let revealTrackRequest = $state<{ trackId: string; seq: number } | null>(null);
  let revealSeq = 0;

  const playableFreshCount = $derived(
    snapshot.tracks.filter(
      (t) =>
        t.resolution.kind === 'missing' &&
        !t.swipeDeferred &&
        t.availability.status === 'available',
    ).length,
  );

  const activePlayerTrack = $derived(
    player.currentTrackId !== null
      ? (snapshot.tracks.find((t) => t.id === player.currentTrackId) ?? null)
      : null,
  );

  $effect(() => {
    player.attachAudioElement(audioEl);
  });

  $effect(() => {
    player.reconcileSnapshot(snapshot.tracks);
  });

  function dismissToast(id: number) {
    const timer = toastTimers[id];
    if (timer !== undefined) {
      clearTimeout(timer);
      delete toastTimers[id];
    }
    toasts = toasts.filter((t) => t.id !== id);
  }

  function pushToast(tone: 'info' | 'error', message: string) {
    const trimmed = message.trim();
    if (!trimmed) return;
    const id = nextToastId++;
    const next = [...toasts, { id, tone, message: trimmed }];
    while (next.length > MAX_TOASTS) {
      const removed = next.shift();
      if (removed) {
        const timer = toastTimers[removed.id];
        if (timer !== undefined) {
          clearTimeout(timer);
          delete toastTimers[removed.id];
        }
      }
    }
    toasts = next;
    toastTimers[id] = setTimeout(() => dismissToast(id), TOAST_TIMEOUT_MS);
  }

  function showStatus(message: string) {
    pushToast('info', message);
  }

  function showError(err: unknown) {
    pushToast('error', formatError(err));
  }

  function handleTaskProgress(event: TaskProgressEvent) {
    if (event.done) {
      activeTasks = activeTasks.filter((t) => t.taskId !== event.taskId);
      return;
    }
    const idx = activeTasks.findIndex((t) => t.taskId === event.taskId);
    if (idx >= 0) {
      activeTasks = activeTasks.map((t, i) => (i === idx ? event : t));
    } else {
      activeTasks = [...activeTasks, event];
    }
  }

  function handleCancelTask(taskId: string) {
    if (taskId === 'convert') {
      void cancelConversion();
    } else if (taskId === 'musicbrainz-batch') {
      void cancelMusicBrainzLookup();
    } else if (taskId === 'loudness-analyze') {
      void cancelLoudnessAnalysis();
    }
  }

  onDestroy(() => {
    if (unlistenProgress) {
      unlistenProgress();
      unlistenProgress = null;
    }
    for (const id of Object.keys(toastTimers)) {
      const numId = Number(id);
      const timer = toastTimers[numId];
      if (timer !== undefined) {
        clearTimeout(timer);
        delete toastTimers[numId];
      }
    }
  });

  async function runAction<T>(fn: () => Promise<T>): Promise<T | null> {
    isBusy = true;
    try {
      return await fn();
    } catch (err: unknown) {
      showError(err);
      return null;
    } finally {
      isBusy = false;
    }
  }

  async function refreshCompatibility(playerId: string) {
    if (!playerId) {
      compatibilityReports = [];
      return;
    }
    try {
      compatibilityReports = await evaluatePlayerCompatibility(playerId);
    } catch {
      compatibilityReports = [];
    }
  }

  onMount(async () => {
    void listenTaskProgress(handleTaskProgress).then((unlisten) => {
      unlistenProgress = unlisten;
    });
    try {
      const [loadedSnap, loadedProfiles, loadedArtworkBase] = await Promise.all([
        getWorkspaceSnapshot(),
        getPlayerProfiles(),
        getArtworkBaseUrl().catch(() => ''),
      ]);
      snapshot = loadedSnap;
      playerProfiles = loadedProfiles;
      artworkBaseUrl = loadedArtworkBase;
      if (loadedProfiles.length > 0 && !loadedProfiles.some((p) => p.id === selectedPlayerId)) {
        selectedPlayerId = loadedProfiles[0]?.id ?? '';
      }
    } catch (err: unknown) {
      showError(err);
    } finally {
      isLoading = false;
    }
  });

  $effect(() => {
    const pid = selectedPlayerId;
    void snapshot;
    if (!isLoading && pid) {
      void refreshCompatibility(pid);
    }
  });

  async function handleImportDialog() {
    const selected = await runAction(() => pickFolderDialog());
    if (!selected) return;
    await handleImportPath(selected);
  }

  async function handleImportPath(path: string) {
    const res = await runAction(() => importFolder(path));
    if (!res) return;
    const [summary, next] = res;
    snapshot = next;
    showStatus(
      `Imported ${summary.added} new, ${summary.updated} updated, ${summary.duplicatesSkipped} already tracked${summary.unreadable > 0 ? `, ${summary.unreadable} unreadable` : ''}${summary.duplicateGroups > 0 ? `, ${summary.duplicateGroups} duplicate group(s)` : ''}. Originals untouched.`,
    );
  }

  function handlePreviewRemoveRoot(rootId: string): Promise<ImpactPreview | null> {
    return runAction(() => previewRemoveRoot(rootId));
  }

  async function handleRemoveRoot(rootId: string) {
    const next = await runAction(() => removeRoot(rootId));
    if (!next) return;
    snapshot = next;
    showStatus('Removed folder from Gordium. Original audio files were not touched.');
  }

  async function handleRescan() {
    const res = await runAction(() => rescanLibrary());
    if (!res) return;
    const [summary, next] = res;
    snapshot = next;
    showStatus(
      `Rescan complete: ${summary.newlyAdded} added, ${summary.updated} updated, ${summary.markedOffline} offline, ${summary.tagsChanged} changed tag(s)${summary.duplicateGroups > 0 ? `, ${summary.duplicateGroups} duplicate group(s)` : ''}.`,
    );
  }

  async function handleSyncSoundCloud(trackId: string, url: string): Promise<boolean> {
    const next = await runAction(() => syncTrackFromSoundCloud(trackId, url));
    if (!next) return false;
    snapshot = next;
    showStatus('Synced info & cover from SoundCloud.');
    return true;
  }

  async function handleUpdateRekordboxSettings(settings: RekordboxSettings) {
    const next = await runAction(() => updateRekordboxSettings(settings));
    if (!next) return;
    snapshot = next;
    if (!next.rekordbox.enabled && activeTab === 'rekordbox') {
      activeTab = 'library';
    }
    showStatus(
      next.rekordbox.enabled
        ? 'Saved Rekordbox connector settings.'
        : 'Rekordbox connector disabled.',
    );
  }

  function handleScanRekordbox(): Promise<RekordboxScanReport | null> {
    return runAction(() => scanRekordboxDiff());
  }

  async function handleApplyRekordboxPull(
    entries: RekordboxPullEntry[],
  ): Promise<RekordboxPullReport | null> {
    const res = await runAction(() => applyRekordboxPull(entries));
    if (!res) return null;
    const [report, next] = res;
    snapshot = next;
    const lockedNote =
      report.skippedLockedCount > 0 ? `, ${report.skippedLockedCount} locked WAV skipped` : '';
    const failedNote = report.failed.length > 0 ? `, ${report.failed.length} failed` : '';
    showStatus(
      `Pulled Rekordbox tags to ${report.updatedCount} file(s)${lockedNote}${failedNote}.`,
    );
    return report;
  }

  async function handleExportRekordbox(
    outputPath: string | null,
  ): Promise<RekordboxExportReport | null> {
    const report = await runAction(() => exportRekordboxXml(outputPath));
    if (!report) return null;
    showStatus(
      `Exported ${report.exportedTracks} track(s) to Rekordbox XML (${report.preservedCuesTracks} with cues).`,
    );
    return report;
  }

  async function handleUndo() {
    if (!snapshot.undoLabel || isBusy) return;
    const res = await runAction(() => undoLastAction());
    if (!res) return;
    snapshot = res.snapshot;
    const extra =
      res.preservedGenreNames.length > 0
        ? ` Preserved genre(s) in use: ${res.preservedGenreNames.join(', ')}.`
        : '';
    showStatus(`Undid: ${res.undoneLabel}.${extra}`);
  }

  async function handleSeedExamples() {
    const next = await runAction(() => seedExampleGenres());
    if (next) {
      snapshot = next;
      showStatus('Added example genres: House, Techno, Breaks.');
    }
  }

  async function handleCreateGenre(name: string, parentId: string | null) {
    const res = await runAction(() => createGenre(name, parentId));
    if (res) {
      snapshot = res[1];
      showStatus(`Added genre "${res[0].name}".`);
    }
  }

  async function handleRenameGenre(genreId: string, newName: string) {
    const next = await runAction(() => renameGenre(genreId, newName));
    if (next) {
      snapshot = next;
      showStatus(`Renamed genre to "${newName}".`);
    }
  }

  async function handleMoveGenre(
    genreId: string,
    newParentId: string | null,
    newIndex: number | null,
  ) {
    const next = await runAction(() => moveGenre(genreId, newParentId, newIndex));
    if (next) {
      snapshot = next;
      showStatus('Moved genre.');
    }
  }

  function handlePreviewMerge(sourceId: string, targetId: string): Promise<ImpactPreview | null> {
    return runAction(() => previewMergeGenre(sourceId, targetId));
  }

  async function handleMergeGenre(sourceId: string, targetId: string) {
    const next = await runAction(() => mergeGenre(sourceId, targetId));
    if (next) {
      snapshot = next;
      showStatus('Merged genres.');
    }
  }

  function handlePreviewDelete(
    genreId: string,
    reassignTo: string | null,
  ): Promise<ImpactPreview | null> {
    return runAction(() => previewDeleteGenre(genreId, reassignTo));
  }

  async function handleDeleteGenre(genreId: string, reassignTo: string | null) {
    const next = await runAction(() => deleteGenre(genreId, reassignTo));
    if (next) {
      snapshot = next;
      showStatus('Removed genre.');
    }
  }

  function handlePreviewResolution(req: ResolutionRequest): Promise<ImpactPreview | null> {
    return runAction(() => previewResolution(req));
  }

  async function handleApplyResolution(req: ResolutionRequest) {
    const next = await runAction(() => applyResolution(req));
    if (next) {
      snapshot = next;
      showStatus('Applied resolution.');
    }
  }

  async function handleUpdateRule(
    ruleId: string,
    sourceValue: string,
    targetGenreId: string,
    kind: RuleKind,
  ) {
    const next = await runAction(() => updateRule(ruleId, sourceValue, targetGenreId, kind));
    if (next) {
      snapshot = next;
      showStatus('Updated rule.');
    }
  }

  async function handleDeleteRule(ruleId: string) {
    const next = await runAction(() => deleteRule(ruleId));
    if (next) {
      snapshot = next;
      showStatus('Removed rule.');
    }
  }

  async function handleRetryTrack(trackId: string) {
    const next = await runAction(() => retryTrackAvailability(trackId));
    if (next) {
      snapshot = next;
    }
  }

  async function handleAssignTrack(trackId: string, genreId: string): Promise<boolean> {
    const next = await runAction(() => assignTrackGenre(trackId, genreId));
    if (!next) return false;
    snapshot = next;
    return true;
  }

  async function handleDeferTrack(trackId: string): Promise<boolean> {
    const next = await runAction(() => deferTrack(trackId));
    if (!next) return false;
    snapshot = next;
    return true;
  }

  async function handleTrashTrack(trackId: string): Promise<boolean> {
    const res = await runAction(() => trashTrack(trackId));
    if (!res) return false;
    const [name, next] = res;
    snapshot = next;
    showStatus(`Moved "${name}" to Trash.`);
    return true;
  }

  async function handleSetPinnedGenres(genreIds: string[]) {
    const next = await runAction(() => setPinnedGenres(genreIds));
    if (next) {
      snapshot = next;
    }
  }

  function handlePreviewConvert(
    trackIds: string[],
    targetFormat: ConversionTargetFormat,
    forPlayerId?: string | null,
  ): Promise<ConversionPreview | null> {
    return runAction(() => previewConvertTracks(trackIds, targetFormat, forPlayerId));
  }

  async function handleRunConvert(
    trackIds: string[],
    targetFormat: ConversionTargetFormat,
    forPlayerId?: string | null,
  ): Promise<ConversionReport | null> {
    const res = await runAction(() => convertTracksInPlace(trackIds, targetFormat, forPlayerId));
    if (!res) return null;
    const [report, next] = res;
    snapshot = next;
    showStatus(
      `Converted ${report.verifiedCount} file(s) to ${targetFormat.toUpperCase()}${report.failedCount > 0 ? `, ${report.failedCount} failed` : ''}.`,
    );
    return report;
  }

  async function handleCancelConvert() {
    await runAction(() => cancelConversion());
  }

  function handleSuggestMetadata(trackId: string): Promise<ParsedMetadataSuggestion | null> {
    return runAction(() => suggestTrackMetadata(trackId));
  }

  async function handleSaveMetadata(
    trackId: string,
    update: TrackMetadataUpdate,
  ): Promise<boolean> {
    const next = await runAction(() => updateTrackMetadata(trackId, update));
    if (!next) return false;
    snapshot = next;
    showStatus('Updated track metadata.');
    return true;
  }

  async function handleAddSourceLink(
    trackId: string,
    provider: string,
    url: string,
    kind: SourceLinkKind,
    label: string | null,
  ): Promise<boolean> {
    const next = await runAction(() => addTrackSourceLink(trackId, provider, url, kind, label));
    if (!next) return false;
    snapshot = next;
    showStatus(`Saved ${provider} source link.`);
    return true;
  }

  async function handleRemoveSourceLink(trackId: string, linkId: string) {
    const next = await runAction(() => removeTrackSourceLink(trackId, linkId));
    if (next) {
      snapshot = next;
      showStatus('Removed source link.');
    }
  }

  function handleLookupMusicBrainz(
    query: string,
    localArtist: string | null,
    localTitle: string | null,
    localMix: string | null,
    localDurationSecs: number | null,
  ): Promise<MusicBrainzCandidate[] | null> {
    return runAction(() =>
      lookupMusicBrainzTrack(query, localArtist, localTitle, localMix, localDurationSecs),
    );
  }

  function handleRunBatchLookup(trackIds: string[]): Promise<BatchLookupReport | null> {
    return runAction(() => batchLookupMusicBrainz(trackIds));
  }

  async function handleCancelBatchLookup() {
    await runAction(() => cancelMusicBrainzLookup());
  }

  async function handleApplyBatchMatches(entries: BatchApplyCandidate[]): Promise<boolean> {
    const next = await runAction(() => batchApplyMusicBrainz(entries));
    if (!next) return false;
    snapshot = next;
    showStatus(`Applied MusicBrainz matches to ${entries.length} track(s).`);
    return true;
  }

  async function handleUpdateLoudnessSettings(settings: LoudnessSettings) {
    const next = await runAction(() => updateLoudnessSettings(settings));
    if (next) {
      snapshot = next;
      showStatus(`Target loudness set to ${settings.targetLufs.toFixed(1)} LUFS.`);
    }
  }

  async function handleAnalyzeLoudness(trackIds: string[]) {
    const res = await runAction(() => analyzeTrackLoudness(trackIds));
    if (!res) return;
    const [report, next] = res;
    snapshot = next;
    const parts = [`Analyzed ${report.analyzedCount} track(s)`];
    if (report.skippedCount > 0) parts.push(`${report.skippedCount} skipped`);
    if (report.failed.length > 0) parts.push(`${report.failed.length} failed`);
    if (report.wasCanceled) parts.push('canceled');
    showStatus(`${parts.join(', ')}.`);
    if (report.failed.length > 0) {
      showError(report.failed.slice(0, 3).join('\n'));
    }
  }

  async function handleApplyReplayGain(
    trackIds: string[],
    targetLufs: number,
    preventClipping: boolean,
  ): Promise<boolean> {
    const res = await runAction(() => applyReplaygainTags(trackIds, targetLufs, preventClipping));
    if (!res) return false;
    const [report, next] = res;
    snapshot = next;
    const parts = [`Wrote ReplayGain tags to ${report.updatedCount} track(s)`];
    if (report.skippedLockedCount > 0) {
      parts.push(`${report.skippedLockedCount} locked WAV skipped`);
    }
    if (report.failed.length > 0) parts.push(`${report.failed.length} failed`);
    showStatus(`${parts.join(', ')}.`);
    if (report.failed.length > 0) {
      showError(report.failed.slice(0, 3).join('\n'));
    }
    return report.failed.length === 0;
  }

  function handleSelectPlayer(playerId: string) {
    selectedPlayerId = playerId;
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('gordium.playerProfile', playerId);
    }
  }

  async function handleRecordPlaybackReport(
    trackId: string,
    playerId: string,
    status: PlaybackReportStatus,
    firmware: string | null,
    notes: string | null,
  ) {
    const today = new Date().toISOString().slice(0, 10);
    const next = await runAction(() =>
      recordPlaybackReport(trackId, playerId, status, firmware, today, notes),
    );
    if (next) {
      snapshot = next;
      showStatus('Saved deck observation.');
    }
  }

  function handleInspectGenre(genreId: string) {
    libraryGenreId = genreId;
    activeTab = 'library';
  }

  function handleGoToSwipe(mode: SwipeMode = 'fresh') {
    swipeMode = mode;
    activeTab = 'swipe';
  }

  function handleRevealPlayingTrack(trackId: string) {
    revealSeq += 1;
    revealTrackRequest = { trackId, seq: revealSeq };
    activeTab = 'library';
  }

  function handlePlayTrackFromLibrary(
    trackId: string,
    queueIds: string[],
    durationHint: number | null,
  ) {
    void player.playTrack(trackId, { queueIds, durationHint });
  }

  function handleGlobalKeydown(event: KeyboardEvent) {
    if (activeTab === 'swipe') return;
    const target = event.target;
    const isInteractive =
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      target instanceof HTMLButtonElement ||
      (target instanceof HTMLElement && target.isContentEditable);

    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'z' && !event.shiftKey) {
      if (isInteractive) return;
      if (snapshot.undoLabel) {
        event.preventDefault();
        void handleUndo();
      }
      return;
    }

    if (showSettings || isInteractive) return;
    if (player.mode !== 'full' || !player.currentTrackId) return;

    if (event.code === 'Space' && !event.metaKey && !event.ctrlKey && !event.altKey) {
      event.preventDefault();
      void player.togglePlay();
    } else if (event.shiftKey && event.key === 'ArrowLeft') {
      event.preventDefault();
      player.seek(player.currentTime - 10);
    } else if (event.shiftKey && event.key === 'ArrowRight') {
      event.preventDefault();
      player.seek(player.currentTime + 10);
    } else if (
      event.key.toLowerCase() === 'm' &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey
    ) {
      event.preventDefault();
      player.toggleMute();
    }
  }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<audio
  bind:this={audioEl}
  preload="metadata"
  onloadedmetadata={() => player.handleLoadedMetadata()}
  ontimeupdate={() => player.handleTimeUpdate()}
  onended={() => player.handleEnded()}
  onerror={() => player.handleAudioError()}
></audio>

<div
  class="flex h-dvh flex-col bg-neutral-50 text-neutral-900 dark:bg-neutral-950 dark:text-neutral-100"
>
  <header
    class="flex flex-wrap items-center justify-between gap-3 border-b border-neutral-200 bg-white px-4 py-2.5 dark:border-neutral-800 dark:bg-neutral-900"
  >
    <div class="flex items-center gap-4">
      <div class="flex items-center gap-2">
        <img
          src="/gordium-logo.png"
          alt=""
          aria-hidden="true"
          class="h-6 w-6 rounded-md object-cover ring-1 ring-neutral-300 dark:ring-neutral-700/60"
        />
        <h1 class="text-sm font-semibold tracking-tight">Gordium</h1>
      </div>

      <nav aria-label="Primary" class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (activeTab = 'library')}
          aria-current={activeTab === 'library' ? 'page' : undefined}
          class={`rounded-lg px-3 py-1.5 text-xs font-medium focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
            activeTab === 'library'
              ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
              : 'text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100'
          }`}
        >
          Library
          <span class="ml-1 tabular-nums opacity-70">{snapshot.counts.total}</span>
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'genres')}
          aria-current={activeTab === 'genres' ? 'page' : undefined}
          class={`rounded-lg px-3 py-1.5 text-xs font-medium focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
            activeTab === 'genres'
              ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
              : 'text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100'
          }`}
        >
          Genre Manager
          {#if snapshot.reviewGroups.length > 0}
            <span
              class={`ml-1 rounded-full px-1.5 py-0.5 text-2xs font-semibold tabular-nums ${
                activeTab === 'genres'
                  ? 'bg-amber-400/20 text-amber-200 dark:bg-amber-500/25 dark:text-amber-900'
                  : 'bg-amber-500/20 text-amber-800 dark:text-amber-200'
              }`}
            >
              {snapshot.reviewGroups.length}
            </span>
          {/if}
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'swipe')}
          aria-current={activeTab === 'swipe' ? 'page' : undefined}
          class={`rounded-lg px-3 py-1.5 text-xs font-medium focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
            activeTab === 'swipe'
              ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
              : 'text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100'
          }`}
        >
          Genre Swipe
          {#if playableFreshCount > 0}
            <span
              class={`ml-1 rounded-full px-1.5 py-0.5 text-2xs font-semibold tabular-nums ${
                activeTab === 'swipe'
                  ? 'bg-amber-400/20 text-amber-200 dark:bg-amber-500/25 dark:text-amber-900'
                  : 'bg-amber-500/20 text-amber-800 dark:text-amber-200'
              }`}
            >
              {playableFreshCount}
            </span>
          {/if}
        </button>

        {#if snapshot.rekordbox.enabled}
          <button
            type="button"
            onclick={() => (activeTab = 'rekordbox')}
            aria-current={activeTab === 'rekordbox' ? 'page' : undefined}
            class={`rounded-lg px-3 py-1.5 text-xs font-medium focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
              activeTab === 'rekordbox'
                ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
                : 'text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100'
            }`}
          >
            Rekordbox
          </button>
        {/if}
      </nav>
    </div>

    <div class="flex items-center gap-2">
      <button
        type="button"
        disabled={!snapshot.undoLabel || isBusy}
        aria-label="Undo"
        title={snapshot.undoLabel ? `Undo: ${snapshot.undoLabel}` : 'Nothing to undo'}
        onclick={() => void handleUndo()}
        class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-40 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        <ArrowCounterClockwise size={16} aria-hidden="true" />
      </button>
      <button
        type="button"
        aria-label="Settings"
        title="Settings (DJ player profile)"
        onclick={() => (showSettings = true)}
        class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        <Gear size={16} aria-hidden="true" />
      </button>
    </div>
  </header>

  <main class="min-h-0 flex-1 p-4">
    {#if isLoading}
      <div
        class="flex h-full items-center justify-center text-sm text-neutral-500 dark:text-neutral-400"
      >
        Loading library…
      </div>
    {:else if activeTab === 'library'}
      <LibraryView
        {snapshot}
        selectedRootId={libraryRootId}
        selectedGenreId={libraryGenreId}
        directOnly={libraryDirectOnly}
        searchQuery={librarySearch}
        {isBusy}
        onSelectRoot={(v) => (libraryRootId = v)}
        onSelectGenre={(v) => (libraryGenreId = v)}
        onToggleDirectOnly={(v) => (libraryDirectOnly = v)}
        onSearchChange={(v) => (librarySearch = v)}
        onImportDialog={() => void handleImportDialog()}
        onImportPath={(p) => void handleImportPath(p)}
        onRescan={() => void handleRescan()}
        onPreviewRemoveRoot={handlePreviewRemoveRoot}
        onRemoveRoot={handleRemoveRoot}
        onRetryTrack={(id) => void handleRetryTrack(id)}
        onTrashTrack={handleTrashTrack}
        onGoToSwipe={handleGoToSwipe}
        onGoToReview={() => (activeTab = 'genres')}
        onPreviewConvert={handlePreviewConvert}
        onRunConvert={handleRunConvert}
        onCancelConvert={handleCancelConvert}
        onSuggestMetadata={handleSuggestMetadata}
        onSaveMetadata={handleSaveMetadata}
        onAddSourceLink={handleAddSourceLink}
        onRemoveSourceLink={handleRemoveSourceLink}
        onLookupMusicBrainz={handleLookupMusicBrainz}
        onRunBatchLookup={handleRunBatchLookup}
        onCancelBatchLookup={handleCancelBatchLookup}
        onApplyBatchMatches={handleApplyBatchMatches}
        onAnalyzeLoudness={handleAnalyzeLoudness}
        onApplyReplayGain={handleApplyReplayGain}
        activePlayerProfile={playerProfiles.find((p) => p.id === selectedPlayerId) ?? null}
        {artworkBaseUrl}
        {compatibilityReports}
        onRecordPlaybackReport={handleRecordPlaybackReport}
        playingTrackId={player.mode === 'full' ? player.currentTrackId : null}
        isPlayerPlaying={player.mode === 'full' && player.isPlaying}
        {revealTrackRequest}
        onPlayTrack={handlePlayTrackFromLibrary}
      />
    {:else if activeTab === 'genres'}
      <GenreManagerView
        {snapshot}
        {isBusy}
        onSeedExamples={() => void handleSeedExamples()}
        onCreateGenre={handleCreateGenre}
        onRenameGenre={handleRenameGenre}
        onMoveGenre={handleMoveGenre}
        onPreviewMerge={handlePreviewMerge}
        onMergeGenre={handleMergeGenre}
        onPreviewDelete={handlePreviewDelete}
        onDeleteGenre={handleDeleteGenre}
        onPreviewResolution={handlePreviewResolution}
        onApplyResolution={handleApplyResolution}
        onUpdateRule={handleUpdateRule}
        onDeleteRule={handleDeleteRule}
        onInspectGenreInLibrary={handleInspectGenre}
        onGoToSwipe={() => handleGoToSwipe('fresh')}
      />
    {:else if activeTab === 'rekordbox' && snapshot.rekordbox.enabled}
      <RekordboxView
        settings={snapshot.rekordbox}
        {isBusy}
        onScan={handleScanRekordbox}
        onApplyPull={handleApplyRekordboxPull}
        onExportXml={handleExportRekordbox}
        onOpenSettings={() => (showSettings = true)}
      />
    {:else}
      <SwipeView
        {snapshot}
        mode={swipeMode}
        {isBusy}
        {player}
        {artworkBaseUrl}
        onModeChange={(next) => (swipeMode = next)}
        onAssignTrack={handleAssignTrack}
        onDeferTrack={handleDeferTrack}
        onTrashTrack={handleTrashTrack}
        onUndo={handleUndo}
        onSetPinnedGenres={handleSetPinnedGenres}
        onCreateGenre={handleCreateGenre}
        onRetryTrack={handleRetryTrack}
        onSuggestMetadata={handleSuggestMetadata}
        onSaveMetadata={handleSaveMetadata}
        onAddSourceLink={handleAddSourceLink}
        onRemoveSourceLink={handleRemoveSourceLink}
        onLookupMusicBrainz={handleLookupMusicBrainz}
        onSyncSoundCloud={handleSyncSoundCloud}
        onReturnToLibrary={() => (activeTab = 'library')}
      />
    {/if}
  </main>

  {#if activeTab !== 'swipe' && player.mode === 'full' && activePlayerTrack}
    <PlayerBar
      {player}
      track={activePlayerTrack}
      {artworkBaseUrl}
      onRevealTrack={handleRevealPlayingTrack}
    />
  {/if}
</div>

{#if showSettings}
  <SettingsModal
    {playerProfiles}
    {selectedPlayerId}
    rekordboxSettings={snapshot.rekordbox}
    loudnessSettings={snapshot.loudness}
    {isBusy}
    onSelectPlayer={(pid) => void handleSelectPlayer(pid)}
    onUpdateRekordbox={handleUpdateRekordboxSettings}
    onUpdateLoudness={handleUpdateLoudnessSettings}
    onClose={() => (showSettings = false)}
  />
{/if}

<TaskProgressBanner tasks={activeTasks} onCancel={handleCancelTask} />
<ToastStack {toasts} onDismiss={dismissToast} />
