<script lang="ts">
  import GreetingForm from '$lib/features/greeting/components/GreetingForm.svelte';
</script>

<main
  class="flex min-h-full items-center justify-center bg-neutral-50 p-6 text-neutral-900 dark:bg-neutral-950 dark:text-neutral-100"
>
  <section
    class="w-full max-w-md space-y-6 rounded-2xl border border-neutral-200 bg-white p-6 shadow-sm sm:p-8 dark:border-neutral-800 dark:bg-neutral-900"
  >
    <header class="space-y-1.5">
      <h1 class="text-2xl font-semibold tracking-tight">Gordium</h1>
      <p class="text-sm text-neutral-600 dark:text-neutral-400">
        Enter a name to receive a validated offline greeting from Rust.
      </p>
    </header>

    <GreetingForm />
  </section>
</main>
