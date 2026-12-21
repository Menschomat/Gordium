<script lang="ts">
  import {
    type GenreView,
    type ImpactPreview,
    type ResolutionRequest,
    type RuleKind,
    type WorkspaceSnapshot,
  } from '$lib/features/workspace/api/workspace';
  import ImpactPreviewModal from '$lib/features/workspace/components/ImpactPreviewModal.svelte';
  import GenreTreeTab from './GenreTreeTab.svelte';
  import ReviewQueueTab from './ReviewQueueTab.svelte';
  import RulesTab from './RulesTab.svelte';

  interface Props {
    snapshot: WorkspaceSnapshot;
    isBusy: boolean;
    onSeedExamples: () => void;
    onCreateGenre: (name: string, parentId: string | null) => Promise<void>;
    onRenameGenre: (genreId: string, newName: string) => Promise<void>;
    onMoveGenre: (
      genreId: string,
      newParentId: string | null,
      newIndex: number | null,
    ) => Promise<void>;
    onPreviewMerge: (sourceId: string, targetId: string) => Promise<ImpactPreview | null>;
    onMergeGenre: (sourceId: string, targetId: string) => Promise<void>;
    onPreviewDelete: (genreId: string, reassignTo: string | null) => Promise<ImpactPreview | null>;
    onDeleteGenre: (genreId: string, reassignTo: string | null) => Promise<void>;
    onPreviewResolution: (req: ResolutionRequest) => Promise<ImpactPreview | null>;
    onApplyResolution: (req: ResolutionRequest) => Promise<void>;
    onUpdateRule: (
      ruleId: string,
      sourceValue: string,
      targetGenreId: string,
      kind: RuleKind,
    ) => Promise<void>;
    onDeleteRule: (ruleId: string) => Promise<void>;
    onInspectGenreInLibrary: (genreId: string) => void;
    onGoToSwipe: () => void;
  }

  let {
    snapshot,
    isBusy,
    onSeedExamples,
    onCreateGenre,
    onRenameGenre,
    onMoveGenre,
    onPreviewMerge,
    onMergeGenre,
    onPreviewDelete,
    onDeleteGenre,
    onPreviewResolution,
    onApplyResolution,
    onUpdateRule,
    onDeleteRule,
    onInspectGenreInLibrary,
    onGoToSwipe,
  }: Props = $props();

  let subSection = $state<'tree' | 'review' | 'rules'>('tree');
  let pendingModal = $state<{
    preview: ImpactPreview;
    confirmLabel: string;
    execute: () => Promise<void>;
  } | null>(null);

  const genreById = $derived(new Map<string, GenreView>(snapshot.genres.map((g) => [g.id, g])));
  const trackById = $derived(new Map(snapshot.tracks.map((t) => [t.id, t])));
</script>

<div class="flex h-full flex-col gap-4">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div
      role="tablist"
      aria-label="Genre Manager sections"
      class="inline-flex rounded-lg border border-neutral-200 bg-neutral-100 p-0.5 dark:border-neutral-800 dark:bg-neutral-900"
    >
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'tree'}
        onclick={() => (subSection = 'tree')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'tree'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Taxonomy ({snapshot.genres.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'review'}
        onclick={() => (subSection = 'review')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'review'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Review queue
        {#if snapshot.reviewGroups.length > 0}
          <span
            class="ml-1 rounded-full bg-amber-500/20 px-1.5 py-0.5 text-2xs font-semibold text-amber-800 tabular-nums dark:text-amber-200"
          >
            {snapshot.reviewGroups.length}
          </span>
        {/if}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subSection === 'rules'}
        onclick={() => (subSection = 'rules')}
        class={`rounded-md px-3 py-1.5 text-xs font-medium ${
          subSection === 'rules'
            ? 'bg-white text-neutral-900 shadow-xs dark:bg-neutral-800 dark:text-neutral-100'
            : 'text-neutral-600 hover:text-neutral-900 dark:text-neutral-400 dark:hover:text-neutral-100'
        }`}
      >
        Rules ({snapshot.rules.length})
      </button>
    </div>

    <div class="flex items-center gap-3 text-xs text-neutral-500 dark:text-neutral-400">
      <button
        type="button"
        onclick={onGoToSwipe}
        class="hover:text-neutral-900 dark:hover:text-neutral-100"
      >
        Missing: <strong class="tabular-nums">{snapshot.counts.missingFresh}</strong> fresh
        {#if snapshot.counts.missingLater > 0}
          · <span class="tabular-nums">{snapshot.counts.missingLater}</span> later
        {/if}
      </button>
      <span>
        Unrecognized / conflict:
        <strong class="text-amber-700 tabular-nums dark:text-amber-300">
          {snapshot.counts.unrecognized + snapshot.counts.conflict}
        </strong>
      </span>
    </div>
  </div>

  {#if subSection === 'tree'}
    <GenreTreeTab
      {snapshot}
      {genreById}
      {isBusy}
      {onSeedExamples}
      {onCreateGenre}
      {onRenameGenre}
      {onMoveGenre}
      {onPreviewMerge}
      {onMergeGenre}
      {onPreviewDelete}
      {onDeleteGenre}
      {onInspectGenreInLibrary}
      onRequestModal={(modal) => (pendingModal = modal)}
    />
  {:else if subSection === 'review'}
    <ReviewQueueTab
      {snapshot}
      {genreById}
      {trackById}
      {isBusy}
      {onPreviewResolution}
      {onApplyResolution}
      onRequestModal={(modal) => (pendingModal = modal)}
    />
  {:else}
    <RulesTab
      rules={snapshot.rules}
      genres={snapshot.genres}
      {genreById}
      {onUpdateRule}
      {onDeleteRule}
    />
  {/if}
</div>

{#if pendingModal}
  <ImpactPreviewModal
    preview={pendingModal.preview}
    confirmLabel={pendingModal.confirmLabel}
    {isBusy}
    onCancel={() => (pendingModal = null)}
    onConfirm={() => {
      const modal = pendingModal;
      pendingModal = null;
      if (modal) {
        void modal.execute();
      }
    }}
  />
{/if}
