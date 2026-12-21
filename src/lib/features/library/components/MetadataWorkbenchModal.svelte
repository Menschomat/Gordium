<script lang="ts">
  import ArrowSquareOut from 'phosphor-svelte/lib/ArrowSquareOut';
  import Copy from 'phosphor-svelte/lib/Copy';
  import LinkSimple from 'phosphor-svelte/lib/LinkSimple';
  import MagicWand from 'phosphor-svelte/lib/MagicWand';
  import MagnifyingGlass from 'phosphor-svelte/lib/MagnifyingGlass';
  import Plus from 'phosphor-svelte/lib/Plus';
  import Trash from 'phosphor-svelte/lib/Trash';
  import Modal from '$lib/ui/Modal.svelte';
  import { confidenceBadgeClass, sanitizeSearchQuery } from '$lib/features/workspace/state/helpers';
  import { onMount } from 'svelte';
  import {
    formatDuration,
    openExternalUrl,
    type MusicBrainzCandidate,
    type ParsedMetadataSuggestion,
    type ResolvedTrackView,
    type SourceLinkKind,
    type TrackMetadataUpdate,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    track: ResolvedTrackView;
    isBusy: boolean;
    onSuggestMetadata: (trackId: string) => Promise<ParsedMetadataSuggestion | null>;
    onSaveMetadata: (trackId: string, update: TrackMetadataUpdate) => Promise<boolean>;
    onAddSourceLink: (
      trackId: string,
      provider: string,
      url: string,
      kind: SourceLinkKind,
      label: string | null,
    ) => Promise<boolean>;
    onRemoveSourceLink: (trackId: string, linkId: string) => Promise<void>;
    onLookupMusicBrainz: (
      query: string,
      localArtist: string | null,
      localTitle: string | null,
      localMix: string | null,
      localDurationSecs: number | null,
    ) => Promise<MusicBrainzCandidate[] | null>;
    autoLookupMusicBrainz?: boolean | undefined;
    onClose: () => void;
  }

  let {
    track,
    isBusy,
    onSuggestMetadata,
    onSaveMetadata,
    onAddSourceLink,
    onRemoveSourceLink,
    onLookupMusicBrainz,
    autoLookupMusicBrainz = false,
    onClose,
  }: Props = $props();

  let suggestion = $state<ParsedMetadataSuggestion | null>(null);
  let searchQuery = $state('');
  let copiedNote = $state('');
  let mbCandidates = $state<MusicBrainzCandidate[]>([]);
  let isSearchingMb = $state(false);
  let mbSearched = $state(false);
  let stagedMbLink = $state<MusicBrainzCandidate | null>(null);

  // Editable proposed fields
  let draftTitle = $state('');
  let draftArtist = $state('');
  let draftMix = $state('');
  let draftAlbum = $state('');
  let draftLabel = $state('');
  let draftYear = $state('');
  let draftBpm = $state('');
  let draftKey = $state('');

  // Field-by-field apply toggles (never blank existing values)
  let applyTitle = $state(false);
  let applyArtist = $state(false);
  let applyMix = $state(false);
  let applyAlbum = $state(false);
  let applyLabel = $state(false);
  let applyYear = $state(false);
  let applyBpm = $state(false);
  let applyKey = $state(false);

  // Source link form
  let linkProvider = $state('SoundCloud');
  let linkUrl = $state('');
  let linkKind = $state<SourceLinkKind>('exact_recording');
  let linkLabel = $state('');

  onMount(async () => {
    draftTitle = track.title ?? '';
    draftArtist = track.artist ?? '';
    draftMix = track.mix ?? '';
    draftAlbum = track.releaseAlbum ?? '';
    draftLabel = track.label ?? '';
    draftYear = track.year ? String(track.year) : '';
    draftBpm = track.bpm ? String(track.bpm) : '';
    draftKey = track.musicalKey ?? '';

    const s = await onSuggestMetadata(track.id);
    if (s) {
      suggestion = s;
      searchQuery = s.searchQuery;
      if (!track.title && s.title) {
        draftTitle = s.title;
        applyTitle = true;
      }
      if (!track.artist && s.artist) {
        draftArtist = s.artist;
        applyArtist = true;
      }
      if (!track.mix && s.mix) {
        draftMix = s.mix;
        applyMix = true;
      }
    }

    if (autoLookupMusicBrainz) {
      if (!searchQuery.trim()) {
        searchQuery =
          [track.artist, track.title].filter(Boolean).join(' ').trim() ||
          track.filename.replace(/\.[^.]+$/, '');
      }
      if (searchQuery.trim()) {
        await handleSearchMusicBrainz();
      }
    }
  });

  function applySuggestionsAll() {
    if (!suggestion) return;
    if (suggestion.title) {
      draftTitle = suggestion.title;
      applyTitle = true;
    }
    if (suggestion.artist) {
      draftArtist = suggestion.artist;
      applyArtist = true;
    }
    if (suggestion.mix) {
      draftMix = suggestion.mix;
      applyMix = true;
    }
  }

  function selectBlanksOnly() {
    applyTitle = !track.title && draftTitle.trim().length > 0;
    applyArtist = !track.artist && draftArtist.trim().length > 0;
    applyMix = !track.mix && draftMix.trim().length > 0;
    applyAlbum = !track.releaseAlbum && draftAlbum.trim().length > 0;
    applyLabel = !track.label && draftLabel.trim().length > 0;
    applyYear = !track.year && draftYear.trim().length > 0;
    applyBpm = !track.bpm && draftBpm.trim().length > 0;
    applyKey = !track.musicalKey && draftKey.trim().length > 0;
  }

  function buildProviderSearchUrl(provider: 'SoundCloud' | 'Beatport' | 'MusicBrainz'): string {
    const raw = searchQuery.trim() || track.filename;
    if (provider === 'SoundCloud') {
      const sanitized = sanitizeSearchQuery(raw) || raw;
      return `https://soundcloud.com/search?q=${encodeURIComponent(sanitized)}`;
    }
    const q = encodeURIComponent(raw);
    if (provider === 'Beatport') return `https://www.beatport.com/search?q=${q}`;
    return `https://musicbrainz.org/search?type=recording&query=${q}`;
  }

  async function openProviderSearch(provider: 'SoundCloud' | 'Beatport' | 'MusicBrainz') {
    const url = buildProviderSearchUrl(provider);
    try {
      await openExternalUrl(url);
      copiedNote = `Opened ${provider} in browser`;
      setTimeout(() => {
        if (copiedNote === `Opened ${provider} in browser`) copiedNote = '';
      }, 2000);
    } catch {
      await copyText(url, `${provider} URL`);
    }
  }

  async function copyText(text: string, label: string) {
    try {
      await navigator.clipboard.writeText(text);
      copiedNote = `Copied ${label}`;
      setTimeout(() => {
        if (copiedNote === `Copied ${label}`) copiedNote = '';
      }, 2000);
    } catch {
      copiedNote = 'Clipboard unavailable';
    }
  }

  const badgeClass = confidenceBadgeClass;

  async function handleSearchMusicBrainz() {
    if (isSearchingMb || !searchQuery.trim()) return;
    isSearchingMb = true;
    mbSearched = false;
    try {
      const results = await onLookupMusicBrainz(
        searchQuery.trim(),
        draftArtist.trim() || track.artist,
        draftTitle.trim() || track.title,
        draftMix.trim() || track.mix,
        track.durationSecs,
      );
      if (results) {
        mbCandidates = results;
        mbSearched = true;
      }
    } finally {
      isSearchingMb = false;
    }
  }

  function applyCandidateToComparison(cand: MusicBrainzCandidate) {
    draftTitle = cand.title;
    draftArtist = cand.artist;
    if (cand.releaseAlbum) draftAlbum = cand.releaseAlbum;
    if (cand.year) draftYear = String(cand.year);

    // Checkback safety: default checkboxes to BLANK fields only.
    applyTitle = !track.title;
    applyArtist = !track.artist;
    applyAlbum = !track.releaseAlbum && Boolean(cand.releaseAlbum);
    applyYear = !track.year && Boolean(cand.year);

    stagedMbLink = cand;
    linkProvider = 'MusicBrainz';
    linkUrl = cand.url;
    linkKind = cand.confidence === 'high' ? 'exact_recording' : 'related_version';
    linkLabel = `MBID ${cand.mbid}`;
  }

  async function handleSave() {
    const parsedYear = draftYear.trim() ? Number.parseInt(draftYear.trim(), 10) : null;
    const parsedBpm = draftBpm.trim() ? Number.parseFloat(draftBpm.trim()) : null;

    const update: TrackMetadataUpdate = {};
    if (applyTitle && draftTitle.trim()) update.title = draftTitle.trim();
    if (applyArtist && draftArtist.trim()) update.artist = draftArtist.trim();
    if (applyMix && draftMix.trim()) update.mix = draftMix.trim();
    if (applyAlbum && draftAlbum.trim()) update.releaseAlbum = draftAlbum.trim();
    if (applyLabel && draftLabel.trim()) update.label = draftLabel.trim();
    if (applyYear && parsedYear && Number.isFinite(parsedYear)) update.year = parsedYear;
    if (applyBpm && parsedBpm && Number.isFinite(parsedBpm)) update.bpm = parsedBpm;
    if (applyKey && draftKey.trim()) update.musicalKey = draftKey.trim();

    if (stagedMbLink && !track.sourceLinks.some((l) => l.url === stagedMbLink?.url)) {
      await onAddSourceLink(
        track.id,
        'MusicBrainz',
        stagedMbLink.url,
        stagedMbLink.confidence === 'high' ? 'exact_recording' : 'related_version',
        `MBID ${stagedMbLink.mbid}`,
      );
    }

    const ok = await onSaveMetadata(track.id, update);
    if (ok) onClose();
  }

  async function handleAddLink(event: SubmitEvent) {
    event.preventDefault();
    if (!linkUrl.trim()) return;
    const ok = await onAddSourceLink(
      track.id,
      linkProvider,
      linkUrl.trim(),
      linkKind,
      linkLabel.trim() || null,
    );
    if (ok) {
      linkUrl = '';
      linkLabel = '';
    }
  }
