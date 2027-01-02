<script lang="ts">
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import Pause from 'phosphor-svelte/lib/Pause';
  import Play from 'phosphor-svelte/lib/Play';
  import Repeat from 'phosphor-svelte/lib/Repeat';
  import RepeatOnce from 'phosphor-svelte/lib/RepeatOnce';
  import SkipBack from 'phosphor-svelte/lib/SkipBack';
  import SkipForward from 'phosphor-svelte/lib/SkipForward';
  import SpeakerHigh from 'phosphor-svelte/lib/SpeakerHigh';
  import SpeakerX from 'phosphor-svelte/lib/SpeakerX';
  import X from 'phosphor-svelte/lib/X';
  import type { AudioPlayer } from '$lib/features/player/state/player.svelte';
  import {
    formatDuration,
    trackArtworkUrl,
    type ResolvedTrackView,
  } from '$lib/features/workspace/api/workspace';
  import { trackDisplayTitle } from '$lib/features/workspace/state/helpers';
  import WaveformScrubber from '$lib/ui/WaveformScrubber.svelte';

  interface Props {
    player: AudioPlayer;
    track: ResolvedTrackView;
    artworkBaseUrl?: string | undefined;
    onRevealTrack: (trackId: string) => void;
  }

  let { player, track, artworkBaseUrl = '', onRevealTrack }: Props = $props();

  const artworkUrl = $derived(trackArtworkUrl(artworkBaseUrl, track));
  const title = $derived(trackDisplayTitle(track));
  const repeatLabel = $derived(
    player.repeatMode === 'one'
      ? 'Repeat one (click to turn off)'
      : player.repeatMode === 'all'
        ? 'Repeat all (click to repeat one)'
        : 'Repeat off (click to repeat all)',
  );

  function handleVolumeInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    player.setVolume(value);
  }
</script>

<footer
  aria-label="Audio player"
  class="shrink-0 border-t border-neutral-200 bg-white px-4 py-2 dark:border-neutral-800 dark:bg-neutral-900"
>
  <div class="flex flex-wrap items-center gap-3 md:flex-nowrap">
    <!-- Left: artwork + track info -->
    <button
      type="button"
      title="Reveal track in Library"
      onclick={() => onRevealTrack(track.id)}
      class="flex min-w-0 shrink-0 items-center gap-2.5 rounded-lg text-left hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none md:w-52 dark:hover:bg-neutral-800"
    >
      {#if artworkUrl}
        <img
          src={artworkUrl}
          alt=""
          decoding="async"
          class="h-10 w-10 shrink-0 rounded-md object-cover ring-1 ring-neutral-200 dark:ring-neutral-700"
        />
      {:else}
        <div
          aria-hidden="true"
          class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-neutral-100 text-neutral-400 ring-1 ring-neutral-200 dark:bg-neutral-800 dark:text-neutral-500 dark:ring-neutral-700"
        >
          <MusicNote size={16} aria-hidden="true" />
        </div>
      {/if}
      <div class="min-w-0 pr-1.5">
        <div class="truncate text-xs font-semibold text-neutral-900 dark:text-neutral-100">
          {title}
        </div>
        <div class="truncate text-2xs text-neutral-500 dark:text-neutral-400">
          {track.artist ?? 'Unknown artist'}
        </div>
      </div>
    </button>

    <!-- Center: transport + compact scrubber -->
    <div class="flex min-w-0 flex-1 items-center gap-2.5">
      <div class="flex shrink-0 items-center gap-1">
        <button
          type="button"
          disabled={!player.canPrevious}
          aria-label="Previous track"
          title="Previous track"
          onclick={() => void player.previous()}
          class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-35 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          <SkipBack size={15} weight="fill" aria-hidden="true" />
        </button>

        <button
          type="button"
          aria-label={player.isPlaying ? 'Pause' : 'Play'}
          title={player.isPlaying ? 'Pause (Space)' : 'Play (Space)'}
          onclick={() => void player.togglePlay()}
          class="inline-flex h-9 w-9 items-center justify-center rounded-full bg-neutral-900 text-white hover:bg-neutral-800 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
        >
          {#if player.isPlaying}
            <Pause size={16} weight="fill" aria-hidden="true" />
          {:else}
            <Play size={16} weight="fill" aria-hidden="true" />
          {/if}
        </button>

        <button
          type="button"
          disabled={!player.canNext}
          aria-label="Next track"
          title="Next track"
          onclick={() => void player.next()}
          class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-35 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          <SkipForward size={15} weight="fill" aria-hidden="true" />
        </button>

        <button
          type="button"
          aria-label={repeatLabel}
          title={repeatLabel}
          aria-pressed={player.repeatMode !== 'off'}
          onclick={() => player.cycleRepeat()}
          class={`inline-flex h-8 w-8 items-center justify-center rounded-lg focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
            player.repeatMode !== 'off'
              ? 'bg-amber-500/15 text-amber-700 hover:bg-amber-500/25 dark:text-amber-300'
              : 'text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100'
          }`}
        >
          {#if player.repeatMode === 'one'}
            <RepeatOnce size={15} aria-hidden="true" />
          {:else}
            <Repeat size={15} aria-hidden="true" />
          {/if}
        </button>
      </div>

      <div class="hidden min-w-0 flex-1 items-center gap-2 sm:flex">
        <span
          class="w-10 shrink-0 text-right text-2xs text-neutral-500 tabular-nums dark:text-neutral-400"
        >
          {formatDuration(player.currentTime)}
        </span>
        <div class="min-w-0 flex-1">
          <WaveformScrubber
            waveform={player.waveform}
            isLoading={player.isLoadingWaveform}
            unavailable={player.waveformUnavailable}
            currentTime={player.currentTime}
            duration={player.effectiveDuration}
            compact={true}
            onSeek={(target) => player.seek(target)}
            onScrubStateChange={(scrubbing) => player.setScrubbing(scrubbing)}
          />
        </div>
        <span class="w-10 shrink-0 text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
          {formatDuration(player.effectiveDuration)}
        </span>
      </div>
    </div>

    <!-- Right: volume + close -->
    <div class="flex shrink-0 items-center gap-1.5">
      <button
        type="button"
        aria-label={player.muted || player.volume === 0 ? 'Unmute' : 'Mute'}
        title={player.muted || player.volume === 0 ? 'Unmute (M)' : 'Mute (M)'}
        onclick={() => player.toggleMute()}
        class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
      >
        {#if player.muted || player.volume === 0}
          <SpeakerX size={16} aria-hidden="true" />
        {:else}
          <SpeakerHigh size={16} aria-hidden="true" />
        {/if}
      </button>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={player.muted ? 0 : player.volume}
        oninput={handleVolumeInput}
        aria-label="Volume"
        class="w-16 accent-amber-600"
      />
      <button
        type="button"
        aria-label="Close player"
        title="Stop and close player"
        onclick={() => player.close()}
        class="ml-1 inline-flex h-8 w-8 items-center justify-center rounded-lg text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
      >
        <X size={15} aria-hidden="true" />
      </button>
    </div>
  </div>

  {#if player.audioError}
    <div
      role="alert"
      class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-1.5 text-xs text-red-700 dark:text-red-300"
    >
      <span>{player.audioError}</span>
      <div class="flex items-center gap-3">
        <button type="button" onclick={() => void player.retryLoad()} class="font-medium underline">
          Retry
        </button>
        {#if player.canNext}
          <button type="button" onclick={() => void player.next()} class="font-medium underline">
            Next
          </button>
        {/if}
      </div>
    </div>
  {/if}
</footer>
