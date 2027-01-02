<script lang="ts">
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import { trackArtworkUrl, type ResolvedTrackView } from '$lib/features/workspace/api/workspace';

  type ArtworkSize = 'xs' | 'sm' | 'md' | 'full';

  interface Props {
    track: Pick<ResolvedTrackView, 'id' | 'hasArtwork' | 'title' | 'filename'>;
    artworkBaseUrl?: string | undefined;
    size?: ArtworkSize | undefined;
    alt?: string | undefined;
    lazy?: boolean | undefined;
    class?: string | undefined;
  }

  let {
    track,
    artworkBaseUrl = '',
    size = 'sm',
    alt = '',
    lazy = false,
    class: className = '',
  }: Props = $props();

  const sizeConfig: Record<
    ArtworkSize,
    { container: string; iconSize: number; iconWeight: 'regular' | 'thin' }
  > = {
    xs: {
      container: 'h-9 w-9',
      iconSize: 14,
      iconWeight: 'regular',
    },
    sm: {
      container: 'h-10 w-10 rounded-md ring-1 ring-neutral-200 dark:ring-neutral-700',
      iconSize: 16,
      iconWeight: 'regular',
    },
    md: {
      container: 'h-16 w-16 rounded-lg ring-1 ring-neutral-200 dark:ring-neutral-700',
      iconSize: 22,
      iconWeight: 'regular',
    },
    full: {
      container: 'aspect-square w-full rounded-lg ring-1 ring-neutral-200 dark:ring-neutral-700',
      iconSize: 40,
      iconWeight: 'thin',
    },
  };

  let artworkUrl = $derived(trackArtworkUrl(artworkBaseUrl, track));
  let config = $derived(sizeConfig[size]);
</script>

{#if artworkUrl}
  <img
    src={artworkUrl}
    {alt}
    decoding="async"
    loading={lazy ? 'lazy' : undefined}
    class={`object-cover ${config.container} ${className}`.trim()}
  />
{:else}
  <div
    aria-hidden="true"
    class={`flex items-center justify-center bg-neutral-100 text-neutral-400 dark:bg-neutral-800 dark:text-neutral-500 ${config.container} ${className}`.trim()}
  >
    <MusicNote size={config.iconSize} weight={config.iconWeight} aria-hidden="true" />
  </div>
{/if}
