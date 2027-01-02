<script lang="ts">
  import ArrowsClockwise from 'phosphor-svelte/lib/ArrowsClockwise';
  import CheckCircle from 'phosphor-svelte/lib/CheckCircle';
  import MusicNote from 'phosphor-svelte/lib/MusicNote';
  import NotePencil from 'phosphor-svelte/lib/NotePencil';
  import Pause from 'phosphor-svelte/lib/Pause';
  import Play from 'phosphor-svelte/lib/Play';
  import Trash from 'phosphor-svelte/lib/Trash';
  import X from 'phosphor-svelte/lib/X';
  import {
    formatBitrate,
    formatBytes,
    formatChannels,
    formatDuration,
    formatSampleRate,
    trackArtworkUrl,
    type DuplicateGroupView,
    type GenreView,
    type PlaybackReportStatus,
    type PlayerProfile,
    type ResolvedTrackView,
    type TrackCompatibilityReport,
  } from '$lib/features/workspace/api/workspace';
  import { resolutionDisplay, trackDisplayTitle } from '$lib/features/workspace/state/helpers';

  interface Props {
    track: ResolvedTrackView | null;
    genreById: Map<string, GenreView>;
    isBusy: boolean;
    playerProfile: PlayerProfile | null;
    artworkBaseUrl?: string;
    compatibility: TrackCompatibilityReport | null;
    duplicateGroup?: DuplicateGroupView | null | undefined;
    duplicatePeers?: ResolvedTrackView[] | undefined;
    isPlaying?: boolean | undefined;
    onSelectTrack?: ((trackId: string) => void) | undefined;
    onTogglePlayTrack?: ((trackId: string) => void) | undefined;
    onResolveDuplicates?: ((keepId: string, trashIds: string[]) => void) | undefined;
    onEditMetadata: (trackId: string) => void;
    onAutoGain?: ((trackId: string) => void) | undefined;
    onConvertTrack: (trackId: string) => void;
    onMakeCompatible?: ((trackId: string) => void) | undefined;
    onRetryTrack: (trackId: string) => void;
    onTrashTrack?: ((trackId: string) => void) | undefined;
    onRecordPlaybackReport: (
      trackId: string,
      playerId: string,
      status: PlaybackReportStatus,
      firmware: string | null,
      notes: string | null,
    ) => Promise<void>;
    onClose: () => void;
  }

  let {
    track,
    genreById,
    isBusy,
    playerProfile,
    artworkBaseUrl = '',
    compatibility,
    duplicateGroup = null,
    duplicatePeers = [],
    isPlaying = false,
    onSelectTrack,
    onTogglePlayTrack,
    onResolveDuplicates,
    onEditMetadata,
    onAutoGain,
    onConvertTrack,
    onMakeCompatible,
    onRetryTrack,
    onTrashTrack,
    onRecordPlaybackReport,
    onClose,
  }: Props = $props();

  let reportStatus = $state<PlaybackReportStatus>('not_tested');
  let reportFirmware = $state('');
  let reportNotes = $state('');
  let showObservationEditor = $state(false);

  const reportStatusLabel = $derived.by(() => {
    const s = currentReport?.status ?? 'not_tested';
    if (s === 'played_ok') return 'Played OK';
    if (s === 'failed_to_load') return 'Failed to load';
    if (s === 'playback_issue') return 'Playback issue';
    return 'Not tested';
  });

  const currentReport = $derived(
    track && playerProfile
      ? (track.playbackReports.find((r) => r.playerId === playerProfile.id) ?? null)
      : null,
  );

  const isReportStale = $derived(
    Boolean(currentReport && track && currentReport.fileSize !== track.fileSize),
  );

  $effect(() => {
    reportStatus = currentReport?.status ?? 'not_tested';
    reportFirmware = currentReport?.firmware ?? '';
    reportNotes = currentReport?.notes ?? '';
  });

  function verdictBadge(verdict: TrackCompatibilityReport['verdict']): {
    label: string;
    cls: string;
  } {
    if (verdict === 'meets_specs') {
      return {
        label: 'Meets specs',
        cls: 'bg-emerald-500/15 text-emerald-800 dark:text-emerald-200',
      };
    }
    if (verdict === 'incompatible') {
      return {
        label: 'Incompatible',
        cls: 'bg-red-500/15 text-red-800 dark:text-red-200',
      };
    }
    if (verdict === 'needs_review') {
      return {
        label: 'Needs review',
        cls: 'bg-amber-500/15 text-amber-800 dark:text-amber-200',
      };
    }
    return {
      label: 'Unknown',
      cls: 'bg-neutral-500/15 text-neutral-700 dark:text-neutral-300',
    };
  }

  function effectiveGenreText(t: ResolvedTrackView): { text: string; tone: string } {
    return resolutionDisplay(t, genreById);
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
      class="inline-flex h-6 w-6 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
    >
      <X size={14} aria-hidden="true" />
    </button>
  </div>

  {#if !track}
    <div
      class="flex flex-1 items-center justify-center p-4 text-center text-xs text-neutral-500 dark:text-neutral-400"
    >
      Select a track to inspect its stream properties, tags, and findings.
    </div>
  {:else}
    <div class="flex flex-col gap-4 p-3.5 text-xs">
      <!-- Full-width cover artwork -->
      <div class="flex flex-col gap-2.5">
        {#if trackArtworkUrl(artworkBaseUrl, track)}
          <img
            src={trackArtworkUrl(artworkBaseUrl, track)}
            alt={`Cover art for ${trackDisplayTitle(track)}`}
            decoding="async"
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
          <div class="flex shrink-0 items-center gap-1">
            {#if onTogglePlayTrack && track.availability.status === 'available'}
              <button
                type="button"
                aria-label={isPlaying ? 'Pause track' : 'Play track'}
                title={isPlaying ? 'Pause track' : 'Play track'}
                onclick={() => onTogglePlayTrack(track.id)}
                class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-neutral-900 text-white hover:bg-neutral-800 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200"
              >
                {#if isPlaying}
                  <Pause size={13} weight="fill" aria-hidden="true" />
                {:else}
                  <Play size={13} weight="fill" aria-hidden="true" />
                {/if}
              </button>
            {/if}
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
      </div>

      <!-- Actionable findings (separate from playback) -->
      {#if duplicateGroup || track.format.toUpperCase() === 'WAV' || track.extensionMismatch || track.availability.status !== 'available'}
        <div class="flex flex-col gap-2">
          <h3
            class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
          >
            Findings
          </h3>

          {#if duplicateGroup}
            <div
              class="rounded-lg border border-amber-500/35 bg-amber-500/10 p-2.5 text-amber-900 dark:text-amber-200"
            >
              <p class="font-medium">
                Duplicate ({duplicateGroup.kind === 'exact_file' ? 'exact file' : 'same track'})
              </p>
              <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                {#if track.id === duplicateGroup.recommendedKeepId}
                  <span
                    class="rounded-full bg-emerald-500/20 px-1.5 py-0.5 text-2xs font-semibold whitespace-nowrap text-emerald-800 dark:text-emerald-200"
                  >
                    Recommended keep
                  </span>
                {/if}
                {#if onResolveDuplicates}
                  <button
                    type="button"
                    disabled={isBusy}
                    title="Keep the recommended copy and move the others to Trash"
                    onclick={() =>
                      onResolveDuplicates(
                        duplicateGroup.recommendedKeepId,
                        duplicateGroup.trackIds.filter(
                          (id) => id !== duplicateGroup.recommendedKeepId,
                        ),
                      )}
                    class="rounded-md bg-emerald-600 px-2 py-0.5 text-2xs font-medium whitespace-nowrap text-white hover:bg-emerald-500 disabled:opacity-50"
                  >
                    Resolve
                  </button>
                {/if}
              </div>
              <p class="mt-1 opacity-90">{duplicateGroup.reason}</p>
              {#if duplicatePeers.length > 0}
                <ul class="mt-2 space-y-1.5">
                  {#each duplicatePeers as peer (peer.id)}
                    <li
                      class="rounded-md border border-amber-500/25 bg-white/70 p-2 text-neutral-800 dark:bg-neutral-900/70 dark:text-neutral-200"
                    >
                      <div class="flex items-center justify-between gap-2">
                        {#if onSelectTrack}
                          <button
                            type="button"
                            title="Inspect this copy"
                            onclick={() => onSelectTrack(peer.id)}
                            class="min-w-0 truncate text-left font-medium hover:underline"
                          >
                            {peer.filename}
                          </button>
                        {:else}
                          <span class="min-w-0 truncate font-medium">{peer.filename}</span>
                        {/if}
                        {#if peer.id === duplicateGroup.recommendedKeepId}
                          <span
                            class="shrink-0 rounded bg-emerald-500/15 px-1 py-0.5 text-2xs font-medium text-emerald-700 dark:text-emerald-300"
                          >
                            Keep
                          </span>
                        {/if}
                      </div>
                      <p
                        class="mt-0.5 text-2xs text-neutral-500 tabular-nums dark:text-neutral-400"
                      >
                        {peer.format} · {formatBitrate(peer.bitrateKbps, peer.bitrateKind)} ·
                        {formatBytes(peer.fileSize)}
                      </p>
                      <p class="truncate font-mono text-2xs text-neutral-500 dark:text-neutral-400">
                        {peer.folderPath}
                      </p>
                      <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                        {#if onResolveDuplicates}
                          <button
                            type="button"
                            disabled={isBusy}
                            aria-label={`Keep ${peer.filename} and trash the other copies`}
                            title="Keep this copy, move all other copies to Trash"
                            onclick={() =>
                              onResolveDuplicates(
                                peer.id,
                                duplicateGroup.trackIds.filter((id) => id !== peer.id),
                              )}
                            class="inline-flex h-6 w-6 items-center justify-center rounded border border-emerald-500/50 text-emerald-700 hover:bg-emerald-500/15 disabled:opacity-50 dark:text-emerald-300"
                          >
                            <CheckCircle size={14} aria-hidden="true" />
                          </button>
                        {/if}
                        {#if onTrashTrack}
                          <button
                            type="button"
                            disabled={isBusy}
                            aria-label={`Move ${peer.filename} to Trash`}
                            title="Move this copy to Trash"
                            onclick={() => onTrashTrack(peer.id)}
                            class="inline-flex h-6 w-6 items-center justify-center rounded border border-red-500/50 text-red-700 hover:bg-red-500/15 disabled:opacity-50 dark:text-red-300"
                          >
                            <Trash size={14} aria-hidden="true" />
                          </button>
                        {/if}
                      </div>
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}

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
                  class="mt-2 rounded-md bg-amber-600 px-2.5 py-1 text-2xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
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
                class="mt-2 rounded-md border border-red-500/40 px-2 py-0.5 text-2xs font-medium hover:bg-red-500/15"
              >
                Retry
              </button>
            </div>
          {:else if track.availability.status === 'unreadable'}
            <div
              class="rounded-lg border border-red-500/30 bg-red-500/10 p-2.5 text-red-800 dark:text-red-200"
            >
              <p class="font-medium">Broken / unreadable file</p>
              <p class="mt-1 opacity-90">{track.availability.reason}</p>
              <div class="mt-2 flex flex-wrap items-center gap-1.5">
                <button
                  type="button"
                  disabled={isBusy}
                  onclick={() => onRetryTrack(track.id)}
                  class="rounded-md border border-red-500/40 px-2 py-0.5 text-2xs font-medium hover:bg-red-500/15 disabled:opacity-50"
                >
                  Retry
                </button>
                {#if onTrashTrack}
                  <button
                    type="button"
                    disabled={isBusy}
                    onclick={() => onTrashTrack(track.id)}
                    class="rounded-md bg-red-600 px-2 py-0.5 text-2xs font-medium text-white hover:bg-red-500 disabled:opacity-50"
                  >
                    Move to Trash
                  </button>
                {/if}
              </div>
            </div>
          {/if}
        </div>
      {/if}

      <!-- Genre & Tags -->
      <div class="flex flex-col gap-1.5">
        <h3
          class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
        >
          Tags
        </h3>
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
                <span class="ml-1 rounded bg-neutral-500/15 px-1 py-0.5 text-2xs">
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
          <h3
            class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
          >
            Stream properties
          </h3>
          <button
            type="button"
            disabled={isBusy}
            aria-label="Refresh"
            title="Refresh stream metadata and tags"
            onclick={() => onRetryTrack(track.id)}
            class="inline-flex h-6 w-6 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 disabled:opacity-40 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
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
          {#if track.integratedLufs !== null}
            <dt class="text-neutral-500 dark:text-neutral-400">Loudness</dt>
            <dd class="text-neutral-900 dark:text-neutral-100">
              {track.integratedLufs.toFixed(1)} LUFS
              {#if track.truePeakDbtp !== null}
                <span class="text-neutral-500 dark:text-neutral-400">
                  ({track.truePeakDbtp.toFixed(1)} dBTP)
                </span>
              {/if}
            </dd>
          {/if}
          {#if track.replayGainDb !== null}
            <dt class="text-neutral-500 dark:text-neutral-400">ReplayGain</dt>
            <dd class="text-emerald-700 dark:text-emerald-300">
              {track.replayGainDb >= 0 ? '+' : ''}{track.replayGainDb.toFixed(2)} dB
            </dd>
          {/if}
        </dl>
        {#if onAutoGain && track.availability.status === 'available'}
          <button
            type="button"
            disabled={isBusy}
            onclick={() => onAutoGain(track.id)}
            class="mt-1 rounded-md border border-neutral-300 px-2.5 py-1 text-2xs font-medium text-neutral-700 hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
          >
            {track.integratedLufs !== null ? 'Auto Gain (ReplayGain)…' : 'Analyze loudness…'}
          </button>
        {/if}
      </div>

      <!-- Metadata & Source links -->
      {#if track.mix || track.releaseAlbum || track.label || track.year || track.bpm || track.musicalKey || track.sourceLinks.length > 0}
        <div class="flex flex-col gap-1.5">
          <h3
            class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
          >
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

      <!-- Player compatibility -->
      {#if playerProfile && compatibility}
        <div class="flex flex-col gap-2">
          <div class="flex items-center justify-between gap-2">
            <h3
              class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
            >
              {playerProfile.name}
            </h3>
            <span
              class={`rounded-full px-2 py-0.5 text-2xs font-semibold ${verdictBadge(compatibility.verdict).cls}`}
            >
              {verdictBadge(compatibility.verdict).label}
            </span>
          </div>
          <p class="text-2xs text-neutral-600 dark:text-neutral-400">{compatibility.summary}</p>
          <ul
            class="divide-y divide-neutral-200/80 rounded-lg border border-neutral-200 text-2xs dark:divide-neutral-800/80 dark:border-neutral-800"
          >
            {#each compatibility.checks as check (check.field)}
              <li class="px-2.5 py-1.5">
                <div class="flex items-center justify-between gap-2">
                  <span class="font-medium text-neutral-800 dark:text-neutral-200">
                    {check.field}
                  </span>
                  <span
                    class={check.status === 'fail'
                      ? 'font-semibold text-red-700 dark:text-red-300'
                      : check.status === 'pass'
                        ? 'text-emerald-700 dark:text-emerald-300'
                        : 'text-amber-700 dark:text-amber-300'}
                  >
                    {check.observed}
                  </span>
                </div>
                <div class="text-neutral-500 dark:text-neutral-400">Req: {check.requirement}</div>
                {#if check.nextAction}
                  <div class="mt-0.5 text-amber-800 dark:text-amber-200">{check.nextAction}</div>
                {/if}
              </li>
            {/each}
          </ul>
          {#if compatibility.verdict === 'incompatible' && track.availability.status === 'available' && onMakeCompatible}
            <button
              type="button"
              disabled={isBusy}
              onclick={() => onMakeCompatible(track.id)}
              class="rounded-md bg-amber-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-50"
            >
              Make compatible for {playerProfile.name}
            </button>
          {/if}
          <p class="text-2xs text-neutral-500 dark:text-neutral-400">
            Source: {compatibility.sourceTitle} (checked {compatibility.checkedDate})
          </p>

          <!-- Compact manual deck observation -->
          <div class="pt-0.5">
            {#if !showObservationEditor}
              <div class="flex items-center justify-between gap-2 text-2xs">
                <span class="text-neutral-500 dark:text-neutral-400">
                  Deck test:
                  <span
                    class={currentReport?.status === 'failed_to_load' ||
                    currentReport?.status === 'playback_issue'
                      ? 'font-medium text-red-700 dark:text-red-300'
                      : currentReport?.status === 'played_ok'
                        ? 'font-medium text-emerald-700 dark:text-emerald-300'
                        : 'text-neutral-700 dark:text-neutral-300'}
                  >
                    {reportStatusLabel}
                  </span>
                  {#if isReportStale}
                    <span class="text-amber-700 dark:text-amber-300"> (stale)</span>
                  {/if}
                </span>
                <button
                  type="button"
                  onclick={() => (showObservationEditor = true)}
                  class="text-neutral-500 underline hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                >
                  Log
                </button>
              </div>
            {:else}
              <div
                class="space-y-1.5 rounded-lg border border-neutral-200 bg-neutral-50/60 p-2.5 dark:border-neutral-800 dark:bg-neutral-950/50"
              >
                <div class="flex items-center justify-between">
                  <span
                    class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
                  >
                    Log deck test
                  </span>
                  <button
                    type="button"
                    onclick={() => (showObservationEditor = false)}
                    class="text-2xs text-neutral-500 underline hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100"
                  >
                    Cancel
                  </button>
                </div>
                <select
                  aria-label="Deck playback status"
                  bind:value={reportStatus}
                  class="w-full rounded border border-neutral-300 bg-white px-2 py-1 text-2xs dark:border-neutral-700 dark:bg-neutral-900"
                >
                  <option value="not_tested">Not tested</option>
                  <option value="played_ok">Played successfully</option>
                  <option value="failed_to_load">Failed to load</option>
                  <option value="playback_issue">Playback issue</option>
                </select>
                <input
                  type="text"
                  aria-label="Player firmware"
                  bind:value={reportFirmware}
                  placeholder="Firmware (optional)"
                  class="w-full rounded border border-neutral-300 bg-white px-2 py-1 text-2xs dark:border-neutral-700 dark:bg-neutral-900"
                />
                <input
                  type="text"
                  aria-label="Observation notes"
                  bind:value={reportNotes}
                  placeholder="Notes (optional)"
                  class="w-full rounded border border-neutral-300 bg-white px-2 py-1 text-2xs dark:border-neutral-700 dark:bg-neutral-900"
                />
                <button
                  type="button"
                  disabled={isBusy}
                  onclick={async () => {
                    await onRecordPlaybackReport(
                      track.id,
                      playerProfile.id,
                      reportStatus,
                      reportFirmware || null,
                      reportNotes || null,
                    );
                    showObservationEditor = false;
                  }}
                  class="w-full rounded-md bg-amber-600 px-2 py-1 text-2xs font-medium text-white hover:bg-amber-500 disabled:opacity-45"
                >
                  Save
                </button>
              </div>
            {/if}
          </div>
        </div>
      {/if}

      <!-- Path -->
      <div class="flex flex-col gap-1">
        <h3
          class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
        >
          Path
        </h3>
        <p class="font-mono text-2xs break-all text-neutral-600 dark:text-neutral-400">
          {track.canonicalPath}
        </p>
      </div>
    </div>
  {/if}
</aside>
