import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';
import VirtualTable from './VirtualTable.svelte';

interface RowItem {
  id: string;
  label: string;
}

function makeItems(count: number): RowItem[] {
  return Array.from({ length: count }, (_, i) => ({
    id: `item-${i}`,
    label: `Item ${i}`,
  }));
}

const headerSnippet = createRawSnippet(() => ({
  render: () => '<tr><th>Label</th></tr>',
}));

const rowSnippet = createRawSnippet<[item: RowItem, index: number, rowHeight: number]>(
  (getItem, getIndex, getRowHeight) => ({
    render: () => {
      const item = getItem();
      const index = getIndex();
      const h = getRowHeight();
      return `<tr aria-rowindex="${index + 1}" style="height: ${h}px;"><td>${item.label}</td></tr>`;
    },
  }),
);

describe('VirtualTable', () => {
  it('renders all rows without spacers below the threshold', () => {
    render(VirtualTable<RowItem>, {
      items: makeItems(5),
      getKey: (item: RowItem) => item.id,
      colCount: 1,
      ariaLabel: 'Small virtual table',
      header: headerSnippet,
      row: rowSnippet,
    });

    expect(screen.getByText('Item 0')).toBeInTheDocument();
    expect(screen.getByText('Item 4')).toBeInTheDocument();
    expect(screen.queryByTestId('virtual-spacer-top')).not.toBeInTheDocument();
    expect(screen.queryByTestId('virtual-spacer-bottom')).not.toBeInTheDocument();
  });

  it('windows large lists, updates on scroll, and clamps when list shrinks', async () => {
    const items = makeItems(500);
    const { rerender } = render(VirtualTable<RowItem>, {
      items,
      getKey: (item: RowItem) => item.id,
      colCount: 1,
      ariaLabel: 'Large virtual table',
      header: headerSnippet,
      row: rowSnippet,
    });

    const table = screen.getByRole('table');
    expect(table).toHaveAttribute('aria-rowcount', '500');
    expect(screen.getByText('Item 0')).toBeInTheDocument();
    expect(screen.queryByText('Item 499')).not.toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-bottom')).toBeInTheDocument();

    const scroller = screen.getByRole('region', { name: 'Large virtual table' });
    scroller.scrollTop = 36 * 200;
    await fireEvent.scroll(scroller);

    expect(screen.queryByText('Item 0')).not.toBeInTheDocument();
    expect(screen.getByText('Item 200')).toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-top')).toBeInTheDocument();
    expect(screen.getByTestId('virtual-spacer-bottom')).toBeInTheDocument();

    // Shrinking items below the scroll offset clamps back into view.
    await rerender({
      items: makeItems(10),
      getKey: (item: RowItem) => item.id,
      colCount: 1,
      ariaLabel: 'Large virtual table',
      header: headerSnippet,
      row: rowSnippet,
    });
    expect(screen.getByText('Item 0')).toBeInTheDocument();
    expect(scroller.scrollTop).toBe(0);
  });

  it('scrolls activeKey into view', async () => {
    const items = makeItems(500);
    const { rerender } = render(VirtualTable<RowItem>, {
      items,
      getKey: (item: RowItem) => item.id,
      colCount: 1,
      ariaLabel: 'Active virtual table',
      activeKey: null,
      header: headerSnippet,
      row: rowSnippet,
    });

    expect(screen.queryByText('Item 350')).not.toBeInTheDocument();
    await rerender({
      items,
      getKey: (item: RowItem) => item.id,
      colCount: 1,
      ariaLabel: 'Active virtual table',
      activeKey: 'item-350',
      header: headerSnippet,
      row: rowSnippet,
    });
    expect(await screen.findByText('Item 350')).toBeInTheDocument();
  });
});
