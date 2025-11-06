<script lang="ts">
    import {convertFileSrc} from "@tauri-apps/api/core";
    import type {MediaFile, MediaFileRaw, Settings} from '../structures/types';
    import {appDataDir} from "@tauri-apps/api/path";

    let {mediaFileData, settings} = $props<{ mediaFileData: MediaFileRaw, settings: Settings }>()

    const mediaFile = $derived({
        ...mediaFileData,
        created_at: new Date(mediaFileData.created_at * 1000),
        modified_at: new Date(mediaFileData.modified_at * 1000),
    })

    let thumbnail_dir = $state<string>('')

    const loadThumbnailDir = async () => {
        thumbnail_dir = settings.thumbnails_dir || await appDataDir()
    }

    $effect(() => {
        loadThumbnailDir()
    })

    const thumbnailPath = $derived(thumbnail_dir ? `${thumbnail_dir}/${mediaFile.hash}.webp` : null)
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
    <img src={convertFileSrc(thumbnailPath || mediaFile.path)} alt={mediaFile.path}>
</div>