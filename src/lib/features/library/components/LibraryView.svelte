<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import Columns from 'phosphor-svelte/lib/Columns';
  import FolderOpen from 'phosphor-svelte/lib/FolderOpen';
  import FolderSimplePlus from 'phosphor-svelte/lib/FolderSimplePlus';
  import Info from 'phosphor-svelte/lib/Info';
  import SidebarSimple from 'phosphor-svelte/lib/SidebarSimple';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import {
    type BatchApplyCandidate,
    type BatchLookupReport,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
    type DuplicateGroupView,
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
  import BulkActionBar, { type BulkActionItem } from '$lib/ui/BulkActionBar.svelte';
  import Modal from '$lib/ui/Modal.svelte';
  import AutoGainModal from './AutoGainModal.svelte';
  import BatchMetadataModal from './BatchMetadataModal.svelte';
  import ConvertFormatModal from './ConvertFormatModal.svelte';
  import FolderManagerModal from './FolderManagerModal.svelte';
  import LibrarySidebar from './LibrarySidebar.svelte';
  import TrackTable from './TrackTable.svelte';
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
    onTrashTrack?: (trackId: string) => Promise<boolean>;
    onGoToSwipe: (mode?: 'fresh' | 'later') => void;
    onGoToReview: () => void;
    onPreviewConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
      forPlayerId?: string | null,
    ) => Promise<ConversionPreview | null>;
    onRunConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
      forPlayerId?: string | null,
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
    onAnalyzeLoudness?: ((trackIds: string[]) => Promise<void>) | undefined;
    onApplyReplayGain?: (
      trackIds: string[],
      targetLufs: number,
      preventClipping: boolean,
    ) => Promise<boolean>;
    activePlayerProfile: PlayerProfile | null;
    artworkBaseUrl?: string;
    compatibilityReports: TrackCompatibilityReport[];
    onRecordPlaybackReport: (
      trackId: string,
      playerId: string,
      status: PlaybackReportStatus,
      firmware: string | null,
      notes: string | null,
    ) => Promise<void>;
    playingTrackId?: string | null | undefined;
    isPlayerPlaying?: boolean | undefined;
    revealTrackRequest?: { trackId: string; seq: number } | null | undefined;
    onPlayTrack?:
      ((trackId: string, queueIds: string[], durationHint: number | null) => void) | undefined;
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
    | 'unreadable'
    | 'duplicates';

  type SortKey =
    | 'title'
    | 'artist'
    | 'format'
    | 'codec'
    | 'sampleRate'
    | 'bitrate'
    | 'duration'
    | 'size'
    | 'loudness'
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
    onTrashTrack,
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
    onAnalyzeLoudness,
    onApplyReplayGain,
    activePlayerProfile,
    artworkBaseUrl = '',
    compatibilityReports,
    onRecordPlaybackReport,
    playingTrackId = null,
    isPlayerPlaying = false,
    revealTrackRequest = null,
    onPlayTrack,
  }: Props = $props();

  let manualPath = $state('');
  let showPathInput = $state(false);
  let showFolderManager = $state(false);
  let convertTrackIds = $state<string[] | null>(null);
  let convertForPlayer = $state(false);
  let metadataTrackId = $state<string | null>(null);
  let batchMbTrackIds = $state<string[] | null>(null);
  let autoGainTrackIds = $state<string[] | null>(null);
  let pendingTrashTrack = $state<ResolvedTrackView | null>(null);
  let pendingResolve = $state<{
    title: string;
    keep?: ResolvedTrackView;
    keepSummary?: string;
    trash: ResolvedTrackView[];
  } | null>(null);
  let isResolving = $state(false);

  function requestResolveDuplicates(keepId: string, trashIds: string[]) {
    const keep = snapshot.tracks.find((t) => t.id === keepId);
    const trash = trashIds
      .map((id) => snapshot.tracks.find((t) => t.id === id))
      .filter((t): t is ResolvedTrackView => Boolean(t));
    if (keep && trash.length > 0) {
      pendingResolve = { title: 'Resolve duplicates?', keep, trash };
    }
  }

  function requestBulkResolveDuplicates(groups: DuplicateGroupView[]) {
    const trashSet = new SvelteSet<string>();
    for (const g of groups) {
      for (const id of g.trackIds) {
        if (id !== g.recommendedKeepId) {
          trashSet.add(id);
        }
      }
    }
    const trash = [...trashSet]
      .map((id) => snapshot.tracks.find((t) => t.id === id))
      .filter((t): t is ResolvedTrackView => Boolean(t));
    if (trash.length > 0) {
      pendingResolve = {
        title: `Resolve ${groups.length} duplicate group${groups.length === 1 ? '' : 's'}?`,
        keepSummary: `Keeping the recommended best copy in each of the ${groups.length} group(s)`,
        trash,
      };
    }
  }

  function requestBulkTrash(title: string, tracks: ResolvedTrackView[]) {
    if (tracks.length === 0) return;
    pendingResolve = { title, trash: tracks };
  }

  async function confirmResolveDuplicates() {
    const target = pendingResolve;
    if (!target || !onTrashTrack || isResolving) return;
    isResolving = true;
    try {
      for (const t of target.trash) {
        const ok = await onTrashTrack(t.id);
        if (!ok) break;
      }
      if (target.keep) {
        activeTrackId = target.keep.id;
      }
      selectedIds.clear();
    } finally {
      isResolving = false;
      pendingResolve = null;
    }
  }

  let selectedFolderPath = $state('');
  let quickFilter = $state<QuickFilter>('all');
  let activeTrackId = $state<string | null>(null);
  let showInspector = $state(true);
  let showSidebar = $state(true);
  let showColumnMenu = $state(false);

  let sortKey = $state<SortKey>('title');
  let sortDir = $state<'asc' | 'desc'>('asc');

  $effect(() => {
    if (revealTrackRequest) {
      activeTrackId = revealTrackRequest.trackId;
      showInspector = true;
    }
  });

  function handlePlayTrack(trackId: string) {
    if (!onPlayTrack) return;
    const track =
      filteredTracks.find((t) => t.id === trackId) ?? snapshot.tracks.find((t) => t.id === trackId);
    const queue = filteredTracks
      .filter((t) => t.availability.status === 'available')
      .map((t) => t.id);
    onPlayTrack(trackId, queue, track?.durationSecs ?? null);
  }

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
  let colLoudness = $state(false);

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

  const duplicateGroupByTrackId = $derived.by(() => {
    const map = new SvelteMap<string, DuplicateGroupView>();
    for (const group of snapshot.duplicateGroups) {
      for (const tid of group.trackIds) {
        map.set(tid, group);
      }
    }
    return map;
  });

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
      if (quickFilter === 'duplicates' && !duplicateGroupByTrackId.has(track.id)) return false;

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
    if (quickFilter === 'duplicates') {
      const groupOrder = new SvelteMap<string, number>();
      snapshot.duplicateGroups.forEach((g, idx) => groupOrder.set(g.id, idx));
      return [...list].sort((a, b) => {
        const ga = duplicateGroupByTrackId.get(a.id);
        const gb = duplicateGroupByTrackId.get(b.id);
        const oa = ga ? (groupOrder.get(ga.id) ?? 0) : 0;
        const ob = gb ? (groupOrder.get(gb.id) ?? 0) : 0;
        if (oa !== ob) return oa - ob;
        const ia = ga ? ga.trackIds.indexOf(a.id) : 0;
        const ib = gb ? gb.trackIds.indexOf(b.id) : 0;
        return ia - ib;
      });
    }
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
        case 'loudness':
          return ((a.integratedLufs ?? -999) - (b.integratedLufs ?? -999)) * dir;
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
  const activeDuplicateGroup = $derived(
    activeTrack ? (duplicateGroupByTrackId.get(activeTrack.id) ?? null) : null,
  );
  const activeDuplicatePeers = $derived.by<ResolvedTrackView[]>(() => {
    if (!activeDuplicateGroup || !activeTrack) return [];
    const byId = new SvelteMap<string, ResolvedTrackView>();
    for (const t of snapshot.tracks) {
      byId.set(t.id, t);
    }
    return activeDuplicateGroup.trackIds
      .filter((id) => id !== activeTrack.id)
      .map((id) => byId.get(id))
      .filter((t): t is ResolvedTrackView => Boolean(t));
  });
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

  const availableIncompatibleIds = $derived(
    snapshot.tracks
      .filter(
        (t) =>
          t.availability.status === 'available' &&
          compatibilityByTrackId.get(t.id)?.verdict === 'incompatible',
      )
      .map((t) => t.id),
  );

  const selectedIncompatibleIds = $derived(
    availableIncompatibleIds.filter((id) => selectedIds.has(id)),
  );

  const visibleIncompatibleIds = $derived(
    filteredTracks
      .filter(
        (t) =>
          t.availability.status === 'available' &&
          compatibilityByTrackId.get(t.id)?.verdict === 'incompatible',
      )
      .map((t) => t.id),
  );

  const visibleLockedIds = $derived(
    filteredTracks
      .filter((t) => t.id3Locked && t.availability.status === 'available')
      .map((t) => t.id),
  );

  const visibleMismatchIds = $derived(
    filteredTracks
      .filter((t) => t.extensionMismatch && t.availability.status === 'available')
      .map((t) => t.id),
  );

  const selectedMismatchIds = $derived(
    snapshot.tracks
      .filter(
        (t) =>
          selectedIds.has(t.id) && t.extensionMismatch && t.availability.status === 'available',
      )
      .map((t) => t.id),
  );

  const visibleUnreadableTracks = $derived(
    filteredTracks.filter((t) => t.availability.status === 'unreadable'),
  );

  const selectedUnreadableTracks = $derived(
    snapshot.tracks.filter((t) => selectedIds.has(t.id) && t.availability.status === 'unreadable'),
  );

  const selectedTrashableTracks = $derived(
    snapshot.tracks.filter((t) => selectedIds.has(t.id) && t.availability.status !== 'offline'),
  );

  const visibleDuplicateGroups = $derived.by(() => {
    const seen = new SvelteSet<string>();
    const groups: DuplicateGroupView[] = [];
    for (const t of filteredTracks) {
      const g = duplicateGroupByTrackId.get(t.id);
      if (g && !seen.has(g.id)) {
        seen.add(g.id);
        groups.push(g);
      }
    }
    return groups;
  });

  const selectedDuplicateGroups = $derived.by(() => {
    const seen = new SvelteSet<string>();
    const groups: DuplicateGroupView[] = [];
    for (const id of selectedIds) {
      const g = duplicateGroupByTrackId.get(id);
      if (g && !seen.has(g.id)) {
        seen.add(g.id);
        groups.push(g);
      }
    }
    return groups;
  });

  const bulkBarConfig = $derived.by<{
    label: string;
    sublabel: string | null;
    actions: BulkActionItem[];
  } | null>(() => {
    const hasSelection = selectedIds.size > 0;
    const actions: BulkActionItem[] = [];
    let label: string;
    let sublabel: string | null = null;

    if (quickFilter === 'incompatible' && activePlayerProfile) {
      const targetIds = hasSelection ? selectedIncompatibleIds : visibleIncompatibleIds;
      if (targetIds.length === 0 && !hasSelection) return null;
      label = `Incompatible (${activePlayerProfile.name})`;
      sublabel = hasSelection
        ? `${selectedIds.size} selected`
        : `${visibleIncompatibleIds.length} track(s)`;
      if (targetIds.length > 0) {
        actions.push({
          id: 'make-compatible',
          label: hasSelection
            ? `Make ${targetIds.length} selected compatible`
            : `Make all ${targetIds.length} compatible`,
          tone: 'danger',
          disabled: isBusy,
          onclick: () => {
            convertForPlayer = true;
            convertTrackIds = [...targetIds];
          },
        });
      }
    } else if (quickFilter === 'locked') {
      const targetIds = hasSelection ? selectedLockedIds : visibleLockedIds;
      if (targetIds.length === 0 && !hasSelection) return null;
      label = 'Locked (non-ID3)';
      sublabel = hasSelection
        ? `${selectedIds.size} selected`
        : `${visibleLockedIds.length} track(s)`;
      if (targetIds.length > 0) {
        actions.push({
          id: 'convert-aiff',
          label: hasSelection
            ? `Convert ${targetIds.length} selected to AIFF`
            : `Convert all ${targetIds.length} to AIFF`,
          tone: 'amber',
          disabled: isBusy,
          onclick: () => {
            convertForPlayer = false;
            convertTrackIds = [...targetIds];
          },
        });
      }
    } else if (quickFilter === 'mismatch') {
      const targetIds = hasSelection ? selectedMismatchIds : visibleMismatchIds;
      if (targetIds.length === 0 && !hasSelection) return null;
      label = 'Extension mismatch';
      sublabel = hasSelection
        ? `${selectedIds.size} selected`
        : `${visibleMismatchIds.length} track(s)`;
      if (targetIds.length > 0) {
        actions.push({
          id: 'fix-mismatch',
          label: hasSelection
            ? `Fix & convert ${targetIds.length} selected to AIFF`
            : `Fix & convert all ${targetIds.length} to AIFF`,
          tone: 'amber',
          disabled: isBusy,
          onclick: () => {
            convertForPlayer = Boolean(activePlayerProfile);
            convertTrackIds = [...targetIds];
          },
        });
      }
    } else if (quickFilter === 'duplicates' && onTrashTrack) {
      const targetGroups = hasSelection ? selectedDuplicateGroups : visibleDuplicateGroups;
      if (targetGroups.length === 0 && !hasSelection) return null;
      label = 'Duplicates';
      sublabel = hasSelection
        ? `${selectedIds.size} selected`
        : `${visibleDuplicateGroups.length} group(s)`;
      if (targetGroups.length > 0) {
        actions.push({
          id: 'resolve-dups',
          label: hasSelection
            ? `Resolve ${targetGroups.length} group${targetGroups.length === 1 ? '' : 's'}`
            : `Resolve all ${targetGroups.length} group${targetGroups.length === 1 ? '' : 's'}`,
          tone: 'amber',
          disabled: isBusy,
          onclick: () => requestBulkResolveDuplicates(targetGroups),
        });
      }
    } else if (quickFilter === 'unreadable' && onTrashTrack) {
      const targets = hasSelection ? selectedUnreadableTracks : visibleUnreadableTracks;
      if (targets.length === 0 && !hasSelection) return null;
      label = 'Broken files';
      sublabel = hasSelection
        ? `${selectedIds.size} selected`
        : `${visibleUnreadableTracks.length} track(s)`;
      if (targets.length > 0) {
        actions.push({
          id: 'trash-broken',
          label: hasSelection
            ? `Move ${targets.length} selected to Trash`
            : `Move all ${targets.length} to Trash`,
          tone: 'danger',
          disabled: isBusy,
          onclick: () =>
            requestBulkTrash(`Move ${targets.length} broken file(s) to Trash?`, targets),
        });
      }
    } else if (quickFilter === 'missing' && filteredTracks.length > 0 && !hasSelection) {
      label = 'Missing genre';
      sublabel = `${filteredTracks.length} track(s)`;
      actions.push({
        id: 'go-swipe',
        label: 'Swipe missing genres',
        tone: 'primary',
        disabled: isBusy,
        onclick: () => onGoToSwipe('fresh'),
      });
    } else if (quickFilter === 'review' && filteredTracks.length > 0 && !hasSelection) {
      label = 'Review / conflict';
      sublabel = `${filteredTracks.length} track(s)`;
      actions.push({
        id: 'go-review',
        label: 'Open Review Queue',
        tone: 'primary',
        disabled: isBusy,
        onclick: onGoToReview,
      });
    } else if (hasSelection) {
      label = `${selectedIds.size} selected`;
    } else {
      return null;
    }

    if (hasSelection) {
      if (onAnalyzeLoudness && onApplyReplayGain) {
        actions.push({
          id: 'auto-gain',
          label: `Auto Gain (${selectedIds.size})`,
          title: 'Analyze loudness and write non-destructive ReplayGain 2.0 tags',
          tone: 'neutral',
          disabled: isBusy,
          onclick: () => (autoGainTrackIds = [...selectedIds]),
        });
      }
      actions.push({
        id: 'match-mb',
        label: `Match ${selectedIds.size} on MusicBrainz`,
        title: 'Look up selected tracks on MusicBrainz',
        tone: 'neutral',
        disabled: isBusy,
        onclick: () => (batchMbTrackIds = [...selectedIds]),
      });
      if (
        quickFilter !== 'incompatible' &&
        selectedIncompatibleIds.length > 0 &&
        activePlayerProfile
      ) {
        actions.push({
          id: 'sel-compatible',
          label: `Make ${selectedIncompatibleIds.length} compatible`,
          tone: 'danger',
          disabled: isBusy,
          onclick: () => {
            convertForPlayer = true;
            convertTrackIds = [...selectedIncompatibleIds];
          },
        });
      }
      if (quickFilter !== 'locked' && selectedLockedIds.length > 0) {
        actions.push({
          id: 'sel-convert',
          label: `Convert ${selectedLockedIds.length} to AIFF`,
          tone: 'amber',
          disabled: isBusy,
          onclick: () => {
            convertForPlayer = false;
            convertTrackIds = [...selectedLockedIds];
          },
        });
      }
      if (quickFilter !== 'unreadable' && onTrashTrack && selectedTrashableTracks.length > 0) {
        actions.push({
          id: 'sel-trash',
          label: `Move ${selectedTrashableTracks.length} to Trash`,
          tone: 'danger',
          disabled: isBusy,
          onclick: () =>
            requestBulkTrash(
              `Move ${selectedTrashableTracks.length} selected file(s) to Trash?`,
              selectedTrashableTracks,
            ),
        });
      }
    }

    return actions.length > 0 ? { label, sublabel, actions } : null;
  });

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

    {#if snapshot.counts.unreadable > 0}
      <button
        type="button"
        onclick={() => (quickFilter = quickFilter === 'unreadable' ? 'all' : 'unreadable')}
        class="inline-flex items-center gap-1.5 rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-1.5 text-xs font-medium text-red-700 hover:bg-red-500/20 dark:text-red-300"
      >
        <span>Broken files</span>
        <span class="rounded-full bg-red-500/20 px-1.5 py-0.5 text-2xs font-semibold tabular-nums">
          {snapshot.counts.unreadable}
        </span>
      </button>
    {/if}

    {#if snapshot.duplicateGroups.length > 0}
      <button
        type="button"
        onclick={() => (quickFilter = quickFilter === 'duplicates' ? 'all' : 'duplicates')}
        class="inline-flex items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-500/20 dark:text-amber-200"
      >
        <span>Duplicates</span>
        <span
          class="rounded-full bg-amber-500/25 px-1.5 py-0.5 text-2xs font-semibold tabular-nums"
        >
          {snapshot.duplicateGroups.length} groups ({snapshot.counts.duplicates})
        </span>
      </button>
    {/if}

    {#if snapshot.counts.offline > 0}
      <button
        type="button"
        onclick={() => (quickFilter = quickFilter === 'offline' ? 'all' : 'offline')}
        class="inline-flex items-center gap-1.5 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-1.5 text-xs font-medium text-red-700 tabular-nums hover:bg-red-500/20 dark:text-red-300"
      >
        {snapshot.counts.offline} offline
      </button>
    {/if}

    <div class="ml-auto flex items-center gap-2">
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
        <LibrarySidebar
          counts={snapshot.counts}
          {quickFilter}
          {selectedGenreId}
          {selectedFolderPath}
          {incompatibleCount}
          {reportedFailCount}
          {mismatchCount}
          {genreTreeRows}
          {folderTreeRows}
          {collapsedGenres}
          {collapsedFolders}
          onQuickFilterChange={(f) => (quickFilter = f)}
          {onSelectGenre}
          onSelectFolderPath={(p) => {
            selectedFolderPath = p;
            if (p) onSelectRoot('');
          }}
          onToggleGenreCollapse={toggleGenreCollapse}
          onToggleFolderCollapse={toggleFolderCollapse}
        />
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
            class="py-1.5 text-xs"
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
            class="py-1.5 text-xs"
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
                <label class="flex cursor-pointer items-center gap-2 px-1 py-0.5">
                  <input type="checkbox" bind:checked={colLoudness} class="accent-amber-600" />
                  Loudness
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

        {#if bulkBarConfig}
          <BulkActionBar
            label={bulkBarConfig.label}
            sublabel={bulkBarConfig.sublabel}
            selectedCount={selectedIds.size}
            totalCount={filteredTracks.length}
            onSelectAll={toggleSelectAll}
            onClearSelection={() => selectedIds.clear()}
            actions={bulkBarConfig.actions}
          />
        {:else}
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
          </div>
        {/if}

        <TrackTable
          tracks={filteredTracks}
          {genreById}
          {compatibilityByTrackId}
          {activePlayerProfile}
          {artworkBaseUrl}
          {selectedIds}
          {allVisibleSelected}
          {activeTrackId}
          {playingTrackId}
          {isPlayerPlaying}
          {sortKey}
          {sortDir}
          {isBusy}
          {colArtist}
          {colCodec}
          {colSampleRate}
          {colBitrate}
          {colSize}
          {colLoudness}
          onToggleSort={toggleSort}
          onToggleSelectAll={toggleSelectAll}
          onToggleSelectOne={toggleSelectOne}
          onSelectActiveTrack={(id) => (activeTrackId = id)}
          onPlayTrack={onPlayTrack ? handlePlayTrack : undefined}
          onTableKeydown={handleTableKeydown}
          onConvertTrack={(id) => (convertTrackIds = [id])}
          {onRetryTrack}
        />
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
            {artworkBaseUrl}
            duplicateGroup={activeDuplicateGroup}
            duplicatePeers={activeDuplicatePeers}
            isPlaying={activeTrack !== null && playingTrackId === activeTrack.id && isPlayerPlaying}
            onSelectTrack={(id) => (activeTrackId = id)}
            onTogglePlayTrack={onPlayTrack ? handlePlayTrack : undefined}
            onResolveDuplicates={onTrashTrack ? requestResolveDuplicates : undefined}
            onEditMetadata={(id) => (metadataTrackId = id)}
            onAutoGain={onAnalyzeLoudness && onApplyReplayGain
              ? (id) => (autoGainTrackIds = [id])
              : undefined}
            onConvertTrack={(id) => {
              convertForPlayer = false;
              convertTrackIds = [id];
            }}
            onMakeCompatible={(id) => {
              convertForPlayer = true;
              convertTrackIds = [id];
            }}
            {onRetryTrack}
            onTrashTrack={onTrashTrack
              ? (id) => {
                  const found = snapshot.tracks.find((t) => t.id === id) ?? null;
                  if (found) pendingTrashTrack = found;
                }
              : undefined}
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
    forPlayerProfile={convertForPlayer ? activePlayerProfile : null}
    {onPreviewConvert}
    {onRunConvert}
    {onCancelConvert}
    onClose={() => {
      convertTrackIds = null;
      convertForPlayer = false;
    }}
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

{#if autoGainTrackIds !== null && onAnalyzeLoudness && onApplyReplayGain}
  <AutoGainModal
    tracks={snapshot.tracks.filter((t) => autoGainTrackIds?.includes(t.id))}
    targetLufs={snapshot.loudness.targetLufs}
    {isBusy}
    onAnalyze={onAnalyzeLoudness}
    onApply={async (ids, lufs, preventClipping) => {
      const ok = await onApplyReplayGain(ids, lufs, preventClipping);
      if (ok) {
        autoGainTrackIds = null;
      }
    }}
    onClose={() => (autoGainTrackIds = null)}
  />
{/if}

{#if pendingResolve && onTrashTrack}
  <Modal
    title={pendingResolve.title}
    titleId="library-resolve-dup-title"
    maxWidth="max-w-md"
    onClose={() => (pendingResolve = null)}
  >
    {#if pendingResolve.keep}
      <p
        class="text-xs font-semibold tracking-wide text-emerald-700 uppercase dark:text-emerald-300"
      >
        Keep
      </p>
      <p class="mt-0.5 text-sm font-medium text-neutral-900 dark:text-neutral-100">
        {pendingResolve.keep.filename}
      </p>
    {:else if pendingResolve.keepSummary}
      <p
        class="text-xs font-semibold tracking-wide text-emerald-700 uppercase dark:text-emerald-300"
      >
        Keep
      </p>
      <p class="mt-0.5 text-xs text-neutral-700 dark:text-neutral-300">
        {pendingResolve.keepSummary}
      </p>
    {/if}
    <p
      class={`${pendingResolve.keep || pendingResolve.keepSummary ? 'mt-3' : ''} text-xs font-semibold tracking-wide text-red-700 uppercase dark:text-red-300`}
    >
      Move to Trash ({pendingResolve.trash.length})
    </p>
    <ul class="mt-1 max-h-40 space-y-1 overflow-y-auto text-xs">
      {#each pendingResolve.trash as t (t.id)}
        <li class="rounded-md bg-neutral-100 px-2 py-1 font-mono break-all dark:bg-neutral-800">
          {t.canonicalPath}
        </li>
      {/each}
    </ul>
    <p
      role="alert"
      class="mt-3 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-800 dark:text-red-200"
    >
      Files move to your OS Trash and are removed from Gordium. Gordium's Undo cannot restore
      trashed files.
    </p>

    {#snippet footer()}
      <button
        type="button"
        onclick={() => (pendingResolve = null)}
        class="rounded-lg border border-neutral-300 px-3.5 py-2 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
      >
        Cancel
      </button>
      <button
        type="button"
        disabled={isBusy || isResolving}
        onclick={() => void confirmResolveDuplicates()}
        class="rounded-lg bg-red-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
      >
        {isResolving
          ? 'Processing…'
          : pendingResolve?.keep || pendingResolve?.keepSummary
            ? 'Keep & trash others'
            : 'Move to Trash'}
      </button>
    {/snippet}
  </Modal>
{/if}

{#if pendingTrashTrack && onTrashTrack}
  <Modal
    title="Move broken file to Trash?"
    titleId="library-trash-confirm-title"
    maxWidth="max-w-md"
    onClose={() => (pendingTrashTrack = null)}
  >
    <p class="text-sm font-medium text-neutral-900 dark:text-neutral-100">
      {trackDisplayTitle(pendingTrashTrack)}
    </p>
    <p
      class="mt-1 rounded-md bg-neutral-100 px-2.5 py-1.5 font-mono text-2xs break-all text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
    >
      {pendingTrashTrack.canonicalPath}
    </p>
    <p
      role="alert"
      class="mt-3 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-800 dark:text-red-200"
    >
      This moves the original audio file to your OS Trash and removes it from Gordium. You can
      recover it from Trash, but Gordium's Undo button cannot restore trashed files.
    </p>

    {#snippet footer()}
      <button
        type="button"
        onclick={() => (pendingTrashTrack = null)}
        class="rounded-lg border border-neutral-300 px-3.5 py-2 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
      >
        Cancel
      </button>
      <button
        type="button"
        disabled={isBusy}
        onclick={() => {
          const target = pendingTrashTrack;
          pendingTrashTrack = null;
          if (target) {
            void onTrashTrack(target.id);
          }
        }}
        class="rounded-lg bg-red-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
      >
        Move to Trash
      </button>
    {/snippet}
  </Modal>
{/if}
