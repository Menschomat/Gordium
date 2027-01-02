<script lang="ts">
  import CaretDown from 'phosphor-svelte/lib/CaretDown';
  import CaretRight from 'phosphor-svelte/lib/CaretRight';
  import type { GenreView, WorkspaceCounts } from '$lib/features/workspace/api/workspace';

  export type QuickFilter =
    | 'all'
    | 'missing'
    | 'review'
    | 'locked'
    | 'missing_replaygain'
    | 'incompatible'
    | 'reported_fail'
    | 'mismatch'
    | 'offline'
    | 'unreadable'
    | 'duplicates';

  export interface FolderTreeRow {
    path: string;
    label: string;
    depth: number;
    count: number;
    hasChildren: boolean;
  }

  export interface GenreTreeRow {
    genre: GenreView;
    depth: number;
    hasChildren: boolean;
  }

  interface Props {
    counts: WorkspaceCounts;
    quickFilter: QuickFilter;
    selectedGenreId: string;
    selectedFolderPath: string;
    missingReplayGainCount: number;
    incompatibleCount: number;
    reportedFailCount: number;
    mismatchCount: number;
    genreTreeRows: GenreTreeRow[];
    folderTreeRows: FolderTreeRow[];
    collapsedGenres: Set<string>;
    collapsedFolders: Set<string>;
    onQuickFilterChange: (filter: QuickFilter) => void;
    onSelectGenre: (genreId: string) => void;
    onSelectFolderPath: (path: string) => void;
    onToggleGenreCollapse: (genreId: string) => void;
    onToggleFolderCollapse: (path: string) => void;
  }

  let {
    counts,
    quickFilter,
    selectedGenreId,
    selectedFolderPath,
    missingReplayGainCount,
    incompatibleCount,
    reportedFailCount,
    mismatchCount,
    genreTreeRows,
    folderTreeRows,
    collapsedGenres,
    collapsedFolders,
    onQuickFilterChange,
    onSelectGenre,
    onSelectFolderPath,
    onToggleGenreCollapse,
    onToggleFolderCollapse,
  }: Props = $props();
</script>

<aside
  aria-label="Library navigation"
  class="hidden w-52 shrink-0 flex-col gap-4 overflow-y-auto rounded-xl border border-neutral-200 bg-white p-3 text-xs lg:flex dark:border-neutral-800 dark:bg-neutral-900"
