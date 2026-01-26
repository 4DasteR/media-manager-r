<script lang="ts">
    import '../../global.scss';
    import {convertFileSrc} from "@tauri-apps/api/core";
    import type {MediaFile} from '../../structures/types';
    import * as CMD from '../../structures/commands'
    import {
        formatDuration,
        formatResolution,
        trimText,
        upperFirstLetter,
        upperFirstLetterInWords
    } from "../../structures/util";

    let {mediaFile, thumbnail_dir}: { mediaFile: MediaFile, thumbnail_dir: string } = $props()

    let thumbnailExists: boolean = $state(false)

    const checkThumbnail = async () => {
        const result = await CMD.thumbnailExists(mediaFile.hash)
        if (result.success) thumbnailExists = result.data
    }

    $effect(() => {
        checkThumbnail()
    })

    $effect(() => {
        $inspect(mediaFile)
    })

    const imagePath = $derived.by(() => {
        if (thumbnailExists) {
            return `${thumbnail_dir}/${mediaFile.hash}.webp`
        }

        if (mediaFile.media_type === 'image') {
            return mediaFile.path
        }

        return null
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
    <div class="thumbnail">
        <img src={imagePath ? convertFileSrc(imagePath): `${mediaFile.media_type}.svg`} alt={mediaFile.path}>
    </div>
    <div class="name">
        <span class="text-link">{trimText(mediaFile.path)}</span>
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

      & > img {
        position: absolute;
        top: 0;
        left: 0;
        @include size(100%);
        object-fit: cover;
        object-position: top;
      }
    }

    & > .name {
      width: 100%;
      height: fit-content;
      padding: 3cqw 4cqw;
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