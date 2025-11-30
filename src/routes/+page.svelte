<script lang="ts">
    import '../global.scss'
    import Gallery from "./gallery/gallery.svelte"
    import Sidebar from "./sidebar.svelte";
    import {listen} from "@tauri-apps/api/event"
    import {invoke} from "@tauri-apps/api/core"
    import {initTheme} from '../stores/theme'
    import {getSettings} from "../structures/commands.js";

    let fileSynced = $state(false)

    $effect(() => {
        const setupSync = async () => {
            const result = await getSettings()
            if(result.success){
               initTheme(result.data.theme)
            }else{
                initTheme()
            }

            const unlisten = await listen('sync-completed', (event) => {
                fileSynced = event.payload as boolean
            })

            try {
                await invoke('start_sync')
            } catch (_) {
                fileSynced = false
            }

            return () => {
                unlisten()
            }
        }

        const cleanupPromise = setupSync()

        return () => {
            cleanupPromise.then(cleanupFn => {
                if (cleanupFn) cleanupFn()
            }).catch(console.error)
        }
    })

    /*function changeTheme(newTheme) {
        applyTheme(newTheme)

        // Optionally save to backend
        invoke('save_settings', { settings: { theme: newTheme } })
            .catch(console.error)
    }*/

</script>
<style>
    #container{
        width: 100%;
        height: 100%;
    }
</style>
<!--<Sidebar />-->
{#if fileSynced}
    <div id="container">
        <Gallery/>
    </div>
{:else}
    <p>Syncing files...</p>
{/if}