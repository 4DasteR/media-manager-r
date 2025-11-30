<script lang="ts">
    import {invoke} from "@tauri-apps/api/core"
    import type {ApplicationError, MediaFileRaw, Settings, SortOption} from "../../structures/types"
    import MediaFile from "./mediafile.svelte"
    import {listen} from "@tauri-apps/api/event";
    import {onDestroy} from 'svelte';
    import * as CMD from "../../structures/commands";

    let pageNum: number = $state(1)
    let mediaFileDataArr: MediaFileRaw[] = $state([])
    let settings: Settings | null = $state(null)
    let sortOption: SortOption = $state("Newest")

    const unlistenSyncPromise = listen('sync-completed', async (event) => {
        if (event.payload) {
            await getMediaFiles()
            await syncThumbnails()
        }
    })

    /*const unlistenThumbnailPromise = listen('thumbnail-generation', async (event) => {
        // await getMediaFiles() this wont work cuz mediafiles is updated with unlistenSync so it won't reflect changes
        event
    })*/

    const getMediaFiles = async () => {
        mediaFileDataArr = await CMD.getPage(pageNum, sortOption)
    }

    const getSettings = async () => {
        const result = await CMD.getSettings()
        if (result.success) settings = result.data
    }

    const syncThumbnails = async () => {
        const result = await CMD.syncThumbnails()
        if(!result.success) $inspect(result.error)
    }

    $effect(() => {
        getSettings()
        getMediaFiles()
        syncThumbnails()
        // $inspect(settings)
    })

    onDestroy(async () => {
        const unlistenSync = await unlistenSyncPromise
        // const unlistenThumbnail = await unlistenThumbnailPromise
        unlistenSync()
        // unlistenThumbnail()
    })
</script>

<style lang="scss">
  #galleryContainer {
    display: grid;
    grid-template-rows: repeat(2, auto);
    grid-template-columns: repeat(6, minmax(0, 1fr));
    grid-gap: 1vw;
    padding: 0 1vw;
    width: 100%;
  }
</style>

{#if settings}
    <div id="galleryContainer">
        {#each mediaFileDataArr as mediaFileData}
            <MediaFile {mediaFileData} {settings}/>
        {/each}
    </div>
    <input name="pageNumber" type="number" min="1" bind:value={pageNum}>
{/if}

