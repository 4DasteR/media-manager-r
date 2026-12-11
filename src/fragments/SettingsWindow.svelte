<script lang="ts">
    import {settingsState} from "../stores/general.svelte"
    import {_, fakeProcessing, upperFirstLetter} from "../utilities/util";
    import * as CMD from "../utilities/commands"
    import type {Settings, Theme} from "../constants/types";
    import {onMount} from "svelte";
    import {open} from "@tauri-apps/plugin-dialog";
    import {openPath} from "@tauri-apps/plugin-opener";
    import {appDataDir, join} from "@tauri-apps/api/path";

    let settings: Settings | undefined = $state()
    let defaultThumbnailsDir = $state("");
    const themeOptions: Theme[] = ["light", "dark", "warm"];

    const display = $derived(settingsState.isOpened ? 'flex' : 'none')
    const thumbnailsDirLabel = $derived(settings?.thumbnails_dir ?? defaultThumbnailsDir);

    const themeIcons: Record<Theme, string> = {
        light: "☀️ ",
        dark: "🌙 ",
        warm: "🔥 "
    };

    const mapThemeIcon = (theme: Theme) => themeIcons[theme] + upperFirstLetter(theme)

    const loadSettings = async () => {
        const result = await CMD.getSettings()
        if (result.success) settings = result.data
    }

    const selectDirectory = async (title: string) => {
        return await open({
            directory: true,
            multiple: false,
            title: title
        })
    }

    const changeThumbnailsDirectory = async () => {
        if (!settings) return
        const selectedDir = await selectDirectory("Select new thumbnails directory")
        if (!selectedDir) return
        settings.thumbnails_dir = selectedDir
    }

    const removeThumbnailsDirectory = async () => {
        if (!settings) return
        settings.thumbnails_dir = undefined
    }

    const addNewDirectory = async () => {
        if (!settings) return
        const selectedDir = await selectDirectory("Select directory")
        if (!selectedDir) return
        settings.directories.push(selectedDir)
    }

    const removeDirectory = (directory: string) => {
        if (!settings) return
        settings.directories = settings.directories.filter((dir: string) => dir !== directory)
    }

    const updateSettings = async () => {
        if (!settings) return
        const result = await CMD.updateSettings(settings.directories, settings.thumbnails_dir)
        if (result.success) {
            const dirResult = await CMD.getThumbnailsDir()
            if (dirResult.success) settingsState.thumbnailsDir = dirResult.data
            closeSettings()
        }
    }

    const closeSettings = () => {
        settingsState.toggle()
    }

    const openDirectory = async (path: string) => {
        await fakeProcessing(() => openPath(path))
    }

    onMount(async () => {
        const appData = await appDataDir();
        defaultThumbnailsDir = await join(appData, "thumbnails");
        await loadSettings()
    })
</script>

{#if settingsState.isOpened && settings}
    <div id="settingsBackdrop" style:display={display} onclick={closeSettings} role="button" tabindex="0"
         onkeydown={_}></div>
    <div id="settings">
        <fieldset id="settings-theme-picker">
            <legend>Theme</legend>
            {#each themeOptions as theme}
                <label>
                    <input type="radio" name="theme" value={theme} bind:group={settings.theme} disabled>
                    {mapThemeIcon(theme)}
                </label>
            {/each}
        </fieldset>

        <fieldset id="settings-thumbnails">
            <legend>Thumbnails Directory</legend>
            <span onclick={() => openDirectory(thumbnailsDirLabel)} role="link" tabindex="0" onkeydown={_}>
                {thumbnailsDirLabel}
            </span>
            <div>
                <button onclick={changeThumbnailsDirectory}>Change</button>
                <button onclick={removeThumbnailsDirectory}>Set to default</button>
            </div>
        </fieldset>

        <fieldset id="settings-directories">
            <legend>Scanned directories</legend>
            <button class="new-dir" onclick={addNewDirectory}>Add new directory</button>
            {#each settings.directories as directory}
                <div>
                    <button onclick={() => removeDirectory(directory)}>❌</button>
                    {directory}
                </div>
            {/each}
        </fieldset>

        <button id="settings-save" onclick={updateSettings}>Save</button>
    </div>
{/if}

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  #settingsBackdrop {
    @include size(100%);
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 999999;
    background: #0005;
  }

  #settings {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 1000000;
    background: var(--color-sidebar);
    @include size(min(50vw, 52rem), min(60vh, 36rem));
    border-radius: .25vw;
    box-shadow: 0 0 .25vw .05vw #0002;
    flex-direction: column;
    padding: 1vw;
    box-sizing: border-box;
    gap: .75vw;
    flex: 1;

    $saveBtnHeight: min(4vh, 4.16rem);
    margin-bottom: $saveBtnHeight;

    fieldset {
      padding: .25vw .25vw .5vw;
      margin-bottom: .5vw;

      & > legend {
        font-weight: bold;
      }
    }

    button {
      cursor: pointer;
    }

    #{&}-theme-picker {
      display: flex;
      flex-direction: row;
      gap: .7vw;
    }

    #{&}-thumbnails {
      display: flex;
      flex-direction: column;
      gap: .5vw;

      & > span {
        cursor: pointer;
        color: var(--color-primary);

        &:hover {
          text-decoration: underline;
        }
      }

      & > div {
        display: flex;
        flex-direction: row;
        gap: inherit;

        & > button {
          padding: .25vw;
        }
      }
    }

    #{&}-directories {
      display: flex;
      flex-direction: column;
      gap: .5vw;

      & > .new-dir {
        @include size(min(10vw, 10.4rem), min(4vh, 4.16rem));
      }
    }

    #{&}-save {
      position: absolute;
      right: .5vw;
      bottom: .5vw;
      @include size(min(5vw, 5.2rem), $saveBtnHeight);
      color: #fff;
      background: forestgreen;
      border-radius: .5vw;
      font-weight: bold;
      border: none;

      &:hover {
        filter: brightness(1.1);
      }
    }
  }
</style>
