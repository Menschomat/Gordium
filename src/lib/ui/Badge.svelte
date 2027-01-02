<script lang="ts">
  import type { Snippet } from 'svelte';

  type BadgeTone = 'neutral' | 'amber' | 'emerald' | 'red' | 'sky';

  interface Props {
    tone?: BadgeTone | undefined;
    pill?: boolean | undefined;
    uppercase?: boolean | undefined;
    title?: string | undefined;
    class?: string | undefined;
    children: Snippet;
  }

  let {
    tone = 'neutral',
    pill = false,
    uppercase = false,
    title,
    class: className = '',
    children,
  }: Props = $props();

  const toneClasses: Record<BadgeTone, string> = {
    neutral: 'bg-neutral-100 text-neutral-600 dark:bg-neutral-800 dark:text-neutral-300',
    amber: 'bg-amber-500/15 text-amber-800 dark:text-amber-200',
    emerald: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300',
    red: 'bg-red-500/15 text-red-700 dark:text-red-300',
    sky: 'bg-sky-500/15 text-sky-800 dark:text-sky-200',
  };
</script>

<span
  {title}
  class={`inline-flex items-center px-1.5 py-0.5 text-[10px] font-medium ${pill ? 'rounded-full' : 'rounded'} ${uppercase ? 'uppercase' : ''} ${toneClasses[tone]} ${className}`.trim()}
>
  {@render children()}
</span>
