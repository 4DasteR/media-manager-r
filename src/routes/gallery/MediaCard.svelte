<script lang="ts">
    import '../../global.scss'
    import * as CMD from "../../utilities/commands"
    import type {MediaFile} from '../../constants/types'
    import {
        formatDuration, formatPath,
        formatResolution,
        trimText,
        upperFirstLetter,
        upperFirstLetterInWords
    } from "../../utilities/util"

    const {mediaFile, thumbnailDir, thumbnailExists}: {
        mediaFile: MediaFile,
        thumbnailDir: string,
        thumbnailExists: boolean
    } = $props()

    let srcUrl: string | undefined = $state()
    let fallBack: string | undefined = $state()

    const namePath = $derived.by(() => formatPath(mediaFile.path))

    const targetFilePath = $derived.by(() => {
        if (thumbnailExists) {
            return `${thumbnailDir}/${mediaFile.hash}.webp`
        }
        return null
    })

    $effect(() => {
        let activeUrl: string | undefined;
        let isCancelled = false;

        const loadThumbnail = async () => {
            if (!targetFilePath) {
                srcUrl = undefined
                const result = await CMD.readImageFile(mediaFile.path)
                if (result.success) {
                    const blob = new Blob([result.data as BlobPart])
                    activeUrl = URL.createObjectURL(blob)
                    fallBack = activeUrl
                }
                return
            }
            if (isCancelled) return

            const result = await CMD.readThumbnail(targetFilePath)
            if (result.success) {
                const blob = new Blob([result.data as BlobPart])
                activeUrl = URL.createObjectURL(blob)
                srcUrl = activeUrl;
            } else srcUrl = undefined
        }

        loadThumbnail()

        return () => {
            isCancelled = true
            if (activeUrl) {
                URL.revokeObjectURL(activeUrl)
            }
        }
    })

    const resolution = $derived.by(() => {
        if (mediaFile.media_type === 'image' || mediaFile.media_type === 'video') {
            const width = mediaFile.width
            const height = mediaFile.height
            return {size: `${width}×${height}`, standard: formatResolution(width, height)}
        }
        return null
    })

    const duration = $derived.by(() => {
        if (mediaFile.media_type === 'video' || mediaFile.media_type === 'audio') {
            return formatDuration(mediaFile.duration)
        }
        return null
    })
</script>

<div class="media-card">
    <a class="thumbnail" href="/media/{mediaFile.file_id}">
        <img src={srcUrl ? srcUrl : fallBack ? fallBack :`/${mediaFile.media_type}.svg`} alt={mediaFile.path}
             loading="lazy"
             decoding="async">
    </a>
    <div class="name">
        <a class="text-link" href="/media/{mediaFile.file_id}">{trimText(namePath.name)}</a>
    </div>
    <div class="path">
        <a class="text-link" href="/media/{mediaFile.file_id}">{trimText(namePath.directory)}</a>
    </div>
    <div class="tags">
        <button class="tag {mediaFile.media_type}">
            <img src="/{mediaFile.media_type}.svg" alt="">{upperFirstLetter(mediaFile.media_type)}
        </button>
        <button class="tag">{mediaFile.extension.toUpperCase()}</button>
        {#if resolution}
            <div class="tag" title={resolution.size !== resolution.standard ? resolution.size : undefined}>
                {resolution.standard}
            </div>
        {/if}
        {#if duration}
            <div class="tag">{duration}</div>
        {/if}
        {#each mediaFile.tags as tag}
            <button class="tag">{upperFirstLetterInWords(tag)}</button>
        {/each}
    </div>
</div>

<style lang="scss">
  /* Your existing styles remain exactly the same */
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  @mixin max-size($width, $height: $width) {
    max-width: $width;
    max-height: $height;
  }

  .media-card {
    container-type: inline-size;
    container-name: card;
    @include size(auto);
    position: relative;
    box-sizing: border-box;
    border-radius: 0 0 .25vw .25vw;
    background: #fff;
    box-shadow: 0 1px 1px rgba(0, 0, 0, 0.05),
    2px 0 2px rgba(0, 0, 0, 0.1),
    -2px 0 2px rgba(0, 0, 0, 0.2),
    0 4px 4px rgba(0, 0, 0, 0.25);
    display: flex;
    flex-direction: column;
    user-select: none;

    & > .thumbnail {
      width: 100%;
      position: relative;
      padding-bottom: 100%;
      overflow: hidden;
      border: none;
      /* Light background to indicate card area while image loads */
      background: #f4f4f4;

      &:focus {
        outline: none;
      }

      & > img {
        position: absolute;
        top: 0;
        left: 0;
        @include size(100%);
        object-fit: cover;
        object-position: top;
        transition: opacity 0.2s ease-in-out;
      }
    }

    & > .name {
      width: 100%;
      height: fit-content;
      padding: 3cqw 4cqw 0 4cqw;
      box-sizing: border-box;

      .text-link {
        overflow-wrap: break-word;
        word-wrap: break-word;
        display: block;
        width: 100%;
        color: #000;
        text-decoration: none;
        font-size: clamp(10px, 7cqw, 16px);
        line-height: 1.3;
      }
    }

    & > .path {
      width: 100%;
      height: fit-content;
      padding: 0 4cqw 3cqw;
      box-sizing: border-box;

      .text-link {
        overflow-wrap: break-word;
        word-wrap: break-word;
        display: block;
        width: 100%;
        color: #555;
        text-decoration: none;
        font-size: clamp(8px, 5cqw, 12px);
        line-height: 1.3;
      }
    }

    & > .tags {
      width: 100%;
      min-height: 10cqw;
      display: flex;
      flex-wrap: wrap;
      gap: 3cqw;
      padding: 1cqw 4cqw 4cqw;
      box-sizing: border-box;

      $tag-colors: (
              "image": #2e8b6f,
              "video": #e74c3c,
              "audio": #3498db
      );

      @each $name, $color in $tag-colors {
        & > .#{$name} {
          background: $color !important;
          color: #fff !important;
        }
      }

      & > .tag {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 3cqw;
        border-radius: .25vw;
        white-space: nowrap;
        width: fit-content;
        height: auto;
        font-size: clamp(8px, 6.5cqw, 14px);
        background: #e3e3e3;
        border: none;
        box-sizing: border-box;
        cursor: pointer;

        &:hover {
          filter: brightness(1.04);
        }

        &:focus {
          outline: none;
        }

        & > img {
          @include size(8cqw);
          @include max-size(18px);
          margin-right: 1.5cqw;
        }
      }
    }
  }
</style>