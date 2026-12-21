import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import BulkActionBar from './BulkActionBar.svelte';

describe('BulkActionBar', () => {
  it('renders label, sublabel, selection controls, and fires actions', async () => {
    const user = userEvent.setup();
    const onSelectAll = vi.fn();
    const onClearSelection = vi.fn();
    const onMakeCompatible = vi.fn();

    render(BulkActionBar, {
      label: 'Incompatible (XDJ-700)',
      sublabel: '2 selected',
      selectedCount: 2,
      totalCount: 7,
      onSelectAll,
      onClearSelection,
      actions: [
        {
          id: 'make-compatible',
          label: 'Make 2 compatible',
          tone: 'danger',
          onclick: onMakeCompatible,
        },
      ],
    });

    expect(screen.getByText('Incompatible (XDJ-700)')).toBeInTheDocument();
    expect(screen.getByText('2 selected')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Select all' }));
    expect(onSelectAll).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole('button', { name: 'Clear' }));
    expect(onClearSelection).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole('button', { name: 'Make 2 compatible' }));
    expect(onMakeCompatible).toHaveBeenCalledTimes(1);
  });
});
