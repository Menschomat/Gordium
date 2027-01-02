<script lang="ts">
  import { untrack } from 'svelte';
  import type { AudioPlayer } from '$lib/features/player/state/player.svelte';
  import { formatDuration } from '$lib/features/workspace/api/workspace';
  import WaveformScrubber from '$lib/ui/WaveformScrubber.svelte';

  interface Props {
    player: AudioPlayer;
    trackId: string;
    durationHint: number | null;
    autoPlayRequested: boolean;
    onPlaybackStateChange?: ((playing: boolean) => void) | undefined;
    onSkipRequested?: (() => void) | undefined;
  }

  let {
    player,
    trackId,
    durationHint,
    autoPlayRequested,
    onPlaybackStateChange,
    onSkipRequested,
  }: Props = $props();

  const isCurrent = $derived(player.mode === 'excerpt' && player.currentTrackId === trackId);
  const isPlaying = $derived(isCurrent && player.isPlaying);
  const currentTime = $derived(isCurrent ? player.currentTime : 0);
  const effectiveDuration = $derived(isCurrent ? player.effectiveDuration : (durationHint ?? 0));
  const waveform = $derived(isCurrent ? player.waveform : null);
  const isLoadingWaveform = $derived(isCurrent && player.isLoadingWaveform);
  const waveformUnavailable = $derived(isCurrent && player.waveformUnavailable);
  const audioError = $derived(isCurrent ? player.audioError : '');

  // Load excerpt into the shared audio engine when trackId changes.
  $effect(() => {
    const currentId = trackId;
    const hint = untrack(() => durationHint);
    const shouldAutoPlay = untrack(() => autoPlayRequested);
    untrack(() => {
      player.loadExcerpt(currentId, {
        durationHint: hint,
        autoPlay: shouldAutoPlay,
        buckets: 160,
      });
    });

    return () => {
      untrack(() => {
        if (player.mode === 'excerpt' && player.currentTrackId === currentId) {
          player.pause();
        }
      });
    };
  });

  // Notify parent when playback state changes for this excerpt track.
  $effect(() => {
    const playing = isPlaying;
    untrack(() => {
      onPlaybackStateChange?.(playing);
    });
  });

  export async function togglePlay() {
    if (!isCurrent) {
      player.loadExcerpt(trackId, {
        durationHint,
        autoPlay: true,
        buckets: 160,
      });
      return;
    }
    await player.togglePlay();
  }

  export async function replayExcerpt() {
    if (!isCurrent) {
      player.loadExcerpt(trackId, {
        durationHint,
        autoPlay: true,
        buckets: 160,
      });
      return;
    }
    await player.replayExcerpt();
  }

  export async function jumpToAnotherSection() {
    if (!isCurrent) {
      player.loadExcerpt(trackId, {
        durationHint,
        autoPlay: true,
        buckets: 160,
      });
      return;
    }
    await player.jumpToAnotherSection();
  }

  function handleVolumeInput(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    player.setVolume(value);
  }
</script>

<div class="space-y-3" data-no-swipe="true">
  <WaveformScrubber
    {waveform}
    isLoading={isLoadingWaveform}
    unavailable={waveformUnavailable}
    {currentTime}
    duration={effectiveDuration}
    onSeek={(target) => player.seek(target)}
    onScrubStateChange={(scrubbing) => player.setScrubbing(scrubbing)}
  />

  <!-- Time & controls -->
  <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
    <span class="font-medium text-neutral-600 tabular-nums dark:text-neutral-300">
      {formatDuration(currentTime)} / {formatDuration(effectiveDuration)}
    </span>

    <div class="flex items-center gap-1.5">
      <button
        type="button"
        onclick={() => void togglePlay()}
        class="rounded-lg bg-neutral-900 px-3.5 py-1.5 font-medium text-white hover:bg-neutral-800 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
      >
        {isPlaying ? 'Pause' : 'Play excerpt'}
      </button>
      <button
        type="button"
        onclick={() => void replayExcerpt()}
        title="Replay excerpt (R)"
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Replay
      </button>
      <button
        type="button"
        onclick={() => void jumpToAnotherSection()}
        title="Jump to another section (N)"
        class="rounded-lg border border-neutral-300 px-2.5 py-1.5 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
      >
        Another section
      </button>
    </div>

    <label class="flex items-center gap-1.5 text-neutral-500 dark:text-neutral-400">
      <span>Vol</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={player.volume}
        oninput={handleVolumeInput}
        aria-label="Volume"
        class="w-16 accent-amber-600"
      />
    </label>
  </div>

  {#if audioError}
    <div
      role="alert"
      class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-700 dark:text-red-300"
    >
      <span>{audioError}</span>
      <div class="flex items-center gap-2">
        <button type="button" onclick={() => void player.retryLoad()} class="font-medium underline">
          Retry
        </button>
        {#if onSkipRequested}
          <button type="button" onclick={onSkipRequested} class="font-medium underline">
            Skip (Later)
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>
