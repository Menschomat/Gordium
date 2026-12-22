<script lang="ts">
  import Modal from '$lib/ui/Modal.svelte';
  import {
    pickXmlFileDialog,
    saveXmlFileDialog,
    type LoudnessSettings,
    type PlayerProfile,
    type RekordboxSettings,
  } from '$lib/features/workspace/api/workspace';

  interface Props {
    playerProfiles: PlayerProfile[];
    selectedPlayerId: string;
    rekordboxSettings: RekordboxSettings;
    loudnessSettings: LoudnessSettings;
    isBusy: boolean;
    onSelectPlayer: (playerId: string) => void;
    onUpdateRekordbox: (settings: RekordboxSettings) => Promise<void>;
    onUpdateLoudness: (settings: LoudnessSettings) => Promise<void>;
    onClose: () => void;
  }

  let {
    playerProfiles,
    selectedPlayerId,
    rekordboxSettings,
    loudnessSettings,
    isBusy,
    onSelectPlayer,
    onUpdateRekordbox,
    onUpdateLoudness,
    onClose,
  }: Props = $props();

  let rbEnabled = $state(false);
  let rbXmlPath = $state('');
  let rbExportPath = $state('');
  let rbInitialized = false;
  let targetLufs = $state(-9.0);
  let loudnessInitialized = false;

  $effect(() => {
    if (!rbInitialized) {
      rbEnabled = rekordboxSettings.enabled;
      rbXmlPath = rekordboxSettings.xmlPath ?? '';
      rbExportPath = rekordboxSettings.exportXmlPath ?? '';
      rbInitialized = true;
    }
    if (!loudnessInitialized) {
      targetLufs = loudnessSettings.targetLufs;
      loudnessInitialized = true;
    }
  });

  async function saveLoudness(nextTarget: number) {
    targetLufs = nextTarget;
    await onUpdateLoudness({ targetLufs: nextTarget });
  }

  const activeProfile = $derived(playerProfiles.find((p) => p.id === selectedPlayerId) ?? null);

  async function saveRekordbox(nextEnabled = rbEnabled) {
    rbEnabled = nextEnabled;
    await onUpdateRekordbox({
      enabled: nextEnabled,
      xmlPath: rbXmlPath.trim() || null,
      exportXmlPath: rbExportPath.trim() || null,
    });
  }

  async function handleBrowseXml() {
    const path = await pickXmlFileDialog();
    if (!path) return;
    rbXmlPath = path;
    await saveRekordbox(rbEnabled);
  }

  async function handleBrowseExportXml() {
    const path = await saveXmlFileDialog();
    if (!path) return;
    rbExportPath = path;
    await saveRekordbox(rbEnabled);
  }
</script>

