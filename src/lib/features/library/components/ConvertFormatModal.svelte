<script lang="ts">
  import { onMount } from 'svelte';
  import X from 'phosphor-svelte/lib/X';
  import {
    formatBytes,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    trackIds: string[];
    isBusy: boolean;
    onPreviewConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
    ) => Promise<ConversionPreview | null>;
    onRunConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
    ) => Promise<ConversionReport | null>;
    onCancelConvert: () => Promise<void>;
    onClose: () => void;
  }

  let { trackIds, isBusy, onPreviewConvert, onRunConvert, onCancelConvert, onClose }: Props =
    $props();

  let targetFormat = $state<ConversionTargetFormat>('aiff');
  let preview = $state<ConversionPreview | null>(null);
  let report = $state<ConversionReport | null>(null);
  let isConverting = $state(false);
  let isLoadingPreview = $state(true);

  onMount(async () => {
    try {
      preview = await onPreviewConvert(trackIds, targetFormat);
    } finally {
      isLoadingPreview = false;
    }
  });

  async function handleConfirmConvert() {
    if (!preview || preview.convertCount === 0 || isConverting) return;
    isConverting = true;
    try {
      const result = await onRunConvert(trackIds, targetFormat);
      if (result) {
        report = result;
      }
    } finally {
      isConverting = false;
    }
  }

  async function handleCancel() {
    if (isConverting) {
      await onCancelConvert();
    } else {
      onClose();
    }
  }
</script>

<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
  role="dialog"
  aria-modal="true"
  aria-labelledby="convert-modal-title"
