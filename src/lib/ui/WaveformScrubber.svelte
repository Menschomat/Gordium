<script lang="ts">
  import type { WaveformData } from '$lib/features/workspace/api/workspace';

  interface Props {
    waveform: WaveformData | null;
    isLoading: boolean;
    unavailable: boolean;
    currentTime: number;
    duration: number;
    disabled?: boolean | undefined;
    compact?: boolean | undefined;
    onSeek: (targetSeconds: number) => void;
    onScrubStateChange?: ((scrubbing: boolean) => void) | undefined;
  }

  let {
    waveform,
    isLoading,
    unavailable,
    currentTime,
    duration,
    disabled = false,
    compact = false,
    onSeek,
    onScrubStateChange,
  }: Props = $props();

  let isScrubbing = $state(false);

  const safeDuration = $derived(Number.isFinite(duration) && duration > 0 ? duration : 0);
  const progressFraction = $derived(
    safeDuration > 0 ? Math.min(1, Math.max(0, currentTime / safeDuration)) : 0,
  );

  function seekToPointer(event: PointerEvent, container: HTMLElement) {
    if (disabled || safeDuration <= 0) return;
    const rect = container.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    onSeek(ratio * safeDuration);
  }

  function handleScrubDown(event: PointerEvent) {
    if (disabled) return;
    event.stopPropagation();
    const target = event.currentTarget as HTMLElement;
    isScrubbing = true;
    onScrubStateChange?.(true);
    if (typeof target.setPointerCapture === 'function') {
      target.setPointerCapture(event.pointerId);
    }
    seekToPointer(event, target);
  }

  function handleScrubMove(event: PointerEvent) {
    if (!isScrubbing || disabled) return;
    event.stopPropagation();
    seekToPointer(event, event.currentTarget as HTMLElement);
  }

  function handleScrubUp(event: PointerEvent) {
    if (!isScrubbing) return;
    event.stopPropagation();
    isScrubbing = false;
    onScrubStateChange?.(false);
    const target = event.currentTarget as HTMLElement;
    if (
      typeof target.hasPointerCapture === 'function' &&
      target.hasPointerCapture(event.pointerId)
    ) {
      target.releasePointerCapture(event.pointerId);
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (disabled || safeDuration <= 0) return;
    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      onSeek(Math.max(0, currentTime - 5));
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      onSeek(Math.min(safeDuration, currentTime + 5));
    }
  }
</script>

<div
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label="Audio playback position"
  aria-valuemin={0}
  aria-valuemax={Math.round(safeDuration)}
  aria-valuenow={Math.round(currentTime)}
  aria-disabled={disabled ? 'true' : undefined}
  data-no-swipe="true"
  onpointerdown={handleScrubDown}
  onpointermove={handleScrubMove}
  onpointerup={handleScrubUp}
  onpointercancel={handleScrubUp}
  onkeydown={handleKeydown}
  class={`relative flex w-full items-center overflow-hidden rounded-lg border border-neutral-200 bg-neutral-100 select-none focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-950 ${
    compact ? 'h-9 px-1.5' : 'h-20 px-2'
  } ${disabled ? 'cursor-default opacity-60' : 'cursor-pointer'}`}
>
  {#if waveform && waveform.peaks.length > 0}
    <div class={`flex w-full items-center gap-0.5 ${compact ? 'h-6' : 'h-14'}`}>
      {#each waveform.peaks as peak, i (i)}
        <div
          class={`flex-1 rounded-full ${
            i / waveform.peaks.length <= progressFraction
              ? 'bg-amber-500'
              : 'bg-neutral-300 dark:bg-neutral-700'
          }`}
          style={`height: ${Math.max(8, Math.round(peak * 100))}%;`}
        ></div>
      {/each}
    </div>
  {:else}
    <div class="w-full space-y-1.5">
      <div
        class={`w-full overflow-hidden rounded-full bg-neutral-300 dark:bg-neutral-800 ${
          compact ? 'h-1.5' : 'h-2'
        }`}
      >
        <div
          class="h-full bg-amber-500"
          style={`width: ${Math.round(progressFraction * 100)}%;`}
        ></div>
      </div>
      {#if !compact}
        <p class="text-center text-2xs text-neutral-500 dark:text-neutral-400">
          {#if isLoading}
            Analyzing waveform…
          {:else if unavailable}
            Waveform unavailable — playback progress shown
          {:else}
            Ready to play
          {/if}
        </p>
      {/if}
    </div>
  {/if}
</div>
