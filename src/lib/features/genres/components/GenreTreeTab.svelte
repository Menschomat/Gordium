<script lang="ts">
  import ArrowElbowDownRight from 'phosphor-svelte/lib/ArrowElbowDownRight';
  import GitMerge from 'phosphor-svelte/lib/GitMerge';
  import PencilSimple from 'phosphor-svelte/lib/PencilSimple';
  import Trash from 'phosphor-svelte/lib/Trash';
  import { SvelteMap } from 'svelte/reactivity';
  import type {
    GenreView,
    ImpactPreview,
    WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import { genreDisplayLabel } from '$lib/features/workspace/state/helpers';

  interface PendingModalRequest {
    preview: ImpactPreview;
    confirmLabel: string;
    execute: () => Promise<void>;
  }

  interface FlatTreeRow {
    genre: GenreView;
    depth: number;
  }

  interface Props {
    snapshot: WorkspaceSnapshot;
    genreById: Map<string, GenreView>;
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
    onInspectGenreInLibrary: (genreId: string) => void;
    onRequestModal: (modal: PendingModalRequest) => void;
  }

  let {
    snapshot,
    genreById,
    isBusy,
    onSeedExamples,
    onCreateGenre,
    onRenameGenre,
    onMoveGenre,
    onPreviewMerge,
    onMergeGenre,
    onPreviewDelete,
    onDeleteGenre,
    onInspectGenreInLibrary,
    onRequestModal,
  }: Props = $props();

  let treeSearch = $state('');
  let newGenreName = $state('');
  let newGenreParentId = $state('');
  let draggingGenreId = $state<string | null>(null);

  let renamingId = $state<string | null>(null);
  let renameDraft = $state('');
  let movingId = $state<string | null>(null);
  let moveParentDraft = $state('');
  let mergeSourceId = $state<string | null>(null);
  let mergeTargetId = $state('');
  let deleteSourceId = $state<string | null>(null);
  let deleteReassignId = $state('');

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
    onRequestModal({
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
    });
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
    onRequestModal({
      preview,
      confirmLabel: 'Merge genres',
      execute: async () => {
        await onMergeGenre(sourceId, target);
        mergeSourceId = null;
        mergeTargetId = '';
      },
    });
  }

  async function openDeletePreview(sourceId: string) {
    const dest = deleteReassignId || null;
    const preview = await onPreviewDelete(sourceId, dest);
    if (!preview) return;
    onRequestModal({
      preview,
      confirmLabel: dest ? 'Reassign & remove' : 'Remove genre',
      execute: async () => {
        await onDeleteGenre(sourceId, dest);
        deleteSourceId = null;
        deleteReassignId = '';
      },
    });
  }
</script>

<form
  onsubmit={handleAddGenre}
  class="flex flex-wrap items-center gap-2 rounded-xl border border-neutral-200 bg-white p-3 dark:border-neutral-800 dark:bg-neutral-900"
>
  <label for="new-genre-name" class="sr-only">New genre name</label>
  <input
    id="new-genre-name"
    type="text"
    bind:value={newGenreName}
    placeholder={snapshot.genres.length === 0 ? 'Add first genre (e.g. House)' : 'New genre name'}
    class="min-w-44 flex-1 rounded-lg border border-neutral-300 bg-transparent px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700"
  />
  {#if snapshot.genres.length > 0}
    <label for="new-genre-parent" class="sr-only">Parent genre</label>
    <select id="new-genre-parent" bind:value={newGenreParentId} class="py-1.5 text-sm">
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
      Gordium never invents genres from imported tags automatically. Add your first genre above or
      start from optional examples.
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
      class="ml-auto rounded border border-dashed border-neutral-300 px-2.5 py-1 text-2xs text-neutral-500 dark:border-neutral-700 dark:text-neutral-400"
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
            <select aria-label="Destination parent" bind:value={moveParentDraft} class="py-1">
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
            <select aria-label="Merge target genre" bind:value={mergeTargetId} class="py-1">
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
              class="py-1"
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
