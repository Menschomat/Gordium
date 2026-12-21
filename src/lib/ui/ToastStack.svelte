<script lang="ts">
  import CheckCircle from 'phosphor-svelte/lib/CheckCircle';
  import WarningCircle from 'phosphor-svelte/lib/WarningCircle';
  import X from 'phosphor-svelte/lib/X';

  export interface ToastItem {
    id: number;
    tone: 'info' | 'error';
    message: string;
  }

  interface Props {
    toasts: ToastItem[];
    onDismiss: (id: number) => void;
  }

  let { toasts, onDismiss }: Props = $props();
  let hostEl: HTMLDivElement | undefined = $state();

  $effect(() => {
    const count = toasts.length;
    const latestId = toasts[count - 1]?.id ?? null;
    void latestId;

    if (!hostEl || typeof hostEl.showPopover !== 'function') return;

    try {
      const isOpen = hostEl.matches(':popover-open');
      if (count === 0) {
        if (isOpen) hostEl.hidePopover();
        return;
      }
      // Re-promote popover to the top layer so new toasts appear above open <dialog> modals.
      if (isOpen) hostEl.hidePopover();
      hostEl.showPopover();
    } catch {
      // Ignore environments with partial popover implementations.
    }
  });
</script>

<div
  bind:this={hostEl}
  popover="manual"
  aria-label="Notifications"
  class="pointer-events-none fixed inset-auto right-4 bottom-4 m-0 flex w-full max-w-sm flex-col gap-2 overflow-visible border-0 bg-transparent p-0"
>
  {#each toasts as toast (toast.id)}
    <div
      role={toast.tone === 'error' ? 'alert' : 'status'}
      aria-live={toast.tone === 'error' ? 'assertive' : 'polite'}
      class={`pointer-events-auto flex items-start gap-2.5 rounded-xl border bg-white px-3.5 py-2.5 text-xs leading-snug shadow-lg dark:bg-neutral-900 ${
        toast.tone === 'error'
          ? 'border-red-500/40 text-red-900 dark:text-red-200'
          : 'border-emerald-500/35 text-neutral-900 dark:text-neutral-100'
      }`}
    >
      {#if toast.tone === 'error'}
        <WarningCircle
          size={16}
          weight="fill"
          class="mt-0.5 shrink-0 text-red-600 dark:text-red-400"
          aria-hidden="true"
        />
      {:else}
        <CheckCircle
          size={16}
          weight="fill"
          class="mt-0.5 shrink-0 text-emerald-600 dark:text-emerald-400"
          aria-hidden="true"
        />
      {/if}
      <span class="min-w-0 flex-1 break-words">{toast.message}</span>
      <button
        type="button"
        aria-label="Dismiss notification"
        title="Dismiss"
        onclick={() => onDismiss(toast.id)}
        class={`shrink-0 rounded p-0.5 ${
          toast.tone === 'error'
            ? 'text-red-700 hover:bg-red-500/15 dark:text-red-300'
            : 'text-neutral-500 hover:bg-neutral-100 dark:text-neutral-400 dark:hover:bg-neutral-800'
        }`}
      >
        <X size={14} aria-hidden="true" />
      </button>
    </div>
  {/each}
</div>