>
  <div>
    <h3
      class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
    >
      Views
    </h3>
    <ul class="space-y-0.5">
      <li>
        <button
          type="button"
          onclick={() => {
            onQuickFilterChange('all');
            onSelectFolderPath('');
          }}
          class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
            quickFilter === 'all' && !selectedFolderPath
              ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
              : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
          }`}
        >
          <span>All tracks</span>
          <span class="tabular-nums opacity-70">{counts.total}</span>
        </button>
      </li>
      <li>
        <button
          type="button"
          onclick={() => onQuickFilterChange('missing')}
          class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
            quickFilter === 'missing'
              ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
              : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
          }`}
        >
          <span>Missing genre</span>
          <span class="tabular-nums opacity-70">
            {counts.missingFresh + counts.missingLater}
          </span>
        </button>
      </li>
      <li>
        <button
          type="button"
          onclick={() => onQuickFilterChange('review')}
          class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
            quickFilter === 'review'
              ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
              : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
          }`}
        >
          <span>Review / conflict</span>
          <span class="tabular-nums opacity-70">
            {counts.unrecognized + counts.conflict}
          </span>
        </button>
      </li>
      <li>
        <button
          type="button"
          onclick={() => onQuickFilterChange('locked')}
          class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
            quickFilter === 'locked'
              ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
              : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
          }`}
        >
          <span>Locked (non-ID3)</span>
          <span class="tabular-nums opacity-70">{counts.lockedFormat}</span>
        </button>
      </li>
      {#if missingReplayGainCount > 0 || quickFilter === 'missing_replaygain'}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('missing_replaygain')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'missing_replaygain'
                ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
            }`}
          >
            <span>Missing ReplayGain</span>
            <span class="tabular-nums opacity-70">{missingReplayGainCount}</span>
          </button>
        </li>
      {/if}
      {#if counts.duplicates > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('duplicates')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'duplicates'
                ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                : 'text-amber-800 hover:bg-amber-500/10 dark:text-amber-300 dark:hover:bg-amber-500/15'
            }`}
          >
            <span>Duplicates</span>
            <span class="tabular-nums opacity-80">{counts.duplicates}</span>
          </button>
        </li>
      {/if}
      {#if incompatibleCount > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('incompatible')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'incompatible'
                ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                : 'text-red-700 hover:bg-red-500/10 dark:text-red-300 dark:hover:bg-red-500/15'
            }`}
          >
            <span>Incompatible</span>
            <span class="tabular-nums opacity-80">{incompatibleCount}</span>
          </button>
        </li>
      {/if}
      {#if reportedFailCount > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('reported_fail')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'reported_fail'
                ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                : 'text-red-700 hover:bg-red-500/10 dark:text-red-300 dark:hover:bg-red-500/15'
            }`}
          >
            <span>Reported fail</span>
            <span class="tabular-nums opacity-80">{reportedFailCount}</span>
          </button>
        </li>
      {/if}
      {#if mismatchCount > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('mismatch')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'mismatch'
                ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
            }`}
          >
            <span>Ext. mismatch</span>
            <span class="tabular-nums opacity-70">{mismatchCount}</span>
          </button>
        </li>
      {/if}
      {#if counts.offline > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('offline')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'offline'
                ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
            }`}
          >
            <span>Offline</span>
            <span class="tabular-nums opacity-70">{counts.offline}</span>
          </button>
        </li>
      {/if}
      {#if counts.unreadable > 0}
        <li>
          <button
            type="button"
            onclick={() => onQuickFilterChange('unreadable')}
            class={`flex w-full items-center justify-between rounded-md px-2 py-1 text-left ${
              quickFilter === 'unreadable'
                ? 'bg-red-500/20 font-medium text-red-900 dark:text-red-200'
                : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
            }`}
          >
            <span>Broken / unreadable</span>
            <span class="tabular-nums opacity-70">{counts.unreadable}</span>
          </button>
        </li>
      {/if}
    </ul>
  </div>

  {#if genreTreeRows.length > 0}
    <div>
      <h3
        class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
      >
        Genres
      </h3>
      <ul class="space-y-0.5">
        {#each genreTreeRows as row (row.genre.id)}
          <li class="flex items-center gap-0.5" style={`padding-left: ${row.depth * 12}px`}>
            {#if row.hasChildren}
              <button
                type="button"
                aria-label={collapsedGenres.has(row.genre.id)
                  ? `Expand ${row.genre.name}`
                  : `Collapse ${row.genre.name}`}
                title={collapsedGenres.has(row.genre.id)
                  ? 'Expand subgenres'
                  : 'Collapse subgenres'}
                onclick={() => onToggleGenreCollapse(row.genre.id)}
                class="inline-flex h-5 w-4 shrink-0 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
              >
                {#if collapsedGenres.has(row.genre.id)}
                  <CaretRight size={11} aria-hidden="true" />
                {:else}
                  <CaretDown size={11} aria-hidden="true" />
                {/if}
              </button>
            {:else}
              <span class="inline-block w-4 shrink-0" aria-hidden="true"></span>
            {/if}
            <button
              type="button"
              onclick={() => onSelectGenre(selectedGenreId === row.genre.id ? '' : row.genre.id)}
              class={`flex min-w-0 flex-1 items-center justify-between gap-1 rounded-md px-1.5 py-1 text-left ${
                selectedGenreId === row.genre.id
                  ? 'bg-amber-500/20 font-medium text-amber-900 dark:text-amber-200'
                  : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
              }`}
            >
              <span class="truncate" title={row.genre.fullPath}>{row.genre.name}</span>
              <span class="shrink-0 tabular-nums opacity-65">
                {row.genre.inclusiveCount}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if folderTreeRows.length > 0}
    <div>
      <h3
        class="mb-1.5 text-2xs font-semibold tracking-wider text-neutral-500 uppercase dark:text-neutral-400"
      >
        Folders
      </h3>
      <ul class="space-y-0.5">
        {#each folderTreeRows as row (row.path)}
          <li class="flex items-center gap-0.5" style={`padding-left: ${row.depth * 12}px`}>
            {#if row.hasChildren}
              <button
                type="button"
                aria-label={collapsedFolders.has(row.path)
                  ? `Expand ${row.label}`
                  : `Collapse ${row.label}`}
                title={collapsedFolders.has(row.path) ? 'Expand folder' : 'Collapse folder'}
                onclick={() => onToggleFolderCollapse(row.path)}
                class="inline-flex h-5 w-4 shrink-0 items-center justify-center rounded text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
              >
                {#if collapsedFolders.has(row.path)}
                  <CaretRight size={11} aria-hidden="true" />
                {:else}
                  <CaretDown size={11} aria-hidden="true" />
                {/if}
              </button>
            {:else}
              <span class="inline-block w-4 shrink-0" aria-hidden="true"></span>
            {/if}
            <button
              type="button"
              onclick={() => onSelectFolderPath(selectedFolderPath === row.path ? '' : row.path)}
              class={`flex min-w-0 flex-1 items-center justify-between gap-1 rounded-md px-1.5 py-1 text-left ${
                selectedFolderPath === row.path
                  ? 'bg-neutral-900 text-white dark:bg-neutral-100 dark:text-neutral-950'
                  : 'text-neutral-700 hover:bg-neutral-100 dark:text-neutral-300 dark:hover:bg-neutral-800'
              }`}
            >
              <span class="truncate" title={row.path}>{row.label}</span>
              <span class="shrink-0 tabular-nums opacity-65">{row.count}</span>
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</aside>
