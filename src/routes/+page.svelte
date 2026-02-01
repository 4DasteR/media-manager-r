<script lang="ts">
    import '../global.scss'
    import Gallery from "./gallery/Gallery.svelte"
    import Sidebar from "../fragments/Sidebar.svelte";
    import Menu from "../fragments/Menu.svelte"
    import {listen} from "@tauri-apps/api/event"
    import {startSync, syncThumbnails} from "../utilities/commands";
    import {syncState} from "../stores/general.svelte";

    $effect(() => {
        const setupSync = async () => {
            const unlisten = await listen('sync-completed', (event) => {
                syncState.isSynced = event.payload as boolean
                syncThumbnails()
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

<style>
    #container {
        display: flex;
        flex-direction: column;
        width: 100vw;
        height: 100vh;
        overflow: hidden;
        user-select: none;

        #menu {
            width: 102%;
            height: min(3vw, 4rem);
            /*box-shadow: 0 min(.125vw, .15rem) min(.3vw, .35rem) min(.05vw, .6rem) #00000045;*/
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