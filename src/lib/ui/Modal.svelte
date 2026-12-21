<script lang="ts">
  import type { Snippet } from 'svelte';
  import X from 'phosphor-svelte/lib/X';

  interface Props {
    title?: string;
    subtitle?: string;
    titleId?: string;
    maxWidth?:
      'max-w-sm' | 'max-w-md' | 'max-w-lg' | 'max-w-xl' | 'max-w-2xl' | 'max-w-3xl' | 'max-w-4xl';
    bodyClass?: string;
    closeDisabled?: boolean;
    hideHeader?: boolean;
    onClose: () => void;
    children: Snippet;
    headerActions?: Snippet;
    footer?: Snippet;
  }

  let {
    title,
    subtitle,
    titleId = 'modal-title',
    maxWidth = 'max-w-lg',
    bodyClass = 'px-5 py-4',
    closeDisabled = false,
    hideHeader = false,
    onClose,
    children,
    headerActions,
    footer,
  }: Props = $props();

  let dialogEl: HTMLDialogElement | undefined = $state();

  $effect(() => {
    const el = dialogEl;
    if (!el) return;
    if (!el.open) {
      el.showModal();
    }
    return () => {
      if (el.open) {
        el.close();
      }
    };
  });

  function handleCancel(event: Event) {
    event.preventDefault();
    if (!closeDisabled) {
      onClose();
    }
  }

  function handleBackdropClick(event: MouseEvent) {
    if (!closeDisabled && event.target === dialogEl) {
      onClose();
    }
  }
</script>

<dialog
  bind:this={dialogEl}
  aria-labelledby={title ? titleId : undefined}
  oncancel={handleCancel}
  onclick={handleBackdropClick}
  class={`m-auto w-[calc(100%-2rem)] ${maxWidth} rounded-xl border border-neutral-200 bg-white p-0 text-neutral-900 shadow-xl backdrop:bg-black/55 backdrop:backdrop-blur-xs open:flex open:max-h-[85dvh] open:flex-col dark:border-neutral-800 dark:bg-neutral-900 dark:text-neutral-100`}
>
  {#if !hideHeader}
    <div
      class="flex shrink-0 items-start justify-between gap-3 border-b border-neutral-200 px-5 py-3.5 dark:border-neutral-800"
    >
      <div class="min-w-0">
        {#if title}
          <h2 id={titleId} class="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            {title}
          </h2>
        {/if}
        {#if subtitle}
          <p class="mt-0.5 text-xs text-neutral-500 dark:text-neutral-400">
            {subtitle}
          </p>
        {/if}
      </div>
      <div class="flex shrink-0 items-center gap-2">
        {#if headerActions}
          {@render headerActions()}
        {/if}
        <button
          type="button"
          disabled={closeDisabled}
          onclick={onClose}
          aria-label="Close"
          title="Close"
          class="inline-flex h-7 w-7 items-center justify-center rounded-md text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 disabled:opacity-40 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
        >
          <X size={16} aria-hidden="true" />
        </button>
      </div>
    </div>
  {/if}

  <div class={`min-h-0 flex-1 overflow-y-auto ${bodyClass}`}>
    {@render children()}
  </div>

  {#if footer}
    <div
      class="flex shrink-0 items-center justify-end gap-2 border-t border-neutral-200 px-5 py-3 dark:border-neutral-800"
    >
      {@render footer()}
    </div>
  {/if}
</dialog>