</script>

<Modal
  title="Metadata Workbench"
  subtitle={track.filename}
  titleId="metadata-workbench-title"
  maxWidth="max-w-3xl"
  bodyClass="space-y-5 px-5 py-4 text-xs"
  {onClose}
>
  {#if track.id3Locked}
    <div
      class="rounded-lg border border-amber-500/35 bg-amber-500/10 p-3 text-amber-900 dark:text-amber-200"
    >
      <strong>{track.format} is locked for ID3 tag writes.</strong> Approved edits and source links are
      saved in Gordium without touching the file. Convert to AIFF to embed tags.
    </div>
  {/if}

  {#if suggestion && suggestion.cleanedItems.length > 0}
    <div
      class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-neutral-200 bg-neutral-50 p-2.5 dark:border-neutral-800 dark:bg-neutral-950/60"
    >
      <span class="text-neutral-600 dark:text-neutral-300">
        Filename cleanup: {suggestion.cleanedItems.join(' · ')}
      </span>
      <button
        type="button"
        onclick={applySuggestionsAll}
        class="inline-flex items-center gap-1 rounded-md border border-neutral-300 bg-white px-2 py-1 text-2xs font-medium hover:bg-neutral-100 dark:border-neutral-700 dark:bg-neutral-900 dark:hover:bg-neutral-800"
      >
        <MagicWand size={13} aria-hidden="true" />
        Apply suggestions
      </button>
    </div>
  {/if}

  <!-- Comparison grid -->
  <section class="space-y-2">
    <div class="flex items-center justify-between">
      <h3
        class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
      >
        Fields (existing values are never blanked)
      </h3>
      <button
        type="button"
        onclick={selectBlanksOnly}
        class="text-2xs text-amber-700 underline hover:text-amber-600 dark:text-amber-300"
      >
        Select blanks only
      </button>
    </div>

    <div class="overflow-hidden rounded-lg border border-neutral-200 dark:border-neutral-800">
      <table class="w-full border-collapse text-left text-xs">
        <thead
          class="border-b border-neutral-200 bg-neutral-50 text-2xs text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/80 dark:text-neutral-400"
        >
          <tr>
            <th class="w-8 px-2.5 py-1.5">Apply</th>
            <th class="w-24 px-2.5 py-1.5">Field</th>
            <th class="w-40 px-2.5 py-1.5">Current</th>
            <th class="px-2.5 py-1.5">Proposed value</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-neutral-200/80 dark:divide-neutral-800/80">
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply title"
                bind:checked={applyTitle}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Title</td>
            <td class="max-w-40 truncate px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.title ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed title"
                bind:value={draftTitle}
                oninput={() => (applyTitle = true)}
                class="w-full rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply artist"
                bind:checked={applyArtist}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Artist</td>
            <td class="max-w-40 truncate px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.artist ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed artist"
                bind:value={draftArtist}
                oninput={() => (applyArtist = true)}
                class="w-full rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply mix"
                bind:checked={applyMix}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Mix / Version</td>
            <td class="max-w-40 truncate px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.mix ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed mix"
                placeholder="Extended Mix, Remix, Edit…"
                bind:value={draftMix}
                oninput={() => (applyMix = true)}
                class="w-full rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply release"
                bind:checked={applyAlbum}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Release</td>
            <td class="max-w-40 truncate px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.releaseAlbum ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed release"
                bind:value={draftAlbum}
                oninput={() => (applyAlbum = true)}
                class="w-full rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply label"
                bind:checked={applyLabel}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Label</td>
            <td class="max-w-40 truncate px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.label ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed label"
                bind:value={draftLabel}
                oninput={() => (applyLabel = true)}
                class="w-full rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply year"
                bind:checked={applyYear}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Year</td>
            <td class="px-2.5 py-1.5 text-neutral-500 tabular-nums dark:text-neutral-400">
              {track.year ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="number"
                aria-label="Proposed year"
                min="1900"
                max="2100"
                bind:value={draftYear}
                oninput={() => (applyYear = true)}
                class="w-28 rounded border border-neutral-300 bg-transparent px-2 py-1 tabular-nums dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply BPM"
                bind:checked={applyBpm}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">BPM</td>
            <td class="px-2.5 py-1.5 text-neutral-500 tabular-nums dark:text-neutral-400">
              {track.bpm ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="number"
                aria-label="Proposed BPM"
                step="0.1"
                min="20"
                max="400"
                bind:value={draftBpm}
                oninput={() => (applyBpm = true)}
                class="w-28 rounded border border-neutral-300 bg-transparent px-2 py-1 tabular-nums dark:border-neutral-700"
              />
            </td>
          </tr>
          <tr>
            <td class="px-2.5 py-1.5">
              <input
                type="checkbox"
                aria-label="Apply key"
                bind:checked={applyKey}
                class="accent-amber-600"
              />
            </td>
            <td class="px-2.5 py-1.5 font-medium">Key</td>
            <td class="px-2.5 py-1.5 text-neutral-500 dark:text-neutral-400">
              {track.musicalKey ?? 'Empty'}
            </td>
            <td class="px-2.5 py-1.5">
              <input
                type="text"
                aria-label="Proposed key"
                placeholder="8A, Am, C#m…"
                bind:value={draftKey}
                oninput={() => (applyKey = true)}
                class="w-28 rounded border border-neutral-300 bg-transparent px-2 py-1 dark:border-neutral-700"
              />
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- Provider search handoff & source links -->
  <section class="space-y-3">
    <div class="flex items-center justify-between">
      <h3
        class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
      >
        Source lookup & links (manual handoff — no audio uploaded)
      </h3>
      {#if copiedNote}
        <span class="text-2xs text-emerald-600 dark:text-emerald-400">{copiedNote}</span>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <input
        type="text"
        aria-label="Editable search query"
        bind:value={searchQuery}
        placeholder="Artist Title Mix"
        class="min-w-48 flex-1 rounded-lg border border-neutral-300 bg-transparent px-2.5 py-1.5 dark:border-neutral-700"
      />
      <button
        type="button"
        disabled={isBusy || isSearchingMb || !searchQuery.trim()}
        onclick={() => void handleSearchMusicBrainz()}
        class="inline-flex items-center gap-1 rounded-lg bg-amber-600 px-2.5 py-1.5 font-medium text-white hover:bg-amber-500 disabled:opacity-45"
        title="Search free MusicBrainz API (1 req/sec)"
      >
        <MagnifyingGlass size={13} aria-hidden="true" />
        {isSearchingMb ? 'Searching…' : 'Lookup MusicBrainz'}
      </button>
      <button
        type="button"
        onclick={() => void openProviderSearch('SoundCloud')}
        class="inline-flex items-center gap-1 rounded-lg border border-neutral-300 px-2.5 py-1.5 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
        title="Open SoundCloud search in browser"
      >
        <ArrowSquareOut size={13} aria-hidden="true" />
        SoundCloud
      </button>
      <button
        type="button"
        onclick={() => void openProviderSearch('Beatport')}
        class="inline-flex items-center gap-1 rounded-lg border border-neutral-300 px-2.5 py-1.5 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
        title="Open Beatport search in browser"
      >
        <ArrowSquareOut size={13} aria-hidden="true" />
        Beatport
      </button>
      <button
        type="button"
        onclick={() => void openProviderSearch('MusicBrainz')}
        class="inline-flex items-center gap-1 rounded-lg border border-neutral-300 px-2.5 py-1.5 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
        title="Open MusicBrainz search in browser"
      >
        <ArrowSquareOut size={13} aria-hidden="true" />
        MusicBrainz
      </button>
    </div>

    {#if mbCandidates.length > 0}
      <ul
        class="divide-y divide-neutral-200 rounded-lg border border-neutral-200 dark:divide-neutral-800 dark:border-neutral-800"
      >
        {#each mbCandidates as cand (cand.mbid)}
          <li class="flex items-start justify-between gap-3 px-3 py-2">
            <div class="min-w-0 space-y-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="truncate font-medium text-neutral-900 dark:text-neutral-100">
                  {cand.artist} — {cand.title}
                </span>
                <span
                  class={`rounded-full px-2 py-0.5 text-2xs font-semibold uppercase ${badgeClass(cand.confidence)}`}
                >
                  {cand.confidence} ({cand.confidenceScore}%)
                </span>
              </div>
              <div class="text-2xs text-neutral-500 tabular-nums dark:text-neutral-400">
                {cand.releaseAlbum ?? 'Unknown release'}
                {cand.year ? ` (${cand.year})` : ''}
                · {cand.durationSecs ? formatDuration(cand.durationSecs) : 'Duration unknown'}
              </div>
              <div class="flex flex-wrap gap-1 text-2xs">
                {#each cand.reasons as reason, ri (ri)}
                  <span
                    class="rounded bg-emerald-500/10 px-1.5 py-0.5 text-emerald-800 dark:text-emerald-200"
                  >
                    {reason}
                  </span>
                {/each}
                {#each cand.warnings as warning, wi (wi)}
                  <span
                    class="rounded bg-amber-500/10 px-1.5 py-0.5 text-amber-800 dark:text-amber-200"
                  >
                    {warning}
                  </span>
                {/each}
              </div>
            </div>
            <button
              type="button"
              onclick={() => applyCandidateToComparison(cand)}
              class="shrink-0 rounded-md border border-neutral-300 px-2.5 py-1 text-2xs font-medium hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
            >
              Review
            </button>
          </li>
        {/each}
      </ul>
    {:else if mbSearched}
      <p class="text-2xs text-neutral-500 dark:text-neutral-400">
        No matching MusicBrainz recordings found.
      </p>
    {/if}

    <form onsubmit={(e) => void handleAddLink(e)} class="flex flex-wrap items-center gap-2">
      <select
        aria-label="Source provider"
        bind:value={linkProvider}
        class="rounded-lg border border-neutral-300 bg-white px-2 py-1.5 text-xs dark:border-neutral-700 dark:bg-neutral-900"
      >
        <option value="SoundCloud">SoundCloud</option>
        <option value="Beatport">Beatport</option>
        <option value="MusicBrainz">MusicBrainz</option>
        <option value="Bandcamp">Bandcamp</option>
        <option value="Other">Other</option>
      </select>
      <select
        aria-label="Link match type"
        bind:value={linkKind}
        class="rounded-lg border border-neutral-300 bg-white px-2 py-1.5 text-xs dark:border-neutral-700 dark:bg-neutral-900"
      >
        <option value="exact_recording">Exact recording</option>
        <option value="related_version">Related version</option>
        <option value="search">Search link</option>
      </select>
      <input
        type="url"
        aria-label="Source URL"
        bind:value={linkUrl}
        placeholder="https://soundcloud.com/..."
        class="min-w-44 flex-1 rounded-lg border border-neutral-300 bg-transparent px-2.5 py-1.5 dark:border-neutral-700"
      />
      <button
        type="submit"
        disabled={isBusy || !linkUrl.trim()}
        class="inline-flex items-center gap-1 rounded-lg border border-neutral-300 px-2.5 py-1.5 font-medium hover:bg-neutral-100 disabled:opacity-40 dark:border-neutral-700 dark:hover:bg-neutral-800"
      >
        <Plus size={13} aria-hidden="true" />
        Add link
      </button>
    </form>

    {#if track.sourceLinks.length > 0}
      <ul
        class="divide-y divide-neutral-200 rounded-lg border border-neutral-200 dark:divide-neutral-800 dark:border-neutral-800"
      >
        {#each track.sourceLinks as link (link.id)}
          <li class="flex items-center justify-between gap-2 px-3 py-1.5">
            <div class="flex min-w-0 items-center gap-2">
              <LinkSimple size={13} class="shrink-0 text-neutral-400" aria-hidden="true" />
              <span class="shrink-0 font-medium">{link.provider}</span>
              <span
                class="shrink-0 rounded bg-neutral-100 px-1.5 py-0.5 text-2xs text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
              >
                {link.kind === 'exact_recording'
                  ? 'Exact'
                  : link.kind === 'related_version'
                    ? 'Related'
                    : 'Search'}
              </span>
              <span class="truncate font-mono text-2xs text-neutral-500 dark:text-neutral-400">
                {link.url}
              </span>
            </div>
            <div class="flex shrink-0 items-center gap-1">
              <button
                type="button"
                aria-label="Copy link"
                title="Copy URL"
                onclick={() => void copyText(link.url, 'link')}
                class="inline-flex h-6 w-6 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 dark:text-neutral-400 dark:hover:bg-neutral-800"
              >
                <Copy size={13} aria-hidden="true" />
              </button>
              <button
                type="button"
                aria-label="Remove link"
                title="Remove link"
                onclick={() => void onRemoveSourceLink(track.id, link.id)}
                class="inline-flex h-6 w-6 items-center justify-center rounded text-red-600 hover:bg-red-50 dark:text-red-400 dark:hover:bg-red-950/40"
              >
                <Trash size={13} aria-hidden="true" />
              </button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
  {#snippet footer()}
    <button
      type="button"
      onclick={onClose}
      class="rounded-lg border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
    >
      Cancel
    </button>
    <button
      type="button"
      disabled={isBusy}
      onclick={() => void handleSave()}
      class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500 disabled:opacity-45"
    >
      Save selected fields
    </button>
  {/snippet}
</Modal>
