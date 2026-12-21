import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import TaskProgressBanner from './TaskProgressBanner.svelte';

describe('TaskProgressBanner', () => {
  it('renders determinate progress and calls cancel when clicked', async () => {
    const user = userEvent.setup();
    const onCancel = vi.fn();

    render(TaskProgressBanner, {
      tasks: [
        {
          taskId: 'convert',
          title: 'Converting audio files',
          detail: 'track-one.wav',
          current: 4,
          total: 10,
          done: false,
          cancellable: true,
        },
      ],
      onCancel,
    });

    expect(screen.getByText('Converting audio files')).toBeInTheDocument();
    expect(screen.getByText('4 / 10 · 40%')).toBeInTheDocument();
    expect(screen.getByText('track-one.wav')).toBeInTheDocument();
    const bar = screen.getByRole('progressbar', { name: 'Converting audio files', hidden: true });
    expect(bar).toHaveAttribute('aria-valuenow', '4');
    expect(bar).toHaveAttribute('aria-valuemax', '10');

    await user.click(
      screen.getByRole('button', { name: 'Cancel Converting audio files', hidden: true }),
    );
    expect(onCancel).toHaveBeenCalledWith('convert');
  });

  it('renders indeterminate progress without cancel button', () => {
    render(TaskProgressBanner, {
      tasks: [
        {
          taskId: 'rekordbox-scan',
          title: 'Scanning Rekordbox XML',
          detail: 'rekordbox.xml',
          current: 0,
          total: null,
          done: false,
          cancellable: false,
        },
      ],
    });

    expect(screen.getByText('Scanning Rekordbox XML')).toBeInTheDocument();
    expect(screen.getByText('Working…')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Cancel/i, hidden: true })).not.toBeInTheDocument();
  });
});
