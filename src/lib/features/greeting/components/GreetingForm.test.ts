import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import GreetingForm from './GreetingForm.svelte';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const mockedInvoke = vi.mocked(invoke);

function createDeferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe('GreetingForm', () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it('renders the initial accessible form state', () => {
    render(GreetingForm);

    expect(screen.getByLabelText('Your name')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Greet' })).toBeEnabled();
    expect(screen.getByText('0 / 80')).toBeInTheDocument();
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('submits a valid name via IPC and announces the greeting', async () => {
    const user = userEvent.setup();
    mockedInvoke.mockResolvedValueOnce('Hello, Alice!');
    render(GreetingForm);

    await user.type(screen.getByLabelText('Your name'), 'Alice');
    await user.click(screen.getByRole('button', { name: 'Greet' }));

    expect(mockedInvoke).toHaveBeenCalledWith('greet', { name: 'Alice' });
    expect(await screen.findByRole('status')).toHaveTextContent('Hello, Alice!');
  });

  it('rejects empty and whitespace-only input without invoking IPC', async () => {
    const user = userEvent.setup();
    render(GreetingForm);

    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Please enter a name before submitting.',
    );
    expect(screen.getByLabelText('Your name')).toHaveAttribute('aria-invalid', 'true');
    expect(mockedInvoke).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText('Your name'), '   ');
    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Please enter a name before submitting.',
    );
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it('measures trimmed Unicode code points for emoji and accented names', async () => {
    const user = userEvent.setup();
    const eightyEmoji = '🙂'.repeat(80);
    mockedInvoke.mockResolvedValueOnce(`Hello, ${eightyEmoji}!`);
    render(GreetingForm);

    const input = screen.getByLabelText('Your name');
    await user.click(input);
    await user.paste(`  ${eightyEmoji}  `);

    expect(screen.getByText('80 / 80')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(mockedInvoke).toHaveBeenCalledWith('greet', { name: `  ${eightyEmoji}  ` });
    expect(await screen.findByRole('status')).toHaveTextContent(`Hello, ${eightyEmoji}!`);

    await user.clear(input);
    await user.paste('é'.repeat(81));
    expect(screen.getByText('81 / 80')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Please keep your name to 80 characters or fewer.',
    );
    expect(mockedInvoke).toHaveBeenCalledTimes(1);
  });

  it('prevents duplicate submissions while pending and restores controls afterward', async () => {
    const user = userEvent.setup();
    const deferred = createDeferred<string>();
    mockedInvoke.mockReturnValueOnce(deferred.promise);
    render(GreetingForm);

    await user.type(screen.getByLabelText('Your name'), 'Alice');
    const button = screen.getByRole('button', { name: 'Greet' });
    await user.click(button);

    expect(button).toBeDisabled();
    expect(button).toHaveTextContent('Greeting…');
    await user.click(button);
    expect(mockedInvoke).toHaveBeenCalledTimes(1);

    deferred.resolve('Hello, Alice!');

    expect(await screen.findByRole('status')).toHaveTextContent('Hello, Alice!');
    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Greet' })).toBeEnabled();
    });
  });

  it('handles backend rejection codes safely and recovers on valid retry', async () => {
    const user = userEvent.setup();
    mockedInvoke.mockRejectedValueOnce('name_too_long');
    mockedInvoke.mockRejectedValueOnce(new Error('raw internal failure'));
    mockedInvoke.mockResolvedValueOnce('Hello, Alice!');
    render(GreetingForm);

    const input = screen.getByLabelText('Your name');
    await user.type(input, 'Alice');
    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Please keep your name to 80 characters or fewer.',
    );

    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Unable to create a greeting right now. Please try again.',
    );

    await user.click(screen.getByRole('button', { name: 'Greet' }));
    expect(await screen.findByRole('status')).toHaveTextContent('Hello, Alice!');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
