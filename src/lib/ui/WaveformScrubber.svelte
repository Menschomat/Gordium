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
  let trackEl = $state<HTMLDivElement | null>(null);

  const safeDuration = $derived(Number.isFinite(duration) && duration > 0 ? duration : 0);
  const progressFraction = $derived(
    safeDuration > 0 ? Math.min(1, Math.max(0, currentTime / safeDuration)) : 0,
  );
  const progressPercent = $derived(progressFraction * 100);

  function seekToPointer(event: PointerEvent, container: HTMLElement) {
    if (disabled || safeDuration <= 0) return;
    const rect = (trackEl ?? container).getBoundingClientRect();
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
    <div bind:this={trackEl} class={`relative w-full ${compact ? 'h-7' : 'h-16'}`}>
      <!-- Unplayed base waveform -->
      <svg
        viewBox={`0 0 ${waveform.peaks.length * 3} 100`}
        preserveAspectRatio="none"
        aria-hidden="true"
        class="block h-full w-full text-neutral-300 dark:text-neutral-700"
      >
        {#each waveform.peaks as peak, i (i)}
          <rect
            x={i * 3 + 0.5}
            y={(100 - Math.max(6, Math.round(peak * 96))) / 2}
            width="2"
            height={Math.max(6, Math.round(peak * 96))}
            rx="1"
            fill="currentColor"
          />
        {/each}
      </svg>

      <!-- Played waveform overlay clipped precisely at playhead position -->
      <svg
        viewBox={`0 0 ${waveform.peaks.length * 3} 100`}
        preserveAspectRatio="none"
        aria-hidden="true"
        class="pointer-events-none absolute inset-0 block h-full w-full text-amber-500"
        style={`clip-path: inset(0 ${100 - progressPercent}% 0 0);`}
      >
        {#each waveform.peaks as peak, i (i)}
          <rect
            x={i * 3 + 0.5}
            y={(100 - Math.max(6, Math.round(peak * 96))) / 2}
            width="2"
            height={Math.max(6, Math.round(peak * 96))}
            rx="1"
            fill="currentColor"
          />
        {/each}
      </svg>

      <!-- Glowing vertical playhead marker -->
      {#if safeDuration > 0}
        <div
          data-testid="waveform-playhead"
          aria-hidden="true"
          class="pointer-events-none absolute inset-y-0 z-10 -translate-x-1/2"
          style={`left: ${progressPercent}%;`}
        >
          <div
            class="absolute inset-y-0 -left-1 w-2.5 rounded-full bg-amber-400/40 blur-[3px]"
          ></div>
          <div
            class="relative h-full w-0.5 rounded-full bg-amber-300 shadow-[0_0_8px_2px_rgba(245,158,11,0.85)] dark:bg-amber-100"
          ></div>
        </div>
      {/if}
    </div>
  {:else}
    <div bind:this={trackEl} class="relative w-full space-y-1.5">
      <div
        class={`relative w-full overflow-hidden rounded-full bg-neutral-300 dark:bg-neutral-800 ${
          compact ? 'h-1.5' : 'h-2'
        }`}
      >
        <div class="h-full bg-amber-500" style={`width: ${progressPercent}%;`}></div>
      </div>
      {#if safeDuration > 0}
        <div
          data-testid="waveform-playhead"
          aria-hidden="true"
          class="pointer-events-none absolute top-0 z-10 -translate-x-1/2"
          style={`left: ${progressPercent}%;`}
        >
          <div
            class={`rounded-full bg-amber-300 shadow-[0_0_8px_2px_rgba(245,158,11,0.85)] dark:bg-amber-100 ${
              compact ? 'h-1.5 w-1.5' : 'h-2 w-2'
            }`}
          ></div>
        </div>
      {/if}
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
