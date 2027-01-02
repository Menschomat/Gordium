<script lang="ts">
  import type { ComponentProps, Snippet } from 'svelte';
  import Modal from './Modal.svelte';

  type ConfirmTone = 'danger' | 'warning' | 'primary';
  type ModalMaxWidth = ComponentProps<typeof Modal>['maxWidth'];

  interface Props {
    title: string;
    titleId: string;
    confirmLabel: string;
    cancelLabel?: string | undefined;
    tone?: ConfirmTone | undefined;
    disabled?: boolean | undefined;
    warningText?: string | undefined;
    maxWidth?: ModalMaxWidth | undefined;
    onConfirm: () => void;
    onClose: () => void;
    children?: Snippet | undefined;
  }

  let {
    title,
    titleId,
    confirmLabel,
    cancelLabel = 'Cancel',
    tone = 'danger',
    disabled = false,
    warningText,
    maxWidth = 'max-w-md',
    onConfirm,
    onClose,
    children,
  }: Props = $props();

  const warningToneClasses: Record<ConfirmTone, string> = {
    danger: 'text-red-700 dark:text-red-400',
    warning: 'text-amber-700 dark:text-amber-400',
    primary: 'text-amber-700 dark:text-amber-400',
  };

  const confirmButtonToneClasses: Record<ConfirmTone, string> = {
    danger: 'bg-red-600 text-white hover:bg-red-500',
    warning: 'bg-amber-600 text-white hover:bg-amber-500',
    primary: 'bg-amber-600 text-white hover:bg-amber-500',
  };
</script>

<Modal {title} {titleId} {maxWidth} closeDisabled={disabled} {onClose}>
  {@render children?.()}

  {#if warningText}
    <p role="alert" class={`mt-2 text-xs ${warningToneClasses[tone]}`}>
      {warningText}
    </p>
  {/if}

  {#snippet footer()}
    <button
      type="button"
      {disabled}
      onclick={onClose}
      class="rounded-md border border-neutral-300 px-3 py-1.5 text-xs font-medium text-neutral-700 hover:bg-neutral-100 focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-45 dark:border-neutral-700 dark:text-neutral-300 dark:hover:bg-neutral-800"
    >
      {cancelLabel}
    </button>
    <button
      type="button"
      {disabled}
      onclick={onConfirm}
      class={`rounded-md px-3 py-1.5 text-xs font-medium focus-visible:ring-2 focus-visible:ring-amber-500 focus-visible:outline-none disabled:opacity-45 ${confirmButtonToneClasses[tone]}`}
    >
      {confirmLabel}
    </button>
  {/snippet}
</Modal>
