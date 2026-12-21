<script lang="ts">
  import PencilSimple from 'phosphor-svelte/lib/PencilSimple';
  import Trash from 'phosphor-svelte/lib/Trash';
  import type { GenreRule, GenreView, RuleKind } from '$lib/features/workspace/api/workspace';

  interface Props {
    rules: GenreRule[];
    genres: GenreView[];
    genreById: Map<string, GenreView>;
    onUpdateRule: (
      ruleId: string,
      sourceValue: string,
      targetGenreId: string,
      kind: RuleKind,
    ) => Promise<void>;
    onDeleteRule: (ruleId: string) => Promise<void>;
  }

  let { rules, genres, genreById, onUpdateRule, onDeleteRule }: Props = $props();

  let editingRuleId = $state<string | null>(null);
  let ruleSourceDraft = $state('');
  let ruleTargetDraft = $state('');
  let ruleKindDraft = $state<RuleKind>('alias');

  function startEditRule(rule: GenreRule) {
    editingRuleId = rule.id;
    ruleSourceDraft = rule.sourceValue;
    ruleTargetDraft = rule.targetGenreId;
    ruleKindDraft = rule.kind;
  }

  async function saveEditRule() {
    if (!editingRuleId) return;
    await onUpdateRule(editingRuleId, ruleSourceDraft, ruleTargetDraft, ruleKindDraft);
    editingRuleId = null;
  }
</script>

{#if rules.length === 0}
  <div
    class="flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-neutral-300 bg-white/60 p-10 text-center dark:border-neutral-800 dark:bg-neutral-900/40"
  >
    <h2 class="text-base font-medium">No saved mapping rules</h2>
    <p class="mt-1 max-w-md text-sm text-neutral-500 dark:text-neutral-400">
      When resolving an unrecognized tag, you can optionally remember it as a spelling alias or
      broad mapping for future imports.
    </p>
  </div>
{:else}
  <ul
    class="min-h-0 flex-1 divide-y divide-neutral-200 overflow-y-auto rounded-xl border border-neutral-200 bg-white dark:divide-neutral-800 dark:border-neutral-800 dark:bg-neutral-900"
  >
    {#each rules as rule (rule.id)}
      <li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
        {#if editingRuleId === rule.id}
          <input
            type="text"
            aria-label="Rule source tag"
            bind:value={ruleSourceDraft}
            class="rounded border border-neutral-300 bg-transparent px-2 py-1 text-xs dark:border-neutral-700"
          />
          <select aria-label="Target genre" bind:value={ruleTargetDraft} class="py-1 text-xs">
            {#each genres as g (g.id)}
              <option value={g.id}>{g.fullPath}</option>
            {/each}
          </select>
          <select aria-label="Rule type" bind:value={ruleKindDraft} class="py-1 text-xs">
            <option value="alias">Spelling alias</option>
            <option value="broad_mapping">Broad mapping</option>
          </select>
          <button
            type="button"
            onclick={() => void saveEditRule()}
            class="rounded bg-amber-600 px-2.5 py-1 text-xs text-white"
          >
            Save
          </button>
          <button
            type="button"
            onclick={() => (editingRuleId = null)}
            class="rounded border border-neutral-300 px-2.5 py-1 text-xs dark:border-neutral-700"
          >
            Cancel
          </button>
        {:else}
          <span class="font-medium">“{rule.sourceValue}”</span>
          <span class="text-neutral-400">→</span>
          <span class="font-medium">
            {genreById.get(rule.targetGenreId)?.fullPath ?? 'Unknown'}
          </span>
          <span
            class="rounded bg-neutral-100 px-1.5 py-0.5 text-2xs text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300"
          >
            {rule.kind === 'alias' ? 'Spelling alias' : 'Broad mapping'}
          </span>
          <div class="ml-auto flex items-center gap-1 text-xs">
            <button
              type="button"
              aria-label="Edit"
              title="Edit rule"
              onclick={() => startEditRule(rule)}
              class="inline-flex h-7 w-7 items-center justify-center rounded border border-neutral-300 text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
            >
              <PencilSimple size={14} aria-hidden="true" />
            </button>
            <button
              type="button"
              aria-label="Remove"
              title="Remove rule"
              onclick={() => void onDeleteRule(rule.id)}
              class="inline-flex h-7 w-7 items-center justify-center rounded border border-red-300 text-red-700 hover:bg-red-50 dark:border-red-900/60 dark:text-red-300 dark:hover:bg-red-950/40"
            >
              <Trash size={14} aria-hidden="true" />
            </button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}
