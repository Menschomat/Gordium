import { render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { describe, expect, it } from 'vitest';
import Badge from './Badge.svelte';

function textSnippet(text: string) {
  return createRawSnippet(() => ({
    render: () => `<span>${text}</span>`,
  }));
}

describe('Badge', () => {
  it('renders content with default neutral styles', () => {
    render(Badge, {
      children: textSnippet('AIFF'),
    });

    const badge = screen.getByText('AIFF').parentElement;
    expect(badge).toBeInTheDocument();
    expect(badge).toHaveClass('bg-neutral-100', 'text-neutral-600', 'rounded');
    expect(badge).not.toHaveClass('rounded-full', 'uppercase');
  });

  it('applies tone, pill, uppercase, title, and custom class', () => {
    render(Badge, {
      tone: 'emerald',
      pill: true,
      uppercase: true,
      title: 'Verified format',
      class: 'ml-2',
      children: textSnippet('verified'),
    });

    const badge = screen.getByTitle('Verified format');
    expect(badge).toHaveTextContent('verified');
    expect(badge).toHaveClass(
      'bg-emerald-500/15',
      'text-emerald-700',
      'rounded-full',
      'uppercase',
      'ml-2',
    );
  });
});
