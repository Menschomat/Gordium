<script lang="ts">
  import { onDestroy } from 'svelte';
  import ArrowCounterClockwise from 'phosphor-svelte/lib/ArrowCounterClockwise';
  import ArrowSquareOut from 'phosphor-svelte/lib/ArrowSquareOut';
  import MagnifyingGlass from 'phosphor-svelte/lib/MagnifyingGlass';
  import PushPin from 'phosphor-svelte/lib/PushPin';
  import Trash from 'phosphor-svelte/lib/Trash';
  import { SvelteMap } from 'svelte/reactivity';
  import MetadataWorkbenchModal from '$lib/features/library/components/MetadataWorkbenchModal.svelte';
  import { createAudioPlayer, type AudioPlayer } from '$lib/features/player/state/player.svelte';
  import {
    formatDuration,
    openExternalUrl,
    trackArtworkUrl,
    type GenreView,
    type MusicBrainzCandidate,
    type ParsedMetadataSuggestion,
    type ResolvedTrackView,
    type SourceLinkKind,
    type TrackMetadataUpdate,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import {
    buildSoundCloudSearchQuery,
    genreDisplayLabel,
    isTrackSwipeEligible,
    trackDisplayTitle,
    type SwipeMode,
  } from '$lib/features/workspace/state/helpers';
  import Modal from '$lib/ui/Modal.svelte';
  import PinEditorModal from './PinEditorModal.svelte';
  import WaveformPlayer from './WaveformPlayer.svelte';

  interface Props {
    snapshot: WorkspaceSnapshot;
    mode: SwipeMode;
    isBusy: boolean;
    player?: AudioPlayer | undefined;
    artworkBaseUrl?: string;
    onModeChange: (mode: SwipeMode) => void;
    onAssignTrack: (trackId: string, genreId: string) => Promise<boolean>;
    onDeferTrack: (trackId: string) => Promise<boolean>;
    onTrashTrack: (trackId: string) => Promise<boolean>;
    onUndo: () => Promise<void>;
    onSetPinnedGenres: (genreIds: string[]) => Promise<void>;
    onCreateGenre: (name: string, parentId: string | null) => Promise<void>;
    onRetryTrack: (trackId: string) => Promise<void>;
    onSuggestMetadata?: ((trackId: string) => Promise<ParsedMetadataSuggestion | null>) | undefined;
    onSaveMetadata?:
      ((trackId: string, update: TrackMetadataUpdate) => Promise<boolean>) | undefined;
    onAddSourceLink?:
      | ((
          trackId: string,
          provider: string,
          url: string,
          kind: SourceLinkKind,
          label: string | null,
        ) => Promise<boolean>)
      | undefined;
    onRemoveSourceLink?: ((trackId: string, linkId: string) => Promise<void>) | undefined;
    onLookupMusicBrainz?:
      | ((
          query: string,
          localArtist: string | null,
          localTitle: string | null,
          localMix: string | null,
          localDurationSecs: number | null,
        ) => Promise<MusicBrainzCandidate[] | null>)
      | undefined;
    onSyncSoundCloud?: ((trackId: string, url: string) => Promise<boolean>) | undefined;
    onReturnToLibrary: () => void;
  }

  let {
    snapshot,
    mode,
    isBusy,
    player: externalPlayer,
    artworkBaseUrl = '',
    onModeChange,
    onAssignTrack,
    onDeferTrack,
    onTrashTrack,
    onUndo,
    onSetPinnedGenres,
    onCreateGenre,
    onRetryTrack,
    onSuggestMetadata,
    onSaveMetadata,
    onAddSourceLink,
    onRemoveSourceLink,
    onLookupMusicBrainz,
    onSyncSoundCloud,
    onReturnToLibrary,
  }: Props = $props();

  let scopeRootId = $state('');
  let queueIds = $state<string[]>([]);
  let sessionTotal = $state(0);

  // Use the app-level shared player when provided; fall back to a local instance for isolated tests.
  const localPlayer = $derived(externalPlayer ? null : createAudioPlayer());
  const activePlayer = $derived(externalPlayer ?? localPlayer!);
  let localAudioEl = $state<HTMLAudioElement | null>(null);

  $effect(() => {
    if (localPlayer && localAudioEl) {
      localPlayer.attachAudioElement(localAudioEl);
    }
  });

  onDestroy(() => {
    if (activePlayer.mode === 'excerpt') {
      activePlayer.pause();
    }
  });
  let sessionAssignedCount = $state(0);
  let sessionDeferredCount = $state(0);
  const sessionGenreCounts = new SvelteMap<string, number>();
  let actionLock = $state(false);
  let lastActionFeedback = $state('');
  let keepPlayingNext = $state(false);
  let isPickerOpen = $state(false);
  let pickerSearch = $state('');
  let isPinEditorOpen = $state(false);
  let isMetadataOpen = $state(false);
  let soundCloudUrl = $state('');
  let isSyncingSoundCloud = $state(false);
  let isDropActive = $state(false);
  let pendingTrashTrack = $state<ResolvedTrackView | null>(null);
  let quickGenreName = $state('');
  let showUnavailable = $state(false);

  // Audio shortcut signals
  let waveformPlayer: ReturnType<typeof WaveformPlayer> | undefined = $state();

  // Drag / swipe gesture state
  let dragOffsetX = $state(0);
  let dragActive = $state(false);
  let dragStartX = 0;
  let dragStartY = 0;
  let dragDirectionLocked: 'none' | 'horizontal' | 'vertical' = 'none';
  const SWIPE_THRESHOLD_PX = 96;

  // History for local session revert sync on Undo
  let sessionHistory = $state<
    Array<{ trackId: string; kind: 'assign' | 'defer'; genreId?: string }>
  >([]);

  const genreById = $derived(new Map<string, GenreView>(snapshot.genres.map((g) => [g.id, g])));
  const trackById = $derived(
    new Map<string, ResolvedTrackView>(snapshot.tracks.map((t) => [t.id, t])),
  );

  const eligiblePool = $derived(
    snapshot.tracks.filter((t) => {
      if (scopeRootId && t.rootId !== scopeRootId) return false;
      if (!isTrackSwipeEligible(t)) return false;
      return mode === 'later' ? t.swipeDeferred : !t.swipeDeferred;
    }),
  );

  const unavailableMissing = $derived(
    snapshot.tracks.filter((t) => {
      if (scopeRootId && t.rootId !== scopeRootId) return false;
      return t.resolution.kind === 'missing' && t.availability.status !== 'available';
    }),
  );

  const freshCount = $derived(
    snapshot.tracks.filter(
      (t) =>
        (!scopeRootId || t.rootId === scopeRootId) && isTrackSwipeEligible(t) && !t.swipeDeferred,
    ).length,
  );

  const laterCount = $derived(
    snapshot.tracks.filter(
      (t) =>
        (!scopeRootId || t.rootId === scopeRootId) && isTrackSwipeEligible(t) && t.swipeDeferred,
    ).length,
  );

  const MAX_PINNED_GENRES = 12;

  function shortcutLabel(index: number): string | null {
    if (index < 9) return String(index + 1);
    if (index === 9) return '0';
    return null;
  }

  const activePinnedGenres = $derived.by(() => {
    const pinned = snapshot.pinnedGenreIds
      .map((id) => genreById.get(id))
      .filter((g): g is GenreView => Boolean(g));
    if (pinned.length > 0) return pinned.slice(0, MAX_PINNED_GENRES);
    return snapshot.genres.slice(0, MAX_PINNED_GENRES);
  });

  const filteredPickerGenres = $derived.by(() => {
    const q = pickerSearch.trim().toLowerCase();
    if (!q) return snapshot.genres;
    return snapshot.genres.filter(
      (g) => g.name.toLowerCase().includes(q) || g.fullPath.toLowerCase().includes(q),
    );
  });

  const currentTrack = $derived.by(() => {
    for (const tid of queueIds) {
      const t = trackById.get(tid);
      if (t && isTrackSwipeEligible(t) && (mode === 'later' ? t.swipeDeferred : !t.swipeDeferred)) {
        return t;
      }
    }
    return null;
  });

  const reviewedCount = $derived(sessionAssignedCount + sessionDeferredCount);

  function initializeQueue() {
    const ids = eligiblePool.map((t) => t.id);
    queueIds = ids;
    sessionTotal = ids.length;
    sessionAssignedCount = 0;
    sessionDeferredCount = 0;
    sessionGenreCounts.clear();
    sessionHistory = [];
    lastActionFeedback = '';
    dragOffsetX = 0;
  }

  // Initialize queue once when entering or switching scope/mode.
  let initializedKey = '';
  $effect(() => {
    const key = `${mode}::${scopeRootId}`;
    if (key !== initializedKey) {
      initializedKey = key;
      initializeQueue();
    }
  });

  async function handleAssign(genreId: string) {
    if (!currentTrack || actionLock || isBusy) return;
    actionLock = true;
    const targetTrack = currentTrack;
    const genre = genreById.get(genreId);
    try {
      const ok = await onAssignTrack(targetTrack.id, genreId);
      if (!ok) return;
      queueIds = queueIds.filter((id) => id !== targetTrack.id);
      sessionAssignedCount += 1;
      sessionGenreCounts.set(genreId, (sessionGenreCounts.get(genreId) ?? 0) + 1);
      sessionHistory = [...sessionHistory, { trackId: targetTrack.id, kind: 'assign', genreId }];
      lastActionFeedback = genre
        ? `Assigned "${trackDisplayTitle(targetTrack)}" to ${genreDisplayLabel(genre)}`
        : 'Assigned genre';
      isPickerOpen = false;
      pickerSearch = '';
      dragOffsetX = 0;
    } finally {
      actionLock = false;
    }
  }

  async function handleDefer() {
    if (!currentTrack || actionLock || isBusy) return;
    actionLock = true;
    const targetTrack = currentTrack;
    try {
      const ok = await onDeferTrack(targetTrack.id);
      if (!ok) return;
      // Remove from active pass so deferred items never repeat in the same pass.
      queueIds = queueIds.filter((id) => id !== targetTrack.id);
      sessionDeferredCount += 1;
      sessionHistory = [...sessionHistory, { trackId: targetTrack.id, kind: 'defer' }];
      lastActionFeedback = `Moved "${trackDisplayTitle(targetTrack)}" to Later`;
      dragOffsetX = 0;
    } finally {
      actionLock = false;
    }
  }

  async function handleConfirmTrash() {
    if (!pendingTrashTrack || actionLock || isBusy) return;
    actionLock = true;
    const targetTrack = pendingTrashTrack;
    pendingTrashTrack = null;
    try {
      const ok = await onTrashTrack(targetTrack.id);
      if (!ok) return;
      queueIds = queueIds.filter((id) => id !== targetTrack.id);
      sessionHistory = sessionHistory.filter((entry) => entry.trackId !== targetTrack.id);
      sessionTotal = Math.max(0, sessionTotal - 1);
      lastActionFeedback = `Moved "${trackDisplayTitle(targetTrack)}" to Trash`;
      dragOffsetX = 0;
    } finally {
      actionLock = false;
    }
  }

  async function handleUndoClick() {
    if (actionLock || isBusy) return;
    actionLock = true;
    try {
      await onUndo();
      const last = sessionHistory[sessionHistory.length - 1];
      if (last) {
        sessionHistory = sessionHistory.slice(0, -1);
        if (!queueIds.includes(last.trackId)) {
          queueIds = [last.trackId, ...queueIds];
        }
        if (last.kind === 'assign') {
          sessionAssignedCount = Math.max(0, sessionAssignedCount - 1);
          if (last.genreId) {
            const nextCount = (sessionGenreCounts.get(last.genreId) ?? 1) - 1;
            if (nextCount <= 0) sessionGenreCounts.delete(last.genreId);
            else sessionGenreCounts.set(last.genreId, nextCount);
          }
        } else {
          sessionDeferredCount = Math.max(0, sessionDeferredCount - 1);
        }
      }
      lastActionFeedback = 'Undid last action';
    } finally {
      actionLock = false;
    }
  }

  function handleCardPointerDown(event: PointerEvent) {
    const target = event.target as HTMLElement | null;
    if (target?.closest('[data-no-swipe="true"], button, input, select, textarea, a')) {
      return;
    }
    dragActive = true;
    dragDirectionLocked = 'none';
    dragStartX = event.clientX;
    dragStartY = event.clientY;
    dragOffsetX = 0;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function handleCardPointerMove(event: PointerEvent) {
    if (!dragActive) return;
    const dx = event.clientX - dragStartX;
    const dy = event.clientY - dragStartY;
    if (dragDirectionLocked === 'none') {
      if (Math.abs(dx) > 10 || Math.abs(dy) > 10) {
        dragDirectionLocked = Math.abs(dx) > Math.abs(dy) * 1.2 ? 'horizontal' : 'vertical';
      }
    }
    if (dragDirectionLocked === 'horizontal') {
      dragOffsetX = dx;
    }
  }

  function handleCardPointerUp(event: PointerEvent) {
    if (!dragActive) return;
    dragActive = false;
    const card = event.currentTarget as HTMLElement;
    if (card.hasPointerCapture(event.pointerId)) {
      card.releasePointerCapture(event.pointerId);
    }
    const offset = dragOffsetX;
    if (dragDirectionLocked === 'horizontal' && Math.abs(offset) >= SWIPE_THRESHOLD_PX) {
      void handleDefer();
    } else {
      dragOffsetX = 0;
    }
    dragDirectionLocked = 'none';
  }

  function handleKeydown(event: KeyboardEvent) {
    const target = event.target;
    const isEditing =
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      (target instanceof HTMLElement && target.isContentEditable);

    if (event.key === 'Escape') {
      if (pendingTrashTrack) {
        pendingTrashTrack = null;
      } else if (isPickerOpen) {
        isPickerOpen = false;
        pickerSearch = '';
      } else if (isPinEditorOpen) {
        isPinEditorOpen = false;
      } else if (isMetadataOpen) {
        isMetadataOpen = false;
      } else {
        onReturnToLibrary();
      }
      return;
    }

    if (isEditing || pendingTrashTrack || isPickerOpen || isPinEditorOpen || isMetadataOpen) return;

    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'z' && !event.shiftKey) {
      event.preventDefault();
      void handleUndoClick();
      return;
    }

    if (!currentTrack) return;

    if (/^[0-9]$/.test(event.key)) {
      const idx = event.key === '0' ? 9 : Number(event.key) - 1;
      const genre = activePinnedGenres[idx];
      if (genre) {
        event.preventDefault();
        void handleAssign(genre.id);
      }
      return;
    }

    if (event.key === ' ') {
      event.preventDefault();
      void waveformPlayer?.togglePlay();
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      void handleDefer();
    } else if (event.key.toLowerCase() === 'r') {
      event.preventDefault();
      void waveformPlayer?.replayExcerpt();
    } else if (event.key.toLowerCase() === 'n') {
      event.preventDefault();
      void waveformPlayer?.jumpToAnotherSection();
    } else if (event.key.toLowerCase() === 'g') {
      event.preventDefault();
      isPickerOpen = true;
    }
  }

  let lastTrackId: string | null = null;
  $effect(() => {
    const tid = currentTrack?.id ?? null;
    if (tid !== lastTrackId) {
      lastTrackId = tid;
      soundCloudUrl = '';
      isDropActive = false;
    }
  });

  async function handleOpenSoundCloudSearch() {
    if (!currentTrack) return;
    const query = buildSoundCloudSearchQuery(
      currentTrack.artist,
      currentTrack.title,
      currentTrack.filename,
    );
    const url = `https://soundcloud.com/search?q=${encodeURIComponent(query)}`;
    try {
      await openExternalUrl(url);
      lastActionFeedback = 'Opened SoundCloud search in browser';
    } catch {
      try {
        await navigator.clipboard.writeText(url);
        lastActionFeedback = 'Copied SoundCloud search URL';
      } catch {
        lastActionFeedback = 'Unable to open SoundCloud search';
      }
    }
  }

  async function handleSyncSoundCloudSubmit(rawUrl?: string) {
    if (!currentTrack || !onSyncSoundCloud || isSyncingSoundCloud || isBusy) return;
    const trimmed = (rawUrl ?? soundCloudUrl).trim();
    if (!trimmed) return;
    isSyncingSoundCloud = true;
    try {
      const ok = await onSyncSoundCloud(currentTrack.id, trimmed);
      if (ok) {
        soundCloudUrl = '';
        lastActionFeedback = 'Synced info & cover from SoundCloud';
      }
    } finally {
      isSyncingSoundCloud = false;
    }
  }

  function handleSoundCloudDrop(event: DragEvent) {
    event.preventDefault();
    isDropActive = false;
    const dropped =
      event.dataTransfer?.getData('text/uri-list')?.split(/\r?\n/)[0]?.trim() ||
      event.dataTransfer?.getData('text/plain')?.trim() ||
      '';
    if (!dropped) return;
    soundCloudUrl = dropped;
    void handleSyncSoundCloudSubmit(dropped);
  }

  const canLookupMetadata = $derived(
    Boolean(
      onSuggestMetadata &&
      onSaveMetadata &&
      onAddSourceLink &&
      onRemoveSourceLink &&
      onLookupMusicBrainz,
    ),
  );

  async function handleSavePinnedGenres(genreIds: string[]) {
    await onSetPinnedGenres(genreIds);
    isPinEditorOpen = false;
  }

  async function handleQuickCreateGenre(event: SubmitEvent) {
    event.preventDefault();
    const name = quickGenreName.trim();
    if (!name) return;
    await onCreateGenre(name, null);
    quickGenreName = '';
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="mx-auto flex h-full w-full max-w-3xl flex-col gap-4">
  <!-- Session bar -->
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
    <div class="flex items-center gap-2">
      <label for="swipe-scope" class="sr-only">Swipe folder scope</label>
      <select
        id="swipe-scope"
        bind:value={scopeRootId}
        class="rounded-lg border border-neutral-300 bg-white py-1.5 dark:border-neutral-700 dark:bg-neutral-900"
      >
        <option value="">All music</option>
        {#each snapshot.roots as root (root.id)}
          <option value={root.id}>{root.path.split('/').filter(Boolean).pop() ?? root.path}</option>
        {/each}
      </select>

      <div
        class="inline-flex rounded-lg border border-neutral-200 bg-neutral-100 p-0.5 dark:border-neutral-800 dark:bg-neutral-900"
      >
        <button
          type="button"
          onclick={() => onModeChange('fresh')}
          class={`rounded-md px-2.5 py-1 font-medium tabular-nums ${
            mode === 'fresh'
              ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
              : 'text-neutral-600 dark:text-neutral-400'
          }`}
        >
          Fresh ({freshCount})
        </button>
        <button
          type="button"
          onclick={() => onModeChange('later')}
          class={`rounded-md px-2.5 py-1 font-medium tabular-nums ${
            mode === 'later'
              ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
              : 'text-neutral-600 dark:text-neutral-400'
          }`}
        >
          Later ({laterCount})
        </button>
      </div>
    </div>

    <div class="flex items-center gap-3 text-neutral-500 tabular-nums dark:text-neutral-400">
      <span>{reviewedCount} / {sessionTotal} in pass</span>
      {#if unavailableMissing.length > 0}
        <button
          type="button"
          onclick={() => (showUnavailable = !showUnavailable)}
          class="text-amber-700 underline dark:text-amber-300"
        >
          {unavailableMissing.length} unavailable
        </button>
      {/if}
    </div>
  </div>

  {#if showUnavailable && unavailableMissing.length > 0}
    <ul
      class="divide-y divide-neutral-200 rounded-lg border border-amber-500/30 bg-amber-500/5 px-3 py-1 text-xs dark:divide-neutral-800"
    >
      {#each unavailableMissing as item (item.id)}
        <li class="flex items-center justify-between gap-2 py-1.5">
          <span class="truncate">{trackDisplayTitle(item)}</span>
          <button
            type="button"
            onclick={() => void onRetryTrack(item.id)}
            class="font-medium underline"
          >
            Retry
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if snapshot.genres.length === 0}
    <!-- Empty taxonomy recovery -->
    <div
      class="flex flex-1 flex-col items-center justify-center rounded-2xl border border-dashed border-neutral-300 bg-white/60 p-8 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
    >
      <h2 class="text-base font-semibold">Add a genre first</h2>
      <p class="mt-1 max-w-sm text-sm text-neutral-500 dark:text-neutral-400">
        Create your first genre to start classifying untagged tracks by ear.
      </p>
      <form onsubmit={handleQuickCreateGenre} class="mt-4 flex w-full max-w-xs gap-2">
        <label for="swipe-first-genre" class="sr-only">First genre name</label>
        <input
          id="swipe-first-genre"
          type="text"
          bind:value={quickGenreName}
          placeholder="e.g. House"
          class="flex-1 rounded-lg border border-neutral-300 bg-white px-3 py-2 text-sm dark:border-neutral-700 dark:bg-neutral-900"
        />
        <button
          type="submit"
          disabled={!quickGenreName.trim()}
          class="rounded-lg bg-amber-600 px-3.5 py-2 text-sm font-medium text-white disabled:opacity-50"
        >
          Add
        </button>
      </form>
    </div>
  {:else if !currentTrack}
    <!-- Pass complete / empty queue -->
    <div
      class="flex flex-1 flex-col items-center justify-center rounded-2xl border border-neutral-200 bg-white p-8 text-center dark:border-neutral-800 dark:bg-neutral-900"
    >
      <h2 class="text-lg font-semibold">
        {reviewedCount > 0
          ? 'Pass complete'
          : mode === 'later'
            ? 'Later is empty'
            : 'No fresh tracks'}
      </h2>
      {#if reviewedCount > 0}
        <dl class="mt-4 grid grid-cols-3 gap-3 text-sm">
          <div class="rounded-lg bg-neutral-100 px-4 py-2 dark:bg-neutral-800">
            <dt class="text-xs text-neutral-500 dark:text-neutral-400">Reviewed</dt>
            <dd class="font-semibold tabular-nums">{reviewedCount}</dd>
          </div>
          <div class="rounded-lg bg-emerald-500/10 px-4 py-2">
            <dt class="text-xs text-emerald-700 dark:text-emerald-300">Assigned</dt>
            <dd class="font-semibold text-emerald-800 tabular-nums dark:text-emerald-200">
              {sessionAssignedCount}
            </dd>
          </div>
          <div class="rounded-lg bg-amber-500/10 px-4 py-2">
            <dt class="text-xs text-amber-700 dark:text-amber-300">Deferred</dt>
            <dd class="font-semibold text-amber-800 tabular-nums dark:text-amber-200">
              {sessionDeferredCount}
            </dd>
          </div>
        </dl>
        {#if sessionGenreCounts.size > 0}
          <ul class="mt-4 space-y-1 text-xs text-neutral-600 dark:text-neutral-300">
            {#each Array.from(sessionGenreCounts.entries()) as [gid, count] (gid)}
              <li>{genreById.get(gid)?.fullPath ?? 'Genre'}: {count}</li>
            {/each}
          </ul>
        {/if}
      {:else}
        <p class="mt-1 max-w-sm text-sm text-neutral-500 dark:text-neutral-400">
          {mode === 'later'
            ? 'No tracks are currently waiting in Later.'
            : 'All available untagged tracks have been reviewed in this scope.'}
        </p>
      {/if}

      <div class="mt-6 flex flex-wrap items-center justify-center gap-2">
        {#if laterCount > 0 && mode === 'fresh'}
          <button
            type="button"
            onclick={() => onModeChange('later')}
            class="rounded-lg bg-amber-600 px-4 py-2 text-sm font-medium text-white hover:bg-amber-500"
          >
            Revisit later ({laterCount})
          </button>
        {/if}
        {#if freshCount > 0 && mode === 'later'}
          <button
            type="button"
            onclick={() => onModeChange('fresh')}
            class="rounded-lg bg-amber-600 px-4 py-2 text-sm font-medium text-white hover:bg-amber-500"
          >
            Review fresh ({freshCount})
          </button>
        {/if}
        <button
          type="button"
          onclick={onReturnToLibrary}
          class="rounded-lg border border-neutral-300 px-4 py-2 text-sm font-medium dark:border-neutral-700"
        >
          Return to Library
        </button>
      </div>
    </div>
  {:else}
    <!-- Centered swipe card -->
    <article
      aria-label={`Current track: ${trackDisplayTitle(currentTrack)}`}
      onpointerdown={handleCardPointerDown}
      onpointermove={handleCardPointerMove}
      onpointerup={handleCardPointerUp}
      onpointercancel={handleCardPointerUp}
      style={`transform: translateX(${dragOffsetX}px) rotate(${dragOffsetX * 0.02}deg);`}
      class={`relative cursor-grab rounded-2xl border border-neutral-200 bg-white p-5 shadow-sm active:cursor-grabbing motion-reduce:transform-none motion-reduce:transition-none dark:border-neutral-800 dark:bg-neutral-900 ${dragActive ? '' : 'transition-transform'}`}
    >
      <div class="flex items-start gap-4">
        {#if trackArtworkUrl(artworkBaseUrl, currentTrack)}
          <img
            src={trackArtworkUrl(artworkBaseUrl, currentTrack)}
            alt="Album artwork"
            decoding="async"
            class="h-16 w-16 shrink-0 rounded-lg border border-neutral-200 object-cover dark:border-neutral-800"
          />
        {/if}
        <div class="min-w-0 flex-1">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0 flex-1">
              <h2 class="truncate text-lg font-semibold tracking-tight">
                {trackDisplayTitle(currentTrack)}
              </h2>
              <p class="truncate text-sm text-neutral-600 dark:text-neutral-400">
                {currentTrack.artist ?? 'Unknown artist'}
              </p>
              <p class="mt-1 text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
                {currentTrack.format} · {formatDuration(currentTrack.durationSecs)} · Swipe card left
                or right for Later
              </p>
            </div>
            <div class="flex shrink-0 flex-col items-end gap-1.5" data-no-swipe="true">
              <div class="flex items-center gap-1.5">
                <button
                  type="button"
                  onclick={() => void handleOpenSoundCloudSearch()}
                  title="Search this track on SoundCloud in browser"
                  class="inline-flex items-center gap-1 rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800"
                >
                  <ArrowSquareOut size={13} aria-hidden="true" />
                  SoundCloud
                </button>
                <button
                  type="button"
                  disabled={isBusy || !canLookupMetadata}
                  onclick={() => (isMetadataOpen = true)}
                  title="Look up this track on MusicBrainz"
                  class="inline-flex items-center gap-1 rounded-lg border border-amber-500/40 bg-amber-500/10 px-2.5 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-40 dark:text-amber-200"
                >
                  <MagnifyingGlass size={13} aria-hidden="true" />
                  MusicBrainz
                </button>
              </div>
              {#if onSyncSoundCloud}
                <form
                  onsubmit={(event) => {
                    event.preventDefault();
                    void handleSyncSoundCloudSubmit();
                  }}
                  ondragover={(event) => {
                    event.preventDefault();
                    isDropActive = true;
                  }}
                  ondragleave={() => (isDropActive = false)}
                  ondrop={handleSoundCloudDrop}
                  class={`flex w-56 items-center gap-1.5 rounded-lg border border-dashed px-2 py-1 text-2xs transition-colors ${
                    isDropActive
                      ? 'border-amber-500 bg-amber-500/10'
                      : 'border-neutral-300 bg-neutral-50/70 dark:border-neutral-700 dark:bg-neutral-950/40'
                  }`}
                >
                  <label for="swipe-soundcloud-url" class="sr-only">SoundCloud track URL</label>
                  <input
                    id="swipe-soundcloud-url"
                    type="url"
                    bind:value={soundCloudUrl}
                    disabled={isSyncingSoundCloud || isBusy}
                    placeholder="Drop SoundCloud link…"
                    class="min-w-0 flex-1 bg-transparent text-2xs outline-none placeholder:text-neutral-500 dark:placeholder:text-neutral-400"
                  />
                  <button
                    type="submit"
                    disabled={!soundCloudUrl.trim() || isSyncingSoundCloud || isBusy}
                    class="shrink-0 rounded bg-amber-600 px-2 py-0.5 text-2xs font-medium text-white hover:bg-amber-500 disabled:opacity-40"
                  >
                    {isSyncingSoundCloud ? '…' : 'Sync'}
                  </button>
                </form>
              {/if}
            </div>
          </div>
        </div>
      </div>

      <div class="mt-5">
        {#if !externalPlayer}
          <audio
            bind:this={localAudioEl}
            preload="metadata"
            onloadedmetadata={() => localPlayer?.handleLoadedMetadata()}
            ontimeupdate={() => localPlayer?.handleTimeUpdate()}
            onended={() => localPlayer?.handleEnded()}
            onerror={() => localPlayer?.handleAudioError()}
          ></audio>
        {/if}
        <WaveformPlayer
          bind:this={waveformPlayer}
          player={activePlayer}
          trackId={currentTrack.id}
          durationHint={currentTrack.durationSecs}
          autoPlayRequested={keepPlayingNext}
          onPlaybackStateChange={(playing) => (keepPlayingNext = playing)}
          onSkipRequested={() => void handleDefer()}
        />
      </div>
    </article>

    <!-- Fixed action buttons below card -->
    <div class="space-y-2.5">
      <div class="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4">
        {#each activePinnedGenres as genre, index (genre.id)}
          <button
            type="button"
            disabled={actionLock || isBusy}
            onclick={() => void handleAssign(genre.id)}
            class="flex items-center justify-between gap-2 rounded-xl border border-neutral-300 bg-white px-3 py-2.5 text-left text-sm font-medium hover:border-amber-500 hover:bg-amber-500/5 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:bg-neutral-900 dark:hover:border-amber-500"
          >
            <span class="truncate">{genreDisplayLabel(genre)}</span>
            {#if shortcutLabel(index)}
              <kbd
                class="shrink-0 rounded bg-neutral-100 px-1.5 py-0.5 text-2xs font-normal text-neutral-500 dark:bg-neutral-800 dark:text-neutral-400"
              >
                {shortcutLabel(index)}
              </kbd>
            {/if}
          </button>
        {/each}
      </div>

      <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (isPickerOpen = true)}
            class="rounded-lg border border-neutral-300 bg-white px-3 py-2 font-medium dark:border-neutral-700 dark:bg-neutral-900"
          >
            All genres (G)
          </button>
          <button
            type="button"
            aria-label="Pins"
            title="Edit pinned genre buttons"
            onclick={() => (isPinEditorOpen = !isPinEditorOpen)}
            class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-600 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            <PushPin size={15} aria-hidden="true" />
          </button>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            disabled={actionLock || isBusy}
            aria-label="Move to Trash"
            title="Move this song to the OS Trash"
            onclick={() => {
              if (currentTrack) pendingTrashTrack = currentTrack;
            }}
            class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-red-300 text-red-700 hover:bg-red-50 disabled:opacity-40 dark:border-red-900/60 dark:text-red-300 dark:hover:bg-red-950/40"
          >
            <Trash size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            disabled={!snapshot.undoLabel || actionLock || isBusy}
            aria-label="Undo"
            title={snapshot.undoLabel ? `Undo: ${snapshot.undoLabel}` : 'Nothing to undo'}
            onclick={() => void handleUndoClick()}
            class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 disabled:opacity-40 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            <ArrowCounterClockwise size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            disabled={actionLock || isBusy}
            onclick={() => void handleDefer()}
            class="rounded-lg border border-amber-500/50 bg-amber-500/10 px-3.5 py-2 font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
          >
            Later (→)
          </button>
        </div>
      </div>

      {#if lastActionFeedback}
        <p
          role="status"
          aria-live="polite"
          class="text-center text-xs text-neutral-500 dark:text-neutral-400"
        >
          {lastActionFeedback}
        </p>
      {/if}
    </div>
  {/if}
</div>

{#if pendingTrashTrack}
  <Modal
    title="Move song to Trash?"
    titleId="trash-confirm-title"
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
        disabled={actionLock || isBusy}
        onclick={() => void handleConfirmTrash()}
        class="rounded-lg bg-red-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
      >
        Move to Trash
      </button>
    {/snippet}
  </Modal>
{/if}

{#if isPinEditorOpen}
  <PinEditorModal
    genres={snapshot.genres}
    pinnedGenreIds={snapshot.pinnedGenreIds}
    maxPins={MAX_PINNED_GENRES}
    onSave={handleSavePinnedGenres}
    onClose={() => (isPinEditorOpen = false)}
  />
{/if}

{#if isMetadataOpen && currentTrack && onSuggestMetadata && onSaveMetadata && onAddSourceLink && onRemoveSourceLink && onLookupMusicBrainz}
  <MetadataWorkbenchModal
    track={currentTrack}
    {isBusy}
    autoLookupMusicBrainz={true}
    {onSuggestMetadata}
    {onSaveMetadata}
    {onAddSourceLink}
    {onRemoveSourceLink}
    {onLookupMusicBrainz}
    onClose={() => (isMetadataOpen = false)}
  />
{/if}

{#if isPickerOpen}
  <Modal
    title="Assign genre"
    titleId="assign-genre-title"
    maxWidth="max-w-md"
    onClose={() => {
      isPickerOpen = false;
      pickerSearch = '';
    }}
  >
    <label for="swipe-genre-search" class="sr-only">Search genres</label>
    <input
      id="swipe-genre-search"
      type="search"
      bind:value={pickerSearch}
      placeholder="Type to search genres…"
      class="w-full rounded-lg border border-neutral-300 bg-transparent px-3 py-2 text-sm dark:border-neutral-700"
    />
    <ul class="mt-3 max-h-64 divide-y divide-neutral-200 overflow-y-auto dark:divide-neutral-800">
      {#each filteredPickerGenres as g (g.id)}
        <li>
          <button
            type="button"
            onclick={() => void handleAssign(g.id)}
            class="flex w-full items-center justify-between px-2 py-2 text-left text-sm hover:bg-neutral-100 dark:hover:bg-neutral-800"
          >
            <span>{g.fullPath}</span>
            <span class="text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
              {g.inclusiveCount}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  </Modal>
{/if}
