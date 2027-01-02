<script lang="ts" generics="T">
  import { untrack, type Snippet } from 'svelte';
  import DataTable from './DataTable.svelte';

  interface Props {
    items: readonly T[];
    getKey: (item: T, index: number) => string | number;
    colCount: number;
    ariaLabel: string;
    header: Snippet;
    row: Snippet<[item: T, index: number, rowHeight: number]>;
    empty?: Snippet | undefined;
    rowHeight?: number | undefined;
    headerHeight?: number | undefined;
    overscan?: number | undefined;
    virtualizeThreshold?: number | undefined;
    defaultViewportHeight?: number | undefined;
    activeKey?: string | number | null | undefined;
    containerClass?: string | undefined;
    tableClass?: string | undefined;
    theadClass?: string | undefined;
    tbodyClass?: string | undefined;
    focusable?: boolean | undefined;
    onkeydown?: ((event: KeyboardEvent) => void) | undefined;
  }

  let {
    items,
    getKey,
    colCount,
    ariaLabel,
    header,
    row: renderRow,
    empty,
    rowHeight = 36,
    headerHeight = 32,
    overscan = 12,
    virtualizeThreshold = 80,
    defaultViewportHeight = 720,
    activeKey = null,
    containerClass,
    tableClass,
    theadClass,
    tbodyClass,
    focusable = false,
    onkeydown,
  }: Props = $props();

  let containerEl = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(0);

  const isVirtualized = $derived(items.length > virtualizeThreshold);
  const effectiveViewport = $derived(viewportHeight > 0 ? viewportHeight : defaultViewportHeight);
  const startIndex = $derived(
    isVirtualized ? Math.max(0, Math.floor(scrollTop / rowHeight) - overscan) : 0,
  );
  const endIndex = $derived(
    isVirtualized
      ? Math.min(items.length, Math.ceil((scrollTop + effectiveViewport) / rowHeight) + overscan)
      : items.length,
  );
  const visibleItems = $derived(isVirtualized ? items.slice(startIndex, endIndex) : items);
  const topSpacerHeight = $derived(startIndex * rowHeight);
  const bottomSpacerHeight = $derived(Math.max(0, items.length - endIndex) * rowHeight);

  $effect(() => {
    const el = containerEl;
    if (!el) return;
    viewportHeight = el.clientHeight;
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      viewportHeight = el.clientHeight;
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
    };
  });

  // Clamp scrollTop when the filtered list shrinks below the current scroll offset.
  $effect(() => {
    const totalHeight = items.length * rowHeight;
    const view = effectiveViewport;
    const maxScrollTop = Math.max(0, totalHeight - Math.max(0, view - headerHeight));
    if (scrollTop > maxScrollTop) {
      scrollTop = maxScrollTop;
      if (containerEl) {
        containerEl.scrollTop = maxScrollTop;
      }
    }
  });

  // Scroll the active item into view when activeKey changes without snapping back during manual scroll.
  $effect(() => {
    const targetKey = activeKey;
    if (targetKey === null) return;
    const idx = untrack(() => items.findIndex((item, i) => getKey(item, i) === targetKey));
    if (idx < 0) return;
    const currentScroll = untrack(() => scrollTop);
    const bodyViewport = Math.max(rowHeight, untrack(() => effectiveViewport) - headerHeight);
    const rowTop = idx * rowHeight;
    const rowBottom = rowTop + rowHeight;
    let nextScroll = currentScroll;
    if (rowTop < currentScroll) {
      nextScroll = rowTop;
    } else if (rowBottom > currentScroll + bodyViewport) {
      nextScroll = rowBottom - bodyViewport;
    }
    if (nextScroll !== currentScroll) {
      scrollTop = nextScroll;
      if (containerEl) {
        containerEl.scrollTop = nextScroll;
      }
    }
  });

  function handleScroll(event: Event) {
    scrollTop = (event.currentTarget as HTMLDivElement).scrollTop;
  }
</script>

<DataTable
  items={visibleItems}
  getKey={(item, localIdx) => getKey(item, startIndex + localIdx)}
  totalRowCount={items.length}
  {ariaLabel}
  {header}
  {empty}
  bind:containerEl
  {containerClass}
  {tableClass}
  {theadClass}
  {tbodyClass}
  {focusable}
  onscroll={handleScroll}
  {onkeydown}
>
  {#snippet beforeRows()}
    {#if isVirtualized && topSpacerHeight > 0}
      <tr aria-hidden="true" data-testid="virtual-spacer-top">
        <td colspan={colCount} class="border-0 p-0" style={`height: ${topSpacerHeight}px;`}></td>
      </tr>
    {/if}
  {/snippet}

  {#snippet row(item, localIdx)}
    {@render renderRow(item, startIndex + localIdx, rowHeight)}
  {/snippet}

  {#snippet afterRows()}
    {#if isVirtualized && bottomSpacerHeight > 0}
      <tr aria-hidden="true" data-testid="virtual-spacer-bottom">
        <td colspan={colCount} class="border-0 p-0" style={`height: ${bottomSpacerHeight}px;`}></td>
      </tr>
    {/if}
  {/snippet}
</DataTable>
