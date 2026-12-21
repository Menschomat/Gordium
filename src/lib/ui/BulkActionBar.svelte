<script lang="ts">
  import type { Snippet } from 'svelte';

  export interface BulkActionItem {
    id: string;
    label: string;
    title?: string;
    tone?: 'neutral' | 'primary' | 'amber' | 'danger';
    disabled?: boolean;
    onclick: () => void;
  }

  interface Props {
    label: string;
    sublabel?: string | null;
    selectedCount?: number;
    totalCount?: number;
    onSelectAll?: () => void;
    onClearSelection?: () => void;
    leading?: Snippet;
    actions: BulkActionItem[];
  }

  let {
    label,
    sublabel = null,
    selectedCount = 0,
    totalCount = 0,
    onSelectAll,
    onClearSelection,
    leading,
    actions,
  }: Props = $props();

  const toneClasses: Record<NonNullable<BulkActionItem['tone']>, string> = {
    neutral:
      'border border-neutral-300 bg-white text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-200 dark:hover:bg-neutral-800',
    primary: 'bg-amber-600 text-white hover:bg-amber-500',
    amber:
      'bg-amber-600/15 text-amber-800 ring-1 ring-amber-500/40 hover:bg-amber-600/25 dark:text-amber-200',
    danger:
      'bg-red-600/15 text-red-700 ring-1 ring-red-500/40 hover:bg-red-600/25 dark:text-red-300',
  };
</script>

<div
  role="region"
  aria-label={`${label} actions`}
  class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-neutral-200 bg-neutral-50/90 px-3 py-2 text-xs dark:border-neutral-800 dark:bg-neutral-900/90"
>
  <div class="flex min-w-0 flex-wrap items-center gap-2">
    <span class="font-medium text-neutral-900 dark:text-neutral-100">{label}</span>
    {#if sublabel}
      <span class="text-neutral-500 dark:text-neutral-400">{sublabel}</span>
    {/if}
    {#if leading}
      {@render leading()}
    {/if}
  </div>

  <div class="flex flex-wrap items-center gap-1.5">
    {#if onSelectAll && totalCount > 0 && selectedCount < totalCount}
      <button
        type="button"
        onclick={onSelectAll}
        class="rounded-md border border-neutral-300 px-2 py-1 font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Select all
      </button>
    {/if}
    {#if onClearSelection && selectedCount > 0}
      <button
        type="button"
        onclick={onClearSelection}
        class="rounded-md border border-neutral-300 px-2 py-1 font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Clear
      </button>
    {/if}
    {#each actions as action (action.id)}
      <button
        type="button"
        disabled={action.disabled}
        title={action.title}
        onclick={action.onclick}
        class={`rounded-md px-2.5 py-1 font-medium whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-45 ${toneClasses[action.tone ?? 'neutral']}`}
      >
        {action.label}
      </button>
    {/each}
  </div>
</div>
