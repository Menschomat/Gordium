import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';
import DataTable from './DataTable.svelte';

interface RowItem {
  id: string;
  name: string;
}

const headerSnippet = createRawSnippet(() => ({
  render: () => '<tr><th>Name</th></tr>',
}));

const rowSnippet = createRawSnippet<[item: RowItem, index: number]>((getItem, getIndex) => ({
  render: () => {
    const item = getItem();
    const index = getIndex();
    return `<tr aria-rowindex="${index + 1}"><td>${item.name}</td></tr>`;
  },
}));

const emptySnippet = createRawSnippet(() => ({
  render: () => '<tr><td>No rows</td></tr>',
}));

describe('DataTable', () => {
  it('renders header, keyed rows, and aria-rowcount', () => {
    const items: RowItem[] = [
      { id: '1', name: 'Alpha' },
      { id: '2', name: 'Beta' },
    ];

    render(DataTable<RowItem>, {
      items,
      getKey: (item: RowItem) => item.id,
      ariaLabel: 'Sample table',
      header: headerSnippet,
      row: rowSnippet,
    });

    const table = screen.getByRole('table');
    expect(table).toHaveAttribute('aria-rowcount', '2');
    expect(screen.getByRole('region', { name: 'Sample table' })).toBeInTheDocument();
    expect(screen.getByText('Name')).toBeInTheDocument();
    expect(screen.getByText('Alpha')).toBeInTheDocument();
    expect(screen.getByText('Beta')).toBeInTheDocument();
  });

  it('renders the empty snippet when items is empty', () => {
    render(DataTable<RowItem>, {
      items: [],
      getKey: (item: RowItem) => item.id,
      ariaLabel: 'Empty table',
      header: headerSnippet,
      row: rowSnippet,
      empty: emptySnippet,
    });

    expect(screen.getByText('No rows')).toBeInTheDocument();
    expect(screen.getByRole('table')).toHaveAttribute('aria-rowcount', '0');
  });
});
