<script lang="ts">
  import {
    MAX_GREETING_NAME_LENGTH,
    countCodePoints,
    greetName,
    type GreetingErrorCode,
  } from '$lib/features/greeting/api/greet';

  const ERROR_MESSAGES: Record<GreetingErrorCode, string> = {
    empty_name: 'Please enter a name before submitting.',
    name_too_long: `Please keep your name to ${MAX_GREETING_NAME_LENGTH} characters or fewer.`,
    unexpected_error: 'Unable to create a greeting right now. Please try again.',
  };

  let name = $state('');
  let greeting = $state('');
  let errorMessage = $state('');
  let isSubmitting = $state(false);
  let requestId = 0;

  const trimmedLength = $derived(countCodePoints(name));
  const isOverLimit = $derived(trimmedLength > MAX_GREETING_NAME_LENGTH);
  const describedBy = $derived(errorMessage ? 'greeting-hint greeting-error' : 'greeting-hint');

  function handleInput() {
    if (greeting) {
      greeting = '';
    }
    if (errorMessage) {
      errorMessage = '';
    }
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (isSubmitting) {
      return;
    }

    greeting = '';
    errorMessage = '';

    const length = countCodePoints(name);
    if (length === 0) {
      errorMessage = ERROR_MESSAGES.empty_name;
      return;
    }
    if (length > MAX_GREETING_NAME_LENGTH) {
      errorMessage = ERROR_MESSAGES.name_too_long;
      return;
    }

    const activeRequest = ++requestId;
    isSubmitting = true;

    try {
      const result = await greetName(name);
      if (activeRequest !== requestId) {
        return;
      }

      if (result.ok) {
        greeting = result.message;
      } else {
        errorMessage = ERROR_MESSAGES[result.code];
      }
    } finally {
      if (activeRequest === requestId) {
        isSubmitting = false;
      }
    }
  }
</script>

<form class="w-full space-y-5" novalidate onsubmit={handleSubmit} aria-busy={isSubmitting}>
  <div class="space-y-2">
    <div class="flex items-baseline justify-between gap-2">
      <label for="greeting-name" class="text-sm font-medium text-neutral-800 dark:text-neutral-200">
        Your name
      </label>
      <span
        id="greeting-hint"
        class={`text-xs tabular-nums ${
          isOverLimit
            ? 'font-medium text-red-700 dark:text-red-400'
            : 'text-neutral-500 dark:text-neutral-400'
        }`}
      >
        {trimmedLength} / {MAX_GREETING_NAME_LENGTH}
      </span>
    </div>

    <input
      id="greeting-name"
      name="name"
      type="text"
      autocomplete="off"
      placeholder="Alice"
      bind:value={name}
      oninput={handleInput}
      aria-invalid={errorMessage ? 'true' : undefined}
      aria-describedby={describedBy}
      class="w-full rounded-lg border border-neutral-300 bg-white px-3.5 py-2.5 text-base text-neutral-900 placeholder:text-neutral-400 focus-visible:border-neutral-900 focus-visible:ring-2 focus-visible:ring-neutral-900/20 focus-visible:outline-none dark:border-neutral-700 dark:bg-neutral-900 dark:text-neutral-100 dark:placeholder:text-neutral-500 dark:focus-visible:border-neutral-100 dark:focus-visible:ring-neutral-100/20"
    />
  </div>

  <button
    type="submit"
    disabled={isSubmitting}
    class="inline-flex w-full items-center justify-center rounded-lg bg-neutral-900 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-neutral-800 focus-visible:ring-2 focus-visible:ring-neutral-900 focus-visible:ring-offset-2 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-60 motion-reduce:transition-none dark:bg-neutral-100 dark:text-neutral-950 dark:hover:bg-neutral-200 dark:focus-visible:ring-neutral-100 dark:focus-visible:ring-offset-neutral-950"
  >
    {isSubmitting ? 'Greeting…' : 'Greet'}
  </button>

  {#if errorMessage}
    <p
      id="greeting-error"
      role="alert"
      class="rounded-lg border border-red-200 bg-red-50 px-3.5 py-2.5 text-sm text-red-800 dark:border-red-900/60 dark:bg-red-950/50 dark:text-red-200"
    >
      {errorMessage}
    </p>
  {/if}

  {#if greeting}
    <p
      role="status"
      aria-live="polite"
      class="rounded-lg border border-emerald-200 bg-emerald-50 px-3.5 py-2.5 text-sm font-medium text-emerald-900 dark:border-emerald-900/60 dark:bg-emerald-950/50 dark:text-emerald-200"
    >
      {greeting}
    </p>
  {/if}
</form>