>
  <div
    class="flex max-h-[85vh] w-full max-w-2xl flex-col rounded-xl border border-neutral-200 bg-white shadow-xl dark:border-neutral-800 dark:bg-neutral-900"
  >
    <div
      class="flex items-center justify-between border-b border-neutral-200 px-5 py-3.5 dark:border-neutral-800"
    >
      <div>
        <h2
          id="convert-modal-title"
          class="text-sm font-semibold text-neutral-900 dark:text-neutral-100"
        >
          Convert non-standard files to AIFF
        </h2>
        <p class="mt-0.5 text-xs text-neutral-500 dark:text-neutral-400">
          Replaces each converted file in its library folder after verifying audio and metadata.
        </p>
      </div>
      <button
        type="button"
        disabled={isConverting}
        onclick={onClose}
        aria-label="Close"
        title="Close"
        class="inline-flex h-7 w-7 items-center justify-center rounded-md text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 disabled:opacity-40 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
      >
        <X size={16} aria-hidden="true" />
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-auto px-5 py-4">
      {#if report}
        <div
          class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-xs text-emerald-800 dark:text-emerald-200"
        >
          <p class="font-semibold">
            {report.wasCanceled ? 'Conversion canceled' : 'Conversion complete'}
          </p>
          <p class="mt-1 tabular-nums">
            {report.verifiedCount} verified · {report.failedCount} failed · {report.skippedCount}
            skipped{#if report.canceledCount > 0}
              · {report.canceledCount} canceled
            {/if}
          </p>
        </div>

        <ul class="mt-3 divide-y divide-neutral-200 text-xs dark:divide-neutral-800">
          {#each report.items as item, i (`${item.trackId}-${i}`)}
            <li class="flex items-start justify-between gap-3 py-2">
              <div class="min-w-0">
                <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                  {item.sourceFilename}
                </div>
                <div class="text-neutral-500 dark:text-neutral-400">{item.message}</div>
              </div>
              <span
                class={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase ${
                  item.status === 'verified'
                    ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                    : item.status === 'failed'
                      ? 'bg-red-500/15 text-red-700 dark:text-red-300'
                      : 'bg-neutral-500/15 text-neutral-600 dark:text-neutral-300'
                }`}
              >
                {item.status}
              </span>
            </li>
          {/each}
        </ul>
      {:else if isLoadingPreview}
        <p class="py-8 text-center text-xs text-neutral-500">Scanning files to convert…</p>
      {:else if !preview || preview.convertCount === 0}
        <p class="py-8 text-center text-xs text-neutral-500">
          No eligible non-standard files found to convert.
        </p>
      {:else}
        <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-center gap-2 text-xs">
            <label
              for="convert-target-format"
              class="font-medium text-neutral-700 dark:text-neutral-300"
            >
              Target format
            </label>
            <select
              id="convert-target-format"
              bind:value={targetFormat}
              disabled={isConverting}
              class="rounded-md border border-neutral-300 bg-white px-2.5 py-1 text-xs dark:border-neutral-700 dark:bg-neutral-800"
            >
              <option value="aiff">AIFF (PCM, standard ID3v2)</option>
              <option value="flac" disabled>FLAC (planned)</option>
            </select>
          </div>
          <div class="text-xs text-neutral-500 tabular-nums dark:text-neutral-400">
            {preview.convertCount} file{preview.convertCount === 1 ? '' : 's'} · ~{formatBytes(
              preview.estimatedTotalBytes,
            )}
          </div>
        </div>

        <div
          class="mb-4 rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-900 dark:text-amber-200"
        >
          Each WAV is transcoded to a temporary AIFF, tagged with its preserved metadata and
          verified before the original WAV is replaced in place. Make sure your library folder is
          backed up regularly.
        </div>

        {#if preview.lossyWarningCount > 0}
          <div
            class="mb-4 rounded-lg border border-amber-500/40 bg-amber-500/15 p-3 text-xs text-amber-900 dark:text-amber-100"
          >
            {preview.lossyWarningCount} lossy source file(s): converting does not restore lost audio quality.
          </div>
        {/if}

        <ul class="divide-y divide-neutral-200 text-xs dark:divide-neutral-800">
          {#each preview.items as item, i (`${item.trackId}-${i}`)}
            <li class="flex items-start justify-between gap-3 py-2">
              <div class="min-w-0">
                <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                  {item.sourceFilename}
                </div>
                <div class="text-neutral-500 dark:text-neutral-400">
                  {item.sourceFormat} → {item.targetFormat}
                  {#if item.nonStandardGenres.length > 0}
                    · Preserves non-standard tag: {item.nonStandardGenres.join('; ')}
                  {/if}
                </div>
                {#each item.warnings as warning, wi (wi)}
                  <div class="mt-0.5 text-[11px] text-amber-700 dark:text-amber-300">
                    {warning}
                  </div>
                {/each}
              </div>
              <span
                class="shrink-0 text-[11px] text-neutral-500 tabular-nums dark:text-neutral-400"
              >
                {item.action === 'convert' ? `~${formatBytes(item.estimatedBytes)}` : 'Skipped'}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div
      class="flex items-center justify-end gap-2 border-t border-neutral-200 px-5 py-3 dark:border-neutral-800"
    >
      {#if report}
        <button
          type="button"
          onclick={onClose}
          class="rounded-lg bg-neutral-900 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-neutral-800 dark:bg-neutral-100 dark:text-neutral-950"
        >
          Done
        </button>
      {:else}
        <button
          type="button"
          onclick={() => void handleCancel()}
          class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          {isConverting ? 'Cancel conversion' : 'Cancel'}
        </button>
        <button
          type="button"
          disabled={isBusy ||
            isConverting ||
            isLoadingPreview ||
            !preview ||
            preview.convertCount === 0}
          onclick={() => void handleConfirmConvert()}
          class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:cursor-not-allowed disabled:opacity-45"
        >
          {#if isConverting}
            Converting…
          {:else if preview && preview.convertCount > 0}
            Convert {preview.convertCount} file{preview.convertCount === 1 ? '' : 's'}
          {:else}
            Convert
          {/if}
        </button>
      {/if}
    </div>
  </div>
</div>
