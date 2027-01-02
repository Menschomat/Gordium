<script lang="ts">
  import { onMount } from 'svelte';
  import DataTable from '$lib/ui/DataTable.svelte';
  import Modal from '$lib/ui/Modal.svelte';
  import {
    formatBytes,
    type ConversionPreview,
    type ConversionReport,
    type ConversionTargetFormat,
    type PlayerProfile,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    trackIds: string[];
    isBusy: boolean;
    forPlayerProfile?: PlayerProfile | null;
    onPreviewConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
      forPlayerId?: string | null,
    ) => Promise<ConversionPreview | null>;
    onRunConvert: (
      trackIds: string[],
      targetFormat: ConversionTargetFormat,
      forPlayerId?: string | null,
    ) => Promise<ConversionReport | null>;
    onCancelConvert: () => Promise<void>;
    onClose: () => void;
  }

  let {
    trackIds,
    isBusy,
    forPlayerProfile = null,
    onPreviewConvert,
    onRunConvert,
    onCancelConvert,
    onClose,
  }: Props = $props();

  let targetFormat = $state<ConversionTargetFormat>('aiff');
  let preview = $state<ConversionPreview | null>(null);
  let report = $state<ConversionReport | null>(null);
  let isConverting = $state(false);
  let isLoadingPreview = $state(true);

  onMount(async () => {
    try {
      preview = await onPreviewConvert(trackIds, targetFormat, forPlayerProfile?.id ?? null);
    } finally {
      isLoadingPreview = false;
    }
  });

  async function handleConfirmConvert() {
    if (!preview || preview.convertCount === 0 || isConverting) return;
    isConverting = true;
    try {
      const result = await onRunConvert(trackIds, targetFormat, forPlayerProfile?.id ?? null);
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

<Modal
  title={forPlayerProfile
    ? `Make compatible for ${forPlayerProfile.name}`
    : 'Convert non-standard files to AIFF'}
  subtitle="Replaces each converted file in its library folder after verifying audio and metadata."
  titleId="convert-modal-title"
  maxWidth="max-w-2xl"
  closeDisabled={isConverting}
  {onClose}
>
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

    <DataTable
      items={report.items}
      getKey={(item, i) => `${item.trackId}-${i}`}
      ariaLabel="Conversion results"
      containerClass="mt-3 max-h-72"
      tableClass="text-xs"
      theadClass="bg-neutral-50 text-2xs dark:bg-neutral-900"
    >
      {#snippet header()}
        <tr>
          <th class="px-3 py-1.5">File</th>
          <th class="px-3 py-1.5 text-right">Status</th>
        </tr>
      {/snippet}

      {#snippet row(item)}
        <tr>
          <td class="px-3 py-2">
            <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
              {item.sourceFilename}
            </div>
            <div class="text-neutral-500 dark:text-neutral-400">{item.message}</div>
          </td>
          <td class="px-3 py-2 text-right align-top">
            <span
              class={`shrink-0 rounded-full px-2 py-0.5 text-2xs font-semibold uppercase ${
                item.status === 'verified'
                  ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                  : item.status === 'failed'
                    ? 'bg-red-500/15 text-red-700 dark:text-red-300'
                    : 'bg-neutral-500/15 text-neutral-600 dark:text-neutral-300'
              }`}
            >
              {item.status}
            </span>
          </td>
        </tr>
      {/snippet}
    </DataTable>
  {:else if isLoadingPreview}
    <p class="py-8 text-center text-xs text-neutral-500 dark:text-neutral-400">
      Scanning files to convert…
    </p>
  {:else if !preview || preview.convertCount === 0}
    <p class="py-8 text-center text-xs text-neutral-500 dark:text-neutral-400">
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
          class="py-1 text-xs"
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
      Each WAV is transcoded to a temporary AIFF, tagged with its preserved metadata and verified
      before the original WAV is replaced in place. Make sure your library folder is backed up
      regularly.
    </div>

    {#if preview.lossyWarningCount > 0}
      <div
        class="mb-4 rounded-lg border border-amber-500/40 bg-amber-500/15 p-3 text-xs text-amber-900 dark:text-amber-100"
      >
        {preview.lossyWarningCount} lossy source file(s): converting does not restore lost audio quality.
      </div>
    {/if}

    <DataTable
      items={preview.items}
      getKey={(item, i) => `${item.trackId}-${i}`}
      ariaLabel="Conversion preview"
      containerClass="max-h-72"
      tableClass="text-xs"
      theadClass="bg-neutral-50 text-2xs dark:bg-neutral-900"
    >
      {#snippet header()}
        <tr>
          <th class="px-3 py-1.5">File</th>
          <th class="px-3 py-1.5 text-right">Size</th>
        </tr>
      {/snippet}

      {#snippet row(item)}
        <tr>
          <td class="px-3 py-2">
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
              <div class="mt-0.5 text-2xs text-amber-700 dark:text-amber-300">
                {warning}
              </div>
            {/each}
          </td>
          <td
            class="px-3 py-2 text-right align-top text-2xs text-neutral-500 tabular-nums dark:text-neutral-400"
          >
            {item.action === 'convert' ? `~${formatBytes(item.estimatedBytes)}` : 'Skipped'}
          </td>
        </tr>
      {/snippet}
    </DataTable>
  {/if}

  {#snippet footer()}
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
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:cursor-not-allowed disabled:opacity-50"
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
  {/snippet}
</Modal>
