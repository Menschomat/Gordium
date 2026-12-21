<script lang="ts">
  import LockSimple from 'phosphor-svelte/lib/LockSimple';
  import PushPin from 'phosphor-svelte/lib/PushPin';
  import X from 'phosphor-svelte/lib/X';
  import { SvelteMap } from 'svelte/reactivity';
  import type { GenreView } from '$lib/features/workspace/api/workspace';
  import Modal from '$lib/ui/Modal.svelte';

  interface Props {
    genres: GenreView[];
    pinnedGenreIds: string[];
    maxPins: number;
    onSave: (genreIds: string[]) => Promise<void> | void;
    onClose: () => void;
  }

  let { genres, pinnedGenreIds, maxPins, onSave, onClose }: Props = $props();

  const initialIds = $derived(pinnedGenreIds.slice(0, maxPins));
  let draftIds = $state<string[]>([]);
  let search = $state('');
  let saving = $state(false);
  let initialized = false;

  $effect(() => {
    if (!initialized) {
      draftIds = [...initialIds];
      initialized = true;
    }
  });

  const genreById = $derived.by(() => {
    const map = new SvelteMap<string, GenreView>();
    for (const g of genres) {
      map.set(g.id, g);
    }
    return map;
  });

  const pinnedGenres = $derived(
    draftIds.map((id) => genreById.get(id)).filter((g): g is GenreView => Boolean(g)),
  );

  const isFull = $derived(draftIds.length >= maxPins);

  const filteredGenres = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return genres;
    return genres.filter(
      (g) => g.name.toLowerCase().includes(q) || g.fullPath.toLowerCase().includes(q),
    );
  });

  const isDirty = $derived.by(() => {
    if (draftIds.length !== initialIds.length) return true;
    return draftIds.some((id, idx) => id !== initialIds[idx]);
  });

  function slotLabel(index: number): string {
    if (index < 9) return String(index + 1);
    if (index === 9) return '0';
    return `#${index + 1}`;
  }

  function removePin(genreId: string) {
    draftIds = draftIds.filter((id) => id !== genreId);
  }

  function togglePin(genreId: string) {
    if (draftIds.includes(genreId)) {
      removePin(genreId);
      return;
    }
    if (draftIds.length >= maxPins) return;
    draftIds = [...draftIds, genreId];
  }

  function clearAll() {
    draftIds = [];
  }

  async function handleSave() {
    if (saving) return;
    saving = true;
    try {
      await onSave([...draftIds]);
    } finally {
      saving = false;
    }
  }
</script>

