<script lang="ts">
    import {open} from '@tauri-apps/plugin-dialog';
    import {invoke} from "@tauri-apps/api/core";

    interface Settings {
        directories: string[]
        page_size: number
    }

    let selectedDir: string | null = $state(null)
    let settings: Settings | null = $state(null)

    const s = async () => {
        settings = await invoke('get_settings')
        const page1: any = await invoke('get_files_by_page', {pageNum: 1})
        console.log(page1)
    }

    const addNewDirectory = async () => {
        selectedDir = await open({
            directory: true,
            multiple: false,
            title: 'Select directory'
        })
        if (!selectedDir) return
        settings?.directories.push(selectedDir)
    }

    const removeDirectory = async (directory: string) => {
        if (!settings) return
        settings.directories = settings.directories.filter((dir: string) => dir !== directory)
    }

    const updateSettings = async () => {
        if (!settings) return
        if (await invoke('update_settings', {...settings})) await s()
    }

    $effect(() => {
        s()
    })

</script>

<style lang="scss">
  .container {
    width: 60vw;
    height: 50vh;

    fieldset {
      //border: 1px solid blue;
      display: flex;
      flex-direction: column;
      margin: 1vw 0;

      button {
        cursor: pointer;
      }
    }
  }
</style>

{#if settings}
    <div class="container">
        <fieldset>
            <legend>General</legend>
            <label>
                <span>Theme:</span>
                <select>
                    <option>Light</option>
                    <option>Dark</option>
                </select>
            </label>
            <label><input type="checkbox" disabled>Auto-refresh</label>
        </fieldset>
        <fieldset>
            <legend>Media gallery</legend>
            <label>
                <span>Page size:</span>
                <input type="number" bind:value={settings.page_size} min=12></label>
            <table>
                <tbody>
                <tr>
                    <th>Selected directories</th>
                </tr>
                {#each settings.directories as setDirectory}
                    <tr>
                        <td>{setDirectory}</td>
                        <td>
                            <button onclick={() => removeDirectory(setDirectory)}>❌</button>
                        </td>
                    </tr>
                {/each}
                </tbody>
            </table>
            <button onclick={addNewDirectory}>Add new directory</button>
        </fieldset>
        <button onclick={updateSettings}>Save changes</button>
    </div>
{/if}