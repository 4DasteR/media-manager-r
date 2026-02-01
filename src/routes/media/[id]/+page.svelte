<script lang="ts">
    import '../../../global.scss'
    import {onMount, tick} from "svelte"
    import {page} from '$app/state'
    import {goto} from "$app/navigation"
    import type {MediaFile} from "../../../constants/types";
    import {getFile, readThumbnail, getTags} from "../../../utilities/commands";
    import Sidebar from "../../../fragments/Sidebar.svelte";
    import Menu from "../../../fragments/Menu.svelte";
    import {view} from "../../../stores/general.svelte";
    import {formatDuration, formatSize, makeBlobURL, upperFirstLetterInWords} from "../../../utilities/util";
    import {convertFileSrc} from "@tauri-apps/api/core";

    let mediaFile: MediaFile | undefined = $state()
    let posterURL: string | undefined = $state()
    let existingTags: string[] = $state([])
    const isLandscape = $derived(mediaFile && mediaFile.media_type !== 'audio' ? mediaFile.width > mediaFile.height : false)

    let newTagInput = $state('')
    let newTagElement: HTMLInputElement | undefined = $state()
    let showDropdown = $state(false)
    let dropdownPosition = $state({top: 0, left: 0, minWidth: 0})
    let selectedIndex = $state(-1)

    const filteredTags = $derived.by(() => {
        if (newTagInput.length < 2) return []
        const search = newTagInput.toLowerCase()
        return existingTags.filter(tag => tag.includes(search) && !mediaFile?.tags.includes(tag)).slice(0, 10)
    })

    const updateDropdownPosition = async () => {
        if (!newTagElement) return
        await tick()
        const rect = newTagElement.getBoundingClientRect()
        dropdownPosition = {
            top: rect.bottom + 2,
            left: rect.left,
            minWidth: rect.width
        }
    }

    const handleInput = async () => {
        if (newTagInput.length >= 2 && filteredTags.length > 0) {
            showDropdown = true
            await updateDropdownPosition()

        } else showDropdown = false

        selectedIndex = -1
    }

    const handleFocus = async () => {
        if (newTagInput.length >= 2 && filteredTags.length > 0) {
            showDropdown = true
            await updateDropdownPosition()
        }
    }

    const handleBlur = () => {
        setTimeout(() => {
            showDropdown = false
            selectedIndex = -1
        }, 150)
    }

    const selectTag = (tag: string) => {
        newTagInput = upperFirstLetterInWords(tag)
        showDropdown = false
        selectedIndex = -1
        newTagElement?.focus()
    }

    const handleKeydown = (e: KeyboardEvent) => {
        if (!showDropdown || filteredTags.length === 0) {
            if (e.key === 'ArrowDown' && newTagInput.length >= 2 && filteredTags.length > 0) {
                showDropdown = true
                updateDropdownPosition()
            }
            return
        }

        switch (e.key) {
            case 'ArrowDown':
                e.preventDefault()
                selectedIndex = Math.min(selectedIndex + 1, filteredTags.length - 1)
                break
            case 'ArrowUp':
                e.preventDefault()
                selectedIndex = Math.max(selectedIndex - 1, -1)
                break
            case 'Enter':
                if (selectedIndex >= 0) {
                    e.preventDefault()
                    selectTag(filteredTags[selectedIndex])
                }
                break
            case 'Escape':
                e.preventDefault()
                showDropdown = false
                selectedIndex = -1
                break
            case 'Tab':
                showDropdown = false
                selectedIndex = -1
                break
        }
    }

    const highlightMatch = (text: string, search: string): string => {
        if (!search) return text
        const lowerText = text.toLowerCase()
        const lowerSearch = search.toLowerCase()
        const index = lowerText.indexOf(lowerSearch)
        if (index === -1) return text

        const before = text.slice(0, index)
        const match = text.slice(index, index + search.length)
        const after = text.slice(index + search.length)

        return `${before}<strong>${match}</strong>${after}`
    }

    const loadMediaFile = async (fileID: number) => {
        const result = await getFile(fileID)
        if (result.success) mediaFile = result.data
    }

    const loadVideoPoster = async () => {
        if (!mediaFile || mediaFile.media_type !== 'audio') return
        const result = await readThumbnail(mediaFile.hash)
        if (result.success) posterURL = makeBlobURL(result.data)
    }

    const loadExistingTags = async () => {
        existingTags = await getTags()
    }

    const resolution = $derived.by(() => {
        if (!mediaFile) return undefined
        if (mediaFile.media_type === 'image' || mediaFile.media_type === 'video') {
            return `${mediaFile.width}×${mediaFile.height}`
        }
    })

    const duration = $derived.by(() => {
        if (!mediaFile) return undefined
        if (mediaFile.media_type === 'video' || mediaFile.media_type === 'audio') {
            return formatDuration(mediaFile.duration)
        }
    })

    onMount(() => {
        const fileID = Number(page.params.id)
        if (!fileID) goto('/')
        loadMediaFile(fileID).then(() => {
            loadVideoPoster()
            loadExistingTags()
        })
        view.clear()
    })
