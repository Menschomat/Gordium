<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import ArrowSquareOut from 'phosphor-svelte/lib/ArrowSquareOut';
  import DownloadSimple from 'phosphor-svelte/lib/DownloadSimple';
  import Gear from 'phosphor-svelte/lib/Gear';
  import LockSimple from 'phosphor-svelte/lib/LockSimple';
  import UploadSimple from 'phosphor-svelte/lib/UploadSimple';
  import { SvelteSet } from 'svelte/reactivity';
  import type { RekordboxSettings } from '$lib/features/workspace/api/workspace';
  import { pathBasename } from '$lib/features/workspace/state/helpers';
  import type {
    RekordboxExportReport,
    RekordboxPullEntry,
    RekordboxPullReport,
    RekordboxScanReport,
  } from '../api/rekordbox';

  interface Props {
    settings: RekordboxSettings;
    isBusy: boolean;
    onScan: () => Promise<RekordboxScanReport | null>;
    onApplyPull: (entries: RekordboxPullEntry[]) => Promise<RekordboxPullReport | null>;
    onExportXml: (outputPath: string | null) => Promise<RekordboxExportReport | null>;
    onOpenSettings: () => void;
  }

  let { settings, isBusy, onScan, onApplyPull, onExportXml, onOpenSettings }: Props = $props();

  let subTab = $state<'pull' | 'push'>('pull');
  let scanReport = $state<RekordboxScanReport | null>(null);
  let lastExport = $state<RekordboxExportReport | null>(null);
  let blanksOnly = $state(false);
  let hasAutoScanned = false;
  const selectedIds = new SvelteSet<string>();

  const unlockedDiffTracks = $derived((scanReport?.diffTracks ?? []).filter((t) => !t.id3Locked));

  async function runScan() {
    const report = await onScan();
    if (report) {
      scanReport = report;
      selectedIds.clear();
    }
  }

  $effect(() => {
    if (!hasAutoScanned && settings.enabled && settings.xmlPath) {
      hasAutoScanned = true;
      void runScan();
    }
  });

  function toggleTrack(trackId: string) {
    if (selectedIds.has(trackId)) {
      selectedIds.delete(trackId);
    } else {
      selectedIds.add(trackId);
    }
  }

  function selectAllUnlocked() {
    selectedIds.clear();
    for (const t of unlockedDiffTracks) {
      selectedIds.add(t.trackId);
    }
  }

  function clearSelection() {
    selectedIds.clear();
  }

  async function handlePullSelected() {
    if (!scanReport || selectedIds.size === 0) return;
    const entries: RekordboxPullEntry[] = [];
    for (const track of scanReport.diffTracks) {
      if (!selectedIds.has(track.trackId) || track.id3Locked) continue;
      const fields = track.diffs
        .filter((d) => {
          if (!d.rekordboxValue) return false;
          if (blanksOnly && d.gordiumValue) return false;
          return true;
        })
        .map((d) => d.field);
      if (fields.length > 0) {
        entries.push({ trackId: track.trackId, fields });
      }
    }
    if (entries.length === 0) return;
    const res = await onApplyPull(entries);
    if (res) {
      await runScan();
    }
  }

  async function handleExport() {
    const res = await onExportXml(settings.exportXmlPath);
    if (res) {
      lastExport = res;
    }
  }

  function fieldLabel(field: string): string {
    const labels: Record<string, string> = {
      title: 'Title',
      artist: 'Artist',
      album: 'Album',
      genre: 'Genre',
      year: 'Year',
      bpm: 'BPM',
      key: 'Key',
      label: 'Label',
    };
    return labels[field] ?? field;
  }
</script>

