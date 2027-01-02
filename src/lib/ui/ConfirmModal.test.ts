import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { createRawSnippet } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import ConfirmModal from './ConfirmModal.svelte';

const bodySnippet = createRawSnippet(() => ({
  render: () => '<p>Remove this item from your library?</p>',
}));

describe('ConfirmModal', () => {
  it('renders title, body, warning alert, and fires confirm and cancel callbacks', async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    const onClose = vi.fn();

    render(ConfirmModal, {
      title: 'Delete Track',
      titleId: 'delete-track-title',
      confirmLabel: 'Delete',
      warningText: 'This action cannot be undone.',
      tone: 'danger',
      onConfirm,
      onClose,
      children: bodySnippet,
    });

    expect(screen.getByRole('heading', { name: 'Delete Track' })).toHaveAttribute(
      'id',
      'delete-track-title',
    );
    expect(screen.getByText('Remove this item from your library?')).toBeInTheDocument();

    const alert = screen.getByRole('alert');
    expect(alert).toHaveTextContent('This action cannot be undone.');
    expect(alert).toHaveClass('text-red-700');

    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole('button', { name: 'Delete' }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it('disables buttons when disabled is true and uses amber styling for warning tone', () => {
    render(ConfirmModal, {
      title: 'Convert Track',
      titleId: 'convert-track-title',
      confirmLabel: 'Convert',
      cancelLabel: 'Keep',
      warningText: 'Source metadata will be updated.',
      tone: 'warning',
      disabled: true,
      onConfirm: vi.fn(),
      onClose: vi.fn(),
    });

    expect(screen.getByRole('alert')).toHaveClass('text-amber-700');
    expect(screen.getByRole('button', { name: 'Keep' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Convert' })).toBeDisabled();
  });
});
