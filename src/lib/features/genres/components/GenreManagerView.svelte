<script lang="ts">
  import ArrowElbowDownRight from 'phosphor-svelte/lib/ArrowElbowDownRight';
  import GitMerge from 'phosphor-svelte/lib/GitMerge';
  import PencilSimple from 'phosphor-svelte/lib/PencilSimple';
  import Trash from 'phosphor-svelte/lib/Trash';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import {
    type GenreRule,
    type GenreView,
    type ImpactPreview,
    type ResolutionRequest,
    type ReviewGroupView,
    type RuleKind,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import { genreDisplayLabel, trackDisplayTitle } from '$lib/features/workspace/state/helpers';
  import ImpactPreviewModal from '$lib/features/workspace/components/ImpactPreviewModal.svelte';

  interface Props {
    snapshot: WorkspaceSnapshot;
    isBusy: boolean;
    onSeedExamples: () => void;
    onCreateGenre: (name: string, parentId: string | null) => Promise<void>;
    onRenameGenre: (genreId: string, newName: string) => Promise<void>;
    onMoveGenre: (
      genreId: string,
      newParentId: string | null,
      newIndex: number | null,
    ) => Promise<void>;
    onPreviewMerge: (sourceId: string, targetId: string) => Promise<ImpactPreview | null>;
    onMergeGenre: (sourceId: string, targetId: string) => Promise<void>;
    onPreviewDelete: (genreId: string, reassignTo: string | null) => Promise<ImpactPreview | null>;
    onDeleteGenre: (genreId: string, reassignTo: string | null) => Promise<void>;
    onPreviewResolution: (req: ResolutionRequest) => Promise<ImpactPreview | null>;
    onApplyResolution: (req: ResolutionRequest) => Promise<void>;
    onUpdateRule: (
      ruleId: string,
      sourceValue: string,
      targetGenreId: string,
      kind: RuleKind,
    ) => Promise<void>;
    onDeleteRule: (ruleId: string) => Promise<void>;
    onInspectGenreInLibrary: (genreId: string) => void;
    onGoToSwipe: () => void;
  }

  let {
    snapshot,
    isBusy,
    onSeedExamples,
    onCreateGenre,
    onRenameGenre,
    onMoveGenre,
    onPreviewMerge,
    onMergeGenre,
    onPreviewDelete,
    onDeleteGenre,
    onPreviewResolution,
    onApplyResolution,
    onUpdateRule,
    onDeleteRule,
    onInspectGenreInLibrary,
    onGoToSwipe,
  }: Props = $props();

  let subSection = $state<'tree' | 'review' | 'rules'>('tree');
  let treeSearch = $state('');
  let newGenreName = $state('');
  let newGenreParentId = $state('');
  let draggingGenreId = $state<string | null>(null);

  // Inline genre editor states
  let renamingId = $state<string | null>(null);
  let renameDraft = $state('');
  let movingId = $state<string | null>(null);
  let moveParentDraft = $state('');
  let mergeSourceId = $state<string | null>(null);
  let mergeTargetId = $state('');
  let deleteSourceId = $state<string | null>(null);
  let deleteReassignId = $state('');

  // Pending impact modal
  let pendingModal = $state<{
    preview: ImpactPreview;
    confirmLabel: string;
    execute: () => Promise<void>;
  } | null>(null);

  // Review queue state
  let activeGroupKey = $state<string | null>(null);
  const deferredGroupKeys = new SvelteSet<string>();
  const selectedTrackIds = new SvelteSet<string>();
  let addNameDraft = $state('');
  let addParentDraft = $state('');
  let assignGenreDraft = $state('');
  let rememberKind = $state<'none' | RuleKind>('none');
  let reviewGenreFilter = $state('');

  // Rule edit state
  let editingRuleId = $state<string | null>(null);
  let ruleSourceDraft = $state('');
  let ruleTargetDraft = $state('');
  let ruleKindDraft = $state<RuleKind>('alias');

  const genreById = $derived(new Map<string, GenreView>(snapshot.genres.map((g) => [g.id, g])));
  const trackById = $derived(new Map(snapshot.tracks.map((t) => [t.id, t])));

  interface FlatTreeRow {
    genre: GenreView;
    depth: number;
  }

  const orderedTreeRows = $derived.by((): FlatTreeRow[] => {
    const query = treeSearch.trim().toLowerCase();
    const childrenByParent = new SvelteMap<string | null, GenreView[]>();
    for (const g of snapshot.genres) {
      const list = childrenByParent.get(g.parentId) ?? [];
      list.push(g);
      childrenByParent.set(g.parentId, list);
    }
    const rows: FlatTreeRow[] = [];
    const visit = (parentId: string | null, depth: number) => {
      const kids = (childrenByParent.get(parentId) ?? []).slice().sort((a, b) => {
        if (a.sortOrder !== b.sortOrder) return a.sortOrder - b.sortOrder;
        return a.name.toLowerCase().localeCompare(b.name.toLowerCase());
      });
      for (const kid of kids) {
        if (
          !query ||
          kid.name.toLowerCase().includes(query) ||
          kid.fullPath.toLowerCase().includes(query)
        ) {
          rows.push({ genre: kid, depth });
        }
        visit(kid.id, depth + 1);
      }
    };
    visit(null, 0);
    return rows;
  });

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

  async function handleAddGenre(event: SubmitEvent) {
    event.preventDefault();
    const name = newGenreName.trim();
    if (!name) return;
    await onCreateGenre(name, newGenreParentId || null);
    newGenreName = '';
    newGenreParentId = '';
  }

  function handleRenameSubmit(genreId: string) {
    const next = renameDraft.trim();
    if (!next) return;
    const genre = genreById.get(genreId);
    if (!genre || genre.name === next) {
      renamingId = null;
      return;
    }
    const affectedTracks = snapshot.tracks.filter((t) => t.approvedGenreId === genreId);
    const warnings: string[] = [];
    if (affectedTracks.length > 0) {
      warnings.push(
        `Embedded ID3/standard genre tags on ${affectedTracks.length} approved track(s) will be updated in place to "${next}" (reversible with Undo).`,
      );
    }
    pendingModal = {
      preview: {
        title: `Rename "${genre.name}" to "${next}"`,
        affectedTrackCount: affectedTracks.length,
        affectedTrackNames: affectedTracks.slice(0, 12).map((t) => t.title ?? t.filename),
        affectedChildCount: 0,
        affectedRuleCount: 0,
        affectedPinCount: 0,
        newlyMatchedTrackCount: 0,
        conflictWarnings: warnings,
      },
      confirmLabel: 'Rename & update tags',
      execute: async () => {
        await onRenameGenre(genreId, next);
        renamingId = null;
      },
    };
  }

  async function handleMoveSubmit(genreId: string) {
    await onMoveGenre(genreId, moveParentDraft || null, null);
    movingId = null;
  }

  async function handleDropOnGenre(targetGenreId: string | null) {
    if (!draggingGenreId || draggingGenreId === targetGenreId) {
      draggingGenreId = null;
      return;
    }
    const sourceId = draggingGenreId;
    draggingGenreId = null;
    await onMoveGenre(sourceId, targetGenreId, null);
  }

  async function openMergePreview(sourceId: string) {
    if (!mergeTargetId) return;
    const preview = await onPreviewMerge(sourceId, mergeTargetId);
    if (!preview) return;
    const target = mergeTargetId;
    pendingModal = {
      preview,
      confirmLabel: 'Merge genres',
      execute: async () => {
        await onMergeGenre(sourceId, target);
        mergeSourceId = null;
        mergeTargetId = '';
      },
    };
  }

  async function openDeletePreview(sourceId: string) {
    const dest = deleteReassignId || null;
    const preview = await onPreviewDelete(sourceId, dest);
    if (!preview) return;
    pendingModal = {
      preview,
      confirmLabel: dest ? 'Reassign & remove' : 'Remove genre',
      execute: async () => {
        await onDeleteGenre(sourceId, dest);
        deleteSourceId = null;
        deleteReassignId = '';
      },
    };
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
    pendingModal = {
      preview,
      confirmLabel: 'Add & assign',
      execute: async () => {
        await onApplyResolution(req);
        activeGroupKey = null;
      },
    };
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
    pendingModal = {
      preview,
      confirmLabel: 'Assign tracks',
      execute: async () => {
        await onApplyResolution(req);
        activeGroupKey = null;
      },
    };
  }

  function decideLater(groupKey: string) {
    deferredGroupKeys.add(groupKey);
    activeGroupKey = null;
  }

  function startEditRule(rule: GenreRule) {
    editingRuleId = rule.id;
    ruleSourceDraft = rule.sourceValue;
    ruleTargetDraft = rule.targetGenreId;
    ruleKindDraft = rule.kind;
  }

  async function saveEditRule() {
    if (!editingRuleId) return;
    await onUpdateRule(editingRuleId, ruleSourceDraft, ruleTargetDraft, ruleKindDraft);
    editingRuleId = null;
  }
</script>

<div class="flex h-full flex-col gap-4">
  <!-- Section tabs -->
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div
      class="inline-flex rounded-lg border border-neutral-200 bg-neutral-100 p-0.5 dark:border-neutral-800 dark:bg-neutral-900"
      role="tablist"
      aria-label="Genre Manager sections"
    >
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'tree'}
        onclick={() => (subSection = 'tree')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'tree'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Taxonomy ({snapshot.genres.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'review'}
        onclick={() => (subSection = 'review')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'review'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Review queue
        {#if snapshot.reviewGroups.length > 0}
          <span
            class="ml-1 rounded-full bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-800 tabular-nums dark:text-amber-200"
          >
            {snapshot.reviewGroups.length}
          </span>
        {/if}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'rules'}
        onclick={() => (subSection = 'rules')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'rules'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Rules ({snapshot.rules.length})
      </button>
    </div>

    <div class="flex items-center gap-3 text-xs text-neutral-500 dark:text-neutral-400">
      <button
        type="button"
        onclick={onGoToSwipe}
        class="hover:text-neutral-900 dark:hover:text-neutral-100"
      >
        Missing: <strong class="tabular-nums">{snapshot.counts.missingFresh}</strong> fresh
        {#if snapshot.counts.missingLater > 0}
          · <span class="tabular-nums">{snapshot.counts.missingLater}</span> later
        {/if}
      </button>
      <span>
        Unrecognized / conflict:
        <strong class="text-amber-700 tabular-nums dark:text-amber-300">
          {snapshot.counts.unrecognized + snapshot.counts.conflict}
        </strong>
      </span>
    </div>
  </div>

  {#if subSection === 'tree'}
    <form
      onsubmit={handleAddGenre}
      class="flex flex-wrap items-center gap-2 rounded-xl border border-neutral-200 bg-white p-3 dark:border-neutral-800 dark:bg-neutral-900"
    >
      <label for="new-genre-name" class="sr-only">New genre name</label>
      <input
        id="new-genre-name"
        type="text"
        bind:value={newGenreName}
        placeholder={snapshot.genres.length === 0
          ? 'Add first genre (e.g. House)'
          : 'New genre name'}
        class="min-w-44 flex-1 rounded-lg border border-neutral-300 bg-transparent px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700"
      />
      {#if snapshot.genres.length > 0}
        <label for="new-genre-parent" class="sr-only">Parent genre</label>
        <select
          id="new-genre-parent"
          bind:value={newGenreParentId}
          class="rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
        >
          <option value="">Top level</option>
          {#each snapshot.genres as g (g.id)}
            <option value={g.id}>{g.fullPath}</option>
          {/each}
        </select>
      {/if}
      <button
        type="submit"
        disabled={isBusy || !newGenreName.trim()}
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
      >
        {snapshot.genres.length === 0 ? 'Add first genre' : 'Add genre'}
      </button>
      {#if snapshot.genres.length === 0}
        <button
          type="button"
          disabled={isBusy}
          onclick={onSeedExamples}
          class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          Add examples (House, Techno, Breaks)
        </button>
      {/if}
    </form>

    {#if snapshot.genres.length === 0}
      <div
        class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-10 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
      >
        <h2 class="text-base font-medium">Your genre tree is empty</h2>
        <p class="mt-1 max-w-md text-sm text-neutral-500 dark:text-neutral-400">
          Gordium never invents genres from imported tags automatically. Add your first genre above
          or start from optional examples.
        </p>
      </div>
    {:else}
      <div class="flex items-center gap-2">
        <label for="genre-tree-search" class="sr-only">Search genres</label>
        <input
          id="genre-tree-search"
          type="search"
          bind:value={treeSearch}
          placeholder="Search genres…"
          class="w-full max-w-xs rounded-lg border border-neutral-300 bg-white px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700 dark:bg-neutral-900"
        />
        <span
          class="ml-auto rounded border border-dashed border-neutral-300 px-2.5 py-1 text-[11px] text-neutral-500 dark:border-neutral-700"
          role="region"
          aria-label="Drop genre here to move to top level"
          ondragover={(e) => e.preventDefault()}
          ondrop={(e) => {
            e.preventDefault();
            void handleDropOnGenre(null);
          }}
        >
          Drop here for top level
        </span>
      </div>

      <ul
        class="min-h-0 flex-1 divide-y divide-neutral-200/80 overflow-y-auto rounded-xl border border-neutral-200 bg-white dark:divide-neutral-800/80 dark:border-neutral-800 dark:bg-neutral-900"
      >
        {#each orderedTreeRows as row (row.genre.id)}
          <li
            draggable="true"
            ondragstart={() => (draggingGenreId = row.genre.id)}
            ondragend={() => (draggingGenreId = null)}
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => {
              e.preventDefault();
              void handleDropOnGenre(row.genre.id);
            }}
            class="flex flex-wrap items-center gap-2 px-3 py-2 text-sm hover:bg-neutral-50 dark:hover:bg-neutral-800/40"
            style={`padding-left: ${0.75 + row.depth * 1.25}rem;`}
          >
            {#if renamingId === row.genre.id}
              <input
                type="text"
                aria-label="Rename genre"
                bind:value={renameDraft}
                class="rounded border border-neutral-300 bg-transparent px-2 py-1 text-sm dark:border-neutral-700"
              />
              <button
                type="button"
                onclick={() => void handleRenameSubmit(row.genre.id)}
                class="rounded bg-amber-600 px-2 py-1 text-xs text-white"
              >
                Save
              </button>
              <button
                type="button"
                onclick={() => (renamingId = null)}
                class="rounded border border-neutral-300 px-2 py-1 text-xs dark:border-neutral-700"
              >
                Cancel
              </button>
            {:else}
              <button
                type="button"
                onclick={() => onInspectGenreInLibrary(row.genre.id)}
                class="font-medium text-neutral-900 hover:underline dark:text-neutral-100"
              >
                {genreDisplayLabel(row.genre)}
              </button>
              <span class="text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
                {row.genre.directCount} direct · {row.genre.inclusiveCount} total
              </span>

              <div class="ml-auto flex items-center gap-1 text-xs">
                <button
                  type="button"
                  aria-label="Rename"
                  title={`Rename "${row.genre.name}"`}
                  onclick={() => {
                    renamingId = row.genre.id;
                    renameDraft = row.genre.name;
                  }}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-neutral-300 text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                >
                  <PencilSimple size={14} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  aria-label="Move to"
                  title={`Move "${row.genre.name}" to another parent`}
                  onclick={() => {
                    movingId = movingId === row.genre.id ? null : row.genre.id;
                    moveParentDraft = row.genre.parentId ?? '';
                  }}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-neutral-300 text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                >
                  <ArrowElbowDownRight size={14} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  aria-label="Merge"
                  title={`Merge "${row.genre.name}" into another genre`}
                  onclick={() => {
                    mergeSourceId = mergeSourceId === row.genre.id ? null : row.genre.id;
                    mergeTargetId = '';
                  }}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-neutral-300 text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                >
                  <GitMerge size={14} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  aria-label="Remove"
                  title={`Remove "${row.genre.name}"`}
                  onclick={() => {
                    deleteSourceId = deleteSourceId === row.genre.id ? null : row.genre.id;
                    deleteReassignId = '';
                  }}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-red-300 text-red-700 hover:bg-red-50 dark:border-red-900/60 dark:text-red-300 dark:hover:bg-red-950/40"
                >
                  <Trash size={14} aria-hidden="true" />
                </button>
              </div>
            {/if}

            {#if movingId === row.genre.id}
              <div class="mt-1 flex w-full items-center gap-2 text-xs">
                <select
                  aria-label="Destination parent"
                  bind:value={moveParentDraft}
                  class="rounded border border-neutral-300 bg-white px-2 py-1 dark:border-neutral-700 dark:bg-neutral-900"
                >
                  <option value="">Top level</option>
                  {#each snapshot.genres.filter((x) => x.id !== row.genre.id) as opt (opt.id)}
                    <option value={opt.id}>{opt.fullPath}</option>
                  {/each}
                </select>
                <button
                  type="button"
                  onclick={() => void handleMoveSubmit(row.genre.id)}
                  class="rounded bg-neutral-900 px-2.5 py-1 text-white dark:bg-neutral-100 dark:text-neutral-950"
                >
                  Move
                </button>
              </div>
            {/if}

            {#if mergeSourceId === row.genre.id}
              <div class="mt-1 flex w-full items-center gap-2 text-xs">
                <select
                  aria-label="Merge target genre"
                  bind:value={mergeTargetId}
                  class="rounded border border-neutral-300 bg-white px-2 py-1 dark:border-neutral-700 dark:bg-neutral-900"
                >
                  <option value="">Select target…</option>
                  {#each snapshot.genres.filter((x) => x.id !== row.genre.id) as opt (opt.id)}
                    <option value={opt.id}>{opt.fullPath}</option>
                  {/each}
                </select>
                <button
                  type="button"
                  disabled={!mergeTargetId}
                  onclick={() => void openMergePreview(row.genre.id)}
                  class="rounded bg-amber-600 px-2.5 py-1 text-white disabled:opacity-50"
                >
                  Preview merge
                </button>
              </div>
            {/if}

            {#if deleteSourceId === row.genre.id}
              <div class="mt-1 flex w-full items-center gap-2 text-xs">
                <select
                  aria-label="Reassign tracks before removal"
                  bind:value={deleteReassignId}
                  class="rounded border border-neutral-300 bg-white px-2 py-1 dark:border-neutral-700 dark:bg-neutral-900"
                >
                  <option value="">Return tracks to unresolved</option>
                  {#each snapshot.genres.filter((x) => x.id !== row.genre.id) as opt (opt.id)}
                    <option value={opt.id}>Reassign to {opt.fullPath}</option>
                  {/each}
                </select>
                <button
                  type="button"
                  onclick={() => void openDeletePreview(row.genre.id)}
                  class="rounded bg-red-600 px-2.5 py-1 text-white"
                >
                  Preview removal
                </button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {:else if subSection === 'review'}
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
        <!-- Group list -->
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
                  <div class="mt-0.5 text-[11px] text-neutral-500 dark:text-neutral-400">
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

        <!-- Resolution panel -->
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

            <!-- Action 1: Add as new genre -->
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
                  class="rounded-md border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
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

            <!-- Action 2: Assign to existing -->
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
                  class="min-w-40 flex-1 rounded-md border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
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
                  <input
                    type="radio"
                    bind:group={rememberKind}
                    value="none"
                    class="accent-amber-600"
                  />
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

            <!-- Action 3: Decide later -->
            <div class="flex items-center justify-between">
              <button
                type="button"
                onclick={() => decideLater(activeGroup.key)}
                class="rounded-md border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
              >
                Decide later
              </button>
              <span class="text-xs text-neutral-500 tabular-nums">
                {selectedTrackIds.size} of {activeGroup.trackIds.length} selected
              </span>
            </div>

            <!-- Expandable tracks -->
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
              <ul
                class="max-h-48 divide-y divide-neutral-200 overflow-y-auto dark:divide-neutral-800"
              >
                {#each activeGroup.trackIds as tid (tid)}
                  {#if trackById.get(tid)}
                    <li class="flex items-center gap-2 px-3 py-2 text-xs">
                      <input
                        type="checkbox"
                        checked={selectedTrackIds.has(tid)}
                        onchange={() => toggleTrackSelection(tid)}
                        class="accent-amber-600"
                      />
                      <span class="min-w-0 flex-1 truncate font-medium">
                        {trackDisplayTitle(trackById.get(tid)!)}
                      </span>
                      <span class="truncate text-neutral-500">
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
  {:else}
    <!-- Rules panel -->
    {#if snapshot.rules.length === 0}
      <div
        class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-10 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
      >
        <h2 class="text-base font-medium">No saved mapping rules</h2>
        <p class="mt-1 max-w-md text-sm text-neutral-500 dark:text-neutral-400">
          When resolving an unrecognized tag, you can optionally remember it as a spelling alias or
          broad mapping for future imports.
        </p>
      </div>
    {:else}
      <ul
        class="min-h-0 flex-1 divide-y divide-neutral-200 overflow-y-auto rounded-xl border border-neutral-200 bg-white dark:divide-neutral-800 dark:border-neutral-800 dark:bg-neutral-900"
      >
        {#each snapshot.rules as rule (rule.id)}
          <li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
            {#if editingRuleId === rule.id}
              <input
                type="text"
                bind:value={ruleSourceDraft}
                class="rounded border border-neutral-300 bg-transparent px-2 py-1 text-xs dark:border-neutral-700"
              />
              <select
                bind:value={ruleTargetDraft}
                class="rounded border border-neutral-300 bg-white px-2 py-1 text-xs dark:border-neutral-700 dark:bg-neutral-900"
              >
                {#each snapshot.genres as g (g.id)}
                  <option value={g.id}>{g.fullPath}</option>
                {/each}
              </select>
              <select
                bind:value={ruleKindDraft}
                class="rounded border border-neutral-300 bg-white px-2 py-1 text-xs dark:border-neutral-700 dark:bg-neutral-900"
              >
                <option value="alias">Spelling alias</option>
                <option value="broad_mapping">Broad mapping</option>
              </select>
              <button
                type="button"
                onclick={() => void saveEditRule()}
                class="rounded bg-amber-600 px-2.5 py-1 text-xs text-white"
              >
                Save
              </button>
              <button
                type="button"
                onclick={() => (editingRuleId = null)}
                class="rounded border border-neutral-300 px-2.5 py-1 text-xs dark:border-neutral-700"
              >
                Cancel
              </button>
            {:else}
              <span class="font-medium">“{rule.sourceValue}”</span>
              <span class="text-neutral-400">→</span>
              <span class="font-medium">
                {genreById.get(rule.targetGenreId)?.fullPath ?? 'Unknown'}
              </span>
              <span
                class="rounded bg-neutral-100 px-1.5 py-0.5 text-[11px] text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
              >
                {rule.kind === 'alias' ? 'Spelling alias' : 'Broad mapping'}
              </span>
              <div class="ml-auto flex items-center gap-1 text-xs">
                <button
                  type="button"
                  aria-label="Edit"
                  title="Edit rule"
                  onclick={() => startEditRule(rule)}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-neutral-300 text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
                >
                  <PencilSimple size={14} aria-hidden="true" />
                </button>
                <button
                  type="button"
                  aria-label="Remove"
                  title="Remove rule"
                  onclick={() => void onDeleteRule(rule.id)}
                  class="inline-flex h-7 w-7 items-center justify-center rounded border border-red-300 text-red-700 hover:bg-red-50 dark:border-red-900/60 dark:text-red-300 dark:hover:bg-red-950/40"
                >
                  <Trash size={14} aria-hidden="true" />
                </button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

{#if pendingModal}
  <ImpactPreviewModal
    preview={pendingModal.preview}
    confirmLabel={pendingModal.confirmLabel}
    {isBusy}
    onCancel={() => (pendingModal = null)}
    onConfirm={() => {
      const modal = pendingModal;
      pendingModal = null;
      if (modal) {
        void modal.execute();
      }
    }}
  />
{/if}
