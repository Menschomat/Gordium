<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';

  interface Props {
    items: readonly T[];
    getKey: (item: T, index: number) => string | number;
    ariaLabel: string;
    header: Snippet;
    row: Snippet<[item: T, index: number]>;
    empty?: Snippet | undefined;
    beforeRows?: Snippet | undefined;
    afterRows?: Snippet | undefined;
    totalRowCount?: number | undefined;
    containerEl?: HTMLDivElement | null | undefined;
    containerClass?: string | undefined;
    tableClass?: string | undefined;
    theadClass?: string | undefined;
    tbodyClass?: string | undefined;
    focusable?: boolean | undefined;
    onscroll?: ((event: Event) => void) | undefined;
    onkeydown?: ((event: KeyboardEvent) => void) | undefined;
  }

  let {
    items,
    getKey,
    ariaLabel,
    header,
    row,
    empty,
    beforeRows,
    afterRows,
    totalRowCount,
    containerEl = $bindable(null),
    containerClass = 'min-h-0 flex-1',
    tableClass = 'text-sm whitespace-nowrap',
    theadClass = 'bg-neutral-50 text-xs dark:bg-neutral-950/95',
    tbodyClass = '',
    focusable = false,
    onscroll,
    onkeydown,
  }: Props = $props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
<div
  bind:this={containerEl}
  {onscroll}
  {onkeydown}
  role="region"
  aria-label={ariaLabel}
  tabindex={focusable ? 0 : undefined}
  class={`overflow-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900 ${
    focusable ? 'focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none' : ''
  } ${containerClass}`}
>
  <table
    aria-rowcount={totalRowCount ?? items.length}
    class={`w-full border-collapse text-left ${tableClass}`}
  >
    <thead
      class={`sticky top-0 z-10 border-b border-neutral-200 font-medium text-neutral-500 dark:border-neutral-800 dark:text-neutral-400 ${theadClass}`}
    >
      {@render header()}
    </thead>
    <tbody class={`divide-y divide-neutral-200/80 dark:divide-neutral-800/80 ${tbodyClass}`}>
      {#if items.length === 0 && empty}
        {@render empty()}
      {:else}
        {@render beforeRows?.()}
        {#each items as item, index (getKey(item, index))}
          {@render row(item, index)}
        {/each}
        {@render afterRows?.()}
      {/if}
    </tbody>
  </table>
</div>