</script>

{#if mediaFile}
    <div id="container">
        <div id="menu">
            <Menu/>
        </div>
        <main>
            <Sidebar/>
            <div id="data">
                <div id="tags" class="mediaData side">
                    <span class="header">Tags</span>
                    <div id="newTag">
                        <input name="newTag" type="search" autocomplete="off" placeholder="Search tags..."
                               bind:this={newTagElement} bind:value={newTagInput} oninput={handleInput}
                               onfocus={handleFocus} onblur={handleBlur} onkeydown={handleKeydown}>
                        <button>Add</button>
                    </div>
                    {#if mediaFile.tags.length === 0}
                        <span><i>No tags yet...</i></span>
                    {/if}
                    {#each mediaFile.tags as tag (tag)}
                        <span>{upperFirstLetterInWords(tag)}</span>
                    {/each}
                </div>
                <div id="mediaContent">
                    <div class="path-header">{mediaFile.path}</div>
                    <div class="media-wrapper">
                        {#if mediaFile.media_type === 'image'}
                            <img class="content" src={convertFileSrc(mediaFile.path)} alt={mediaFile.path}>
                        {:else if mediaFile.media_type === 'video'}
                            <video class="content" class:landscape={isLandscape} class:portrait={!isLandscape} controls
                                   controlslist="nodownload" preload="metadata" muted disablepictureinpicture>
                                <source src={convertFileSrc(mediaFile.path)}>
                                <track kind="captions" src="">
                            </video>
                        {:else}
                            <div class="content audio">
                                <img src={posterURL} alt="">
                                <audio src={convertFileSrc(mediaFile.path)} controls
                                       controlslist="nodownload" preload="metadata"></audio>
                            </div>

                        {/if}
                    </div>
                </div>
                <div id="special" class="side">
                    <div id="metadata" class="mediaData">
                        <span class="header">Metadata</span>
                        <span>File size: {formatSize(mediaFile.size)}</span>
                        <span>Created: {mediaFile.created_at.toLocaleString()}</span>
                        <span>Modified: {mediaFile.modified_at.toLocaleString()}</span>
                        {#if resolution}
                            <span>Size: {resolution}</span>
                        {/if}
                        {#if duration}
                            <span>Duration: {duration}</span>
                        {/if}
                    </div>
                    <div id="options" class="mediaData">
                        <span class="header">Options</span>
                    </div>
                </div>
            </div>
        </main>
    </div>
{/if}

<!-- Dropdown Portal -->
{#if showDropdown && filteredTags.length > 0}
    <div class="tag-dropdown-portal"
         style="top: {dropdownPosition.top}px; left: {dropdownPosition.left}px; min-width: {dropdownPosition.minWidth}px;">
        {#each filteredTags as tag, i (tag)}
            <button type="button" class="dropdown-item" class:selected={i === selectedIndex}
                    onmousedown={() => selectTag(tag)} onmouseenter={() => selectedIndex = i}>
                {@html highlightMatch(upperFirstLetterInWords(tag), newTagInput)}
            </button>
        {/each}
    </div>
{/if}

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  @mixin max-size($width, $height: $width) {
    max-width: $width;
    max-height: $height;
  }

  @mixin min-size($width, $height: $width) {
    min-width: $width;
    min-height: $height;
  }

  #container {
    display: flex;
    flex-direction: column;
    @include size(100vw, 100vh);
    overflow: hidden;
    user-select: none;

    #menu {
      width: 102%;
      flex: 1;
    }

    main {
      display: flex;
      @include size(100%, calc(100% - min(3vw, 4rem)));
      flex-direction: row;
      overflow: hidden;

      #data {
        container-type: inline-size;
        container-name: mediaFileData;
        flex: 1;
        overflow: hidden;
        display: flex;
        flex-direction: row;
        padding: 1rem;
        gap: 1rem;

        .side {
          width: 15cqw;
          min-width: 200px;
          flex-shrink: 0;
        }

        .mediaData {
          padding: 1rem;
          box-sizing: border-box;
          background: var(--color-sidebar);
          display: flex;
          flex-direction: column;
          box-shadow: 0 0 .5vw .025vw #0003;
          border-radius: .25vw;

          & > span {
            padding: .25vw;
            box-sizing: border-box;
            font-size: clamp(10px, .95vw, 18px);
            line-height: 1.3;
            color: #666;

            &.header {
              font-weight: bold;
              border-bottom: 1px solid var(--color-accent);
              margin-bottom: .5cqh;
              font-size: clamp(10px, 1.2vw, 22px);
              text-align: center;
              color: var(--color-text);
            }
          }
        }

        #tags {
          height: 100%;
          overflow-y: auto;

          #newTag {
            @include size(100%, 3.75cqh);
            display: flex;
            flex-direction: row;
            align-items: stretch;
            padding: .2vw 0;
            box-sizing: border-box;
            position: relative;

            & > input, & > button {
              box-sizing: border-box;
              margin: 0;
              border: 1px solid #ccc;
              padding: 0 .5cqw;
              height: 100%;
              font-size: clamp(10px, 1cqw, 22px);
              border-radius: .25vw;
            }

            & > input {
              @include size(70%, 95%);
              margin-right: 5% !important;

              &:focus {
                outline: 2px solid var(--color-accent);
                outline-offset: -2px;
              }
            }

            & > button {
              @include size(25%, 95%);
              cursor: pointer;
              background: linear-gradient(135deg, var(--color-primary), var(--color-secondary));
              color: var(--color-sidebar);
              font-weight: bold;
            }
          }
        }

        #special {
          display: flex;
          flex-direction: column;
          gap: 1rem;
          padding: 0;
          overflow: visible;
          height: auto;

          & > .mediaData {
            width: 100%;
          }

          #metadata {
            height: fit-content;
          }

          #options {
            flex: 1;
          }
        }

        #mediaContent {
          flex: 1;
          height: 100%;
          display: flex;
          flex-direction: column;
          overflow: hidden;
          gap: 0.5rem;

          .path-header {
            width: 100%;
            flex-shrink: 0;
            word-break: break-all;
            font-size: clamp(0.9rem, 1vw, 1.5rem);
            opacity: 0.8;
            text-align: center;
          }

          .media-wrapper {
            flex: 1;
            min-height: 0;
            width: 100%;
            display: flex;
            justify-content: center;
            align-items: center;
            padding: .1vw;
            box-sizing: border-box;

            .content:not(.audio) {
              @include max-size(100%);
              @include size(auto);
              object-fit: contain;
              display: block;
              box-shadow: 0 0 1vw .25vw var(--color-secondary-shadow);

              &.landscape:is(video) {
                @include min-size(100%, auto);
              }

              &.portrait:is(video) {
                @include min-size(auto, 100%);
              }
            }

            .content:is(.audio) {
              @include size(100%);
              display: flex;
              flex-direction: column;
              justify-content: center;
              align-items: center;
              gap: 1rem;

              img {
                @include max-size(75%);
                @include size(auto);
                object-fit: contain;
                display: block;
                box-shadow: 0 0 1vw .25vw var(--color-secondary-shadow);
              }

              audio {
                width: 75%;
              }
            }
          }
        }
      }
    }
  }

  .tag-dropdown-portal {
    position: fixed;
    z-index: 9999;
    background: var(--color-sidebar, #fff);
    border: 1px solid #ccc;
    border-radius: 0.25vw;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.15);
    max-height: 250px;
    overflow-y: auto;
    @include min-size(200px, auto);
    width: max-content;
    max-width: 350px;

    .dropdown-item {
      display: block;
      width: 100%;
      padding: 0.5rem 0.75rem;
      font-size: clamp(11px, 1cqw, 16px);
      text-align: left;
      background: transparent;
      border: none;
      cursor: pointer;
      color: var(--color-text, #333);
      transition: background-color 0.1s ease;
      box-sizing: border-box;

      &:hover,
      &.selected {
        background: #e0e0e0;
      }

      :global(strong) {
        color: var(--color-primary, #0066cc);
        font-weight: 700;
      }
    }
  }
</style>