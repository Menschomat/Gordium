<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import ArrowSquareOut from 'phosphor-svelte/lib/ArrowSquareOut';
  import DownloadSimple from 'phosphor-svelte/lib/DownloadSimple';
  import Gear from 'phosphor-svelte/lib/Gear';
  import Info from 'phosphor-svelte/lib/Info';
  import LockSimple from 'phosphor-svelte/lib/LockSimple';
  import UploadSimple from 'phosphor-svelte/lib/UploadSimple';
  import { SvelteSet } from 'svelte/reactivity';
  import type { RekordboxSettings } from '$lib/features/workspace/api/workspace';
  import { pathBasename } from '$lib/features/workspace/state/helpers';
  import BulkActionBar from '$lib/ui/BulkActionBar.svelte';
  import DataTable from '$lib/ui/DataTable.svelte';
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

  const TAG_FIELDS = ['genre', 'title', 'artist', 'album', 'year', 'bpm', 'key', 'label'] as const;

  let subTab = $state<'pull' | 'push'>('pull');
  let pullTagFilter = $state<string>('all');
  let pushFilter = $state<'all' | 'relinks' | 'tags' | 'new'>('all');
  let pushTagFilter = $state<string>('all');
  let showPushGuide = $state(false);
  let scanReport = $state<RekordboxScanReport | null>(null);
  let lastExport = $state<RekordboxExportReport | null>(null);
  let blanksOnly = $state(true);
  let hasAutoScanned = false;
  const selectedIds = new SvelteSet<string>();

  const basePullTracks = $derived(
    (scanReport?.diffTracks ?? [])
      .map((t) => ({
        ...t,
        pullDiffs: t.diffs.filter(
          (d) => d.rekordboxValue !== null && (!blanksOnly || d.gordiumValue === null),
        ),
      }))
      .filter((t) => t.pullDiffs.length > 0),
  );

  const pullTagCounts = $derived(
    TAG_FIELDS.map((field) => ({
      field,
      label: fieldLabel(field),
      count: basePullTracks.filter((t) => t.pullDiffs.some((d) => d.field === field)).length,
    })).filter((entry) => entry.count > 0),
  );

  const effectivePullTagFilter = $derived(
    pullTagFilter === 'all' || pullTagCounts.some((t) => t.field === pullTagFilter)
      ? pullTagFilter
      : 'all',
  );

  const pullableTracks = $derived(
    effectivePullTagFilter === 'all'
      ? basePullTracks
      : basePullTracks
          .map((t) => ({
            ...t,
            pullDiffs: t.pullDiffs.filter((d) => d.field === effectivePullTagFilter),
          }))
          .filter((t) => t.pullDiffs.length > 0),
  );

  const unlockedPullTracks = $derived(pullableTracks.filter((t) => !t.id3Locked));

  const selectedPullCount = $derived(
    unlockedPullTracks.filter((t) => selectedIds.has(t.trackId)).length,
  );

  const outgoingMatchedTracks = $derived(
    (scanReport?.diffTracks ?? [])
      .map((t) => ({
        ...t,
        pushDiffs: t.diffs.filter((d) => d.gordiumValue !== null),
      }))
      .filter((t) => t.convertedFromFormat !== null || t.pushDiffs.length > 0),
  );

  const outgoingRelinkCount = $derived(
    outgoingMatchedTracks.filter((t) => t.convertedFromFormat !== null).length,
  );

  const outgoingTagCount = $derived(
    outgoingMatchedTracks.filter((t) => t.pushDiffs.length > 0).length,
  );

  const outgoingNewTracks = $derived(scanReport?.gordiumOnlyTracks ?? []);

  const pushBaseMatched = $derived(
    pushFilter === 'new'
      ? []
      : outgoingMatchedTracks.filter((t) => {
          if (pushFilter === 'relinks') return t.convertedFromFormat !== null;
          if (pushFilter === 'tags') return t.pushDiffs.length > 0;
          return true;
        }),
  );

  const pushTagCounts = $derived(
    TAG_FIELDS.map((field) => ({
      field,
      label: fieldLabel(field),
      count: pushBaseMatched.filter((t) => t.pushDiffs.some((d) => d.field === field)).length,
    })).filter((entry) => entry.count > 0),
  );

  const effectivePushTagFilter = $derived(
    pushFilter === 'new'
      ? 'all'
      : pushTagFilter === 'all' || pushTagCounts.some((t) => t.field === pushTagFilter)
        ? pushTagFilter
        : 'all',
  );

  const filteredOutgoingMatched = $derived(
    effectivePushTagFilter === 'all'
      ? pushBaseMatched
      : pushBaseMatched
          .map((t) => ({
            ...t,
            pushDiffs: t.pushDiffs.filter((d) => d.field === effectivePushTagFilter),
          }))
          .filter((t) => t.pushDiffs.length > 0),
  );

  const filteredOutgoingNew = $derived(
    (pushFilter === 'all' || pushFilter === 'new') && effectivePushTagFilter === 'all'
      ? outgoingNewTracks
      : [],
  );

  type OutgoingRow =
    | { kind: 'matched'; track: (typeof filteredOutgoingMatched)[number] }
    | { kind: 'new'; track: (typeof filteredOutgoingNew)[number] };

  const outgoingRows = $derived<OutgoingRow[]>([
    ...filteredOutgoingMatched.map((track) => ({ kind: 'matched' as const, track })),
    ...filteredOutgoingNew.map((track) => ({ kind: 'new' as const, track })),
  ]);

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
    for (const t of unlockedPullTracks) {
      selectedIds.add(t.trackId);
    }
  }

  function selectPullTagFilter(field: string) {
    pullTagFilter = field;
    selectedIds.clear();
  }

  function clearSelection() {
    selectedIds.clear();
  }

  async function handlePullSelected() {
    if (!scanReport || selectedIds.size === 0) return;
    const entries: RekordboxPullEntry[] = [];
    for (const track of pullableTracks) {
      if (!selectedIds.has(track.trackId) || track.id3Locked) continue;
      const fields = track.pullDiffs.map((d) => d.field);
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
          Pull to Audio Files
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

      {#if subTab === 'pull' && scanReport}
        <BulkActionBar
          label="Pull to Audio Files"
          sublabel={selectedPullCount > 0
            ? `${selectedPullCount} selected`
            : `${unlockedPullTracks.length} ready`}
          selectedCount={selectedPullCount}
          totalCount={unlockedPullTracks.length}
          onSelectAll={selectAllUnlocked}
          onClearSelection={clearSelection}
          actions={[
            {
              id: 'apply-pull',
              label:
                effectivePullTagFilter === 'all'
                  ? `Apply to audio files (${selectedPullCount})`
                  : `Apply ${fieldLabel(effectivePullTagFilter)} to audio files (${selectedPullCount})`,
              tone: 'primary',
              disabled: isBusy || selectedPullCount === 0,
              onclick: () => void handlePullSelected(),
            },
          ]}
        >
          {#snippet leading()}
            <label
              class="inline-flex cursor-pointer items-center gap-1.5 text-neutral-600 dark:text-neutral-300"
            >
              <input
                type="checkbox"
                bind:checked={blanksOnly}
                onchange={() => selectedIds.clear()}
                class="accent-amber-600"
              />
              <span>Fill blanks only</span>
            </label>
          {/snippet}
        </BulkActionBar>
      {:else if subTab === 'push'}
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            aria-expanded={showPushGuide}
            onclick={() => (showPushGuide = !showPushGuide)}
            class={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 font-medium ${
              showPushGuide
                ? 'border-neutral-400 bg-neutral-100 text-neutral-900 dark:border-neutral-600 dark:bg-neutral-800 dark:text-neutral-100'
                : 'border-neutral-300 text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800'
            }`}
          >
            <Info size={13} aria-hidden="true" />
            How to sync
          </button>
          <button
            type="button"
            disabled={isBusy}
            onclick={() => void handleExport()}
            class="inline-flex items-center gap-1.5 rounded-lg bg-amber-600 px-3 py-1.5 font-medium text-white hover:bg-amber-500 disabled:opacity-50"
          >
            <ArrowSquareOut size={13} aria-hidden="true" />
            Export Rekordbox XML
          </button>
        </div>
      {/if}
    </div>

    {#if subTab === 'pull'}
      <div
        class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
      >
        {#if scanReport && pullTagCounts.length > 0}
          <div
            class="flex flex-wrap items-center gap-1.5 border-b border-neutral-200 px-4 py-2 text-xs dark:border-neutral-800"
          >
            <span class="mr-1 text-2xs font-medium text-neutral-500 dark:text-neutral-400">
              Tag
            </span>
            <button
              type="button"
              aria-pressed={effectivePullTagFilter === 'all'}
              onclick={() => selectPullTagFilter('all')}
              class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                effectivePullTagFilter === 'all'
                  ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-900'
                  : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
              }`}
            >
              All tags ({basePullTracks.length})
            </button>
            {#each pullTagCounts as entry (entry.field)}
              <button
                type="button"
                aria-pressed={effectivePullTagFilter === entry.field}
                onclick={() => selectPullTagFilter(entry.field)}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  effectivePullTagFilter === entry.field
                    ? 'bg-amber-600 text-white'
                    : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
                }`}
              >
                {entry.label} ({entry.count})
              </button>
            {/each}
          </div>
        {/if}

        {#if !scanReport}
          <div class="flex h-48 items-center justify-center text-xs text-neutral-500">
            Click <strong>Reload XML</strong> to compare your Rekordbox collection with Gordium.
          </div>
        {:else if pullableTracks.length === 0}
          <div
            class="flex h-48 flex-col items-center justify-center gap-1 text-xs text-neutral-500"
          >
            <p class="font-medium text-neutral-800 dark:text-neutral-200">
              {blanksOnly
                ? 'No blank fields to fill from Rekordbox'
                : 'No pullable tags from Rekordbox'}
            </p>
            <p>
              {blanksOnly
                ? 'Uncheck "Fill blanks only" to include fields where Rekordbox differs from Gordium.'
                : `${scanReport.matchedCount} matched tracks checked against ${pathBasename(scanReport.xmlPath)}.`}
            </p>
          </div>
        {:else}
          <DataTable
            items={pullableTracks}
            getKey={(track) => track.trackId}
            ariaLabel="Pullable Rekordbox tracks"
            containerClass="min-h-0 flex-1 border-0 rounded-none"
            tableClass="text-xs"
            theadClass="bg-neutral-50 text-2xs dark:bg-neutral-900"
          >
            {#snippet header()}
              <tr>
                <th class="w-10 px-4 py-2">Select</th>
                <th class="px-3 py-2">Track</th>
                <th class="px-4 py-2">Tag changes</th>
              </tr>
            {/snippet}

            {#snippet row(track)}
              <tr>
                <td class="px-4 py-3 align-top">
                  <input
                    type="checkbox"
                    checked={selectedIds.has(track.trackId)}
                    disabled={track.id3Locked}
                    aria-label={`Select ${track.filename}`}
                    onchange={() => toggleTrack(track.trackId)}
                    class="mt-0.5 accent-amber-600"
                  />
                </td>
                <td class="px-3 py-3 align-top">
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
                </td>
                <td class="px-4 py-3">
                  <div class="flex flex-wrap gap-1.5">
                    {#each track.pullDiffs as diff (diff.field)}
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
                          {diff.rekordboxValue}
                        </span>
                      </span>
                    {/each}
                  </div>
                </td>
              </tr>
            {/snippet}
          </DataTable>
        {/if}
      </div>
    {:else}
      <!-- Push to Rekordbox -->
      <div class="flex min-h-0 flex-1 flex-col gap-3">
        {#if showPushGuide}
          <div class="grid shrink-0 gap-3 md:grid-cols-2">
            <section
              class="rounded-xl border border-neutral-200 bg-white p-3.5 text-xs dark:border-neutral-800 dark:bg-neutral-900"
            >
              <h3 class="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                Option A — Reload Tag (fastest)
              </h3>
              <p class="mt-1.5 leading-relaxed text-neutral-600 dark:text-neutral-400">
                Because Gordium writes genre, title, artist, album, year, and cover art directly
                into your audio files, existing Rekordbox tracks only need a tag reload.
              </p>
              <ol class="mt-2.5 list-decimal space-y-1 pl-4 text-neutral-700 dark:text-neutral-300">
                <li>Open Rekordbox and select your tracks in Collection.</li>
                <li>Right-click → <strong>Reload Tag</strong>.</li>
                <li>Your hot cues, memory cues, beatgrids, and playlists stay untouched.</li>
              </ol>
            </section>

            <section
              class="rounded-xl border border-neutral-200 bg-white p-3.5 text-xs dark:border-neutral-800 dark:bg-neutral-900"
            >
              <h3 class="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
                Option B — Export Rekordbox XML
              </h3>
              <p class="mt-1.5 leading-relaxed text-neutral-600 dark:text-neutral-400">
                Export <code>gordium-rekordbox.xml</code> with your Gordium tags, relinked
                <code>WAV → AIFF</code> paths (keeping <code>TrackID</code>, cues &amp; grids),
                untouched <code>RB-only</code> tracks, and <code>&lt;PLAYLISTS&gt;</code>.
              </p>
              <ol class="mt-2.5 list-decimal space-y-1 pl-4 text-neutral-700 dark:text-neutral-300">
                <li>Click <strong>Export Rekordbox XML</strong> above.</li>
                <li>In Rekordbox, delete the missing old <code>.wav</code> entries.</li>
                <li>
                  Import tracks/playlists from the <strong>rekordbox xml</strong> sidebar.
                </li>
              </ol>
            </section>
          </div>
        {/if}

        {#if lastExport}
          <p
            class="shrink-0 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 font-mono text-2xs break-all text-emerald-800 dark:text-emerald-200"
          >
            Exported {lastExport.exportedTracks} tracks ({lastExport.relinkedTracks} relinked,
            {lastExport.preservedCuesTracks} with preserved cues,
            {lastExport.passthroughTracks} RB-only kept,
            {lastExport.preservedPlaylists ? 'playlists preserved' : 'empty playlists'}) → {lastExport.outputPath}
          </p>
        {/if}

        <!-- Outgoing changes preview -->
        <div
          class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
        >
          <div
            class="flex flex-wrap items-center justify-between gap-2 border-b border-neutral-200 px-4 py-2.5 text-xs dark:border-neutral-800"
          >
            <div class="flex flex-wrap items-center gap-1.5">
              <span class="mr-1 font-medium text-neutral-900 dark:text-neutral-100">
                Outgoing changes
              </span>
              <button
                type="button"
                onclick={() => (pushFilter = 'all')}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  pushFilter === 'all'
                    ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-900'
                    : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
                }`}
              >
                All ({outgoingMatchedTracks.length + outgoingNewTracks.length})
              </button>
              <button
                type="button"
                onclick={() => (pushFilter = 'relinks')}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  pushFilter === 'relinks'
                    ? 'bg-sky-600 text-white'
                    : 'bg-sky-500/15 text-sky-800 hover:bg-sky-500/25 dark:text-sky-200'
                }`}
              >
                Format relinks ({outgoingRelinkCount})
              </button>
              <button
                type="button"
                onclick={() => (pushFilter = 'tags')}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  pushFilter === 'tags'
                    ? 'bg-amber-600 text-white'
                    : 'bg-amber-500/15 text-amber-800 hover:bg-amber-500/25 dark:text-amber-200'
                }`}
              >
                Tag updates ({outgoingTagCount})
              </button>
              <button
                type="button"
                onclick={() => (pushFilter = 'new')}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  pushFilter === 'new'
                    ? 'bg-emerald-600 text-white'
                    : 'bg-emerald-500/15 text-emerald-800 hover:bg-emerald-500/25 dark:text-emerald-200'
                }`}
              >
                New tracks ({outgoingNewTracks.length})
              </button>
            </div>
            {#if scanReport && scanReport.rekordboxOnlyCount > 0}
              <span class="text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
                + {scanReport.rekordboxOnlyCount} RB-only kept untouched
              </span>
            {/if}
          </div>

          {#if scanReport && pushTagCounts.length > 0 && pushFilter !== 'new'}
            <div
              class="flex flex-wrap items-center gap-1.5 border-b border-neutral-200 px-4 py-2 text-xs dark:border-neutral-800"
            >
              <span class="mr-1 text-2xs font-medium text-neutral-500 dark:text-neutral-400">
                Tag
              </span>
              <button
                type="button"
                aria-pressed={effectivePushTagFilter === 'all'}
                onclick={() => (pushTagFilter = 'all')}
                class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                  effectivePushTagFilter === 'all'
                    ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-900'
                    : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
                }`}
              >
                All tags ({pushBaseMatched.length})
              </button>
              {#each pushTagCounts as entry (entry.field)}
                <button
                  type="button"
                  aria-pressed={effectivePushTagFilter === entry.field}
                  onclick={() => (pushTagFilter = entry.field)}
                  class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
                    effectivePushTagFilter === entry.field
                      ? 'bg-amber-600 text-white'
                      : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
                  }`}
                >
                  {entry.label} ({entry.count})
                </button>
              {/each}
            </div>
          {/if}

          {#if !scanReport}
            <div class="flex h-32 items-center justify-center text-xs text-neutral-500">
              Click <strong>Reload XML</strong> to preview outgoing changes.
            </div>
          {:else if outgoingRows.length === 0}
            <div class="flex h-32 items-center justify-center text-xs text-neutral-500">
              No outgoing changes in this view.
            </div>
          {:else}
            <DataTable
              items={outgoingRows}
              getKey={(entry) => `${entry.kind}:${entry.track.trackId}`}
              ariaLabel="Outgoing Rekordbox changes"
              containerClass="min-h-0 flex-1 border-0 rounded-none"
              tableClass="text-xs"
              theadClass="bg-neutral-50 text-2xs dark:bg-neutral-900"
            >
              {#snippet header()}
                <tr>
                  <th class="px-4 py-2">Track</th>
                  <th class="px-4 py-2">Changes</th>
                </tr>
              {/snippet}

              {#snippet row(entry)}
                {#if entry.kind === 'matched'}
                  <tr>
                    <td class="px-4 py-2.5 align-top">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                          {entry.track.filename}
                        </span>
                        <span
                          class="rounded bg-neutral-100 px-1.5 py-0.5 text-2xs text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
                        >
                          {entry.track.format}
                        </span>
                        {#if entry.track.convertedFromFormat}
                          <span
                            class="rounded bg-sky-500/15 px-1.5 py-0.5 text-2xs font-medium text-sky-800 dark:text-sky-200"
                          >
                            {entry.track.convertedFromFormat} → {entry.track.format}
                          </span>
                        {/if}
                      </div>
                    </td>
                    <td class="px-4 py-2.5">
                      {#if entry.track.pushDiffs.length > 0}
                        <div class="flex flex-wrap gap-1.5">
                          {#each entry.track.pushDiffs as diff (diff.field)}
                            <span
                              class="inline-flex max-w-full items-center gap-1 rounded-md border border-neutral-200 bg-neutral-50 px-2 py-0.5 text-2xs dark:border-neutral-700 dark:bg-neutral-800/70"
                            >
                              <strong class="text-neutral-500 dark:text-neutral-400">
                                {fieldLabel(diff.field)}:
                              </strong>
                              <span
                                class="truncate text-neutral-600 line-through dark:text-neutral-400"
                              >
                                {diff.rekordboxValue ?? 'Empty'}
                              </span>
                              <span aria-hidden="true">→</span>
                              <span
                                class="truncate font-medium text-emerald-700 dark:text-emerald-300"
                              >
                                {diff.gordiumValue}
                              </span>
                            </span>
                          {/each}
                        </div>
                      {/if}
                    </td>
                  </tr>
                {:else}
                  <tr>
                    <td class="px-4 py-2.5">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                          {entry.track.filename}
                        </span>
                        <span
                          class="rounded bg-neutral-100 px-1.5 py-0.5 text-2xs text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
                        >
                          {entry.track.format}
                        </span>
                        <span
                          class="rounded bg-emerald-500/15 px-1.5 py-0.5 text-2xs font-medium text-emerald-800 dark:text-emerald-200"
                        >
                          New
                        </span>
                      </div>
                    </td>
                    <td class="px-4 py-2.5">
                      {#if entry.track.genre}
                        <span
                          class="rounded border border-neutral-200 bg-neutral-50 px-2 py-0.5 text-2xs text-neutral-700 dark:border-neutral-700 dark:bg-neutral-800/70 dark:text-neutral-200"
                        >
                          Genre: {entry.track.genre}
                        </span>
                      {/if}
                    </td>
                  </tr>
                {/if}
              {/snippet}
            </DataTable>
          {/if}
        </div>
      </div>
    {/if}
  {/if}
</div>