<Modal title="Pinned genre buttons" titleId="pin-editor-title" maxWidth="max-w-lg" {onClose}>
  <div class="space-y-3">
    <!-- Status row -->
    <div class="flex items-center justify-between gap-2 text-xs">
      <span
        class={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 font-medium tabular-nums ${
          isFull
            ? 'bg-amber-500/15 text-amber-800 dark:text-amber-200'
            : 'bg-neutral-100 text-neutral-700 dark:bg-neutral-800 dark:text-neutral-300'
        }`}
      >
        {#if isFull}
          <LockSimple size={12} aria-hidden="true" />
        {:else}
          <PushPin size={12} aria-hidden="true" />
        {/if}
        {draftIds.length} / {maxPins} pinned
      </span>

      {#if draftIds.length > 0}
        <button
          type="button"
          onclick={clearAll}
          class="text-neutral-500 underline-offset-2 hover:text-neutral-800 hover:underline dark:text-neutral-400 dark:hover:text-neutral-200"
        >
          Clear all
        </button>
      {/if}
    </div>

    {#if isFull}
      <p
        role="status"
        class="flex items-center gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-900 dark:text-amber-200"
      >
        <LockSimple size={14} class="shrink-0" aria-hidden="true" />
        <span>Maximum of {maxPins} genres pinned. Remove one below to select another.</span>
      </p>
    {/if}

    <!-- Selected pins tray -->
    <div
      class="rounded-xl border border-neutral-200 bg-neutral-50 p-2.5 dark:border-neutral-800 dark:bg-neutral-950/60"
    >
      {#if pinnedGenres.length === 0}
        <p class="py-1 text-center text-xs text-neutral-500 dark:text-neutral-400">
          No genres pinned yet — pick up to {maxPins} below.
        </p>
      {:else}
        <div class="flex flex-wrap gap-1.5">
          {#each pinnedGenres as genre, index (genre.id)}
            <span
              class="inline-flex max-w-full items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 py-1 pr-1 pl-2 text-xs font-medium text-neutral-900 dark:text-neutral-100"
            >
              <kbd
                class="rounded bg-white/80 px-1 py-0.5 text-2xs font-normal text-neutral-600 tabular-nums dark:bg-neutral-900 dark:text-neutral-300"
              >
                {slotLabel(index)}
              </kbd>
              <span class="truncate">{genre.name}</span>
              <button
                type="button"
                aria-label={`Unpin ${genre.name}`}
                title={`Unpin ${genre.name}`}
                onclick={() => removePin(genre.id)}
                class="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded text-neutral-500 hover:bg-neutral-200/80 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
              >
                <X size={11} aria-hidden="true" />
              </button>
            </span>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Search -->
    <label for="pin-editor-search" class="sr-only">Search genres</label>
    <input
      id="pin-editor-search"
      type="search"
      bind:value={search}
      placeholder="Search genres…"
      class="w-full rounded-lg border border-neutral-300 bg-transparent px-3 py-2 text-sm dark:border-neutral-700"
    />

    <!-- Selectable genre list (locked at capacity, no checkboxes) -->
    <ul class="max-h-64 space-y-1 overflow-y-auto pr-0.5 text-sm">
      {#each filteredGenres as g (g.id)}
        <li>
          <button
            type="button"
            aria-pressed={draftIds.includes(g.id)}
            disabled={!draftIds.includes(g.id) && isFull}
            onclick={() => togglePin(g.id)}
            class={`flex w-full items-center justify-between gap-2 rounded-lg border px-3 py-2 text-left transition-colors ${
              draftIds.includes(g.id)
                ? 'border-amber-500/60 bg-amber-500/10 text-neutral-900 hover:bg-amber-500/15 dark:text-neutral-100'
                : isFull
                  ? 'cursor-not-allowed border-neutral-200 bg-transparent text-neutral-400 opacity-40 dark:border-neutral-800 dark:text-neutral-500'
                  : 'border-neutral-200 bg-white text-neutral-800 hover:border-neutral-400 hover:bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:border-neutral-600 dark:hover:bg-neutral-800'
            }`}
          >
            <span class="min-w-0 truncate">{g.fullPath}</span>
            {#if draftIds.includes(g.id)}
              <span
                class="inline-flex shrink-0 items-center gap-1 text-xs font-medium text-amber-700 dark:text-amber-300"
              >
                <kbd
                  class="rounded bg-white/80 px-1.5 py-0.5 text-2xs font-normal tabular-nums dark:bg-neutral-900"
                >
                  {slotLabel(draftIds.indexOf(g.id))}
                </kbd>
                Pinned
              </span>
            {:else if isFull}
              <span class="inline-flex shrink-0 items-center gap-1 text-xs">
                <LockSimple size={12} aria-hidden="true" />
                Locked
              </span>
            {:else}
              <span class="shrink-0 text-xs text-neutral-500 dark:text-neutral-400">Pin</span>
            {/if}
          </button>
        </li>
      {:else}
        <li class="py-6 text-center text-xs text-neutral-500 dark:text-neutral-400">
          No matching genres
        </li>
      {/each}
    </ul>
  </div>

  {#snippet footer()}
    <button
      type="button"
      onclick={onClose}
      class="rounded-lg border border-neutral-300 px-3.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
    >
      Cancel
    </button>
    <button
      type="button"
      disabled={saving || !isDirty}
      onclick={() => void handleSave()}
      class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
    >
      Save pins
    </button>
  {/snippet}
</Modal>
