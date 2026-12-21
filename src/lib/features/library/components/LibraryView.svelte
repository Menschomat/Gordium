<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import CaretDown from 'phosphor-svelte/lib/CaretDown';
  import CaretRight from 'phosphor-svelte/lib/CaretRight';
  import Columns from 'phosphor-svelte/lib/Columns';
  import FolderOpen from 'phosphor-svelte/lib/FolderOpen';
  import FolderSimplePlus from 'phosphor-svelte/lib/FolderSimplePlus';
  import Info from 'phosphor-svelte/lib/Info';
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import SidebarSimple from 'phosphor-svelte/lib/SidebarSimple';
  import Warning from 'phosphor-svelte/lib/Warning';
  import WarningCircle from 'phosphor-svelte/lib/WarningCircle';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import {
    formatBitrate,
    formatBytes,
    formatDuration,
    formatSampleRate,
    type BatchApplyCandidate,
    type BatchLookupReport,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
    type GenreView,
    type ImpactPreview,
    type MusicBrainzCandidate,
    type ParsedMetadataSuggestion,
    type PlaybackReportStatus,
    type PlayerProfile,
    type ResolvedTrackView,
    type SourceLinkKind,
    type TrackCompatibilityReport,
    type TrackMetadataUpdate,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import {
    collectSubtreeIds,
    genreDisplayLabel,
    trackDisplayTitle,
  } from '$lib/features/workspace/state/helpers';
  import BatchMetadataModal from './BatchMetadataModal.svelte';
  import ConvertFormatModal from './ConvertFormatModal.svelte';
  import FolderManagerModal from './FolderManagerModal.svelte';
  import MetadataWorkbenchModal from './MetadataWorkbenchModal.svelte';
  import TrackInspector from './TrackInspector.svelte';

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
    onSuggestMetadata: (trackId: string) => Promise<ParsedMetadataSuggestion | null>;
    onSaveMetadata: (trackId: string, update: TrackMetadataUpdate) => Promise<boolean>;
    onAddSourceLink: (
      trackId: string,
      provider: string,
      url: string,
      kind: SourceLinkKind,
      label: string | null,
    ) => Promise<boolean>;
    onRemoveSourceLink: (trackId: string, linkId: string) => Promise<void>;
    onLookupMusicBrainz: (
      query: string,
      localArtist: string | null,
      localTitle: string | null,
      localMix: string | null,
      localDurationSecs: number | null,
    ) => Promise<MusicBrainzCandidate[] | null>;
    onRunBatchLookup: (trackIds: string[]) => Promise<BatchLookupReport | null>;
    onCancelBatchLookup: () => Promise<void>;
    onApplyBatchMatches: (entries: BatchApplyCandidate[]) => Promise<boolean>;
    activePlayerProfile: PlayerProfile | null;
    compatibilityReports: TrackCompatibilityReport[];
    onRecordPlaybackReport: (
      trackId: string,
      playerId: string,
      status: PlaybackReportStatus,
      firmware: string | null,
      notes: string | null,
    ) => Promise<void>;
  }

  type QuickFilter =
    | 'all'
    | 'missing'
    | 'review'
    | 'locked'
    | 'incompatible'
    | 'reported_fail'
    | 'mismatch'
    | 'offline'
    | 'unreadable';

  type SortKey =
    | 'title'
    | 'artist'
    | 'format'
    | 'codec'
    | 'sampleRate'
    | 'bitrate'
    | 'duration'
    | 'size'
    | 'genre';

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
    onSuggestMetadata,
    onSaveMetadata,
    onAddSourceLink,
    onRemoveSourceLink,
    onLookupMusicBrainz,
    onRunBatchLookup,
    onCancelBatchLookup,
    onApplyBatchMatches,
    activePlayerProfile,
    compatibilityReports,
    onRecordPlaybackReport,
  }: Props = $props();

  let manualPath = $state('');
  let showPathInput = $state(false);
  let showFolderManager = $state(false);
  let convertTrackIds = $state<string[] | null>(null);
  let metadataTrackId = $state<string | null>(null);
  let batchMbTrackIds = $state<string[] | null>(null);

  let selectedFolderPath = $state('');
  let quickFilter = $state<QuickFilter>('all');
  let activeTrackId = $state<string | null>(null);
  let showInspector = $state(true);
  let showSidebar = $state(true);
  let showColumnMenu = $state(false);

  let sortKey = $state<SortKey>('title');
  let sortDir = $state<'asc' | 'desc'>('asc');

  const selectedIds = new SvelteSet<string>();
  const collapsedFolders = new SvelteSet<string>();
  const collapsedGenres = new SvelteSet<string>();
  const autoInspectedIds = new SvelteSet<string>();

  function toggleFolderCollapse(path: string) {
    if (collapsedFolders.has(path)) {
      collapsedFolders.delete(path);
    } else {
      collapsedFolders.add(path);
    }
  }

  function toggleGenreCollapse(id: string) {
    if (collapsedGenres.has(id)) {
      collapsedGenres.delete(id);
    } else {
      collapsedGenres.add(id);
    }
  }

  // Configurable optional columns
  let colArtist = $state(true);
  let colCodec = $state(false);
  let colSampleRate = $state(false);
  let colBitrate = $state(false);
  let colSize = $state(false);

  const genreById = $derived(new Map<string, GenreView>(snapshot.genres.map((g) => [g.id, g])));
  const compatibilityByTrackId = $derived(
    new SvelteMap<string, TrackCompatibilityReport>(
      compatibilityReports.map((r) => [r.trackId, r]),
    ),
  );

  const allowedGenreIds = $derived.by(() => {
    if (!selectedGenreId) return null;
    if (directOnly) return new Set([selectedGenreId]);
    return collectSubtreeIds(selectedGenreId, snapshot.genres);
  });

  const mismatchCount = $derived(snapshot.tracks.filter((t) => t.extensionMismatch).length);
  const incompatibleCount = $derived(
    compatibilityReports.filter((r) => r.verdict === 'incompatible').length,
  );
  const reportedFailCount = $derived(
    snapshot.tracks.filter((t) =>
      t.playbackReports.some(
        (r) =>
          (!activePlayerProfile || r.playerId === activePlayerProfile.id) &&
          (r.status === 'failed_to_load' || r.status === 'playback_issue'),
      ),
    ).length,
  );

  interface FolderTreeRow {
    path: string;
    label: string;
    depth: number;
    rootId: string;
    count: number;
    hasChildren: boolean;
  }

  const folderTreeRows = $derived.by<FolderTreeRow[]>(() => {
    const rows: FolderTreeRow[] = [];
    for (const root of snapshot.roots) {
      const rootTracks = snapshot.tracks.filter((t) => t.rootId === root.id);
      const childrenByParent = new SvelteMap<string, string[]>();
      const allPaths = new SvelteSet<string>([root.path]);

      for (const track of rootTracks) {
        if (!track.folderPath.startsWith(root.path + '/')) continue;
        const rel = track.folderPath.slice(root.path.length + 1);
        const parts = rel.split('/').filter(Boolean);
        let cur = root.path;
        for (const part of parts) {
          const next = `${cur}/${part}`;
          if (!allPaths.has(next)) {
            allPaths.add(next);
            const list = childrenByParent.get(cur) ?? [];
            list.push(next);
            childrenByParent.set(cur, list);
          }
          cur = next;
        }
      }

      const walk = (path: string, depth: number) => {
        const label = path.split('/').filter(Boolean).pop() ?? path;
        const count =
          path === root.path
            ? rootTracks.length
            : rootTracks.filter((t) => t.folderPath === path || t.folderPath.startsWith(path + '/'))
                .length;
        const children = [...(childrenByParent.get(path) ?? [])].sort((a, b) => a.localeCompare(b));
        rows.push({
          path,
          label,
          depth: Math.min(depth, 5),
          rootId: root.id,
          count,
          hasChildren: children.length > 0,
        });
        if (!collapsedFolders.has(path)) {
          for (const child of children) {
            walk(child, depth + 1);
          }
        }
      };

      walk(root.path, 0);
    }
    return rows;
  });

  interface GenreTreeRow {
    genre: GenreView;
    depth: number;
    hasChildren: boolean;
  }

  const genreTreeRows = $derived.by<GenreTreeRow[]>(() => {
    const childrenByParent = new SvelteMap<string | null, GenreView[]>();
    for (const g of snapshot.genres) {
      const key = g.parentId && genreById.has(g.parentId) ? g.parentId : null;
      const list = childrenByParent.get(key) ?? [];
      list.push(g);
      childrenByParent.set(key, list);
    }
    const rows: GenreTreeRow[] = [];
    const visited = new SvelteSet<string>();

    const walk = (parentId: string | null, depth: number) => {
      const children = [...(childrenByParent.get(parentId) ?? [])].sort(
        (a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name),
      );
      for (const g of children) {
        if (visited.has(g.id)) continue;
        visited.add(g.id);
        const subChildren = childrenByParent.get(g.id) ?? [];
        rows.push({
          genre: g,
          depth: Math.min(depth, 5),
          hasChildren: subChildren.length > 0,
        });
        if (subChildren.length > 0 && !collapsedGenres.has(g.id)) {
          walk(g.id, depth + 1);
        }
      }
    };

    walk(null, 0);
    return rows;
  });

  function toggleSort(key: SortKey) {
    if (sortKey === key) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortKey = key;
      sortDir = 'asc';
    }
  }

  function ariaSort(key: SortKey): 'ascending' | 'descending' | 'none' {
    if (sortKey !== key) return 'none';
    return sortDir === 'asc' ? 'ascending' : 'descending';
  }

  function resolutionLabel(track: ResolvedTrackView): { text: string; tone: string } {
    const res = track.resolution;
    if (res.kind === 'approved') {
      const g = genreById.get(res.genreId);
      return {
        text: g ? genreDisplayLabel(g) : 'Approved',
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

  const filteredTracks = $derived.by(() => {
    const query = searchQuery.trim().toLowerCase();
    const list = snapshot.tracks.filter((track) => {
      if (selectedRootId && track.rootId !== selectedRootId) return false;
      if (
        selectedFolderPath &&
        track.folderPath !== selectedFolderPath &&
        !track.folderPath.startsWith(selectedFolderPath + '/')
      ) {
        return false;
      }
      if (allowedGenreIds) {
        const gid =
          track.resolution.kind === 'approved' || track.resolution.kind === 'matched'
            ? track.resolution.genreId
            : null;
        if (!gid || !allowedGenreIds.has(gid)) return false;
      }
      if (quickFilter === 'missing' && track.resolution.kind !== 'missing') return false;
      if (
        quickFilter === 'review' &&
        track.resolution.kind !== 'unrecognized' &&
        track.resolution.kind !== 'conflict'
      ) {
        return false;
      }
      if (quickFilter === 'locked' && !track.id3Locked) return false;
      if (
        quickFilter === 'incompatible' &&
        compatibilityByTrackId.get(track.id)?.verdict !== 'incompatible'
      ) {
        return false;
      }
      if (
        quickFilter === 'reported_fail' &&
        !track.playbackReports.some(
          (r) =>
            (!activePlayerProfile || r.playerId === activePlayerProfile.id) &&
            (r.status === 'failed_to_load' || r.status === 'playback_issue'),
        )
      ) {
        return false;
      }
      if (quickFilter === 'mismatch' && !track.extensionMismatch) return false;
      if (quickFilter === 'offline' && track.availability.status !== 'offline') return false;
      if (quickFilter === 'unreadable' && track.availability.status !== 'unreadable') return false;

      if (!query) return true;
      const haystack = [
        track.title ?? '',
        track.artist ?? '',
        track.filename,
        track.folderPath,
        track.format,
        track.codec ?? '',
        ...track.originalGenres,
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(query);
    });

    const dir = sortDir === 'asc' ? 1 : -1;
    return [...list].sort((a, b) => {
      switch (sortKey) {
        case 'artist':
          return (a.artist ?? '').localeCompare(b.artist ?? '') * dir;
        case 'format':
          return a.format.localeCompare(b.format) * dir;
        case 'codec':
          return (a.codec ?? '').localeCompare(b.codec ?? '') * dir;
        case 'sampleRate':
          return ((a.sampleRateHz ?? -1) - (b.sampleRateHz ?? -1)) * dir;
        case 'bitrate':
          return ((a.bitrateKbps ?? -1) - (b.bitrateKbps ?? -1)) * dir;
        case 'duration':
          return ((a.durationSecs ?? -1) - (b.durationSecs ?? -1)) * dir;
        case 'size':
          return (a.fileSize - b.fileSize) * dir;
        case 'genre':
          return resolutionLabel(a).text.localeCompare(resolutionLabel(b).text) * dir;
        case 'title':
        default:
          return trackDisplayTitle(a).localeCompare(trackDisplayTitle(b)) * dir;
      }
    });
  });

  const activeTrack = $derived(
    activeTrackId ? (snapshot.tracks.find((t) => t.id === activeTrackId) ?? null) : null,
  );
  const metaTrack = $derived(
    metadataTrackId ? (snapshot.tracks.find((t) => t.id === metadataTrackId) ?? null) : null,
  );

  $effect(() => {
    const t = activeTrack;
    if (
      t &&
      t.codec === null &&
      t.availability.status === 'available' &&
      !autoInspectedIds.has(t.id)
    ) {
      autoInspectedIds.add(t.id);
      onRetryTrack(t.id);
    }
  });

  const selectedLockedIds = $derived(
    snapshot.tracks
      .filter((t) => selectedIds.has(t.id) && t.id3Locked && t.availability.status === 'available')
      .map((t) => t.id),
  );

  const allVisibleSelected = $derived(
    filteredTracks.length > 0 && filteredTracks.every((t) => selectedIds.has(t.id)),
  );

  function toggleSelectAll() {
    if (allVisibleSelected) {
      for (const t of filteredTracks) {
        selectedIds.delete(t.id);
      }
    } else {
      for (const t of filteredTracks) {
        selectedIds.add(t.id);
      }
    }
  }

  function toggleSelectOne(id: string) {
    if (selectedIds.has(id)) {
      selectedIds.delete(id);
    } else {
      selectedIds.add(id);
    }
  }

  function handleTableKeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    if (filteredTracks.length === 0) return;
    const target = event.target;
    if (target instanceof HTMLInputElement || target instanceof HTMLSelectElement) return;
    event.preventDefault();
    const currentIdx = activeTrackId ? filteredTracks.findIndex((t) => t.id === activeTrackId) : -1;
    const nextIdx =
      event.key === 'ArrowDown'
        ? Math.min(filteredTracks.length - 1, currentIdx + 1)
        : Math.max(0, currentIdx <= 0 ? 0 : currentIdx - 1);
    const next = filteredTracks[nextIdx];
    if (next) {
      activeTrackId = next.id;
    }
  }

  function handleManualImport(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = manualPath.trim();
    if (!trimmed) return;
    onImportPath(trimmed);
    manualPath = '';
    showPathInput = false;
  }

  const scopeBreadcrumb = $derived.by(() => {
    if (selectedFolderPath) {
      return selectedFolderPath.split('/').filter(Boolean).slice(-2).join(' / ');
    }
    if (selectedRootId) {
      const r = snapshot.roots.find((root) => root.id === selectedRootId);
      return r ? (r.path.split('/').filter(Boolean).pop() ?? r.path) : 'Folder';
    }
    return 'All folders';
  });
</script>

<div class="flex h-full flex-col gap-3">
  <!-- Top bar: actionable counts + folder/import commands -->
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      onclick={() => (showSidebar = !showSidebar)}
      aria-label="Toggle library sidebar"
      title={showSidebar ? 'Hide folder tree' : 'Show folder tree'}
      class="hidden h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 lg:inline-flex dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
    >
      <SidebarSimple size={16} weight={showSidebar ? 'fill' : 'regular'} aria-hidden="true" />
    </button>

    <button
      type="button"
      onclick={() => onGoToSwipe('fresh')}
      class="inline-flex items-center gap-2 rounded-lg border border-neutral-200 bg-white px-3 py-1.5 text-xs font-medium text-neutral-800 hover:border-amber-500/50 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200"
    >
      <span>Missing genres</span>
      <span
        class="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-2xs font-semibold text-amber-800 tabular-nums dark:text-amber-200"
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
        class="rounded-full bg-amber-500/15 px-1.5 py-0.5 text-2xs font-semibold text-amber-800 tabular-nums dark:text-amber-200"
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
          class="rounded-full bg-amber-500/25 px-1.5 py-0.5 text-2xs font-semibold tabular-nums"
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
      {#if selectedIds.size > 0}
        <button
          type="button"
          disabled={isBusy}
          onclick={() => (batchMbTrackIds = [...selectedIds])}
          class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
          title="Look up selected tracks on MusicBrainz"
        >
          Match {selectedIds.size} on MusicBrainz
        </button>
      {/if}
      {#if selectedLockedIds.length > 0}
        <button
          type="button"
          disabled={isBusy}
          onclick={() => (convertTrackIds = [...selectedLockedIds])}
          class="rounded-lg bg-amber-600/15 px-2.5 py-1.5 text-xs font-medium text-amber-800 ring-1 ring-amber-500/40 hover:bg-amber-600/25 dark:text-amber-200"
        >
          Convert {selectedLockedIds.length} selected
        </button>
      {/if}
      <button
        type="button"
        disabled={isBusy}
        aria-label={`Folders (${snapshot.roots.length})`}
        title="Manage imported folders"
        onclick={() => (showFolderManager = true)}
        class="inline-flex items-center gap-1.5 rounded-lg border border-neutral-300 px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        <FolderOpen size={15} aria-hidden="true" />
        <span class="tabular-nums">{snapshot.roots.length}</span>
      </button>
      <button
        type="button"
        disabled={isBusy}
        aria-label="Import path"
        title="Import folder by path"
        onclick={() => (showPathInput = !showPathInput)}
        class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        <FolderSimplePlus size={16} aria-hidden="true" />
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
          aria-label="Rescan"
          title="Rescan all imported folders"
          onclick={onRescan}
          class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          <ArrowsClockwise size={16} aria-hidden="true" />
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

  <!-- Main 3-pane explorer -->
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
    <div class="flex min-h-0 flex-1 gap-3">
      <!-- Left sidebar: shortcuts, nested folders, genres -->
      {#if showSidebar}
        <aside
          aria-label="Library navigation"
          class="hidden w-52 shrink-0 flex-col gap-4 overflow-y-auto rounded-xl border border-neutral-200 bg-white p-3 text-xs lg:flex dark:border-neutral-800 dark:bg-neutral-900"
        >
          <div>
            <h3
              class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
            >
              Views
            </h3>
            <ul class="space-y-0.5">
              <li>
                <button
                  type="button"
                  onclick={() => {
                    quickFilter = 'all';
                    selectedFolderPath = '';
                  }}
                  class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                    quickFilter === 'all' && !selectedFolderPath
                      ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
                      : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                  }`}
                >
                  <span>All tracks</span>
                  <span class="tabular-nums opacity-70">{snapshot.counts.total}</span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  onclick={() => (quickFilter = 'missing')}
                  class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                    quickFilter === 'missing'
                      ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                      : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                  }`}
                >
                  <span>Missing genre</span>
                  <span class="tabular-nums opacity-70">
                    {snapshot.counts.missingFresh + snapshot.counts.missingLater}
                  </span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  onclick={() => (quickFilter = 'review')}
                  class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                    quickFilter === 'review'
                      ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                      : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                  }`}
                >
                  <span>Review / conflict</span>
                  <span class="tabular-nums opacity-70">
                    {snapshot.counts.unrecognized + snapshot.counts.conflict}
                  </span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  onclick={() => (quickFilter = 'locked')}
                  class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                    quickFilter === 'locked'
                      ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                      : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                  }`}
                >
                  <span>Locked (non-ID3)</span>
                  <span class="tabular-nums opacity-70">{snapshot.counts.lockedFormat}</span>
                </button>
              </li>
              {#if incompatibleCount > 0}
                <li>
                  <button
                    type="button"
                    onclick={() => (quickFilter = 'incompatible')}
                    class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                      quickFilter === 'incompatible'
                        ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                        : 'text-red-700 hover:bg-red-500/10 dark:text-red-300 dark:hover:bg-red-500/15'
                    }`}
                  >
                    <span>Incompatible</span>
                    <span class="tabular-nums opacity-80">{incompatibleCount}</span>
                  </button>
                </li>
              {/if}
              {#if reportedFailCount > 0}
                <li>
                  <button
                    type="button"
                    onclick={() => (quickFilter = 'reported_fail')}
                    class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                      quickFilter === 'reported_fail'
                        ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                        : 'text-red-700 hover:bg-red-500/10 dark:text-red-300 dark:hover:bg-red-500/15'
                    }`}
                  >
                    <span>Reported fail</span>
                    <span class="tabular-nums opacity-80">{reportedFailCount}</span>
                  </button>
                </li>
              {/if}
              {#if mismatchCount > 0}
                <li>
                  <button
                    type="button"
                    onclick={() => (quickFilter = 'mismatch')}
                    class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                      quickFilter === 'mismatch'
                        ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                        : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                    }`}
                  >
                    <span>Ext. mismatch</span>
                    <span class="tabular-nums opacity-70">{mismatchCount}</span>
                  </button>
                </li>
              {/if}
              {#if snapshot.counts.offline > 0}
                <li>
                  <button
                    type="button"
                    onclick={() => (quickFilter = 'offline')}
                    class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                      quickFilter === 'offline'
                        ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                        : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                    }`}
                  >
                    <span>Offline</span>
                    <span class="tabular-nums opacity-70">{snapshot.counts.offline}</span>
                  </button>
                </li>
              {/if}
              {#if snapshot.counts.unreadable > 0}
                <li>
                  <button
                    type="button"
                    onclick={() => (quickFilter = 'unreadable')}
                    class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
                      quickFilter === 'unreadable'
                        ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                        : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                    }`}
                  >
                    <span>Unreadable</span>
                    <span class="tabular-nums opacity-70">{snapshot.counts.unreadable}</span>
                  </button>
                </li>
              {/if}
            </ul>
          </div>

          {#if genreTreeRows.length > 0}
            <div>
              <h3
                class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
              >
                Genres
              </h3>
              <ul class="space-y-0.5">
                {#each genreTreeRows as row (row.genre.id)}
                  <li class="flex items-center gap-0.5" style={`padding-left: ${row.depth * 12}px`}>
                    {#if row.hasChildren}
                      <button
                        type="button"
                        aria-label={collapsedGenres.has(row.genre.id)
                          ? `Expand ${row.genre.name}`
                          : `Collapse ${row.genre.name}`}
                        title={collapsedGenres.has(row.genre.id)
                          ? 'Expand subgenres'
                          : 'Collapse subgenres'}
                        onclick={() => toggleGenreCollapse(row.genre.id)}
                        class="inline-flex h-5 w-4 shrink-0 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                      >
                        {#if collapsedGenres.has(row.genre.id)}
                          <CaretRight size={11} aria-hidden="true" />
                        {:else}
                          <CaretDown size={11} aria-hidden="true" />
                        {/if}
                      </button>
                    {:else}
                      <span class="inline-block w-4 shrink-0" aria-hidden="true"></span>
                    {/if}
                    <button
                      type="button"
                      onclick={() =>
                        onSelectGenre(selectedGenreId === row.genre.id ? '' : row.genre.id)}
                      class={`flex min-w-0 flex-1 items-center justify-between gap-1 rounded-md px-1.5 py-1 text-left ${
                        selectedGenreId === row.genre.id
                          ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                          : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                      }`}
                    >
                      <span class="truncate" title={row.genre.fullPath}>{row.genre.name}</span>
                      <span class="shrink-0 tabular-nums opacity-65">
                        {row.genre.inclusiveCount}
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}

          {#if folderTreeRows.length > 0}
            <div>
              <h3
                class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
              >
                Folders
              </h3>
              <ul class="space-y-0.5">
                {#each folderTreeRows as row (row.path)}
                  <li class="flex items-center gap-0.5" style={`padding-left: ${row.depth * 12}px`}>
                    {#if row.hasChildren}
                      <button
                        type="button"
                        aria-label={collapsedFolders.has(row.path)
                          ? `Expand ${row.label}`
                          : `Collapse ${row.label}`}
                        title={collapsedFolders.has(row.path) ? 'Expand folder' : 'Collapse folder'}
                        onclick={() => toggleFolderCollapse(row.path)}
                        class="inline-flex h-5 w-4 shrink-0 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                      >
                        {#if collapsedFolders.has(row.path)}
                          <CaretRight size={11} aria-hidden="true" />
                        {:else}
                          <CaretDown size={11} aria-hidden="true" />
                        {/if}
                      </button>
                    {:else}
                      <span class="inline-block w-4 shrink-0" aria-hidden="true"></span>
                    {/if}
                    <button
                      type="button"
                      onclick={() => {
                        selectedFolderPath = selectedFolderPath === row.path ? '' : row.path;
                        onSelectRoot('');
                      }}
                      class={`flex min-w-0 flex-1 items-center justify-between gap-1 rounded-md px-1.5 py-1 text-left ${
                        selectedFolderPath === row.path
                          ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
                          : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
                      }`}
                    >
                      <span class="truncate" title={row.path}>{row.label}</span>
                      <span class="shrink-0 tabular-nums opacity-65">{row.count}</span>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        </aside>
      {/if}

      <!-- Center pane: filters + breadcrumb + sortable multi-select table -->
      <div class="flex min-w-0 flex-1 flex-col gap-2">
        <div class="flex flex-wrap items-center gap-2">
          <label for="library-search" class="sr-only">Search tracks</label>
          <input
            id="library-search"
            type="search"
            value={searchQuery}
            oninput={(e) => onSearchChange(e.currentTarget.value)}
            placeholder="Search title, artist, filename, codec, or tag…"
            class="min-w-48 flex-1 rounded-lg border border-neutral-300 bg-white px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700 dark:bg-neutral-900"
          />

          <label for="library-root-filter" class="sr-only">Filter by folder</label>
          <select
            id="library-root-filter"
            value={selectedRootId}
            onchange={(e) => {
              onSelectRoot(e.currentTarget.value);
              selectedFolderPath = '';
            }}
            class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs dark:border-neutral-700 dark:bg-neutral-900"
          >
            <option value="">All folders ({snapshot.roots.length})</option>
            {#each snapshot.roots as root (root.id)}
              <option value={root.id}>
                {root.path.split('/').filter(Boolean).pop() ?? root.path}
              </option>
            {/each}
          </select>

          <label for="library-genre-filter" class="sr-only">Filter by genre</label>
          <select
            id="library-genre-filter"
            value={selectedGenreId}
            onchange={(e) => onSelectGenre(e.currentTarget.value)}
            class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs dark:border-neutral-700 dark:bg-neutral-900"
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

          <div class="relative">
            <button
              type="button"
              aria-label="Columns"
              title="Configure visible columns"
              aria-expanded={showColumnMenu}
              aria-haspopup="menu"
              onclick={() => (showColumnMenu = !showColumnMenu)}
              class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 bg-white text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-300 dark:hover:bg-neutral-800"
            >
              <Columns size={16} aria-hidden="true" />
            </button>
            {#if showColumnMenu}
              <div
                role="menu"
                tabindex="-1"
                onkeydown={(e) => {
                  if (e.key === 'Escape') showColumnMenu = false;
                }}
                class="absolute right-0 z-20 mt-1 flex w-40 flex-col gap-1 rounded-lg border border-neutral-200 bg-white p-2 text-xs shadow-lg dark:border-neutral-700 dark:bg-neutral-900"
              >
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colArtist} class="accent-amber-600" />
                  Artist
                </label>
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colCodec} class="accent-amber-600" />
                  Codec
                </label>
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colSampleRate} class="accent-amber-600" />
                  Sample rate
                </label>
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colBitrate} class="accent-amber-600" />
                  Bitrate
                </label>
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colSize} class="accent-amber-600" />
                  Size
                </label>
              </div>
            {/if}
          </div>

          <button
            type="button"
            aria-label={showInspector ? 'Hide inspector' : 'Inspector'}
            title={showInspector ? 'Hide track inspector' : 'Show track inspector'}
            onclick={() => (showInspector = !showInspector)}
            class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 bg-white text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            <Info size={16} weight={showInspector ? 'fill' : 'regular'} aria-hidden="true" />
          </button>
        </div>

        <div
          class="flex items-center justify-between text-2xs text-neutral-500 dark:text-neutral-400"
        >
          <span class="truncate">
            {scopeBreadcrumb}
            {#if quickFilter !== 'all'}
              · {quickFilter}
            {/if}
            · <span class="tabular-nums">{filteredTracks.length}</span> shown
          </span>
          {#if selectedIds.size > 0}
            <button type="button" onclick={() => selectedIds.clear()} class="underline">
              Clear {selectedIds.size} selected
            </button>
          {/if}
        </div>

        <!-- Track table -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
        <div
          class="min-h-0 flex-1 overflow-auto rounded-xl border border-neutral-200 bg-white focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-900"
          role="region"
          aria-label="Tracks table"
          tabindex="0"
          onkeydown={handleTableKeydown}
        >
          <table class="w-full border-collapse text-left text-sm whitespace-nowrap">
            <thead
              class="sticky top-0 z-10 border-b border-neutral-200 bg-neutral-50 text-xs font-medium whitespace-nowrap text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/95 dark:text-neutral-400"
            >
              <tr>
                <th class="w-8 px-2 py-1.5">
                  <input
                    type="checkbox"
                    aria-label="Select all visible tracks"
                    checked={allVisibleSelected}
                    onchange={toggleSelectAll}
                    class="accent-amber-600"
                  />
                </th>
                <th class="w-9 p-0" aria-label="Cover"></th>
                <th class="px-2.5 py-1.5" aria-sort={ariaSort('title')}>
                  <button
                    type="button"
                    onclick={() => toggleSort('title')}
                    class="hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Track {sortKey === 'title' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                  </button>
                </th>
                {#if colArtist}
                  <th class="hidden px-2.5 py-1.5 sm:table-cell" aria-sort={ariaSort('artist')}>
                    <button
                      type="button"
                      onclick={() => toggleSort('artist')}
                      class="hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Artist {sortKey === 'artist' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                    </button>
                  </th>
                {/if}
                <th class="px-2.5 py-1.5" aria-sort={ariaSort('format')}>
                  <button
                    type="button"
                    onclick={() => toggleSort('format')}
                    class="hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Format {sortKey === 'format' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                  </button>
                </th>
                {#if colCodec}
                  <th class="px-2.5 py-1.5" aria-sort={ariaSort('codec')}>
                    <button
                      type="button"
                      onclick={() => toggleSort('codec')}
                      class="hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Codec {sortKey === 'codec' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                    </button>
                  </th>
                {/if}
                {#if colSampleRate}
                  <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('sampleRate')}>
                    <button
                      type="button"
                      onclick={() => toggleSort('sampleRate')}
                      class="hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Rate {sortKey === 'sampleRate' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                    </button>
                  </th>
                {/if}
                {#if colBitrate}
                  <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('bitrate')}>
                    <button
                      type="button"
                      onclick={() => toggleSort('bitrate')}
                      class="hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Bitrate {sortKey === 'bitrate' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                    </button>
                  </th>
                {/if}
                <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('duration')}>
                  <button
                    type="button"
                    onclick={() => toggleSort('duration')}
                    class="hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Duration {sortKey === 'duration' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                  </button>
                </th>
                {#if colSize}
                  <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('size')}>
                    <button
                      type="button"
                      onclick={() => toggleSort('size')}
                      class="hover:text-neutral-900 dark:hover:text-neutral-100"
                    >
                      Size {sortKey === 'size' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                    </button>
                  </th>
                {/if}
                <th class="px-2.5 py-1.5">Original tag</th>
                <th class="px-2.5 py-1.5" aria-sort={ariaSort('genre')}>
                  <button
                    type="button"
                    onclick={() => toggleSort('genre')}
                    class="hover:text-neutral-900 dark:hover:text-neutral-100"
                  >
                    Effective genre {sortKey === 'genre' ? (sortDir === 'asc' ? '↑' : '↓') : ''}
                  </button>
                </th>
                <th class="px-2.5 py-1.5">Status</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
              {#each filteredTracks as track (track.id)}
                <tr
                  onclick={() => (activeTrackId = track.id)}
                  class={`h-9 cursor-pointer ${
                    activeTrackId === track.id
                      ? 'bg-amber-500/10 dark:bg-amber-500/15'
                      : compatibilityByTrackId.get(track.id)?.verdict === 'incompatible'
                        ? 'bg-red-500/5 hover:bg-red-500/10 dark:bg-red-500/10 dark:hover:bg-red-500/15'
                        : 'hover:bg-neutral-50 dark:hover:bg-neutral-800/40'
                  }`}
                >
                  <td class="px-2 py-0" onclick={(e) => e.stopPropagation()}>
                    <input
                      type="checkbox"
                      aria-label={`Select ${trackDisplayTitle(track)}`}
                      checked={selectedIds.has(track.id)}
                      onchange={() => toggleSelectOne(track.id)}
                      class="accent-amber-600"
                    />
                  </td>
                  <td class="w-9 p-0">
                    {#if track.artworkDataUrl}
                      <img src={track.artworkDataUrl} alt="" class="block h-9 w-9 object-cover" />
                    {:else}
                      <div
                        aria-hidden="true"
                        class="flex h-9 w-9 items-center justify-center bg-neutral-100 text-neutral-400 dark:bg-neutral-800 dark:text-neutral-500"
                      >
                        <MusicNote size={14} aria-hidden="true" />
                      </div>
                    {/if}
                  </td>
                  <td class="max-w-56 px-2.5 py-0.5 leading-tight">
                    <div
                      class="truncate text-xs font-medium text-neutral-900 dark:text-neutral-100"
                    >
                      {trackDisplayTitle(track)}
                    </div>
                    <div class="truncate text-2xs text-neutral-500 dark:text-neutral-400">
                      {track.folderPath.split('/').filter(Boolean).pop() ?? ''}/{track.filename}
                    </div>
                  </td>
                  {#if colArtist}
                    <td
                      class="hidden max-w-36 truncate px-2.5 py-0.5 text-xs text-neutral-600 sm:table-cell dark:text-neutral-400"
                    >
                      {track.artist ?? '—'}
                    </td>
                  {/if}
                  <td class="px-2.5 py-0.5 text-xs text-neutral-500 dark:text-neutral-400">
                    <span class="inline-flex items-center gap-1">
                      {track.format}
                      {#if compatibilityByTrackId.get(track.id)?.verdict === 'incompatible'}
                        <span
                          class="inline-flex text-red-600 dark:text-red-400"
                          title={`Incompatible with ${activePlayerProfile?.name ?? 'player'}: ${compatibilityByTrackId.get(track.id)?.summary ?? ''}`}
                        >
                          <WarningCircle
                            size={14}
                            weight="fill"
                            aria-label={`Incompatible with ${activePlayerProfile?.name ?? 'player'}`}
                          />
                        </span>
                      {:else if compatibilityByTrackId.get(track.id)?.verdict === 'needs_review'}
                        <span
                          class="inline-flex text-amber-600 dark:text-amber-400"
                          title={`Needs review on ${activePlayerProfile?.name ?? 'player'}: ${compatibilityByTrackId.get(track.id)?.summary ?? ''}`}
                        >
                          <Warning
                            size={13}
                            weight="fill"
                            aria-label={`Needs review on ${activePlayerProfile?.name ?? 'player'}`}
                          />
                        </span>
                      {/if}
                      {#if track.extensionMismatch}
                        <span
                          class="rounded bg-amber-500/20 px-1 py-0.5 text-2xs font-medium text-amber-800 dark:text-amber-200"
                          title={`Detected container: ${track.detectedContainer ?? 'unknown'}`}
                        >
                          !
                        </span>
                      {/if}
                    </span>
                  </td>
                  {#if colCodec}
                    <td class="px-2.5 py-0.5 text-xs text-neutral-500 dark:text-neutral-400">
                      {track.codec ?? 'Unknown'}
                    </td>
                  {/if}
                  {#if colSampleRate}
                    <td
                      class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
                    >
                      {formatSampleRate(track.sampleRateHz)}
                    </td>
                  {/if}
                  {#if colBitrate}
                    <td
                      class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
                    >
                      {formatBitrate(track.bitrateKbps, track.bitrateKind)}
                    </td>
                  {/if}
                  <td
                    class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
                  >
                    {formatDuration(track.durationSecs)}
                  </td>
                  {#if colSize}
                    <td
                      class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
                    >
                      {formatBytes(track.fileSize)}
                    </td>
                  {/if}
                  <td class="px-2.5 py-0.5 text-xs">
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
                          class="ml-1 rounded bg-neutral-500/15 px-1 py-0.5 text-2xs font-medium text-neutral-600 dark:text-neutral-300"
                          title="Non-standard embedded tag shown read-only until converted to AIFF"
                        >
                          non-standard
                        </span>
                      {/if}
                    {/if}
                    {#if track.sourceTagsChanged}
                      <span
                        class="ml-1 rounded bg-amber-500/15 px-1 py-0.5 text-2xs font-medium text-amber-700 dark:text-amber-300"
                        title="Source tag changed on disk since previous scan"
                      >
                        changed
                      </span>
                    {/if}
                  </td>
                  <td class="px-2.5 py-0.5 text-xs font-medium {resolutionLabel(track).tone}">
                    {resolutionLabel(track).text}
                  </td>
                  <td class="px-2.5 py-0.5 text-xs" onclick={(e) => e.stopPropagation()}>
                    {#if track.availability.status === 'available'}
                      {#if track.id3Locked}
                        <button
                          type="button"
                          disabled={isBusy}
                          onclick={() => (convertTrackIds = [track.id])}
                          class="rounded border border-amber-500/40 bg-amber-500/10 px-2 py-0.5 text-2xs font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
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
                      <span
                        class="text-red-600 dark:text-red-400"
                        title={track.availability.reason}
                      >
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
      </div>

      <!-- Right Inspector (collapses below md) -->
      {#if showInspector}
        <div class="hidden h-full md:flex">
          <TrackInspector
            track={activeTrack}
            {genreById}
            {isBusy}
            playerProfile={activePlayerProfile}
            compatibility={activeTrack
              ? (compatibilityByTrackId.get(activeTrack.id) ?? null)
              : null}
            onEditMetadata={(id) => (metadataTrackId = id)}
            onConvertTrack={(id) => (convertTrackIds = [id])}
            {onRetryTrack}
            {onRecordPlaybackReport}
            onClose={() => (showInspector = false)}
          />
        </div>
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

{#if metaTrack}
  <MetadataWorkbenchModal
    track={metaTrack}
    {isBusy}
    {onSuggestMetadata}
    {onSaveMetadata}
    {onAddSourceLink}
    {onRemoveSourceLink}
    {onLookupMusicBrainz}
    onClose={() => (metadataTrackId = null)}
  />
{/if}

{#if batchMbTrackIds !== null}
  <BatchMetadataModal
    trackIds={batchMbTrackIds}
    {isBusy}
    {onRunBatchLookup}
    {onCancelBatchLookup}
    {onApplyBatchMatches}
    onClose={() => (batchMbTrackIds = null)}
  />
{/if}
