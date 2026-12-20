<script lang="ts">
  import X from 'phosphor-svelte/lib/X';
  import type { PlayerProfile } from '$lib/features/workspace/api/workspace';

  interface Props {
    playerProfiles: PlayerProfile[];
    selectedPlayerId: string;
    onSelectPlayer: (playerId: string) => void;
    onClose: () => void;
  }

  let { playerProfiles, selectedPlayerId, onSelectPlayer, onClose }: Props = $props();

  const activeProfile = $derived(playerProfiles.find((p) => p.id === selectedPlayerId) ?? null);
</script>

<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
  role="dialog"
  aria-modal="true"
  aria-labelledby="settings-modal-title"
>
  <div
    class="flex w-full max-w-md flex-col rounded-xl border border-neutral-200 bg-white shadow-xl dark:border-neutral-800 dark:bg-neutral-900"
  >
    <div
      class="flex items-center justify-between border-b border-neutral-200 px-5 py-3.5 dark:border-neutral-800"
    >
      <h2
        id="settings-modal-title"
        class="text-sm font-semibold text-neutral-900 dark:text-neutral-100"
      >
        Settings
      </h2>
      <button
        type="button"
        onclick={onClose}
        aria-label="Close"
        title="Close"
        class="inline-flex h-7 w-7 items-center justify-center rounded-md text-neutral-500 hover:bg-neutral-100 hover:text-neutral-900 dark:hover:bg-neutral-800 dark:hover:text-neutral-100"
      >
        <X size={16} aria-hidden="true" />
      </button>
    </div>

    <div class="space-y-4 px-5 py-4 text-xs">
      <div class="space-y-1.5">
        <label
          for="settings-player-profile"
          class="block text-[11px] font-semibold tracking-wide text-neutral-500 uppercase"
        >
          Target DJ Player Profile
        </label>
        <select
          id="settings-player-profile"
          value={selectedPlayerId}
          onchange={(e) => onSelectPlayer(e.currentTarget.value)}
          class="w-full rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs dark:border-neutral-700 dark:bg-neutral-900"
        >
          {#each playerProfiles as profile (profile.id)}
            <option value={profile.id}>
              {profile.manufacturer}
              {profile.name}
            </option>
          {/each}
        </select>
        {#if activeProfile}
          <p class="leading-relaxed text-neutral-600 dark:text-neutral-400">
            {activeProfile.notes}
          </p>
          <p class="text-[10px] text-neutral-500">
            Source: {activeProfile.sourceTitle} (checked {activeProfile.checkedDate})
          </p>
        {/if}
      </div>
    </div>

    <div
      class="flex items-center justify-end border-t border-neutral-200 px-5 py-3 dark:border-neutral-800"
    >
      <button
        type="button"
        onclick={onClose}
        class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500"
      >
        Done
      </button>
    </div>
  </div>
</div>
