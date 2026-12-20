<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import NotePencil from 'phosphor-svelte/lib/NotePencil';
  import X from 'phosphor-svelte/lib/X';
  import {
    formatBitrate,
    formatBytes,
    formatChannels,
    formatDuration,
    formatSampleRate,
    type GenreView,
    type ResolvedTrackView,
  } from '$lib/features/workspace/api/workspace';
  import { genreDisplayLabel, trackDisplayTitle } from '$lib/features/workspace/state/helpers';

  interface Props {
    track: ResolvedTrackView | null;
    genreById: Map<string, GenreView>;
    isBusy: boolean;
    onEditMetadata: (trackId: string) => void;
    onConvertTrack: (trackId: string) => void;
    onRetryTrack: (trackId: string) => void;
    onClose: () => void;
  }

  let { track, genreById, isBusy, onEditMetadata, onConvertTrack, onRetryTrack, onClose }: Props =
    $props();

  function effectiveGenreText(t: ResolvedTrackView): { text: string; tone: string } {
    const res = t.resolution;
    if (res.kind === 'approved') {
      const g = genreById.get(res.genreId);
      return {
        text: g ? genreDisplayLabel(g) : 'Approved',
        tone: 'text-emerald-700 dark:text-emerald-300',
      };
    }
    if (res.kind === 'matched') {
      const g = genreById.get(res.genreId);
      const via = res.via === 'exact_tag' ? 'tag' : res.via === 'alias' ? 'alias' : 'broad mapping';
      return {
        text: g ? `${genreDisplayLabel(g)} (${via})` : via,
        tone: 'text-emerald-700/90 dark:text-emerald-300/90',
      };
    }
    if (res.kind === 'missing') {
      return {
        text: t.swipeDeferred ? 'Missing (Later)' : 'Missing (Fresh)',
        tone: 'text-amber-700 dark:text-amber-300',
      };
    }
    if (res.kind === 'conflict') {
      return { text: 'Conflict — review', tone: 'text-amber-700 dark:text-amber-300' };
    }
    if (res.kind === 'locked_format') {
      return { text: 'Locked — convert to AIFF', tone: 'text-amber-700 dark:text-amber-300' };
    }
    return { text: 'Unrecognized — review', tone: 'text-amber-700 dark:text-amber-300' };
  }
</script>

<aside
  aria-label="Track inspector"
  class="flex h-full w-72 shrink-0 flex-col overflow-y-auto rounded-xl border border-neutral-200 bg-white dark:border-neutral-800 dark:bg-neutral-900"
