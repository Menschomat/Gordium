<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import type {
    GenreView,
    ImpactPreview,
    ResolutionRequest,
    ResolvedTrackView,
    ReviewGroupView,
    RuleKind,
    WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import { trackDisplayTitle } from '$lib/features/workspace/state/helpers';

  interface PendingModalRequest {
    preview: ImpactPreview;
    confirmLabel: string;
    execute: () => Promise<void>;
  }

  interface Props {
    snapshot: WorkspaceSnapshot;
    genreById: Map<string, GenreView>;
    trackById: Map<string, ResolvedTrackView>;
    isBusy: boolean;
    onPreviewResolution: (req: ResolutionRequest) => Promise<ImpactPreview | null>;
    onApplyResolution: (req: ResolutionRequest) => Promise<void>;
    onRequestModal: (modal: PendingModalRequest) => void;
  }

  let {
    snapshot,
    genreById,
    trackById,
    isBusy,
    onPreviewResolution,
    onApplyResolution,
    onRequestModal,
  }: Props = $props();

  let activeGroupKey = $state<string | null>(null);
  const deferredGroupKeys = new SvelteSet<string>();
  const selectedTrackIds = new SvelteSet<string>();
  let addNameDraft = $state('');
  let addParentDraft = $state('');
  let assignGenreDraft = $state('');
  let rememberKind = $state<'none' | RuleKind>('none');
  let reviewGenreFilter = $state('');

  const visibleReviewGroups = $derived(
    snapshot.reviewGroups.filter((g) => !deferredGroupKeys.has(g.key)),
  );

  const activeGroup = $derived(
    visibleReviewGroups.find((g) => g.key === activeGroupKey) ?? visibleReviewGroups[0] ?? null,
  );

  const filteredReviewGenreOptions = $derived.by(() => {
    const q = reviewGenreFilter.trim().toLowerCase();
    if (!q) return snapshot.genres;
    return snapshot.genres.filter(
      (g) => g.name.toLowerCase().includes(q) || g.fullPath.toLowerCase().includes(q),
    );
  });

  function selectReviewGroup(group: ReviewGroupView) {
    activeGroupKey = group.key;
    selectedTrackIds.clear();
    for (const id of group.trackIds) {
      selectedTrackIds.add(id);
    }
    addNameDraft = group.displayValue;
    addParentDraft = group.suggestedParentIds[0] ?? '';
    assignGenreDraft =
      group.suggestedParentIds[0] ?? group.candidateGenreIds[0] ?? snapshot.genres[0]?.id ?? '';
    rememberKind = 'none';
    reviewGenreFilter = '';
  }

  $effect(() => {
    if (activeGroup && activeGroup.key !== activeGroupKey) {
      selectReviewGroup(activeGroup);
    }
  });

  function toggleTrackSelection(trackId: string) {
    if (selectedTrackIds.has(trackId)) {
      selectedTrackIds.delete(trackId);
    } else {
      selectedTrackIds.add(trackId);
    }
  }

  function toggleAllGroupTracks(group: ReviewGroupView) {
    if (selectedTrackIds.size === group.trackIds.length) {
      selectedTrackIds.clear();
    } else {
      selectedTrackIds.clear();
      for (const id of group.trackIds) {
        selectedTrackIds.add(id);
      }
    }
  }

  async function previewAddUnderParent(group: ReviewGroupView) {
    const ids = Array.from(selectedTrackIds);
    const req: ResolutionRequest = {
      groupKey: group.key,
      trackIds: ids,
      decision: {
        action: 'add_genre',
        name: addNameDraft.trim(),
        parentId: addParentDraft || null,
      },
    };
    const preview = await onPreviewResolution(req);
    if (!preview) return;
    onRequestModal({
      preview,
      confirmLabel: 'Add & assign',
      execute: async () => {
        await onApplyResolution(req);
        activeGroupKey = null;
      },
    });
  }

  async function previewAssignExisting(group: ReviewGroupView) {
    if (!assignGenreDraft) return;
    const ids = Array.from(selectedTrackIds);
    const req: ResolutionRequest = {
      groupKey: group.key,
      trackIds: ids,
      decision: {
        action: 'assign_existing',
        genreId: assignGenreDraft,
        rememberRule: rememberKind === 'none' ? null : rememberKind,
      },
    };
    const preview = await onPreviewResolution(req);
    if (!preview) return;
    onRequestModal({
      preview,
      confirmLabel: 'Assign tracks',
      execute: async () => {
        await onApplyResolution(req);
        activeGroupKey = null;
      },
    });
  }

  function decideLater(groupKey: string) {
    deferredGroupKeys.add(groupKey);
    activeGroupKey = null;
  }
</script>

{#if visibleReviewGroups.length === 0}
  <div
    class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-10 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
  >
    <h2 class="text-base font-medium">Review queue is clear</h2>
    <p class="mt-1 max-w-md text-sm text-neutral-500 dark:text-neutral-400">
      {#if deferredGroupKeys.size > 0}
        {deferredGroupKeys.size} group(s) were skipped for later in this session.
      {:else}
        No unrecognized or conflicting genre tags remain. Tracks with empty tags belong in Genre
        Swipe.
      {/if}
    </p>
    {#if deferredGroupKeys.size > 0}
      <button
        type="button"
        onclick={() => deferredGroupKeys.clear()}
        class="mt-3 rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium dark:border-neutral-700"
      >
        Show deferred groups
      </button>
    {/if}
  </div>
{:else}
  <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 md:grid-cols-12">
    <ul
      class="divide-y divide-neutral-200 overflow-y-auto rounded-xl border border-neutral-200 bg-white md:col-span-4 dark:divide-neutral-800 dark:border-neutral-800 dark:bg-neutral-900"
    >
      {#each visibleReviewGroups as group (group.key)}
        <li>
          <button
            type="button"
            onclick={() => selectReviewGroup(group)}
            class={`flex w-full items-start justify-between gap-2 px-3 py-2.5 text-left text-sm ${
              activeGroup?.key === group.key
                ? 'bg-amber-500/10 text-neutral-950 dark:text-neutral-50'
                : 'hover:bg-neutral-50 dark:hover:bg-neutral-800/40'
            }`}
          >
            <div class="min-w-0">
              <div class="truncate font-medium">{group.displayValue}</div>
              <div class="mt-0.5 text-2xs text-neutral-500 dark:text-neutral-400">
                {group.kind === 'conflict' ? 'Conflict' : 'Not in your genres'}
                {#if group.rawVariants.length > 1}
                  · {group.rawVariants.length} variants
                {/if}
              </div>
            </div>
            <span
              class="rounded-full bg-amber-500/15 px-2 py-0.5 text-xs font-semibold text-amber-800 tabular-nums dark:text-amber-200"
            >
              {group.count}
            </span>
          </button>
        </li>
      {/each}
    </ul>

    {#if activeGroup}
      <div
        class="flex min-h-0 flex-col gap-4 overflow-y-auto rounded-xl border border-neutral-200 bg-white p-4 md:col-span-8 dark:border-neutral-800 dark:bg-neutral-900"
      >
        <div>
          <h3 class="text-base font-semibold">
            {#if activeGroup.kind === 'conflict'}
              Conflict for “{activeGroup.displayValue}”
            {:else}
              “{activeGroup.displayValue}” is not in your genres.
            {/if}
          </h3>
          {#if activeGroup.conflictReason}
            <p class="mt-1 text-xs text-amber-700 dark:text-amber-300">
              {activeGroup.conflictReason}
            </p>
          {/if}
          {#if activeGroup.rawVariants.length > 1}
            <p class="mt-1 text-xs text-neutral-500 dark:text-neutral-400">
              Raw variants: {activeGroup.rawVariants.join(' · ')}
            </p>
          {/if}
          {#if activeGroup.suggestedParentIds.length > 0}
            <p class="mt-1 text-xs text-neutral-600 dark:text-neutral-300">
              Possible parent suggestion (never automatic):
              {#each activeGroup.suggestedParentIds as pid (pid)}
                {#if genreById.get(pid)}
                  <span
                    class="ml-1 rounded bg-neutral-100 px-1.5 py-0.5 font-medium dark:bg-neutral-800"
                  >
                    {genreById.get(pid)?.fullPath}
                  </span>
                {/if}
              {/each}
            </p>
          {/if}
        </div>

        <div class="rounded-lg border border-neutral-200 p-3 dark:border-neutral-800">
          <div class="text-xs font-medium text-neutral-700 dark:text-neutral-300">
            1. Add new genre under a parent
          </div>
          <div class="mt-2 flex flex-wrap items-center gap-2">
            <input
              type="text"
              aria-label="New genre name for resolution"
              bind:value={addNameDraft}
              class="min-w-40 flex-1 rounded-md border border-neutral-300 bg-transparent px-2.5 py-1.5 text-sm dark:border-neutral-700"
            />
            <select
              aria-label="Parent destination"
              bind:value={addParentDraft}
              class="py-1.5 text-sm"
            >
              <option value="">Top level</option>
              {#each snapshot.genres as g (g.id)}
                <option value={g.id}>{g.fullPath}</option>
              {/each}
            </select>
            <button
              type="button"
              disabled={isBusy || !addNameDraft.trim() || selectedTrackIds.size === 0}
              onclick={() => void previewAddUnderParent(activeGroup)}
              class="rounded-md bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
            >
              Preview & add
            </button>
          </div>
        </div>

        <div class="rounded-lg border border-neutral-200 p-3 dark:border-neutral-800">
          <div class="text-xs font-medium text-neutral-700 dark:text-neutral-300">
            2. Assign to an existing genre (broader category)
          </div>
          <div class="mt-2 flex flex-wrap items-center gap-2">
            <input
              type="search"
              aria-label="Filter destination genres"
              bind:value={reviewGenreFilter}
              placeholder="Filter genres…"
              class="w-36 rounded-md border border-neutral-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-neutral-700"
            />
            <select
              aria-label="Existing destination genre"
              bind:value={assignGenreDraft}
              class="min-w-40 flex-1 py-1.5 text-sm"
            >
              <option value="">Choose genre…</option>
              {#each filteredReviewGenreOptions as g (g.id)}
                <option value={g.id}>{g.fullPath}</option>
              {/each}
            </select>
            <button
              type="button"
              disabled={isBusy || !assignGenreDraft || selectedTrackIds.size === 0}
              onclick={() => void previewAssignExisting(activeGroup)}
              class="rounded-md bg-neutral-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-neutral-800 disabled:opacity-50 dark:bg-neutral-100 dark:text-neutral-950"
            >
              Preview & assign
            </button>
          </div>
          <div
            class="mt-2 flex flex-wrap items-center gap-3 text-xs text-neutral-600 dark:text-neutral-400"
          >
            <span>Remember for future imports (off by default):</span>
            <label class="inline-flex items-center gap-1">
              <input type="radio" bind:group={rememberKind} value="none" class="accent-amber-600" />
              No
            </label>
            <label class="inline-flex items-center gap-1">
              <input
                type="radio"
                bind:group={rememberKind}
                value="alias"
                class="accent-amber-600"
              />
              Spelling alias
            </label>
            <label class="inline-flex items-center gap-1">
              <input
                type="radio"
                bind:group={rememberKind}
                value="broad_mapping"
                class="accent-amber-600"
              />
              Broad mapping
            </label>
          </div>
        </div>

        <div class="flex items-center justify-between">
          <button
            type="button"
            onclick={() => decideLater(activeGroup.key)}
            class="rounded-md border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            Decide later
          </button>
          <span class="text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
            {selectedTrackIds.size} of {activeGroup.trackIds.length} selected
          </span>
        </div>

        <div class="rounded-lg border border-neutral-200 dark:border-neutral-800">
          <div
            class="flex items-center justify-between border-b border-neutral-200 px-3 py-2 text-xs dark:border-neutral-800"
          >
            <label class="inline-flex cursor-pointer items-center gap-2 font-medium">
              <input
                type="checkbox"
                checked={selectedTrackIds.size === activeGroup.trackIds.length}
                onchange={() => toggleAllGroupTracks(activeGroup)}
                class="accent-amber-600"
              />
              Select all tracks in group
            </label>
          </div>
          <ul class="max-h-48 divide-y divide-neutral-200 overflow-y-auto dark:divide-neutral-800">
            {#each activeGroup.trackIds as tid (tid)}
              {#if trackById.get(tid)}
                <li class="flex items-center gap-2 px-3 py-2 text-xs">
                  <input
                    type="checkbox"
                    aria-label={`Select ${trackDisplayTitle(trackById.get(tid)!)}`}
                    checked={selectedTrackIds.has(tid)}
                    onchange={() => toggleTrackSelection(tid)}
                    class="accent-amber-600"
                  />
                  <span class="min-w-0 flex-1 truncate font-medium">
                    {trackDisplayTitle(trackById.get(tid)!)}
                  </span>
                  <span class="truncate text-neutral-500 dark:text-neutral-400">
                    {trackById.get(tid)?.originalGenres.join('; ')}
                  </span>
                </li>
              {/if}
            {/each}
          </ul>
        </div>
      </div>
    {/if}
  </div>
{/if}
