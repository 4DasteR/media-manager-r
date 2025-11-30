<script lang="ts">
    import {convertFileSrc, invoke} from "@tauri-apps/api/core";
    import type {MediaFile, MediaFileRaw, Settings} from '../structures/types';
    import {appDataDir} from "@tauri-apps/api/path";

    let {mediaFileData, settings} = $props<{ mediaFileData: MediaFileRaw, settings: Settings }>()

    const mediaFile: MediaFile = $derived({
        ...mediaFileData,
        created_at: new Date(mediaFileData.created_at * 1000),
        modified_at: new Date(mediaFileData.modified_at * 1000),
    })

    let thumbnail_dir = $state<string>('')
    let thumbnailExists = $state<boolean>(false)

    const loadThumbnailDir = async () => {
        thumbnail_dir = settings.thumbnails_dir || await appDataDir()
    }

    const checkThumbnail = async () => {
        thumbnailExists = await invoke("thumbnail_exists", {hash: mediaFile.hash})
    }

    $effect(() => {
        loadThumbnailDir()
        checkThumbnail()
    })

    const imagePath = $derived(thumbnailExists ? `${thumbnail_dir}/${mediaFile.hash}.webp` : mediaFile.path)
</script>

<style lang="scss">
  img {
    max-width: 30vw;
    max-height: 30vh;
    height: auto;
    width: auto;
  }
</style>

<div class="media-file">
    <img src={convertFileSrc(imagePath)} alt={mediaFile.path}>
</div>