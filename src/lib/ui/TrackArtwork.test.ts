import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import TrackArtwork from './TrackArtwork.svelte';

const baseTrack = {
  id: 'track-1',
  hasArtwork: false,
  title: 'Night Drive',
  filename: 'night-drive.aiff',
};

describe('TrackArtwork', () => {
  it('renders a placeholder when the track has no artwork', () => {
    const { container } = render(TrackArtwork, {
      track: baseTrack,
      artworkBaseUrl: 'http://127.0.0.1:4321/artwork',
      size: 'md',
    });

    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    const placeholder = container.querySelector('[aria-hidden="true"]');
    expect(placeholder).toBeInTheDocument();
    expect(placeholder).toHaveClass('h-16', 'w-16', 'rounded-lg');
  });

  it('renders an image with lazy loading when artwork URL is present', () => {
    render(TrackArtwork, {
      track: { ...baseTrack, hasArtwork: true },
      artworkBaseUrl: 'http://127.0.0.1:4321/artwork',
      size: 'xs',
      alt: 'Night Drive cover',
      lazy: true,
    });

    const img = screen.getByRole('img', { name: 'Night Drive cover' });
    expect(img).toHaveAttribute('src', 'http://127.0.0.1:4321/artwork/track-1?v=0');
    expect(img).toHaveAttribute('loading', 'lazy');
    expect(img).toHaveAttribute('decoding', 'async');
    expect(img).toHaveClass('h-9', 'w-9', 'object-cover');
  });

  it('renders a placeholder when artworkBaseUrl is empty', () => {
    const { container } = render(TrackArtwork, {
      track: { ...baseTrack, hasArtwork: true },
      artworkBaseUrl: '',
      size: 'full',
    });

    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    const placeholder = container.querySelector('[aria-hidden="true"]');
    expect(placeholder).toBeInTheDocument();
    expect(placeholder).toHaveClass('aspect-square', 'w-full');
  });
});
