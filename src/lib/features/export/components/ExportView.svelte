<script lang="ts">
  import {
    formatBytes,
    formatDuration,
    type CollisionPolicy,
    type ExportJobReport,
    type ExportJobRequest,
    type ExportPreview,
    type ExportTargetFormat,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    snapshot: WorkspaceSnapshot;
    isBusy: boolean;
    onPickDestination: () => Promise<string | null>;
    onPreviewExport: (request: ExportJobRequest) => Promise<ExportPreview | null>;
    onRunExport: (request: ExportJobRequest) => Promise<ExportJobReport | null>;
    onCancelExport: () => Promise<void>;
  }

  let { snapshot, isBusy, onPickDestination, onPreviewExport, onRunExport, onCancelExport }: Props =
    $props();

  let scope = $state<'assigned' | 'all'>('assigned');
  let destinationDir = $state('');
  let targetFormat = $state<ExportTargetFormat>('aiff');
  let includeCompressed = $state(false);
  let collisionPolicy = $state<CollisionPolicy>('unique_name');
  let preview = $state<ExportPreview | null>(null);
  let report = $state<ExportJobReport | null>(null);
  let isExporting = $state(false);

  const selectedTrackIds = $derived.by(() => {
    return snapshot.tracks
      .filter((t) => {
        if (scope === 'assigned') {
          return t.resolution.kind === 'approved' || t.resolution.kind === 'matched';
        }
        return true;
      })
      .map((t) => t.id);
  });

  function buildRequest(): ExportJobRequest {
    return {
      trackIds: selectedTrackIds,
      destinationDir: destinationDir.trim(),
      targetFormat,
      includeCompressed,
      collisionPolicy,
    };
  }

  async function handleChooseDestination() {
    const picked = await onPickDestination();
    if (picked) {
      destinationDir = picked;
      preview = null;
      report = null;
    }
  }

  async function handlePreview() {
    if (!destinationDir.trim()) return;
    report = null;
    preview = await onPreviewExport(buildRequest());
  }

  async function handleRun() {
    if (!preview || preview.convertCount === 0 || isExporting) return;
    isExporting = true;
    try {
      const nextReport = await onRunExport(buildRequest());
      if (nextReport) {
        report = nextReport;
        preview = null;
      }
    } finally {
      isExporting = false;
    }
  }

  function actionBadge(action: string): { label: string; cls: string } {
    switch (action) {
      case 'convert':
        return { label: 'Convert → AIFF', cls: 'text-emerald-700 dark:text-emerald-300' };
      case 'skip_compressed':
        return { label: 'Untouched (compressed)', cls: 'text-neutral-500 dark:text-neutral-400' };
      case 'skip_already_exported':
        return { label: 'Already exported', cls: 'text-neutral-500 dark:text-neutral-400' };
      case 'skip_collision':
        return { label: 'Skip (exists)', cls: 'text-amber-700 dark:text-amber-300' };
      case 'skip_unavailable':
        return { label: 'Offline / unreadable', cls: 'text-red-600 dark:text-red-400' };
      default:
        return { label: 'Blocked', cls: 'text-red-600 dark:text-red-400' };
    }
  }

  function statusBadge(status: string): { label: string; cls: string } {
    switch (status) {
      case 'verified':
        return { label: 'Verified', cls: 'text-emerald-700 dark:text-emerald-300' };
      case 'needs_review':
        return { label: 'Needs review', cls: 'text-amber-700 dark:text-amber-300' };
      case 'canceled':
        return { label: 'Canceled', cls: 'text-neutral-500 dark:text-neutral-400' };
      case 'skipped':
        return { label: 'Skipped', cls: 'text-neutral-500 dark:text-neutral-400' };
      default:
        return { label: 'Failed', cls: 'text-red-600 dark:text-red-400' };
    }
  }
</script>

