<script lang="ts">
  import { untrack } from 'svelte';
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import Pause from 'phosphor-svelte/lib/Pause';
  import Play from 'phosphor-svelte/lib/Play';
  import Warning from 'phosphor-svelte/lib/Warning';
  import WarningCircle from 'phosphor-svelte/lib/WarningCircle';
  import {
    formatBitrate,
    formatBytes,
    formatDuration,
    formatSampleRate,
    trackArtworkUrl,
    type GenreView,
    type PlayerProfile,
    type ResolvedTrackView,
    type TrackCompatibilityReport,
  } from '$lib/features/workspace/api/workspace';
  import {
    pathBasename,
    resolutionDisplay,
    trackDisplayTitle,
  } from '$lib/features/workspace/state/helpers';

  export type SortKey =
    | 'title'
    | 'artist'
    | 'format'
    | 'codec'
    | 'sampleRate'
    | 'bitrate'
    | 'duration'
    | 'size'
    | 'loudness'
    | 'genre';

  interface Props {
    tracks: ResolvedTrackView[];
    genreById: Map<string, GenreView>;
    compatibilityByTrackId: Map<string, TrackCompatibilityReport>;
    activePlayerProfile: PlayerProfile | null;
    artworkBaseUrl?: string;
    selectedIds: Set<string>;
    allVisibleSelected: boolean;
    activeTrackId: string | null;
    playingTrackId?: string | null | undefined;
    isPlayerPlaying?: boolean | undefined;
    sortKey: SortKey;
    sortDir: 'asc' | 'desc';
    isBusy: boolean;
    colArtist: boolean;
    colCodec: boolean;
    colSampleRate: boolean;
    colBitrate: boolean;
    colSize: boolean;
    colLoudness?: boolean;
    onToggleSort: (key: SortKey) => void;
    onToggleSelectAll: () => void;
    onToggleSelectOne: (id: string) => void;
    onSelectActiveTrack: (id: string) => void;
    onPlayTrack?: ((trackId: string) => void) | undefined;
    onTableKeydown: (event: KeyboardEvent) => void;
    onConvertTrack: (trackId: string) => void;
    onRetryTrack: (trackId: string) => void;
  }

  let {
    tracks,
    genreById,
    compatibilityByTrackId,
    activePlayerProfile,
    artworkBaseUrl = '',
    selectedIds,
    allVisibleSelected,
    activeTrackId,
    playingTrackId = null,
    isPlayerPlaying = false,
    sortKey,
    sortDir,
    isBusy,
    colArtist,
    colCodec,
    colSampleRate,
    colBitrate,
    colSize,
    colLoudness = false,
    onToggleSort,
    onToggleSelectAll,
    onToggleSelectOne,
    onSelectActiveTrack,
    onPlayTrack,
    onTableKeydown,
    onConvertTrack,
    onRetryTrack,
  }: Props = $props();

  const ROW_HEIGHT_PX = 36;
  const HEADER_HEIGHT_PX = 32;
  const OVERSCAN_ROWS = 12;
  const VIRTUALIZE_THRESHOLD = 80;
  const DEFAULT_VIEWPORT_HEIGHT = 720;

  let scrollContainerEl = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(0);

  const isVirtualized = $derived(tracks.length > VIRTUALIZE_THRESHOLD);
  const effectiveViewport = $derived(viewportHeight > 0 ? viewportHeight : DEFAULT_VIEWPORT_HEIGHT);
  const startIndex = $derived(
    isVirtualized ? Math.max(0, Math.floor(scrollTop / ROW_HEIGHT_PX) - OVERSCAN_ROWS) : 0,
  );
  const endIndex = $derived(
    isVirtualized
      ? Math.min(
          tracks.length,
          Math.ceil((scrollTop + effectiveViewport) / ROW_HEIGHT_PX) + OVERSCAN_ROWS,
        )
      : tracks.length,
  );
  const visibleTracks = $derived(isVirtualized ? tracks.slice(startIndex, endIndex) : tracks);
  const topSpacerHeight = $derived(startIndex * ROW_HEIGHT_PX);
  const bottomSpacerHeight = $derived(Math.max(0, tracks.length - endIndex) * ROW_HEIGHT_PX);
  const visibleColCount = $derived(
    7 +
      (colArtist ? 1 : 0) +
      (colCodec ? 1 : 0) +
      (colSampleRate ? 1 : 0) +
      (colBitrate ? 1 : 0) +
      (colSize ? 1 : 0) +
      (colLoudness ? 1 : 0),
  );

  $effect(() => {
    const el = scrollContainerEl;
    if (!el) return;
    viewportHeight = el.clientHeight;
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      viewportHeight = el.clientHeight;
    });
    ro.observe(el);
    return () => {
      ro.disconnect();
    };
  });

  // Clamp scrollTop when the filtered list shrinks below the current scroll offset.
  $effect(() => {
    const totalHeight = tracks.length * ROW_HEIGHT_PX;
    const view = effectiveViewport;
    const maxScrollTop = Math.max(0, totalHeight - Math.max(0, view - HEADER_HEIGHT_PX));
    if (scrollTop > maxScrollTop) {
      scrollTop = maxScrollTop;
      if (scrollContainerEl) {
        scrollContainerEl.scrollTop = maxScrollTop;
      }
    }
  });

  // Scroll the active track into view when selection changes (e.g., keyboard navigation or reveal).
  $effect(() => {
    const targetId = activeTrackId;
    if (!targetId) return;
    const idx = untrack(() => tracks.findIndex((t) => t.id === targetId));
    if (idx < 0) return;
    const currentScroll = untrack(() => scrollTop);
    const bodyViewport = Math.max(
      ROW_HEIGHT_PX,
      untrack(() => effectiveViewport) - HEADER_HEIGHT_PX,
    );
    const rowTop = idx * ROW_HEIGHT_PX;
    const rowBottom = rowTop + ROW_HEIGHT_PX;
    let nextScroll = currentScroll;
    if (rowTop < currentScroll) {
      nextScroll = rowTop;
    } else if (rowBottom > currentScroll + bodyViewport) {
      nextScroll = rowBottom - bodyViewport;
    }
    if (nextScroll !== currentScroll) {
      scrollTop = nextScroll;
      if (scrollContainerEl) {
        scrollContainerEl.scrollTop = nextScroll;
      }
    }
  });

  function handleScroll(event: Event) {
    scrollTop = (event.currentTarget as HTMLDivElement).scrollTop;
  }

  function ariaSort(key: SortKey): 'ascending' | 'descending' | 'none' {
    if (sortKey !== key) return 'none';
    return sortDir === 'asc' ? 'ascending' : 'descending';
  }

  function sortIndicator(key: SortKey): string {
    return sortKey === key ? (sortDir === 'asc' ? '↑' : '↓') : '';
  }

  function resolutionLabel(track: ResolvedTrackView): { text: string; tone: string } {
    return resolutionDisplay(track, genreById);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
<div
  bind:this={scrollContainerEl}
  onscroll={handleScroll}
  class="min-h-0 flex-1 overflow-auto rounded-xl border border-neutral-200 bg-white focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:border-neutral-800 dark:bg-neutral-900"
  role="region"
  aria-label="Tracks table"
  tabindex="0"
  onkeydown={onTableKeydown}
>
  <table
    aria-rowcount={tracks.length}
    class="w-full border-collapse text-left text-sm whitespace-nowrap"
  >
    <thead
      class="sticky top-0 z-10 border-b border-neutral-200 bg-neutral-50 text-xs font-medium whitespace-nowrap text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/95 dark:text-neutral-400"
    >
      <tr>
        <th class="w-8 px-2 py-1.5">
          <input
            type="checkbox"
            aria-label="Select all visible tracks"
            checked={allVisibleSelected}
            onchange={onToggleSelectAll}
            class="accent-amber-600"
          />
        </th>
        <th class="w-9 p-0" aria-label="Cover"></th>
        <th class="px-2.5 py-1.5" aria-sort={ariaSort('title')}>
          <button
            type="button"
            onclick={() => onToggleSort('title')}
            class="hover:text-neutral-900 dark:hover:text-neutral-100"
          >
            Track {sortIndicator('title')}
          </button>
        </th>
        {#if colArtist}
          <th class="hidden px-2.5 py-1.5 sm:table-cell" aria-sort={ariaSort('artist')}>
            <button
              type="button"
              onclick={() => onToggleSort('artist')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              Artist {sortIndicator('artist')}
            </button>
          </th>
        {/if}
        <th class="px-2.5 py-1.5" aria-sort={ariaSort('format')}>
          <button
            type="button"
            onclick={() => onToggleSort('format')}
            class="hover:text-neutral-900 dark:hover:text-neutral-100"
          >
            Format {sortIndicator('format')}
          </button>
        </th>
        {#if colCodec}
          <th class="px-2.5 py-1.5" aria-sort={ariaSort('codec')}>
            <button
              type="button"
              onclick={() => onToggleSort('codec')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              Codec {sortIndicator('codec')}
            </button>
          </th>
        {/if}
        {#if colSampleRate}
          <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('sampleRate')}>
            <button
              type="button"
              onclick={() => onToggleSort('sampleRate')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              Rate {sortIndicator('sampleRate')}
            </button>
          </th>
        {/if}
        {#if colBitrate}
          <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('bitrate')}>
            <button
              type="button"
              onclick={() => onToggleSort('bitrate')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              Bitrate {sortIndicator('bitrate')}
            </button>
          </th>
        {/if}
        <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('duration')}>
          <button
            type="button"
            onclick={() => onToggleSort('duration')}
            class="hover:text-neutral-900 dark:hover:text-neutral-100"
          >
            Duration {sortIndicator('duration')}
          </button>
        </th>
        {#if colSize}
          <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('size')}>
            <button
              type="button"
              onclick={() => onToggleSort('size')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              Size {sortIndicator('size')}
            </button>
          </th>
        {/if}
        {#if colLoudness}
          <th class="px-2.5 py-1.5 text-right" aria-sort={ariaSort('loudness')}>
            <button
              type="button"
              onclick={() => onToggleSort('loudness')}
              class="hover:text-neutral-900 dark:hover:text-neutral-100"
            >
              LUFS {sortIndicator('loudness')}
            </button>
          </th>
        {/if}
        <th class="px-2.5 py-1.5">Original tag</th>
        <th class="px-2.5 py-1.5" aria-sort={ariaSort('genre')}>
          <button
            type="button"
            onclick={() => onToggleSort('genre')}
            class="hover:text-neutral-900 dark:hover:text-neutral-100"
          >
            Effective genre {sortIndicator('genre')}
          </button>
        </th>
        <th class="px-2.5 py-1.5">Status</th>
      </tr>
    </thead>
    <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
      {#if isVirtualized && topSpacerHeight > 0}
        <tr aria-hidden="true" data-testid="virtual-spacer-top">
          <td colspan={visibleColCount} class="border-0 p-0" style={`height: ${topSpacerHeight}px;`}
          ></td>
        </tr>
      {/if}
      {#each visibleTracks as track, i (track.id)}
        <tr
          aria-rowindex={startIndex + i + 1}
          style={`height: ${ROW_HEIGHT_PX}px;`}
          onclick={() => onSelectActiveTrack(track.id)}
          ondblclick={() => {
            if (onPlayTrack && track.availability.status === 'available') {
              onPlayTrack(track.id);
            }
          }}
          class={`group h-9 cursor-pointer ${
            activeTrackId === track.id
              ? 'bg-amber-500/10 dark:bg-amber-500/15'
              : compatibilityByTrackId.get(track.id)?.verdict === 'incompatible'
                ? 'bg-red-500/5 hover:bg-red-500/10 dark:bg-red-500/10 dark:hover:bg-red-500/15'
                : 'hover:bg-neutral-50 dark:hover:bg-neutral-800/40'
          }`}
        >
          <td
            class="px-2 py-0"
            onclick={(e) => e.stopPropagation()}
            ondblclick={(e) => e.stopPropagation()}
          >
            <input
              type="checkbox"
              aria-label={`Select ${trackDisplayTitle(track)}`}
              checked={selectedIds.has(track.id)}
              onchange={() => onToggleSelectOne(track.id)}
              class="accent-amber-600"
            />
          </td>
          <td class="relative w-9 p-0">
            {#if trackArtworkUrl(artworkBaseUrl, track)}
              <img
                src={trackArtworkUrl(artworkBaseUrl, track)}
                alt=""
                loading="lazy"
                decoding="async"
                class="block h-9 w-9 object-cover"
              />
            {:else}
              <div
                aria-hidden="true"
                class="flex h-9 w-9 items-center justify-center bg-neutral-100 text-neutral-400 dark:bg-neutral-800 dark:text-neutral-500"
              >
                <MusicNote size={14} aria-hidden="true" />
              </div>
            {/if}
            {#if onPlayTrack && track.availability.status === 'available'}
              <button
                type="button"
                aria-label={`${playingTrackId === track.id && isPlayerPlaying ? 'Pause' : 'Play'} ${trackDisplayTitle(track)}`}
                title={playingTrackId === track.id && isPlayerPlaying ? 'Pause' : 'Play'}
                onclick={(e) => {
                  e.stopPropagation();
                  onPlayTrack(track.id);
                }}
                ondblclick={(e) => e.stopPropagation()}
                class={`absolute inset-0 flex h-9 w-9 items-center justify-center bg-neutral-950/55 text-white transition-opacity focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none ${
                  playingTrackId === track.id ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
                }`}
              >
                {#if playingTrackId === track.id && isPlayerPlaying}
                  <Pause size={14} weight="fill" aria-hidden="true" />
                {:else}
                  <Play size={14} weight="fill" aria-hidden="true" />
                {/if}
              </button>
            {/if}
          </td>
          <td class="max-w-56 px-2.5 py-0.5 leading-tight">
            <div
              class={`truncate text-xs font-medium ${
                playingTrackId === track.id
                  ? 'text-amber-700 dark:text-amber-300'
                  : 'text-neutral-900 dark:text-neutral-100'
              }`}
            >
              {trackDisplayTitle(track)}
            </div>
            <div class="truncate text-2xs text-neutral-500 dark:text-neutral-400">
              {pathBasename(track.folderPath)}/{track.filename}
            </div>
          </td>
          {#if colArtist}
            <td
              class="hidden max-w-36 truncate px-2.5 py-0.5 text-xs text-neutral-600 sm:table-cell dark:text-neutral-400"
            >
              {track.artist ?? '—'}
            </td>
          {/if}
          <td class="px-2.5 py-0.5 text-xs text-neutral-500 dark:text-neutral-400">
            <span class="inline-flex items-center gap-1">
              {track.format}
              {#if compatibilityByTrackId.get(track.id)?.verdict === 'incompatible'}
                <span
                  class="inline-flex text-red-600 dark:text-red-400"
                  title={`Incompatible with ${activePlayerProfile?.name ?? 'player'}: ${compatibilityByTrackId.get(track.id)?.summary ?? ''}`}
                >
                  <WarningCircle
                    size={14}
                    weight="fill"
                    aria-label={`Incompatible with ${activePlayerProfile?.name ?? 'player'}`}
                  />
                </span>
              {:else if compatibilityByTrackId.get(track.id)?.verdict === 'needs_review'}
                <span
                  class="inline-flex text-amber-600 dark:text-amber-400"
                  title={`Needs review on ${activePlayerProfile?.name ?? 'player'}: ${compatibilityByTrackId.get(track.id)?.summary ?? ''}`}
                >
                  <Warning
                    size={13}
                    weight="fill"
                    aria-label={`Needs review on ${activePlayerProfile?.name ?? 'player'}`}
                  />
                </span>
              {/if}
              {#if track.extensionMismatch}
                <span
                  class="rounded bg-amber-500/20 px-1 py-0.5 text-2xs font-medium text-amber-800 dark:text-amber-200"
                  title={`Detected container: ${track.detectedContainer ?? 'unknown'}`}
                >
                  !
                </span>
              {/if}
            </span>
          </td>
          {#if colCodec}
            <td class="px-2.5 py-0.5 text-xs text-neutral-500 dark:text-neutral-400">
              {track.codec ?? 'Unknown'}
            </td>
          {/if}
          {#if colSampleRate}
            <td
              class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
            >
              {formatSampleRate(track.sampleRateHz)}
            </td>
          {/if}
          {#if colBitrate}
            <td
              class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
            >
              {formatBitrate(track.bitrateKbps, track.bitrateKind)}
            </td>
          {/if}
          <td
            class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
          >
            {formatDuration(track.durationSecs)}
          </td>
          {#if colSize}
            <td
              class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
            >
              {formatBytes(track.fileSize)}
            </td>
          {/if}
          {#if colLoudness}
            <td
              class="px-2.5 py-0.5 text-right text-xs text-neutral-500 tabular-nums dark:text-neutral-400"
              title={track.truePeakDbtp !== null
                ? `True peak: ${track.truePeakDbtp.toFixed(1)} dBTP${
                    track.replayGainDb !== null
                      ? ` · RG: ${track.replayGainDb >= 0 ? '+' : ''}${track.replayGainDb.toFixed(2)} dB`
                      : ''
                  }`
                : 'Not analyzed yet'}
            >
              {#if track.integratedLufs !== null}
                {track.integratedLufs.toFixed(1)}
              {:else}
                —
              {/if}
            </td>
          {/if}
          <td class="px-2.5 py-0.5 text-xs">
            {#if track.originalGenres.length === 0}
              <span class="text-neutral-400">Empty</span>
            {:else}
              <span
                class={track.resolution.kind === 'unrecognized' ||
                track.resolution.kind === 'conflict' ||
                track.resolution.kind === 'locked_format'
                  ? 'rounded bg-amber-500/15 px-1.5 py-0.5 text-amber-800 dark:text-amber-200'
                  : 'text-neutral-700 dark:text-neutral-300'}
              >
                {track.originalGenres.join('; ')}
              </span>
              {#if track.resolution.kind === 'locked_format'}
                <span
                  class="ml-1 rounded bg-neutral-500/15 px-1 py-0.5 text-2xs font-medium text-neutral-600 dark:text-neutral-300"
                  title="Non-standard embedded tag shown read-only until converted to AIFF"
                >
                  non-standard
                </span>
              {/if}
            {/if}
            {#if track.sourceTagsChanged}
              <span
                class="ml-1 rounded bg-amber-500/15 px-1 py-0.5 text-2xs font-medium text-amber-700 dark:text-amber-300"
                title="Source tag changed on disk since previous scan"
              >
                changed
              </span>
            {/if}
          </td>
          <td class="px-2.5 py-0.5 text-xs font-medium {resolutionLabel(track).tone}">
            {resolutionLabel(track).text}
          </td>
          <td class="px-2.5 py-0.5 text-xs" onclick={(e) => e.stopPropagation()}>
            {#if track.availability.status === 'available'}
              {#if track.id3Locked}
                <button
                  type="button"
                  disabled={isBusy}
                  onclick={() => onConvertTrack(track.id)}
                  class="rounded border border-amber-500/40 bg-amber-500/10 px-2 py-0.5 text-2xs font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
                >
                  Convert
                </button>
              {:else}
                <span class="text-neutral-500 dark:text-neutral-400">Available</span>
              {/if}
            {:else if track.availability.status === 'offline'}
              <div class="flex items-center gap-1.5">
                <span class="text-red-600 dark:text-red-400">Offline</span>
                <button
                  type="button"
                  onclick={() => onRetryTrack(track.id)}
                  class="underline hover:text-neutral-900 dark:hover:text-neutral-100"
                >
                  Retry
                </button>
              </div>
            {:else}
              <span class="text-red-600 dark:text-red-400" title={track.availability.reason}>
                Unreadable
              </span>
            {/if}
          </td>
        </tr>
      {/each}
      {#if isVirtualized && bottomSpacerHeight > 0}
        <tr aria-hidden="true" data-testid="virtual-spacer-bottom">
          <td
            colspan={visibleColCount}
            class="border-0 p-0"
            style={`height: ${bottomSpacerHeight}px;`}
          ></td>
        </tr>
      {/if}
    </tbody>
  </table>
  {#if tracks.length === 0}
    <p class="p-6 text-center text-sm text-neutral-500 dark:text-neutral-400">
      No tracks match the current filters.
    </p>
  {/if}
</div>
