<script lang="ts">
  import DataTable from '$lib/ui/DataTable.svelte';
  import Modal from '$lib/ui/Modal.svelte';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import {
    formatDuration,
    type BatchApplyCandidate,
    type BatchLookupReport,
    type MusicBrainzCandidate,
  } from '$lib/features/workspace/api/workspace';
  import { confidenceBadgeClass } from '$lib/features/workspace/state/helpers';

  interface Props {
    trackIds: string[];
    isBusy: boolean;
    onRunBatchLookup: (trackIds: string[]) => Promise<BatchLookupReport | null>;
    onCancelBatchLookup: () => Promise<void>;
    onApplyBatchMatches: (entries: BatchApplyCandidate[]) => Promise<boolean>;
    onClose: () => void;
  }

  let {
    trackIds,
    isBusy,
    onRunBatchLookup,
    onCancelBatchLookup,
    onApplyBatchMatches,
    onClose,
  }: Props = $props();

  let isScanning = $state(false);
  let report = $state<BatchLookupReport | null>(null);
  let fillBlanksOnly = $state(true);
  const checkedIds = new SvelteSet<string>();
  const chosenCandidateIdx = new SvelteMap<string, number>();

  const badgeClass = confidenceBadgeClass;

  async function startLookup() {
    if (isScanning || trackIds.length === 0) return;
    isScanning = true;
    report = null;
    checkedIds.clear();
    chosenCandidateIdx.clear();
    try {
      const res = await onRunBatchLookup(trackIds);
      if (res) {
        report = res;
        // Pre-select ONLY high-confidence matches — never Medium or Low.
        for (const item of res.items) {
          if (item.candidates[0]?.confidence === 'high') {
            checkedIds.add(item.trackId);
          }
          if (item.candidates.length > 0) {
            chosenCandidateIdx.set(item.trackId, 0);
          }
        }
      }
    } finally {
      isScanning = false;
    }
  }

  function selectedCandidate(
    trackId: string,
    candidates: MusicBrainzCandidate[],
  ): MusicBrainzCandidate | null {
    if (candidates.length === 0) return null;
    const idx = chosenCandidateIdx.get(trackId) ?? 0;
    return candidates[idx] ?? candidates[0] ?? null;
  }

  function toggleRow(trackId: string) {
    if (checkedIds.has(trackId)) {
      checkedIds.delete(trackId);
    } else {
      checkedIds.add(trackId);
    }
  }

  async function handleApply() {
    if (!report || checkedIds.size === 0) return;
    const entries: BatchApplyCandidate[] = [];
    for (const item of report.items) {
      if (!checkedIds.has(item.trackId)) continue;
      const cand = selectedCandidate(item.trackId, item.candidates);
      if (!cand) continue;
      entries.push({
        trackId: item.trackId,
        mbid: cand.mbid,
        title: cand.title,
        artist: cand.artist,
        releaseAlbum: cand.releaseAlbum,
        year: cand.year,
        url: cand.url,
        fillBlanksOnly,
      });
    }
    if (entries.length === 0) return;
    const ok = await onApplyBatchMatches(entries);
    if (ok) onClose();
  }
</script>

<Modal
  title="Batch MusicBrainz Lookup"
  subtitle={`${trackIds.length} track${trackIds.length === 1 ? '' : 's'} selected · ~${Math.ceil(trackIds.length * 1.1)}s at 1 req/sec · sends artist/title query only, never audio or paths.`}
  titleId="batch-mb-title"
  maxWidth="max-w-4xl"
  closeDisabled={isScanning}
  bodyClass="px-5 py-4 text-xs"
  {onClose}
