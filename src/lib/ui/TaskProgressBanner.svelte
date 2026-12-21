<script lang="ts">
  import X from 'phosphor-svelte/lib/X';
  import type { TaskProgressEvent } from '$lib/features/workspace/api/progress';

  interface Props {
    tasks: TaskProgressEvent[];
    onCancel?: (taskId: string) => void;
  }

  let { tasks, onCancel }: Props = $props();
  let hostEl: HTMLDivElement | undefined = $state();

  $effect(() => {
    const count = tasks.length;
    if (!hostEl || typeof hostEl.showPopover !== 'function') return;

    try {
      const isOpen = hostEl.matches(':popover-open');
      if (count === 0) {
        if (isOpen) hostEl.hidePopover();
        return;
      }
      // Keep active progress bars promoted in the top layer above open <dialog> modals.
      if (!isOpen) hostEl.showPopover();
    } catch {
      // Ignore environments with partial popover implementations.
    }
  });

  function percentFor(task: TaskProgressEvent): number | null {
    if (task.total === null || task.total <= 0) return null;
    return Math.min(100, Math.max(0, Math.round((task.current / task.total) * 100)));
  }
</script>

<div
  bind:this={hostEl}
  popover="manual"
  aria-label="Background tasks"
  class="pointer-events-none fixed inset-auto bottom-4 left-4 m-0 flex w-full max-w-xs flex-col gap-2 overflow-visible border-0 bg-transparent p-0"
>
  {#each tasks as task (task.taskId)}
    <div
      class="pointer-events-auto flex flex-col gap-1.5 rounded-xl border border-neutral-200 bg-white px-3.5 py-2.5 text-xs shadow-lg dark:border-neutral-700 dark:bg-neutral-900"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="truncate font-medium text-neutral-900 dark:text-neutral-100">
          {task.title}
        </span>
        <div class="flex shrink-0 items-center gap-1.5">
          {#if task.total !== null && task.total > 0}
            <span class="text-2xs font-medium text-neutral-600 tabular-nums dark:text-neutral-300">
              {task.current} / {task.total} · {percentFor(task)}%
            </span>
          {:else}
            <span class="text-2xs text-neutral-500 dark:text-neutral-400">Working…</span>
          {/if}
          {#if task.cancellable && onCancel}
            <button
              type="button"
              aria-label={`Cancel ${task.title}`}
              title={`Cancel ${task.title}`}
              onclick={() => onCancel(task.taskId)}
              class="rounded p-0.5 text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
            >
              <X size={13} aria-hidden="true" />
            </button>
          {/if}
        </div>
      </div>

      <div
        role="progressbar"
        aria-label={task.title}
        aria-valuemin={0}
        aria-valuemax={task.total ?? undefined}
        aria-valuenow={task.total !== null ? task.current : undefined}
        class="relative h-1.5 w-full overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800"
      >
        {#if task.total !== null && task.total > 0}
          <div
            class="h-full rounded-full bg-amber-500 transition-[width] duration-150 ease-out"
            style={`width: ${percentFor(task)}%`}
          ></div>
        {:else}
          <div class="h-full w-1/3 animate-pulse rounded-full bg-amber-500"></div>
        {/if}
      </div>

      {#if task.detail}
        <span class="truncate text-2xs text-neutral-500 dark:text-neutral-400">
          {task.detail}
        </span>
      {/if}
    </div>
  {/each}
</div>