<div class="mx-auto flex h-full w-full max-w-5xl flex-col gap-4">
  {#if !settings.xmlPath}
    <div
      class="flex flex-1 flex-col items-center justify-center rounded-2xl border border-dashed border-neutral-300 bg-white/60 p-8 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
    >
      <h2 class="text-base font-semibold">Configure Rekordbox XML</h2>
      <p class="mt-2 max-w-md text-xs leading-relaxed text-neutral-600 dark:text-neutral-400">
        In Rekordbox, run <strong>File → Export Collection in xml format</strong>, then point
        Gordium to that XML file in Settings to compare tags and sync changes back to your audio
        files.
      </p>
      <button
        type="button"
        onclick={onOpenSettings}
        class="mt-4 inline-flex items-center gap-1.5 rounded-lg bg-amber-600 px-3.5 py-2 text-xs font-medium text-white hover:bg-amber-500"
      >
        <Gear size={14} aria-hidden="true" />
        Open Settings
      </button>
    </div>
  {:else}
    <!-- Top bar -->
    <div
      class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-neutral-200 bg-white px-3.5 py-2.5 text-xs dark:border-neutral-800 dark:bg-neutral-900"
    >
      <div class="flex flex-wrap items-center gap-2">
        <span class="font-medium text-neutral-900 dark:text-neutral-100">
          {pathBasename(settings.xmlPath)}
        </span>
        {#if scanReport}
          <span
            class="rounded-full bg-neutral-100 px-2 py-0.5 text-2xs tabular-nums dark:bg-neutral-800"
          >
            {scanReport.matchedCount} matched
          </span>
          {#if scanReport.formatConvertedCount > 0}
            <span
              class="rounded-full bg-sky-500/15 px-2 py-0.5 text-2xs font-medium text-sky-800 tabular-nums dark:text-sky-200"
            >
              {scanReport.formatConvertedCount} format changed
            </span>
          {/if}
          <span
            class="rounded-full bg-amber-500/15 px-2 py-0.5 text-2xs font-medium text-amber-800 tabular-nums dark:text-amber-200"
          >
            {scanReport.diffTracks.length} diffs
          </span>
          <span
            class="rounded-full bg-emerald-500/15 px-2 py-0.5 text-2xs text-emerald-800 tabular-nums dark:text-emerald-200"
          >
            {scanReport.inSyncCount} in sync
          </span>
          {#if scanReport.rekordboxOnlyCount > 0}
            <span class="text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
              {scanReport.rekordboxOnlyCount} RB only
            </span>
          {/if}
          {#if scanReport.gordiumOnlyCount > 0}
            <span class="text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
              {scanReport.gordiumOnlyCount} Gordium only
            </span>
          {/if}
        {/if}
      </div>

      <div class="flex items-center gap-1.5">
        <button
          type="button"
          disabled={isBusy}
          onclick={() => void runScan()}
          class="inline-flex items-center gap-1.5 rounded-lg border border-neutral-300 px-2.5 py-1.5 font-medium hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:hover:bg-neutral-800"
        >
          <ArrowsClockwise size={13} aria-hidden="true" />
          Reload XML
        </button>
        <button
          type="button"
          aria-label="Rekordbox settings"
          title="Configure Rekordbox XML paths"
          onclick={onOpenSettings}
          class="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-neutral-300 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
        >
          <Gear size={14} aria-hidden="true" />
        </button>
      </div>
    </div>

    <!-- Sub-tabs -->
    <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
      <div
        class="inline-flex rounded-lg border border-neutral-200 bg-neutral-100 p-0.5 dark:border-neutral-800 dark:bg-neutral-900"
      >
        <button
          type="button"
          onclick={() => (subTab = 'pull')}
          class={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium ${
            subTab === 'pull'
              ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
              : 'text-neutral-600 dark:text-neutral-400'
          }`}
        >
          <DownloadSimple size={13} aria-hidden="true" />
          Pull to Files
        </button>
        <button
          type="button"
          onclick={() => (subTab = 'push')}
          class={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium ${
            subTab === 'push'
              ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
              : 'text-neutral-600 dark:text-neutral-400'
          }`}
        >
          <UploadSimple size={13} aria-hidden="true" />
          Push to Rekordbox
        </button>
      </div>

      {#if subTab === 'pull' && scanReport && scanReport.diffTracks.length > 0}
        <div class="flex flex-wrap items-center gap-2">
          <label
            class="inline-flex cursor-pointer items-center gap-1.5 text-neutral-600 dark:text-neutral-300"
          >
            <input type="checkbox" bind:checked={blanksOnly} class="accent-amber-600" />
            <span>Fill blanks only</span>
          </label>
          <button
            type="button"
            onclick={selectAllUnlocked}
            class="rounded-md border border-neutral-300 px-2 py-1 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
          >
            Select all
          </button>
          {#if selectedIds.size > 0}
            <button
              type="button"
              onclick={clearSelection}
              class="rounded-md border border-neutral-300 px-2 py-1 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
            >
              Clear
            </button>
          {/if}
          <button
            type="button"
            disabled={isBusy || selectedIds.size === 0}
            onclick={() => void handlePullSelected()}
            class="rounded-lg bg-amber-600 px-3 py-1.5 font-medium text-white hover:bg-amber-500 disabled:opacity-45"
          >
            Write selected to files ({selectedIds.size})
          </button>
        </div>
      {/if}
    </div>

    {#if subTab === 'pull'}
      <div
        class="min-h-0 flex-1 overflow-y-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
      >
        {#if !scanReport}
          <div class="flex h-48 items-center justify-center text-xs text-neutral-500">
            Click <strong>Reload XML</strong> to compare your Rekordbox collection with Gordium.
          </div>
        {:else if scanReport.diffTracks.length === 0}
          <div
            class="flex h-48 flex-col items-center justify-center gap-1 text-xs text-neutral-500"
          >
            <p class="font-medium text-neutral-800 dark:text-neutral-200">
              All matched tracks are in sync
            </p>
            <p>
              {scanReport.matchedCount} matched tracks checked against {pathBasename(
                scanReport.xmlPath,
              )}.
            </p>
          </div>
        {:else}
          <ul class="divide-y divide-neutral-200 text-xs dark:divide-neutral-800">
            {#each scanReport.diffTracks as track (track.trackId)}
              <li class="flex items-start gap-3 px-4 py-3">
                <input
                  type="checkbox"
                  checked={selectedIds.has(track.trackId)}
                  disabled={track.id3Locked}
                  aria-label={`Select ${track.filename}`}
                  onchange={() => toggleTrack(track.trackId)}
                  class="mt-1 accent-amber-600"
                />
                <div class="min-w-0 flex-1 space-y-1.5">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                      {track.filename}
                    </span>
                    <span
                      class="rounded bg-neutral-100 px-1.5 py-0.5 text-2xs text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
                    >
                      {track.format}
                    </span>
                    {#if track.convertedFromFormat}
                      <span
                        title={`Rekordbox points to the old ${track.convertedFromFormat} file; exporting XML will relink cues & playlists to this ${track.format} file.`}
                        class="rounded bg-sky-500/15 px-1.5 py-0.5 text-2xs font-medium text-sky-800 dark:text-sky-200"
                      >
                        {track.convertedFromFormat} → {track.format}
                      </span>
                    {/if}
                    {#if track.id3Locked}
                      <span
                        class="inline-flex items-center gap-1 rounded bg-amber-500/15 px-1.5 py-0.5 text-2xs font-medium text-amber-800 dark:text-amber-200"
                      >
                        <LockSimple size={11} aria-hidden="true" />
                        Locked (convert to AIFF)
                      </span>
                    {/if}
                  </div>
                  <div class="flex flex-wrap gap-1.5">
                    {#each track.diffs as diff (diff.field)}
                      <span
                        class="inline-flex max-w-full items-center gap-1 rounded-md border border-neutral-200 bg-neutral-50 px-2 py-0.5 text-2xs dark:border-neutral-700 dark:bg-neutral-800/70"
                      >
                        <strong class="text-neutral-500 dark:text-neutral-400">
                          {fieldLabel(diff.field)}:
                        </strong>
                        <span class="truncate text-neutral-600 line-through dark:text-neutral-400">
                          {diff.gordiumValue ?? 'Empty'}
                        </span>
                        <span aria-hidden="true">→</span>
                        <span class="truncate font-medium text-emerald-700 dark:text-emerald-300">
                          {diff.rekordboxValue ?? 'Empty'}
                        </span>
                      </span>
                    {/each}
                  </div>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {:else}
      <!-- Push to Rekordbox -->
      <div class="grid gap-3 md:grid-cols-2">
        <section
          class="rounded-xl border border-neutral-200 bg-white p-4 text-xs dark:border-neutral-800 dark:bg-neutral-900"
        >
          <h3 class="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            Option A — Reload Tag (fastest)
          </h3>
          <p class="mt-1.5 leading-relaxed text-neutral-600 dark:text-neutral-400">
            Because Gordium writes genre, title, artist, album, year, and cover art directly into
            your audio files, existing Rekordbox tracks only need a tag reload.
          </p>
          <ol class="mt-3 list-decimal space-y-1 pl-4 text-neutral-700 dark:text-neutral-300">
            <li>Open Rekordbox and select your tracks in Collection.</li>
            <li>Right-click → <strong>Reload Tag</strong>.</li>
            <li>Your hot cues, memory cues, beatgrids, and playlists stay untouched.</li>
          </ol>
        </section>

        <section
          class="flex flex-col justify-between rounded-xl border border-neutral-200 bg-white p-4 text-xs dark:border-neutral-800 dark:bg-neutral-900"
        >
          <div>
            <h3 class="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
              Option B — Export Rekordbox XML
            </h3>
            <p class="mt-1.5 leading-relaxed text-neutral-600 dark:text-neutral-400">
              Export a fresh <code>gordium-rekordbox.xml</code> with updated tags and file paths.
              Format conversions (e.g. <code>WAV → AIFF</code>) are relinked by
              <code>TrackID</code> so existing <code>&lt;TEMPO&gt;</code> beatgrids,
              <code>&lt;POSITION_MARK&gt;</code> cues, and <code>&lt;PLAYLISTS&gt;</code> stay intact.
            </p>
            <ol class="mt-3 list-decimal space-y-1 pl-4 text-neutral-700 dark:text-neutral-300">
              <li>Click <strong>Export Rekordbox XML</strong> below.</li>
              <li>In Rekordbox, delete the missing old <code>.wav</code> entries.</li>
              <li>Import your tracks/playlists from the <strong>rekordbox xml</strong> sidebar.</li>
            </ol>
            {#if lastExport}
              <p
                class="mt-3 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-2 font-mono text-2xs break-all text-emerald-800 dark:text-emerald-200"
              >
                Exported {lastExport.exportedTracks} tracks ({lastExport.relinkedTracks} relinked,
                {lastExport.preservedCuesTracks} with preserved cues,
                {lastExport.preservedPlaylists ? 'playlists preserved' : 'empty playlists'}) → {lastExport.outputPath}
              </p>
            {/if}
          </div>

          <div class="mt-4 flex items-center gap-2">
            <button
              type="button"
              disabled={isBusy}
              onclick={() => void handleExport()}
              class="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 px-3.5 py-2 font-medium text-white hover:bg-amber-500 disabled:opacity-50"
            >
              <ArrowSquareOut size={14} aria-hidden="true" />
              Export Rekordbox XML
            </button>
          </div>
        </section>
      </div>
    {/if}
  {/if}
</div>
