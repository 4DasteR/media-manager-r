<script lang="ts">
    import '../global.scss'
    import Gallery from "./components/Gallery.svelte"
    import Sidebar from "../fragments/Sidebar.svelte";
    import Menu from "../fragments/Menu.svelte"
    import {listen} from "@tauri-apps/api/event"
    import {startSync, syncThumbnails} from "../utilities/commands";
    import {syncState} from "../stores/general.svelte";

    $effect(() => {
        const setupSync = async () => {
            const unlisten = await listen('sync-completed', (event) => {
                syncState.isSynced = event.payload as boolean
                if(syncState.isSynced) syncThumbnails()
            })

            const sync = await startSync()
            if (!sync.success) syncState.isSynced = false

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

{#if syncState.isSynced}
    <div id="container">
        <div id="menu">
            <Menu/>
        </div>
        <main>
            <Sidebar/>
            <Gallery/>
        </main>
    </div>
{:else}
    <p>Syncing files...</p>
{/if}

<style lang="scss">
    #container {
        display: flex;
        flex-direction: column;
        width: 100%;
        height: 100vh;
        overflow: hidden;
        user-select: none;

        #menu {
            flex: 1;
        }

        main {
            display: flex;
            width: 100%;
            height: calc(100% - min(3vw, 4rem));
            flex-direction: row;
            overflow: hidden;
        }
    }
</style>