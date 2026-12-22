<script lang="ts">
  import Modal from '$lib/ui/Modal.svelte';
  import type { ResolvedTrackView } from '$lib/features/workspace/api/workspace';
  import { trackDisplayTitle } from '$lib/features/workspace/state/helpers';

  interface Props {
    tracks: ResolvedTrackView[];
    targetLufs: number;
    isBusy: boolean;
    onAnalyze: (trackIds: string[]) => Promise<void>;
    onApply: (trackIds: string[], targetLufs: number, preventClipping: boolean) => Promise<void>;
    onClose: () => void;
  }

  let {
    tracks,
    targetLufs: initialTargetLufs,
    isBusy,
    onAnalyze,
    onApply,
    onClose,
  }: Props = $props();

  let targetLufs = $state(-9.0);
  let preventClipping = $state(true);
  let initialized = false;

  $effect(() => {
    if (!initialized) {
      targetLufs = initialTargetLufs;
      initialized = true;
    }
  });

  const TRUE_PEAK_CEILING = -1.0;

  interface PreviewRow {
    track: ResolvedTrackView;
    gainDb: number | null;
    projectedPeak: number | null;
    isClipWarning: boolean;
    isCapped: boolean;
    canApply: boolean;
  }

  const rows = $derived<PreviewRow[]>(
    tracks.map((track) => {
      const lufs = track.integratedLufs;
      const peak = track.truePeakDbtp;
      if (lufs === null || peak === null) {
        return {
          track,
          gainDb: null,
          projectedPeak: null,
          isClipWarning: false,
          isCapped: false,
          canApply: false,
        };
      }
      const rawGain = targetLufs - lufs;
      const maxSafe = TRUE_PEAK_CEILING - peak;
      const isCapped = preventClipping && rawGain > maxSafe;
      const gainDb = isCapped ? maxSafe : rawGain;
      const projectedPeak = peak + gainDb;
      const isClipWarning = projectedPeak > TRUE_PEAK_CEILING + 0.01;
      const canApply = !track.id3Locked && track.availability.status === 'available';
      return {
        track,
        gainDb,
        projectedPeak,
        isClipWarning,
        isCapped,
        canApply,
      };
    }),
  );

  const unanalyzedIds = $derived(
    tracks
      .filter((t) => t.availability.status === 'available' && t.integratedLufs === null)
      .map((t) => t.id),
  );

  const applicableIds = $derived(rows.filter((r) => r.canApply).map((r) => r.track.id));
  const lockedCount = $derived(tracks.filter((t) => t.id3Locked).length);
  const clipWarningCount = $derived(rows.filter((r) => r.isClipWarning && r.canApply).length);

  function formatSignedDb(value: number): string {
    return `${value >= 0 ? '+' : ''}${value.toFixed(2)} dB`;
  }
</script>

<Modal
  title="Auto Gain (ReplayGain 2.0)"
  titleId="autogain-modal-title"
  maxWidth="max-w-3xl"
  {onClose}
