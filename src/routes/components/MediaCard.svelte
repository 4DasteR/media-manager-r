<script lang="ts">
    import '../../global.scss'
    import * as CMD from "../../utilities/commands"
    import type {MediaFile} from '../../constants/types'
    import {
        formatDuration,
        formatPath,
        formatResolution,
        makeBlobURL,
        parseResFilter,
        trimText,
        upperFirstLetter,
        upperFirstLetterInWords
    } from "../../utilities/util"
    import {gallery, resetFilter, updateFilter} from "../../stores/general.svelte";

    const {mediaFile, srcUrl, thumbnailsLoaded}: {
        mediaFile: MediaFile,
        srcUrl: string,
        thumbnailsLoaded: boolean
    } = $props()

    let fallBack: string | undefined = $state()

    const namePath = $derived.by(() => formatPath(mediaFile.path.replace(/\\/g, "/")))

    $effect(() => {
        let activeUrl: string | undefined;
        let isCancelled = false;

        const loadOriginal = async () => {
            if (srcUrl) return;
            if (!thumbnailsLoaded) return;

            const result = await CMD.readImageFile(mediaFile.path)
            if (result.success && !isCancelled) {
                activeUrl = makeBlobURL(result.data)
                fallBack = activeUrl
            }
        }

        loadOriginal()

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

    const filterByType = (type: 'image' | 'video' | 'audio') => {
        resetFilter()
        updateFilter(builder =>
            builder
                .withImage(type === 'image')
                .withVideo(type === 'video')
                .withAudio(type === 'audio')
        )
    }

    const filterBy = (prefix: 'tag' | 'ext' | 'res', value: string) => {
        resetFilter()

        value = value.replace(/×/g, "x")
        updateFilter(builder => {
            switch (prefix) {
                case "tag":
                    return builder.withTags([value])
                case "ext":
                    return builder.withExtensions([value])
                case "res":
                    const res = parseResFilter(value)
                    return (res) ? builder.withResolutions([res]) : builder
                default:
                    return builder
            }
        })

        gallery.filterContent = `$${prefix}:${value}`
        gallery.filterExpanded = true
        gallery.pageNum = 1
    }
</script>

<div class="media-card">
    <a class="thumbnail" href="/media/{mediaFile.file_id}">
        <img src={srcUrl ? srcUrl : (fallBack ? fallBack :`/assets/${mediaFile.media_type}.svg`)}
             alt={mediaFile.path} decoding="async">
    </a>
    <div class="name">
        <a class="text-link" href="/media/{mediaFile.file_id}">{trimText(namePath.name)}</a>
    </div>
    <div class="path">
        <a class="text-link" href="/media/{mediaFile.file_id}">{trimText(namePath.directory)}</a>
    </div>
    <div class="tags">
        <button class="tag {mediaFile.media_type}" onclick={() => filterByType(mediaFile.media_type)}>
            <img src="/assets/{mediaFile.media_type}.svg" alt="">{upperFirstLetter(mediaFile.media_type)}
        </button>
        <button class="tag" onclick={() => filterBy('ext', mediaFile.extension)}>
            {mediaFile.extension.toUpperCase()}
        </button>
        {#if resolution}
            <button class="tag" title={resolution.size !== resolution.standard ? resolution.size : undefined}
                    onclick={() => filterBy('res', resolution.standard)}>
                {resolution.standard}
            </button>
        {/if}
        {#if duration}
            <div class="tag">{duration}</div>
        {/if}
        {#each mediaFile.tags as tag (tag)}
            <button class="tag" onclick={() => filterBy('tag', tag)}>{upperFirstLetterInWords(tag)}</button>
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
      border: none;
      background: #ddd;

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
        color: var(--color-mediacard-name);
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
        color: var(--color-mediacard-path);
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
        background: var(--color-gallery-tag);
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
