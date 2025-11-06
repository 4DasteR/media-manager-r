<script>
    import Gallery from "./gallery/gallery.svelte"
    import Sidebar from "./sidebar.svelte";
    import {listen} from "@tauri-apps/api/event"
    import {invoke} from "@tauri-apps/api/core"

    let fileSynced = $state(false)

    $effect(() => {
        const setupSync = async () => {
            const unlisten = await listen('sync-completed', (event) => {
                fileSynced = event.payload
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

</script>
<!--<Sidebar />-->
{#if fileSynced}
    <Gallery/>
{:else}
    <p>Syncing files...</p>
{/if}