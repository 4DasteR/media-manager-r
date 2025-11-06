<script lang="ts">
    import {invoke} from "@tauri-apps/api/core"
    import type {ApplicationError, MediaFileRaw, Settings} from "../structures/types"
    import MediaFile from "./mediafile.svelte"

    let pageNum: number = $state(1)
    let mediaFileDataArr: MediaFileRaw[] = $state([])
    let settings: Settings | null = $state(null)

    const getMediaFiles = async () => {
        mediaFileDataArr = await invoke('get_files_by_page', {pageNum})
    }

    const getSettings = async () => {
        settings = await invoke('get_settings')
    }

    const syncThumbnails = async () => {
        try {
            await invoke<null>('sync_thumbnails')
        } catch (e) {
            $inspect(e as ApplicationError)
        }
    }
    syncThumbnails()

    $effect(() => {
        getSettings()
        getMediaFiles()
        // $inspect(settings)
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