>
  <div class="space-y-4 text-xs">
    <div
      class="flex flex-col gap-3 rounded-xl border border-neutral-200 bg-neutral-50/70 p-3 dark:border-neutral-800 dark:bg-neutral-950/40"
    >
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <label
            for="autogain-target-lufs"
            class="font-medium text-neutral-800 dark:text-neutral-200"
          >
            Target loudness
          </label>
          <span
            class="rounded-full bg-amber-500/15 px-2 py-0.5 font-mono font-semibold text-amber-800 tabular-nums dark:text-amber-200"
          >
            {targetLufs.toFixed(1)} LUFS
          </span>
        </div>
        <label
          class="inline-flex cursor-pointer items-center gap-1.5 text-neutral-700 dark:text-neutral-300"
        >
          <input type="checkbox" bind:checked={preventClipping} class="accent-amber-600" />
          <span>Prevent clipping (-1.0 dBTP ceiling)</span>
        </label>
      </div>

      <input
        id="autogain-target-lufs"
        type="range"
        min="-18"
        max="-6"
        step="0.5"
        bind:value={targetLufs}
        class="w-full accent-amber-600"
      />

      <div class="flex flex-wrap items-center justify-between gap-2 text-2xs">
        <div class="flex flex-wrap gap-1.5">
          <button
            type="button"
            onclick={() => (targetLufs = -18)}
            class={`rounded-full px-2 py-0.5 font-medium tabular-nums ${
              targetLufs === -18
                ? 'bg-amber-600 text-white'
                : 'bg-white text-neutral-600 hover:bg-neutral-100 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -18 LUFS (Rockbox)
          </button>
          <button
            type="button"
            onclick={() => (targetLufs = -14)}
            class={`rounded-full px-2 py-0.5 font-medium tabular-nums ${
              targetLufs === -14
                ? 'bg-amber-600 text-white'
                : 'bg-white text-neutral-600 hover:bg-neutral-100 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -14 LUFS (Streaming)
          </button>
          <button
            type="button"
            onclick={() => (targetLufs = -9)}
            class={`rounded-full px-2 py-0.5 font-medium tabular-nums ${
              targetLufs === -9
                ? 'bg-amber-600 text-white'
                : 'bg-white text-neutral-600 hover:bg-neutral-100 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -9 LUFS (Club / DJ)
          </button>
        </div>

        <span class="text-neutral-500 dark:text-neutral-400">
          {applicableIds.length} ready
          {#if unanalyzedIds.length > 0}
            · {unanalyzedIds.length} unanalyzed
          {/if}
          {#if lockedCount > 0}
            · {lockedCount} locked (WAV)
          {/if}
        </span>
      </div>
    </div>

    {#if clipWarningCount > 0}
      <p
        class="rounded-lg border border-amber-500/35 bg-amber-500/10 px-3 py-2 text-2xs text-amber-800 dark:text-amber-200"
      >
        {clipWarningCount} track(s) exceed -1.0 dBTP without clipping prevention. Enable
        <strong>Prevent clipping</strong> to cap gain safely for headphone playback.
      </p>
    {/if}

    <div
      class="max-h-72 overflow-auto rounded-xl border border-neutral-200 dark:border-neutral-800"
    >
      <table class="w-full border-collapse text-left whitespace-nowrap">
        <thead
          class="sticky top-0 border-b border-neutral-200 bg-neutral-50 text-2xs font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-400"
        >
          <tr>
            <th class="px-3 py-2">Track</th>
            <th class="px-2 py-2">Format</th>
            <th class="px-2 py-2 text-right">Measured</th>
            <th class="px-2 py-2 text-right">True peak</th>
            <th class="px-2 py-2 text-right">Gain</th>
            <th class="px-3 py-2 text-right">Projected peak</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-neutral-200/80 tabular-nums dark:divide-neutral-800/80">
          {#each rows as row (row.track.id)}
            <tr class={row.track.id3Locked ? 'opacity-60' : ''}>
              <td
                class="max-w-56 truncate px-3 py-2 font-medium text-neutral-900 dark:text-neutral-100"
              >
                {trackDisplayTitle(row.track)}
              </td>
              <td class="px-2 py-2 text-2xs text-neutral-500 dark:text-neutral-400">
                {row.track.format}
                {#if row.track.id3Locked}
                  <span
                    class="ml-1 rounded bg-amber-500/15 px-1 py-0.5 text-2xs font-medium text-amber-800 dark:text-amber-200"
                  >
                    Locked
                  </span>
                {/if}
              </td>
              <td class="px-2 py-2 text-right text-neutral-700 dark:text-neutral-300">
                {#if row.track.integratedLufs !== null}
                  {row.track.integratedLufs.toFixed(1)} LUFS
                {:else}
                  <span class="text-neutral-400">Not analyzed</span>
                {/if}
              </td>
              <td class="px-2 py-2 text-right text-neutral-600 dark:text-neutral-400">
                {#if row.track.truePeakDbtp !== null}
                  {row.track.truePeakDbtp.toFixed(1)} dBTP
                {:else}
                  —
                {/if}
              </td>
              <td class="px-2 py-2 text-right font-medium text-emerald-700 dark:text-emerald-300">
                {#if row.gainDb !== null}
                  {formatSignedDb(row.gainDb)}
                  {#if row.isCapped}
                    <span class="ml-1 text-2xs text-amber-700 dark:text-amber-300">cap</span>
                  {/if}
                {:else}
                  —
                {/if}
              </td>
              <td
                class={`px-3 py-2 text-right ${
                  row.isClipWarning
                    ? 'font-semibold text-amber-700 dark:text-amber-300'
                    : 'text-neutral-600 dark:text-neutral-400'
                }`}
              >
                {#if row.projectedPeak !== null}
                  {row.projectedPeak.toFixed(1)} dBTP
                {:else}
                  —
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>

  {#snippet footer()}
    <div class="flex flex-wrap items-center justify-end gap-2">
      <button
        type="button"
        onclick={onClose}
        class="rounded-lg border border-neutral-300 px-3.5 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-200 dark:hover:bg-neutral-800"
      >
        Cancel
      </button>
      {#if unanalyzedIds.length > 0}
        <button
          type="button"
          disabled={isBusy}
          onclick={() => void onAnalyze(unanalyzedIds)}
          class="rounded-lg border border-amber-500/40 bg-amber-500/10 px-3.5 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
        >
          Analyze loudness ({unanalyzedIds.length})
        </button>
      {/if}
      <button
        type="button"
        disabled={isBusy || applicableIds.length === 0}
        onclick={() => void onApply(applicableIds, targetLufs, preventClipping)}
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
      >
        Write ReplayGain tags ({applicableIds.length})
      </button>
    </div>
  {/snippet}
</Modal>
