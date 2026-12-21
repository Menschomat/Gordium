import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import ToastStack, { type ToastItem } from './ToastStack.svelte';

describe('ToastStack', () => {
  it('renders stacked error and info toasts and dismisses individually', async () => {
    const user = userEvent.setup();
    const onDismiss = vi.fn();
    const toasts: ToastItem[] = [
      { id: 1, tone: 'info', message: 'Saved genre' },
      { id: 2, tone: 'error', message: 'MusicBrainz request failed: 503' },
    ];

    render(ToastStack, { toasts, onDismiss });

    // jsdom does not implement showPopover(), so query with hidden: true.
    expect(screen.getByRole('status', { hidden: true })).toHaveTextContent('Saved genre');
    expect(screen.getByRole('alert', { hidden: true })).toHaveTextContent(
      'MusicBrainz request failed: 503',
    );

    const dismissButtons = screen.getAllByRole('button', {
      name: 'Dismiss notification',
      hidden: true,
    });
    expect(dismissButtons).toHaveLength(2);
    const secondBtn = dismissButtons[1];
    expect(secondBtn).toBeDefined();
    if (secondBtn) {
      await user.click(secondBtn);
    }
    expect(onDismiss).toHaveBeenCalledWith(2);
  });

  it('calls popover API to promote toasts above open dialogs', () => {
    const showPopover = vi.fn();
    const hidePopover = vi.fn();
    const origShow = HTMLElement.prototype.showPopover;
    const origHide = HTMLElement.prototype.hidePopover;
    const origMatches = HTMLElement.prototype.matches;

    HTMLElement.prototype.showPopover = showPopover;
    HTMLElement.prototype.hidePopover = hidePopover;
    HTMLElement.prototype.matches = vi
      .fn()
      .mockReturnValue(false) as unknown as typeof HTMLElement.prototype.matches;

    try {
      const { rerender } = render(ToastStack, {
        toasts: [{ id: 1, tone: 'error', message: 'Error 1' }],
        onDismiss: vi.fn(),
      });
      expect(showPopover).toHaveBeenCalledTimes(1);

      HTMLElement.prototype.matches = vi
        .fn()
        .mockReturnValue(true) as unknown as typeof HTMLElement.prototype.matches;
      void rerender({
        toasts: [
          { id: 1, tone: 'error', message: 'Error 1' },
          { id: 2, tone: 'info', message: 'Info 2' },
        ],
        onDismiss: vi.fn(),
      });
    } finally {
      HTMLElement.prototype.showPopover = origShow;
      HTMLElement.prototype.hidePopover = origHide;
      HTMLElement.prototype.matches = origMatches;
    }
  });
});