>
  <div
    class="flex items-center justify-between border-b border-neutral-200 px-3.5 py-2.5 dark:border-neutral-800"
  >
    <h2
      class="text-xs font-semibold tracking-wide text-neutral-700 uppercase dark:text-neutral-300"
    >
      Inspector
    </h2>
    <button
      type="button"
      onclick={onClose}
      aria-label="Hide inspector"
      title="Hide inspector"
      class="inline-flex h-6 w-6 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
    >
      <X size={14} aria-hidden="true" />
    </button>
  </div>

  {#if !track}
    <div class="flex flex-1 items-center justify-center p-4 text-center text-xs text-neutral-500">
      Select a track to inspect its stream properties, tags, and findings.
    </div>
  {:else}
    <div class="flex flex-col gap-4 p-3.5 text-xs">
      <!-- Full-width cover artwork -->
      <div class="flex flex-col gap-2.5">
        {#if track.artworkDataUrl}
          <img
            src={track.artworkDataUrl}
            alt={`Cover art for ${trackDisplayTitle(track)}`}
            class="aspect-square w-full rounded-lg object-cover ring-1 ring-neutral-200 dark:ring-neutral-700"
          />
        {:else}
          <div
            aria-hidden="true"
            class="flex aspect-square w-full items-center justify-center rounded-lg bg-neutral-100 text-neutral-400 ring-1 ring-neutral-200 dark:bg-neutral-800 dark:text-neutral-500 dark:ring-neutral-700"
          >
            <MusicNote size={40} weight="thin" aria-hidden="true" />
          </div>
        {/if}
        <div class="flex items-start justify-between gap-2">
          <div class="min-w-0">
            <div class="truncate text-sm font-semibold text-neutral-900 dark:text-neutral-100">
              {trackDisplayTitle(track)}
            </div>
            <div class="truncate text-neutral-500 dark:text-neutral-400">
              {track.artist ?? 'Unknown artist'}
            </div>
          </div>
          <button
            type="button"
            disabled={isBusy}
            aria-label="Edit metadata"
            title="Open Metadata Workbench"
            onclick={() => onEditMetadata(track.id)}
            class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-neutral-300 text-neutral-700 hover:bg-neutral-100 disabled:opacity-40 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            <NotePencil size={14} aria-hidden="true" />
          </button>
        </div>
      </div>

      <!-- Actionable findings (separate from playback) -->
      {#if track.format.toUpperCase() === 'WAV' || track.extensionMismatch || track.availability.status !== 'available'}
        <div class="flex flex-col gap-2">
          <h3 class="text-[11px] font-semibold tracking-wide text-neutral-500 uppercase">
            Findings
          </h3>

          {#if track.format.toUpperCase() === 'WAV'}
            <div
              class="rounded-lg border border-amber-500/35 bg-amber-500/10 p-2.5 text-amber-900 dark:text-amber-200"
            >
              <p class="font-medium">Metadata caution (WAV)</p>
              <p class="mt-1 leading-relaxed opacity-90">
                WAV has no universally supported standard for ID3 tags. Some apps and players may
                not read tags or artwork. Locked out of ID3 features until converted to AIFF.
              </p>
              {#if track.availability.status === 'available'}
                <button
                  type="button"
                  disabled={isBusy}
                  onclick={() => onConvertTrack(track.id)}
                  class="mt-2 rounded-md bg-amber-600 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-amber-500 disabled:opacity-50"
                >
                  Convert to AIFF
                </button>
              {/if}
            </div>
          {/if}

          {#if track.extensionMismatch}
            <div
              class="rounded-lg border border-amber-500/35 bg-amber-500/10 p-2.5 text-amber-900 dark:text-amber-200"
            >
              <p class="font-medium">Extension mismatch</p>
              <p class="mt-1 opacity-90">
                File extension says <strong>{track.format}</strong>, but container header looks like
                <strong>{track.detectedContainer ?? 'another format'}</strong>.
              </p>
            </div>
          {/if}

          {#if track.availability.status === 'offline'}
            <div
              class="rounded-lg border border-red-500/30 bg-red-500/10 p-2.5 text-red-800 dark:text-red-200"
            >
              <p class="font-medium">File offline</p>
              <p class="mt-1 opacity-90">Decisions are preserved. Reconnect the drive and retry.</p>
              <button
                type="button"
                disabled={isBusy}
                onclick={() => onRetryTrack(track.id)}
                class="mt-2 rounded-md border border-red-500/40 px-2 py-0.5 text-[11px] font-medium hover:bg-red-500/15"
              >
                Retry
              </button>
            </div>
          {:else if track.availability.status === 'unreadable'}
            <div
              class="rounded-lg border border-red-500/30 bg-red-500/10 p-2.5 text-red-800 dark:text-red-200"
            >
              <p class="font-medium">Unreadable stream</p>
              <p class="mt-1 opacity-90">{track.availability.reason}</p>
            </div>
          {/if}
        </div>
      {/if}

      <!-- Genre & Tags -->
      <div class="flex flex-col gap-1.5">
        <h3 class="text-[11px] font-semibold tracking-wide text-neutral-500 uppercase">Tags</h3>
        <dl class="grid grid-cols-[90px_1fr] gap-y-1.5">
          <dt class="text-neutral-500 dark:text-neutral-400">Effective</dt>
          <dd class={`font-medium ${effectiveGenreText(track).tone}`}>
            {effectiveGenreText(track).text}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Raw tag(s)</dt>
          <dd class="text-neutral-700 dark:text-neutral-300">
            {#if track.originalGenres.length === 0}
              <span class="text-neutral-400">Empty</span>
            {:else}
              {track.originalGenres.join('; ')}
              {#if track.id3Locked}
                <span class="ml-1 rounded bg-neutral-500/15 px-1 py-0.5 text-[10px]">
                  non-standard
                </span>
              {/if}
            {/if}
          </dd>
          {#if track.sourceTagsChanged && track.previousOriginalGenres}
            <dt class="text-neutral-500 dark:text-neutral-400">Previous</dt>
            <dd class="text-amber-700 dark:text-amber-300">
              {track.previousOriginalGenres.length > 0
                ? track.previousOriginalGenres.join('; ')
                : 'Empty'}
            </dd>
          {/if}
        </dl>
      </div>

      <!-- Stream properties -->
      <div class="flex flex-col gap-1.5">
        <div class="flex items-center justify-between">
          <h3 class="text-[11px] font-semibold tracking-wide text-neutral-500 uppercase">
            Stream properties
          </h3>
          <button
            type="button"
            disabled={isBusy}
            aria-label="Refresh"
            title="Refresh stream metadata and tags"
            onclick={() => onRetryTrack(track.id)}
            class="inline-flex h-6 w-6 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 disabled:opacity-40 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
          >
            <ArrowsClockwise size={14} aria-hidden="true" />
          </button>
        </div>
        <dl class="grid grid-cols-[90px_1fr] gap-y-1.5 tabular-nums">
          <dt class="text-neutral-500 dark:text-neutral-400">Container</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">
            {track.detectedContainer ?? track.format}
            {#if track.detectedContainer && track.detectedContainer !== track.format}
              <span class="text-amber-700 dark:text-amber-300">
                (ext .{track.format.toLowerCase()})
              </span>
            {/if}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Codec</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">{track.codec ?? 'Unknown'}</dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Sample rate</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">
            {formatSampleRate(track.sampleRateHz)}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Bit depth</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">
            {track.bitDepth ? `${track.bitDepth}-bit` : 'Unknown'}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Bitrate</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">
            {formatBitrate(track.bitrateKbps, track.bitrateKind)}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Channels</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">{formatChannels(track.channels)}</dd>
          <dt class="text-neutral-500 dark:text-neutral-400">Duration</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">
            {formatDuration(track.durationSecs)}
          </dd>
          <dt class="text-neutral-500 dark:text-neutral-400">File size</dt>
          <dd class="text-neutral-900 dark:text-neutral-100">{formatBytes(track.fileSize)}</dd>
        </dl>
      </div>

      <!-- Metadata & Source links -->
      {#if track.mix || track.releaseAlbum || track.label || track.year || track.bpm || track.musicalKey || track.sourceLinks.length > 0}
        <div class="flex flex-col gap-1.5">
          <h3 class="text-[11px] font-semibold tracking-wide text-neutral-500 uppercase">
            Details
          </h3>
          <dl class="grid grid-cols-[90px_1fr] gap-y-1.5 tabular-nums">
            {#if track.mix}
              <dt class="text-neutral-500 dark:text-neutral-400">Mix</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.mix}</dd>
            {/if}
            {#if track.releaseAlbum}
              <dt class="text-neutral-500 dark:text-neutral-400">Release</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.releaseAlbum}</dd>
            {/if}
            {#if track.label}
              <dt class="text-neutral-500 dark:text-neutral-400">Label</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.label}</dd>
            {/if}
            {#if track.year}
              <dt class="text-neutral-500 dark:text-neutral-400">Year</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.year}</dd>
            {/if}
            {#if track.bpm}
              <dt class="text-neutral-500 dark:text-neutral-400">BPM</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.bpm}</dd>
            {/if}
            {#if track.musicalKey}
              <dt class="text-neutral-500 dark:text-neutral-400">Key</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">{track.musicalKey}</dd>
            {/if}
            {#if track.sourceLinks.length > 0}
              <dt class="text-neutral-500 dark:text-neutral-400">Sources</dt>
              <dd class="text-neutral-900 dark:text-neutral-100">
                {track.sourceLinks.map((l) => l.provider).join(', ')}
              </dd>
            {/if}
          </dl>
        </div>
      {/if}

      <!-- Path -->
      <div class="flex flex-col gap-1">
        <h3 class="text-[11px] font-semibold tracking-wide text-neutral-500 uppercase">Path</h3>
        <p class="font-mono text-[11px] break-all text-neutral-600 dark:text-neutral-400">
          {track.canonicalPath}
        </p>
      </div>
    </div>
  {/if}
</aside>
