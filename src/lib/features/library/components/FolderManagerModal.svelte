<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity';
  import Modal from '$lib/ui/Modal.svelte';
  import type {
    ImpactPreview,
    ImportRoot,
    WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import ImpactPreviewModal from '$lib/features/workspace/components/ImpactPreviewModal.svelte';
  import { pathBasename } from '$lib/features/workspace/state/helpers';

  interface Props {
    snapshot: WorkspaceSnapshot;
    isBusy: boolean;
    onImportDialog: () => void;
    onImportPath: (path: string) => void;
    onRescan: () => void;
    onPreviewRemoveRoot: (rootId: string) => Promise<ImpactPreview | null>;
    onRemoveRoot: (rootId: string) => Promise<void>;
    onClose: () => void;
  }

  let {
    snapshot,
    isBusy,
    onImportDialog,
    onImportPath,
    onRescan,
    onPreviewRemoveRoot,
    onRemoveRoot,
    onClose,
  }: Props = $props();

  let manualPath = $state('');
  let pendingRemove = $state<{ root: ImportRoot; preview: ImpactPreview } | null>(null);

  const rootRows = $derived.by(() => {
    const counts = new SvelteMap<string, { total: number; unavailable: number }>();
    for (const track of snapshot.tracks) {
      const entry = counts.get(track.rootId) ?? { total: 0, unavailable: 0 };
      entry.total += 1;
      if (track.availability.status !== 'available') {
        entry.unavailable += 1;
      }
      counts.set(track.rootId, entry);
    }
    return snapshot.roots.map((root) => {
      const stats = counts.get(root.id) ?? { total: 0, unavailable: 0 };
      return { root, total: stats.total, unavailable: stats.unavailable };
    });
  });

  function handlePathSubmit(event: SubmitEvent) {
    event.preventDefault();
    const trimmed = manualPath.trim();
    if (!trimmed) return;
    onImportPath(trimmed);
    manualPath = '';
  }

  async function openRemovePreview(root: ImportRoot) {
    const preview = await onPreviewRemoveRoot(root.id);
    if (!preview) return;
    pendingRemove = { root, preview };
  }
</script>

<Modal
  title="Folder Manager"
  subtitle="Removing a folder only removes its entries from Gordium. Source audio files are never modified or deleted."
  titleId="folder-manager-title"
  maxWidth="max-w-xl"
  {onClose}
>
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      disabled={isBusy}
      onclick={onImportDialog}
      class="rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
    >
      Import folder
    </button>
    {#if snapshot.roots.length > 0}
      <button
        type="button"
        disabled={isBusy}
        onclick={onRescan}
        class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Rescan all
      </button>
    {/if}
  </div>

  <form onsubmit={handlePathSubmit} class="mt-3 flex items-center gap-2">
    <label for="folder-manager-path" class="sr-only">Add folder path</label>
    <input
      id="folder-manager-path"
      type="text"
      bind:value={manualPath}
      placeholder="/path/to/music/folder"
      class="min-w-0 flex-1 rounded-lg border border-neutral-300 bg-transparent px-3 py-1.5 text-xs focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700"
    />
    <button
      type="submit"
      disabled={isBusy || !manualPath.trim()}
      class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
    >
      Add path
    </button>
  </form>

  {#if rootRows.length === 0}
    <div
      class="mt-4 rounded-lg border border-dashed border-neutral-300 p-6 text-center text-xs text-neutral-500 dark:border-neutral-800 dark:text-neutral-400"
    >
      No folders imported yet.
    </div>
  {:else}
    <ul
      class="mt-4 divide-y divide-neutral-200 overflow-y-auto rounded-lg border border-neutral-200 dark:divide-neutral-800 dark:border-neutral-800"
    >
      {#each rootRows as row (row.root.id)}
        <li class="flex items-center justify-between gap-3 px-3.5 py-2.5 text-sm">
          <div class="min-w-0 flex-1">
            <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
              {pathBasename(row.root.path)}
            </div>
            <div class="truncate text-2xs text-neutral-500 dark:text-neutral-400">
              {row.root.path}
            </div>
            <div class="mt-0.5 text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
              {row.total} track{row.total === 1 ? '' : 's'}
              {#if row.unavailable > 0}
                · <span class="text-red-600 dark:text-red-400">
                  {row.unavailable} unavailable
                </span>
              {/if}
            </div>
          </div>
          <button
            type="button"
            disabled={isBusy}
            onclick={() => void openRemovePreview(row.root)}
            class="shrink-0 rounded-md border border-red-300 px-2.5 py-1 text-xs font-medium text-red-700 hover:bg-red-50 disabled:opacity-50 dark:border-red-900/60 dark:text-red-300 dark:hover:bg-red-950/40"
          >
            Remove
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</Modal>

{#if pendingRemove}
  <ImpactPreviewModal
    preview={pendingRemove.preview}
    confirmLabel="Remove folder"
    {isBusy}
    onCancel={() => (pendingRemove = null)}
    onConfirm={() => {
      const target = pendingRemove;
      pendingRemove = null;
      if (target) {
        void onRemoveRoot(target.root.id);
      }
    }}
  />
{/if}
