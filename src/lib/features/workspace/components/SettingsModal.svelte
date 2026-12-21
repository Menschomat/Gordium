<script lang="ts">
  import Modal from '$lib/ui/Modal.svelte';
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

<Modal title="Settings" titleId="settings-modal-title" maxWidth="max-w-md" {onClose}>
  <div class="space-y-4 text-xs">
    <div class="space-y-1.5">
      <label
        for="settings-player-profile"
        class="block text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
      >
        Target DJ Player Profile
      </label>
      <select
        id="settings-player-profile"
        value={selectedPlayerId}
        onchange={(e) => onSelectPlayer(e.currentTarget.value)}
        class="w-full py-1.5 text-xs"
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
        <p class="text-2xs text-neutral-500 dark:text-neutral-400">
          Source: {activeProfile.sourceTitle} (checked {activeProfile.checkedDate})
        </p>
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <button
      type="button"
      onclick={onClose}
      class="rounded-lg bg-amber-600 px-3.5 py-1.5 text-xs font-medium text-white hover:bg-amber-500"
    >
      Done
    </button>
  {/snippet}
</Modal>