>
  {#if !report && !isScanning}
    <div
      class="space-y-3 rounded-lg border border-neutral-200 bg-neutral-50/70 p-4 dark:border-neutral-800 dark:bg-neutral-950/50"
    >
      <p class="text-neutral-700 dark:text-neutral-300">
        Queries the free official MusicBrainz WS/2 API sequentially (respecting their 1
        request/second limit). Nothing is modified until you review the matches — only
        <strong>High confidence</strong> matches are pre-checked by default.
      </p>
      <button
        type="button"
        disabled={isBusy || trackIds.length === 0}
        onclick={() => void startLookup()}
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-45"
      >
        Start lookup ({trackIds.length} track{trackIds.length === 1 ? '' : 's'})
      </button>
    </div>
  {:else if isScanning}
    <div class="flex flex-col items-center justify-center gap-3 py-12 text-center">
      <p class="text-sm font-medium text-neutral-800 dark:text-neutral-200">
        Querying MusicBrainz for {trackIds.length} track{trackIds.length === 1 ? '' : 's'}…
      </p>
      <p class="text-neutral-500 dark:text-neutral-400">Rate-limited to ~1 request/second.</p>
      <button
        type="button"
        onclick={() => void onCancelBatchLookup()}
        class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
      >
        Cancel lookup
      </button>
    </div>
  {:else if report}
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-2 tabular-nums">
        <span
          class="rounded-full bg-emerald-500/15 px-2 py-0.5 font-semibold text-emerald-800 dark:text-emerald-200"
        >
          {report.highCount} high
        </span>
        <span
          class="rounded-full bg-amber-500/15 px-2 py-0.5 font-semibold text-amber-800 dark:text-amber-200"
        >
          {report.mediumCount} medium
        </span>
        <span
          class="rounded-full bg-red-500/15 px-2 py-0.5 font-semibold text-red-800 dark:text-red-200"
        >
          {report.lowCount} low
        </span>
        <span class="text-neutral-500 dark:text-neutral-400">
          {report.noMatchCount} no match
          {#if report.errorCount > 0}
            · {report.errorCount} error
          {/if}
          {#if report.wasCanceled}
            · canceled
          {/if}
        </span>
      </div>

      <label
        class="inline-flex cursor-pointer items-center gap-1.5 text-neutral-700 dark:text-neutral-300"
      >
        <input type="checkbox" bind:checked={fillBlanksOnly} class="accent-amber-600" />
        Fill blanks only (recommended)
      </label>
    </div>

    <DataTable
      items={report.items}
      getKey={(item) => item.trackId}
      ariaLabel="MusicBrainz match results"
      containerClass="max-h-80"
      tableClass="text-xs"
      theadClass="bg-neutral-50 text-2xs dark:bg-neutral-900"
    >
      {#snippet header()}
        <tr>
          <th class="w-10 px-3 py-1.5">Apply</th>
          <th class="px-3 py-1.5">Track &amp; candidate</th>
          <th class="px-3 py-1.5 text-right">Confidence</th>
        </tr>
      {/snippet}

      {#snippet row(item)}
        <tr>
          <td class="px-3 py-2.5 align-top">
            <input
              type="checkbox"
              aria-label={`Apply match for ${item.filename}`}
              disabled={item.candidates.length === 0 || item.canceled}
              checked={checkedIds.has(item.trackId)}
              onchange={() => toggleRow(item.trackId)}
              class="mt-0.5 accent-amber-600"
            />
          </td>
          <td class="px-3 py-2.5">
            <div class="space-y-1">
              <div class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                {item.filename}
              </div>

              {#if item.error}
                <p class="text-2xs text-red-600 dark:text-red-400">{item.error}</p>
              {:else if item.candidates.length > 0}
                <div class="flex flex-wrap items-center gap-2">
                  <select
                    aria-label={`Candidate for ${item.filename}`}
                    value={chosenCandidateIdx.get(item.trackId) ?? 0}
                    onchange={(e) =>
                      chosenCandidateIdx.set(item.trackId, Number(e.currentTarget.value))}
                    class="max-w-full py-1 text-2xs"
                  >
                    {#each item.candidates as cand, idx (cand.mbid)}
                      <option value={idx}>
                        {cand.artist} — {cand.title}
                        {cand.releaseAlbum ? ` · ${cand.releaseAlbum}` : ''}
                        {cand.year ? ` (${cand.year})` : ''}
                        {cand.durationSecs ? ` · ${formatDuration(cand.durationSecs)}` : ''}
                      </option>
                    {/each}
                  </select>
                </div>
                {#if selectedCandidate(item.trackId, item.candidates)}
                  <div class="flex flex-wrap gap-1.5 text-2xs">
                    {#each selectedCandidate(item.trackId, item.candidates)?.reasons ?? [] as reason, ri (ri)}
                      <span
                        class="rounded bg-emerald-500/10 px-1.5 py-0.5 text-emerald-800 dark:text-emerald-200"
                      >
                        {reason}
                      </span>
                    {/each}
                    {#each selectedCandidate(item.trackId, item.candidates)?.warnings ?? [] as warning, wi (wi)}
                      <span
                        class="rounded bg-amber-500/10 px-1.5 py-0.5 text-amber-800 dark:text-amber-200"
                      >
                        {warning}
                      </span>
                    {/each}
                  </div>
                {/if}
              {/if}
            </div>
          </td>
          <td class="px-3 py-2.5 text-right align-top whitespace-nowrap">
            {#if item.canceled}
              <span class="text-neutral-500 dark:text-neutral-400">Canceled</span>
            {:else if item.error}
              <span class="text-red-600 dark:text-red-400">Error</span>
            {:else if item.candidates.length === 0}
              <span class="text-neutral-500 dark:text-neutral-400">No match</span>
            {:else}
              <span
                class={`rounded-full px-2 py-0.5 text-2xs font-semibold uppercase ${badgeClass(selectedCandidate(item.trackId, item.candidates)?.confidence ?? 'low')}`}
              >
                {selectedCandidate(item.trackId, item.candidates)?.confidence}
                ({selectedCandidate(item.trackId, item.candidates)?.confidenceScore}%)
              </span>
            {/if}
          </td>
        </tr>
      {/snippet}
    </DataTable>
  {/if}
  {#snippet footer()}
    <button
      type="button"
      disabled={isScanning}
      onclick={onClose}
      class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 disabled:opacity-40 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
    >
      {report ? 'Close' : 'Cancel'}
    </button>
    {#if report}
      <button
        type="button"
        disabled={isBusy || checkedIds.size === 0}
        onclick={() => void handleApply()}
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-45"
      >
        Apply {checkedIds.size} match{checkedIds.size === 1 ? '' : 'es'}
      </button>
    {/if}
  {/snippet}
</Modal>
