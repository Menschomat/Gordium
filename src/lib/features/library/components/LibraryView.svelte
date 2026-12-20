<script lang="ts">
  import {
    formatDuration,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
    type GenreView,
    type ImpactPreview,
    type ResolvedTrackView,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import {
    collectSubtreeIds,
    genreDisplayLabel,
    trackDisplayTitle,
  } from '$lib/features/workspace/state/helpers';
  import ConvertFormatModal from './ConvertFormatModal.svelte';
  import FolderManagerModal from './FolderManagerModal.svelte';

  interface Props {
    snapshot: WorkspaceSnapshot;
    selectedRootId: string;
    selectedGenreId: string;
    directOnly: boolean;
    searchQuery: string;
    isBusy: boolean;
    onSelectRoot: (rootId: string) => void;
    onSelectGenre: (genreId: string) => void;
    onToggleDirectOnly: (value: boolean) => void;
    onSearchChange: (value: string) => void;
    onImportDialog: () => void;
    onImportPath: (path: string) => void;
    onRescan: () => void;
    onPreviewRemoveRoot: (rootId: string) => Promise<ImpactPreview | null>;
    onRemoveRoot: (rootId: string) => Promise<void>;
    onRetryTrack: (trackId: string) => void;
    onGoToSwipe: (mode?: 'fresh' | 'later') => void;
    onGoToReview: () => void;
    onPreviewConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
    ) => Promise<ConversionPreview | null>;
    onRunConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
    ) => Promise<ConversionReport | null>;
    onCancelConvert: () => Promise<void>;
  }

  let {
    snapshot,
    selectedRootId,
    selectedGenreId,
    directOnly,
    searchQuery,
    isBusy,
    onSelectRoot,
    onSelectGenre,
    onToggleDirectOnly,
    onSearchChange,
    onImportDialog,
    onImportPath,
    onRescan,
    onPreviewRemoveRoot,
    onRemoveRoot,
    onRetryTrack,
    onGoToSwipe,
    onGoToReview,
    onPreviewConvert,
    onRunConvert,
    onCancelConvert,
  }: Props = $props();

  let manualPath = $state('');
  let showPathInput = $state(false);
  let showFolderManager = $state(false);
  let convertTrackIds = $state<string[] | null>(null);

  const genreById = $derived(new Map<string, GenreView>(snapshot.genres.map((g) => [g.id, g])));

  const allowedGenreIds = $derived.by(() => {
    if (!selectedGenreId) return null;
    if (directOnly) return new Set([selectedGenreId]);
    return collectSubtreeIds(selectedGenreId, snapshot.genres);
  });

  const filteredTracks = $derived.by(() => {
    const query = searchQuery.trim().toLowerCase();
    return snapshot.tracks.filter((track) => {
      if (selectedRootId && track.rootId !== selectedRootId) return false;
      if (allowedGenreIds) {
        const gid =
          track.resolution.kind === 'approved' || track.resolution.kind === 'matched'
            ? track.resolution.genreId
            : null;
        if (!gid || !allowedGenreIds.has(gid)) return false;
      }
      if (!query) return true;
      const haystack = [
        track.title ?? '',
        track.artist ?? '',
        track.filename,
        track.folderPath,
        ...track.originalGenres,
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(query);
    });
  });

  function resolutionLabel(track: ResolvedTrackView): { text: string; tone: string } {
    const res = track.resolution;
    if (res.kind === 'approved') {
      const g = genreById.get(res.genreId);
      return {
        text: g ? `${genreDisplayLabel(g)} (approved)` : 'Approved',
        tone: 'text-emerald-700 dark:text-emerald-300',
      };
    }
    if (res.kind === 'matched') {
      const g = genreById.get(res.genreId);
      const via = res.via === 'exact_tag' ? 'tag' : res.via === 'alias' ? 'alias' : 'broad mapping';
      return {
        text: g ? `${genreDisplayLabel(g)} (${via})` : via,
        tone: 'text-emerald-700/90 dark:text-emerald-300/90',
      };
    }
    if (res.kind === 'missing') {
      return {
        text: track.swipeDeferred ? 'Missing (Later)' : 'Missing (Fresh)',
        tone: 'text-amber-700 dark:text-amber-300',
      };
    }
    if (res.kind === 'conflict') {
      return {
        text: 'Conflict — review',
        tone: 'text-amber-700 dark:text-amber-300',
      };
    }
    if (res.kind === 'locked_format') {
      return {
        text: 'Locked — convert to AIFF',
        tone: 'text-amber-700 dark:text-amber-300',
      };
    }
    return {
      text: 'Unrecognized — review',
      tone: 'text-amber-700 dark:text-amber-300',
    };
  }

  function handleManualImport(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = manualPath.trim();
    if (!trimmed) return;
    onImportPath(trimmed);
    manualPath = '';
    showPathInput = false;
  }
</script>

<div class="flex h-full flex-col gap-4">
  <!-- Actionable counts strip -->
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      onclick={() => onGoToSwipe('fresh')}
      class="inline-flex items-center gap-2 rounded-lg border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-800 hover:border-amber-500/50 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
    >
      <span>Missing genres</span>
      <span
        class="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[11px] font-semibold text-amber-800 tabular-nums dark:text-amber-200"
      >
        {snapshot.counts.missingFresh}
      </span>
      {#if snapshot.counts.missingLater > 0}
        <span class="text-neutral-500 tabular-nums dark:text-neutral-400">
          +{snapshot.counts.missingLater} Later
        </span>
      {/if}
    </button>

    <button
      type="button"
      onclick={onGoToReview}
      class="inline-flex items-center gap-2 rounded-lg border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-800 hover:border-amber-500/50 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
    >
      <span>Unrecognized / conflicts</span>
      <span
        class="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[11px] font-semibold text-amber-800 tabular-nums dark:text-amber-200"
      >
        {snapshot.counts.unrecognized + snapshot.counts.conflict}
      </span>
    </button>

    {#if snapshot.counts.lockedFormat > 0}
      <button
        type="button"
        disabled={isBusy}
        onclick={() => (convertTrackIds = [])}
        class="inline-flex items-center gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-500/20 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:text-amber-200"
      >
        <span>Locked (non-ID3)</span>
        <span
          class="rounded-full bg-amber-500/25 px-1.5 py-0.5 text-[11px] font-semibold tabular-nums"
        >
          {snapshot.counts.lockedFormat}
        </span>
        <span class="underline">Convert to AIFF</span>
      </button>
    {/if}

    {#if snapshot.counts.unavailable > 0}
      <span
        class="inline-flex items-center gap-1.5 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-1.5 text-xs font-medium text-red-700 tabular-nums dark:text-red-300"
      >
        {snapshot.counts.offline} offline · {snapshot.counts.unreadable} unreadable
      </span>
    {/if}

    <div class="ml-auto flex items-center gap-2">
      <button
        type="button"
        disabled={isBusy}
        onclick={() => (showFolderManager = true)}
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Folders ({snapshot.roots.length})
      </button>
      <button
        type="button"
        disabled={isBusy}
        onclick={() => (showPathInput = !showPathInput)}
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Import path
      </button>
      <button
        type="button"
        disabled={isBusy}
        onclick={onImportDialog}
        class="rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-500 focus-visible:ring-2 focus-visible:ring-amber-400 focus-visible:outline-none disabled:opacity-50"
      >
        Import folder
      </button>
      {#if snapshot.roots.length > 0}
        <button
          type="button"
          disabled={isBusy}
          onclick={onRescan}
          class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          Rescan
        </button>
      {/if}
    </div>
  </div>

  {#if showPathInput}
    <form
      onsubmit={handleManualImport}
      class="flex items-center gap-2 rounded-lg border border-neutral-200 bg-white p-2.5 dark:border-neutral-800 dark:bg-neutral-900"
    >
      <label for="manual-import-path" class="sr-only">Folder path</label>
      <input
        id="manual-import-path"
        type="text"
        bind:value={manualPath}
        placeholder="/path/to/music/folder"
        class="min-w-0 flex-1 rounded-md border border-neutral-300 bg-transparent px-2.5 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700"
      />
      <button
        type="submit"
        disabled={isBusy}
        class="rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
      >
        Scan
      </button>
    </form>
  {/if}

  <!-- Filters -->
  <div class="flex flex-wrap items-center gap-2">
    <label for="library-search" class="sr-only">Search tracks</label>
    <input
      id="library-search"
      type="search"
      value={searchQuery}
      oninput={(e) => onSearchChange(e.currentTarget.value)}
      placeholder="Search title, artist, filename, or tag…"
      class="min-w-52 flex-1 rounded-lg border border-neutral-300 bg-white px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700 dark:bg-neutral-900"
    />

    <label for="library-root-filter" class="sr-only">Filter by folder</label>
    <select
      id="library-root-filter"
      value={selectedRootId}
      onchange={(e) => onSelectRoot(e.currentTarget.value)}
      class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
    >
      <option value="">All folders ({snapshot.roots.length})</option>
      {#each snapshot.roots as root (root.id)}
        <option value={root.id}>{root.path.split('/').filter(Boolean).pop() ?? root.path}</option>
      {/each}
    </select>

    <label for="library-genre-filter" class="sr-only">Filter by genre</label>
    <select
      id="library-genre-filter"
      value={selectedGenreId}
      onchange={(e) => onSelectGenre(e.currentTarget.value)}
      class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
    >
      <option value="">All genres</option>
      {#each snapshot.genres as g (g.id)}
        <option value={g.id}>
          {g.fullPath} ({directOnly ? g.directCount : g.inclusiveCount})
        </option>
      {/each}
    </select>

    {#if selectedGenreId}
      <label
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-neutral-200 px-2.5 py-1.5 text-xs text-neutral-700 dark:border-neutral-800 dark:text-neutral-300"
      >
        <input
          type="checkbox"
          checked={directOnly}
          onchange={(e) => onToggleDirectOnly(e.currentTarget.checked)}
          class="accent-amber-600"
        />
        Direct only
      </label>
    {/if}
  </div>

  <!-- Track table -->
  {#if snapshot.tracks.length === 0}
    <div
      class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-10 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
    >
      <h2 class="text-base font-medium text-neutral-900 dark:text-neutral-100">
        No audio imported yet
      </h2>
      <p class="mt-1 max-w-md text-sm text-neutral-500 dark:text-neutral-400">
        Import a folder of MP3, AIFF, M4A, AAC, FLAC, or WAV files. Gordium updates standard
        embedded genre tags in place; non-ID3 formats like WAV stay locked until converted to AIFF.
      </p>
      <button
        type="button"
        disabled={isBusy}
        onclick={onImportDialog}
        class="mt-4 rounded-lg bg-amber-600 px-4 py-2 text-sm font-medium text-white hover:bg-amber-500 focus-visible:ring-2 focus-visible:ring-amber-400 focus-visible:outline-none"
      >
        Import folder
      </button>
    </div>
  {:else}
    <div
      class="min-h-0 flex-1 overflow-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
    >
      <table class="w-full border-collapse text-left text-sm">
        <thead
          class="sticky top-0 border-b border-neutral-200 bg-neutral-50 text-xs font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/90 dark:text-neutral-400"
        >
          <tr>
            <th class="px-3 py-2">Track</th>
            <th class="hidden px-3 py-2 sm:table-cell">Artist</th>
            <th class="px-3 py-2">Format</th>
            <th class="px-3 py-2 text-right">Duration</th>
            <th class="px-3 py-2">Original tag</th>
            <th class="px-3 py-2">Effective genre</th>
            <th class="px-3 py-2">Status</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
          {#each filteredTracks as track (track.id)}
            {@const res = resolutionLabel(track)}
            <tr class="hover:bg-neutral-50 dark:hover:bg-neutral-800/40">
              <td class="max-w-56 px-3 py-2">
                <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                  {trackDisplayTitle(track)}
                </div>
                <div class="truncate text-[11px] text-neutral-500 dark:text-neutral-400">
                  {track.folderPath.split('/').filter(Boolean).pop() ?? ''}/{track.filename}
                </div>
              </td>
              <td
                class="hidden max-w-36 truncate px-3 py-2 text-neutral-600 sm:table-cell dark:text-neutral-400"
              >
                {track.artist ?? '—'}
              </td>
              <td class="px-3 py-2 text-xs text-neutral-500 dark:text-neutral-400">
                {track.format}
              </td>
              <td
                class="px-3 py-2 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
              >
                {formatDuration(track.durationSecs)}
              </td>
              <td class="max-w-44 px-3 py-2 text-xs">
                {#if track.originalGenres.length === 0}
                  <span class="text-neutral-400">Empty</span>
                {:else}
                  <span
                    class={track.resolution.kind === 'unrecognized' ||
                    track.resolution.kind === 'conflict' ||
                    track.resolution.kind === 'locked_format'
                      ? 'rounded bg-amber-500/15 px-1.5 py-0.5 text-amber-800 dark:text-amber-200'
                      : 'text-neutral-700 dark:text-neutral-300'}
                  >
                    {track.originalGenres.join('; ')}
                  </span>
                  {#if track.resolution.kind === 'locked_format'}
                    <span
                      class="ml-1 rounded bg-neutral-500/15 px-1 py-0.5 text-[10px] font-medium text-neutral-600 dark:text-neutral-300"
                      title="Non-standard embedded tag shown read-only until converted to AIFF"
                    >
                      non-standard
                    </span>
                  {/if}
                {/if}
                {#if track.sourceTagsChanged}
                  <span
                    class="ml-1 rounded bg-amber-500/15 px-1 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-300"
                    title="Source tag changed on disk since previous scan"
                  >
                    changed
                  </span>
                {/if}
              </td>
              <td class="px-3 py-2 text-xs font-medium {res.tone}">
                {res.text}
              </td>
              <td class="px-3 py-2 text-xs">
                {#if track.availability.status === 'available'}
                  {#if track.id3Locked}
                    <button
                      type="button"
                      disabled={isBusy}
                      onclick={() => (convertTrackIds = [track.id])}
                      class="rounded border border-amber-500/40 bg-amber-500/10 px-2 py-0.5 text-[11px] font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
                    >
                      Convert
                    </button>
                  {:else}
                    <span class="text-neutral-500 dark:text-neutral-400">Available</span>
                  {/if}
                {:else if track.availability.status === 'offline'}
                  <div class="flex items-center gap-1.5">
                    <span class="text-red-600 dark:text-red-400">Offline</span>
                    <button
                      type="button"
                      onclick={() => onRetryTrack(track.id)}
                      class="underline hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Retry
                    </button>
                  </div>
                {:else}
                  <span class="text-red-600 dark:text-red-400" title={track.availability.reason}>
                    Unreadable
                  </span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if filteredTracks.length === 0}
        <p class="p-6 text-center text-sm text-neutral-500 dark:text-neutral-400">
          No tracks match the current filters.
        </p>
      {/if}
    </div>
  {/if}
</div>

{#if showFolderManager}
  <FolderManagerModal
    {snapshot}
    {isBusy}
    {onImportDialog}
    {onImportPath}
    {onRescan}
    {onPreviewRemoveRoot}
    onRemoveRoot={async (rootId) => {
      await onRemoveRoot(rootId);
      if (selectedRootId === rootId) {
        onSelectRoot('');
      }
    }}
    onClose={() => (showFolderManager = false)}
  />
{/if}

{#if convertTrackIds !== null}
  <ConvertFormatModal
    trackIds={convertTrackIds}
    {isBusy}
    {onPreviewConvert}
    {onRunConvert}
    {onCancelConvert}
    onClose={() => (convertTrackIds = null)}
  />
{/if}