<Modal title="Settings" titleId="settings-modal-title" maxWidth="max-w-lg" {onClose}>
  <div class="space-y-5 text-xs">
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

    <div class="space-y-3 border-t border-neutral-200 pt-4 dark:border-neutral-800">
      <div class="flex items-start justify-between gap-3">
        <div>
          <p
            class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
          >
            Loudness / Auto Gain
          </p>
          <p class="mt-0.5 text-sm font-medium text-neutral-900 dark:text-neutral-100">
            Target Loudness (ReplayGain 2.0)
          </p>
        </div>
        <span
          class="shrink-0 rounded-full bg-amber-500/15 px-2.5 py-0.5 font-mono text-xs font-semibold text-amber-800 tabular-nums dark:text-amber-200"
        >
          {targetLufs.toFixed(1)} LUFS
        </span>
      </div>

      <div class="space-y-2">
        <label for="settings-target-lufs" class="sr-only">Target loudness in LUFS</label>
        <input
          id="settings-target-lufs"
          type="range"
          min="-18"
          max="-6"
          step="0.5"
          value={targetLufs}
          oninput={(e) => (targetLufs = Number(e.currentTarget.value))}
          onchange={(e) => void saveLoudness(Number(e.currentTarget.value))}
          class="w-full accent-amber-600"
        />
        <div class="flex flex-wrap gap-1.5">
          <button
            type="button"
            disabled={isBusy}
            onclick={() => void saveLoudness(-18)}
            class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
              targetLufs === -18
                ? 'bg-amber-600 text-white'
                : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -18 LUFS (Rockbox / RG)
          </button>
          <button
            type="button"
            disabled={isBusy}
            onclick={() => void saveLoudness(-14)}
            class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
              targetLufs === -14
                ? 'bg-amber-600 text-white'
                : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -14 LUFS (Streaming)
          </button>
          <button
            type="button"
            disabled={isBusy}
            onclick={() => void saveLoudness(-9)}
            class={`rounded-full px-2.5 py-0.5 text-2xs font-medium tabular-nums ${
              targetLufs === -9
                ? 'bg-amber-600 text-white'
                : 'bg-neutral-100 text-neutral-600 hover:bg-neutral-200 dark:bg-neutral-800 dark:text-neutral-300'
            }`}
          >
            -9 LUFS (Club / DJ)
          </button>
        </div>
        <p class="text-2xs leading-relaxed text-neutral-500 dark:text-neutral-400">
          Writes non-destructive <code>REPLAYGAIN_TRACK_GAIN</code> and peak tags without modifying audio
          samples. Read by Rockbox, foobar2000, and VLC (Pioneer CDJ/XDJ decks use Rekordbox&apos;s own
          Auto Gain).
        </p>
      </div>
    </div>

    <div class="space-y-3 border-t border-neutral-200 pt-4 dark:border-neutral-800">
      <div class="flex items-center justify-between gap-3">
        <div>
          <p
            class="text-2xs font-semibold tracking-wide text-neutral-500 uppercase dark:text-neutral-400"
          >
            Connectors / Plugins
          </p>
          <p class="mt-0.5 text-sm font-medium text-neutral-900 dark:text-neutral-100">
            Rekordbox XML Connector
          </p>
          <p class="text-2xs text-neutral-500 dark:text-neutral-400">
            Shows a dedicated Rekordbox tab for syncing edits via XML without touching master.db.
          </p>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={rbEnabled}
          aria-label="Enable Rekordbox XML Connector"
          disabled={isBusy}
          onclick={() => void saveRekordbox(!rbEnabled)}
          class={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition-colors disabled:opacity-50 ${
            rbEnabled
              ? 'border-amber-600 bg-amber-600'
              : 'border-neutral-300 bg-neutral-200 dark:border-neutral-700 dark:bg-neutral-800'
          }`}
        >
          <span
            class={`inline-block h-4 w-4 transform rounded-full bg-white shadow transition-transform ${
              rbEnabled ? 'translate-x-6' : 'translate-x-1'
            }`}
          ></span>
        </button>
      </div>

      {#if rbEnabled}
        <div
          class="space-y-3 rounded-xl border border-neutral-200 bg-neutral-50/70 p-3 dark:border-neutral-800 dark:bg-neutral-950/40"
        >
          <div class="space-y-1">
            <label
              for="settings-rb-xml-path"
              class="block text-2xs font-medium text-neutral-700 dark:text-neutral-300"
            >
              Rekordbox XML library file
            </label>
            <div class="flex items-center gap-2">
              <input
                id="settings-rb-xml-path"
                type="text"
                bind:value={rbXmlPath}
                placeholder="/path/to/rekordbox.xml"
                class="min-w-0 flex-1 rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 font-mono text-2xs dark:border-neutral-700 dark:bg-neutral-900"
              />
              <button
                type="button"
                disabled={isBusy}
                onclick={() => void handleBrowseXml()}
                class="shrink-0 rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs font-medium hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:bg-neutral-900 dark:hover:bg-neutral-800"
              >
                Browse
              </button>
            </div>
          </div>

          <div class="space-y-1">
            <label
              for="settings-rb-export-path"
              class="block text-2xs font-medium text-neutral-700 dark:text-neutral-300"
            >
              Export XML path (optional)
            </label>
            <div class="flex items-center gap-2">
              <input
                id="settings-rb-export-path"
                type="text"
                bind:value={rbExportPath}
                placeholder="Defaults to gordium-rekordbox.xml next to source XML"
                class="min-w-0 flex-1 rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 font-mono text-2xs dark:border-neutral-700 dark:bg-neutral-900"
              />
              <button
                type="button"
                disabled={isBusy}
                onclick={() => void handleBrowseExportXml()}
                class="shrink-0 rounded-lg border border-neutral-300 bg-white px-2.5 py-1.5 text-xs font-medium hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-700 dark:bg-neutral-900 dark:hover:bg-neutral-800"
              >
                Browse
              </button>
            </div>
          </div>

          <div class="flex justify-end">
            <button
              type="button"
              disabled={isBusy}
              onclick={() => void saveRekordbox(rbEnabled)}
              class="rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-1.5 text-xs font-medium text-amber-800 hover:bg-amber-500/20 disabled:opacity-50 dark:text-amber-200"
            >
              Save paths
            </button>
          </div>
        </div>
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