<div class="flex h-full flex-col gap-4">
  <!-- Export configuration panel -->
  <div
    class="space-y-3 rounded-xl border border-neutral-200 bg-white p-4 dark:border-neutral-800 dark:bg-neutral-900"
  >
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 class="text-sm font-semibold">Safe AIFF export</h2>
        <p class="text-xs text-neutral-500 dark:text-neutral-400">
          Creates separate verified copies with your approved primary genre tag. Originals are never
          modified.
        </p>
      </div>
      <span class="text-xs text-neutral-500 tabular-nums">
        {selectedTrackIds.length} track(s) in scope
      </span>
    </div>

    <div class="grid grid-cols-1 gap-3 md:grid-cols-12">
      <div class="md:col-span-6">
        <label
          for="export-dest"
          class="mb-1 block text-xs font-medium text-neutral-600 dark:text-neutral-300"
        >
          Destination folder (separate from source)
        </label>
        <div class="flex gap-2">
          <input
            id="export-dest"
            type="text"
            bind:value={destinationDir}
            placeholder="/path/to/export/folder"
            class="min-w-0 flex-1 rounded-lg border border-neutral-300 bg-transparent px-3 py-1.5 text-sm focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-700"
          />
          <button
            type="button"
            disabled={isBusy || isExporting}
            onclick={() => void handleChooseDestination()}
            class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:hover:bg-neutral-800"
          >
            Browse…
          </button>
        </div>
      </div>

      <div class="md:col-span-2">
        <label
          for="export-scope"
          class="mb-1 block text-xs font-medium text-neutral-600 dark:text-neutral-300"
        >
          Scope
        </label>
        <select
          id="export-scope"
          bind:value={scope}
          onchange={() => (preview = null)}
          class="w-full rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
        >
          <option value="assigned">Assigned only</option>
          <option value="all">All tracks</option>
        </select>
      </div>

      <div class="md:col-span-2">
        <label
          for="export-format"
          class="mb-1 block text-xs font-medium text-neutral-600 dark:text-neutral-300"
        >
          Output format
        </label>
        <select
          id="export-format"
          bind:value={targetFormat}
          class="w-full rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
        >
          <option value="aiff">AIFF (PCM)</option>
          <option value="flac" disabled>FLAC (planned)</option>
        </select>
      </div>

      <div class="md:col-span-2">
        <label
          for="export-collision"
          class="mb-1 block text-xs font-medium text-neutral-600 dark:text-neutral-300"
        >
          If file exists
        </label>
        <select
          id="export-collision"
          bind:value={collisionPolicy}
          onchange={() => (preview = null)}
          class="w-full rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-sm dark:border-neutral-700 dark:bg-neutral-900"
        >
          <option value="unique_name">Unique name</option>
          <option value="skip">Skip existing</option>
        </select>
      </div>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
      <label
        class="inline-flex cursor-pointer items-center gap-2 text-xs text-neutral-700 dark:text-neutral-300"
      >
        <input
          type="checkbox"
          bind:checked={includeCompressed}
          onchange={() => (preview = null)}
          class="accent-amber-600"
        />
        <span>
          Include compressed tag-capable formats (MP3, M4A, AAC, FLAC) — left untouched by default
        </span>
      </label>

      <div class="flex items-center gap-2">
        {#if isExporting}
          <button
            type="button"
            onclick={() => void onCancelExport()}
            class="rounded-lg border border-red-300 px-3 py-1.5 text-xs font-medium text-red-700 dark:border-red-900/60 dark:text-red-300"
          >
            Cancel export
          </button>
        {/if}
        <button
          type="button"
          disabled={isBusy ||
            isExporting ||
            !destinationDir.trim() ||
            selectedTrackIds.length === 0}
          onclick={() => void handlePreview()}
          class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:hover:bg-neutral-800"
        >
          Preview export
        </button>
        <button
          type="button"
          disabled={isBusy || isExporting || !preview || preview.convertCount === 0}
          onclick={() => void handleRun()}
          class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
        >
          {isExporting
            ? 'Exporting…'
            : preview
              ? `Export ${preview.convertCount} file(s)`
              : 'Export'}
        </button>
      </div>
    </div>

    {#if includeCompressed}
      <p
        role="alert"
        class="rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-800 dark:text-amber-200"
      >
        Warning: Transcoding lossy sources (MP3, M4A, AAC) to AIFF does <strong>not</strong> restore lost
        audio quality and significantly increases file size. Leave this unchecked unless you specifically
        need uncompressed copies.
      </p>
    {/if}
  </div>

  <!-- Preview table -->
  {#if preview}
    <div class="flex min-h-0 flex-1 flex-col gap-2">
      <div class="flex flex-wrap items-center gap-3 text-xs text-neutral-600 dark:text-neutral-300">
        <span><strong class="tabular-nums">{preview.convertCount}</strong> to convert</span>
        <span>
          <strong class="tabular-nums">{preview.skipCompressedCount}</strong> untouched (compressed)
        </span>
        {#if preview.skipCollisionCount > 0}
          <span>
            <strong class="tabular-nums">{preview.skipCollisionCount}</strong> skipped (exists)
          </span>
        {/if}
        {#if preview.skipUnavailableCount > 0}
          <span>
            <strong class="tabular-nums">{preview.skipUnavailableCount}</strong> unavailable
          </span>
        {/if}
        <span class="ml-auto tabular-nums">
          Est. space: <strong>{formatBytes(preview.estimatedTotalBytes)}</strong>
        </span>
      </div>

      <div
        class="min-h-0 flex-1 overflow-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
      >
        <table class="w-full border-collapse text-left text-xs">
          <thead
            class="sticky top-0 border-b border-neutral-200 bg-neutral-50 font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/90 dark:text-neutral-400"
          >
            <tr>
              <th class="px-3 py-2">Source</th>
              <th class="px-3 py-2">Format</th>
              <th class="px-3 py-2">Genre tag</th>
              <th class="px-3 py-2">Action</th>
              <th class="px-3 py-2">Notes</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
            {#each preview.items as item (item.trackId)}
              {@const badge = actionBadge(item.action)}
              <tr>
                <td class="max-w-52 truncate px-3 py-2 font-medium">{item.sourceFilename}</td>
                <td class="px-3 py-2 text-neutral-500">{item.sourceFormat}</td>
                <td class="px-3 py-2">{item.proposedGenre ?? '—'}</td>
                <td class="px-3 py-2 font-medium {badge.cls}">{badge.label}</td>
                <td class="px-3 py-2 text-amber-700 dark:text-amber-300">
                  {item.warnings.join(' ')}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {:else if report}
    <!-- Verification Report -->
    <div class="flex min-h-0 flex-1 flex-col gap-2">
      <div class="flex flex-wrap items-center gap-3 text-xs">
        <span class="font-medium text-emerald-700 tabular-nums dark:text-emerald-300">
          {report.verifiedCount} verified
        </span>
        {#if report.needsReviewCount > 0}
          <span class="font-medium text-amber-700 tabular-nums dark:text-amber-300">
            {report.needsReviewCount} needs review
          </span>
        {/if}
        {#if report.failedCount > 0}
          <span class="font-medium text-red-600 tabular-nums dark:text-red-400">
            {report.failedCount} failed
          </span>
        {/if}
        {#if report.canceledCount > 0}
          <span class="text-neutral-500 tabular-nums">{report.canceledCount} canceled</span>
        {/if}
        <span class="text-neutral-500 tabular-nums">{report.skippedCount} skipped</span>
      </div>

      <div
        class="min-h-0 flex-1 overflow-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
      >
        <table class="w-full border-collapse text-left text-xs">
          <thead
            class="sticky top-0 border-b border-neutral-200 bg-neutral-50 font-medium text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/90 dark:text-neutral-400"
          >
            <tr>
              <th class="px-3 py-2">Source</th>
              <th class="px-3 py-2">Status</th>
              <th class="px-3 py-2">Verified genre</th>
              <th class="px-3 py-2">Duration</th>
              <th class="px-3 py-2">Details</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
            {#each report.items as item (item.trackId)}
              {@const badge = statusBadge(item.status)}
              <tr>
                <td class="max-w-52 truncate px-3 py-2 font-medium">{item.sourceFilename}</td>
                <td class="px-3 py-2 font-medium {badge.cls}">{badge.label}</td>
                <td class="px-3 py-2">{item.verifiedGenre ?? '—'}</td>
                <td class="px-3 py-2 tabular-nums">
                  {formatDuration(item.outputDurationSecs)}
                </td>
                <td class="px-3 py-2 text-neutral-600 dark:text-neutral-300">
                  {item.message}
                  {#if item.warnings.length > 0}
                    <span class="ml-1 text-amber-700 dark:text-amber-300">
                      {item.warnings.join(' ')}
                    </span>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {:else}
    <div
      class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-8 text-center text-sm text-neutral-500 dark:border-neutral-800 dark:bg-neutral-900/40 dark:text-neutral-400"
    >
      Choose a separate destination folder and click <strong>Preview export</strong> to inspect conversions,
      untouched compressed files, and any lossy warnings before writing.
    </div>
  {/if}
</div>
