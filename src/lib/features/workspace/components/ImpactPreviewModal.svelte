<script lang="ts">
  import type { ImpactPreview } from '$lib/features/workspace/api/workspace';

  interface Props {
    preview: ImpactPreview;
    confirmLabel?: string;
    isBusy?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let { preview, confirmLabel = 'Apply', isBusy = false, onConfirm, onCancel }: Props = $props();

  const hasBlockers = $derived(preview.conflictWarnings.length > 0);
</script>

<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
  role="dialog"
  aria-modal="true"
  aria-labelledby="impact-preview-title"
>
  <div
    class="w-full max-w-lg rounded-xl border border-neutral-200 bg-white p-5 shadow-xl dark:border-neutral-800 dark:bg-neutral-900"
  >
    <h3
      id="impact-preview-title"
      class="text-base font-semibold text-neutral-900 dark:text-neutral-100"
    >
      {preview.title}
    </h3>

    <dl class="mt-4 grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
      <div class="rounded-lg bg-neutral-100 px-3 py-2 dark:bg-neutral-800/80">
        <dt class="text-xs text-neutral-500 dark:text-neutral-400">Tracks affected</dt>
        <dd class="mt-0.5 font-semibold tabular-nums">{preview.affectedTrackCount}</dd>
      </div>
      {#if preview.newlyMatchedTrackCount > 0}
        <div class="rounded-lg bg-amber-500/10 px-3 py-2">
          <dt class="text-xs text-amber-700 dark:text-amber-300">Newly matched</dt>
          <dd class="mt-0.5 font-semibold text-amber-800 tabular-nums dark:text-amber-200">
            {preview.newlyMatchedTrackCount}
          </dd>
        </div>
      {/if}
      {#if preview.affectedChildCount > 0}
        <div class="rounded-lg bg-neutral-100 px-3 py-2 dark:bg-neutral-800/80">
          <dt class="text-xs text-neutral-500 dark:text-neutral-400">Child genres</dt>
          <dd class="mt-0.5 font-semibold tabular-nums">{preview.affectedChildCount}</dd>
        </div>
      {/if}
      {#if preview.affectedRuleCount > 0}
        <div class="rounded-lg bg-neutral-100 px-3 py-2 dark:bg-neutral-800/80">
          <dt class="text-xs text-neutral-500 dark:text-neutral-400">Rules affected</dt>
          <dd class="mt-0.5 font-semibold tabular-nums">{preview.affectedRuleCount}</dd>
        </div>
      {/if}
      {#if preview.affectedPinCount > 0}
        <div class="rounded-lg bg-neutral-100 px-3 py-2 dark:bg-neutral-800/80">
          <dt class="text-xs text-neutral-500 dark:text-neutral-400">Pinned buttons</dt>
          <dd class="mt-0.5 font-semibold tabular-nums">{preview.affectedPinCount}</dd>
        </div>
      {/if}
    </dl>

    {#if preview.affectedTrackNames.length > 0}
      <div class="mt-4">
        <p class="text-xs font-medium text-neutral-500 dark:text-neutral-400">
          Sample affected tracks
        </p>
        <ul
          class="mt-1.5 max-h-36 space-y-1 overflow-y-auto rounded-lg border border-neutral-200 px-3 py-2 text-xs text-neutral-700 dark:border-neutral-800 dark:text-neutral-300"
        >
          {#each preview.affectedTrackNames as name (name)}
            <li class="truncate">{name}</li>
          {/each}
          {#if preview.affectedTrackCount > preview.affectedTrackNames.length}
            <li class="text-neutral-500 dark:text-neutral-400">
              +{preview.affectedTrackCount - preview.affectedTrackNames.length} more
            </li>
          {/if}
        </ul>
      </div>
    {/if}

    {#if hasBlockers}
      <div
        role="alert"
        class="mt-4 space-y-1 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2.5 text-xs text-amber-800 dark:text-amber-200"
      >
        {#each preview.conflictWarnings as warning (warning)}
          <p>{warning}</p>
        {/each}
      </div>
    {/if}

    <p class="mt-3 text-xs text-neutral-500 dark:text-neutral-400">
      Source audio files are never modified. This change is undoable.
    </p>

    <div class="mt-5 flex items-center justify-end gap-2">
      <button
        type="button"
        disabled={isBusy}
        onclick={onCancel}
        class="rounded-lg border border-neutral-300 px-3.5 py-2 text-sm font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
      >
        Cancel
      </button>
      <button
        type="button"
        disabled={isBusy}
        onclick={onConfirm}
        class="rounded-lg bg-amber-600 px-3.5 py-2 text-sm font-medium text-white hover:bg-amber-500 focus-visible:ring-2 focus-visible:ring-amber-400 focus-visible:outline-none disabled:opacity-50"
      >
        {isBusy ? 'Applying…' : confirmLabel}
      </button>
    </div>
  </div>
</div>
