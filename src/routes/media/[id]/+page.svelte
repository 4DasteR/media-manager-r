<script lang="ts">
    import '../../../global.scss'
    import {onDestroy, onMount} from "svelte"
    import {page} from '$app/state'
    import {goto} from "$app/navigation"
    import type {MediaFileExtended, Popup, PopupMode, Tag} from "../../../constants/types";
    import * as CMD from "../../../utilities/commands";
    import Sidebar from "../../../fragments/Sidebar.svelte";
    import Menu from "../../../fragments/Menu.svelte";
    import PopupWindow from '../components/PopupWindow.svelte'
    import {convertIntoFilter, galleryState, resetFilter, settingsState, view} from "../../../stores/general.svelte";
    import {
        createDebounce,
        fakeProcessing,
        formatDuration,
        formatPath,
        formatSize,
        makeBlobURL,
        upperFirstLetterInWords
    } from "../../../utilities/util";
    import {convertFileSrc} from "@tauri-apps/api/core";
    import {openPath} from "@tauri-apps/plugin-opener";
    import {open} from '@tauri-apps/plugin-dialog'
    import {BaseDirectory, writeTextFile} from "@tauri-apps/plugin-fs";
    import SettingsWindow from "../../../fragments/SettingsWindow.svelte";
    import {setupSync} from "../../../stores/sync.svelte";

    let mediaFile: MediaFileExtended | undefined = $state()
    let posterURL: string | undefined = $state()
    let filteredTags: Tag[] = $state([])
    let newTagInput = $state('')
    let showDropdown = $state(false)
    let dropdownPosition = $state({top: 0, left: 0, minWidth: 0})
    let selectedIndex = $state(-1)
    let popup: Popup = $state({mode: null, visible: false})
    let deleted: boolean = $state(false)
    let newTagElement: HTMLInputElement | undefined = $state()
    let videoElement: HTMLVideoElement | undefined = $state()
    const isLandscape = $derived(mediaFile?.media_type !== 'audio' && mediaFile ? mediaFile.width > mediaFile.height : false)
    const srcPath = $derived(mediaFile ? convertFileSrc(mediaFile.path) : undefined)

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

    const searchTags = createDebounce(async (searchTerm: string) => {
        const currentFileTags = mediaFile?.tags || []
        const tags = await CMD.getTagsLike(searchTerm, 15)

        if (newTagInput === searchTerm) filteredTags = tags.filter(tag => !currentFileTags.includes(tag.name))
    }, 150)

    const updateDropdownPosition = async () => {
        if (!newTagElement) return
        const rect = newTagElement.getBoundingClientRect()
        dropdownPosition = {
            top: rect.bottom + 2,
            left: rect.left,
            minWidth: rect.width
        }
    }

    const handleInput = () => {
        selectedIndex = -1
        if (newTagInput.length >= 2) {
            showDropdown = true
            updateDropdownPosition()
            searchTags(newTagInput)
        } else {
            searchTags.cancel()
            showDropdown = false
            filteredTags = []
        }
    }

    const handleFocus = () => {
        if (newTagInput.length >= 2 && filteredTags.length > 0) {
            showDropdown = true
            updateDropdownPosition()
        }
    }

    const handleBlur = () => {
        showDropdown = false
        selectedIndex = -1
    }

    const selectTag = (tag: Tag) => {
        newTagInput = upperFirstLetterInWords(tag.name)
        showDropdown = false
        selectedIndex = -1
        searchTags.cancel()
        newTagElement?.focus()
    }

    const handleKeydown = (e: KeyboardEvent) => {
        if (!showDropdown || filteredTags.length === 0) {
            if (e.key === 'ArrowDown' && newTagInput.length >= 2) {
                showDropdown = true
                updateDropdownPosition()
            }
            return
        }

        switch (e.key) {
            case 'ArrowDown':
                e.preventDefault()
                selectedIndex = (selectedIndex + 1) % filteredTags.length
                break
            case 'ArrowUp':
                e.preventDefault()
                selectedIndex = selectedIndex <= 0 ? filteredTags.length - 1 : selectedIndex - 1
                break
            case 'Enter':
                e.preventDefault()
                if (selectedIndex >= 0 && filteredTags[selectedIndex]) {
                    selectTag(filteredTags[selectedIndex])
                } else if (filteredTags.length > 0) {
                    selectTag(filteredTags[0])
                }
                break
            case 'Escape':
                e.preventDefault()
                showDropdown = false
                selectedIndex = -1
                break
            case 'Tab':
                showDropdown = false
                break
        }
    }

    const handleGlobalKeydown = (e: KeyboardEvent) => {
        const target = document.activeElement as HTMLElement
        if (target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA') return
        if (!mediaFile || mediaFile.media_type !== 'video' || !videoElement) return

        const timeStep = e.shiftKey ? 30 : 5
        const volStep = 0.1

        switch (e.key) {
            case 'ArrowLeft':
                e.preventDefault()
                videoElement.currentTime = Math.max(0, videoElement.currentTime - timeStep)
                break
            case 'ArrowRight':
                e.preventDefault()
                videoElement.currentTime = Math.min(videoElement.duration, videoElement.currentTime + timeStep)
                break
            case 'ArrowUp':
                e.preventDefault()
                videoElement.muted = false
                videoElement.volume = Math.min(1, videoElement.volume + volStep)
                break
            case 'ArrowDown':
                e.preventDefault()
                videoElement.volume = Math.max(0, videoElement.volume - volStep)
                break
            case 'm':
            case 'M':
                e.preventDefault()
                videoElement.muted = !videoElement.muted
                break
            case ' ':
                e.preventDefault()
                videoElement.paused ? videoElement.play() : videoElement.pause()
                break
        }
    }

    const highlightMatch = (text: string, search: string) => {
        if (!search) return text
        const index = text.toLowerCase().indexOf(search.toLowerCase())
        if (index === -1) return text
        return `${text.slice(0, index)}<strong>${text.slice(index, index + search.length)}</strong>${text.slice(index + search.length)}`
    }

    const openPopup = (mode: PopupMode) => {
        popup.mode = mode
        popup.visible = true
    }

    const loadMediaFile = async (fileID: number) => {
        const result = await CMD.getFile(fileID)
        if (result.success) {
            mediaFile = result.data
            console.log(result.data)
            if (mediaFile.media_type === 'audio') await loadPoster()
        }
    }

    const loadPoster = async () => {
        if (!mediaFile) return
        if (posterURL) URL.revokeObjectURL(posterURL)

        const result = await CMD.readThumbnail(mediaFile.hash)
        if (result.success) posterURL = makeBlobURL(result.data)
    }

    const getTagByName = (tag: string) => filteredTags.find(t => t.name === tag.toLowerCase())

    const addNewTag = async () => {
        if (!mediaFile) return
        const newTag = getTagByName(newTagInput)
        if (!newTag) return

        const result = await CMD.addTagToFile(mediaFile.file_id, newTag.tag_id)
        if (result.success) {
            await loadMediaFile(mediaFile.file_id)
            newTagInput = ''
            filteredTags = []
            searchTags.cancel()
        }
    }

    const removeTag = async (tag: string) => {
        if (!mediaFile) return
        const tags = await CMD.getTagsLike(tag)
        const tagId = tags.find(t => t.name === tag.toLowerCase())?.tag_id
        if (!tagId) return

        const result = await CMD.removeTagFromFile(mediaFile.file_id, tagId)
        if (result.success) await loadMediaFile(mediaFile.file_id)
    }

    const openFile = async () => {
        if (!mediaFile) return
        await fakeProcessing(() => openPath(mediaFile!.path))
    }

    const importTags = async () => {
        if (!mediaFile) return
        const importPath = await open({filters: [{name: 'JSON', extensions: ['json']}]})
        if (!importPath) return

        await fakeProcessing(async () => {
            const result = await CMD.importTagsToFile(mediaFile!.file_id, importPath)
            if (result.success) await loadMediaFile(mediaFile!.file_id)
        }, 400)
    }

    const exportTags = async () => {
        if (!mediaFile || mediaFile.tags.length === 0) return

        await fakeProcessing(async () => {
            const {name, extension} = formatPath(mediaFile!.path)
            const payload = JSON.stringify(mediaFile!.tags, null, 2)
            await writeTextFile(`tags.${name}.${extension}.json`, payload, {baseDir: BaseDirectory.Download})
        }, 500)
    }

    const flipFavorite = async () => {
        if (!mediaFile) return
        await CMD.flipFileFavorited(mediaFile.file_id, !mediaFile.favorited)
        await loadMediaFile(mediaFile.file_id)
    }

    const filterByTag = (tag: string) => {
        resetFilter()
        galleryState.filterContent = `$tag:${tag}`
        convertIntoFilter(galleryState.filterContent)
        galleryState.filterExpanded = true
    }

    onMount(() => {
        view.clear()
        const fileID = Number(page.params.id)
        if (!fileID) return goto('/', {replaceState: true})

        loadMediaFile(fileID)
    })

    $effect(() => {
        if (deleted) goto('/', {replaceState: true})
    })

    $effect(() => {
        const cleanupPromise = setupSync()

        return () => {
            cleanupPromise.then(cleanupFn => {
                if (cleanupFn) cleanupFn()
            }).catch(console.error)
        }
    })

    onDestroy(() => {
        if (posterURL) URL.revokeObjectURL(posterURL)
        searchTags.cancel()
    })
</script>

<svelte:window onresize={() => showDropdown && updateDropdownPosition()} onkeydown={handleGlobalKeydown}/>
{#if mediaFile}
    <div id="container">
        <div id="menu">
            <Menu/>
        </div>
        <main>
            <Sidebar/>
            <div id="data">
                <!-- TAGS SECTION -->
                <div id="tags" class="mediaData side">
                    <span class="header">Tags</span>
                    <div id="newTag">
                        <input name="newTag" type="search" autocomplete="off" placeholder="Search tags..."
                               bind:this={newTagElement} bind:value={newTagInput} oninput={handleInput}
                               onfocus={handleFocus} onblur={handleBlur} onkeydown={handleKeydown}>
                        <button onclick={addNewTag}>Add</button>
                    </div>

                    <div class="tag-list" onscroll={() => showDropdown && updateDropdownPosition()}>
                        {#if mediaFile.tags.length === 0}
                            <span class="noTags">No tags yet...</span>
                        {/if}

                        {#each mediaFile.tags as tag (tag)}
                        <span class="tag">
                            <span>
                                -
                                <a href="/" class="tagLink" onclick={() => filterByTag(tag)}>
                                    {upperFirstLetterInWords(tag)}
                                </a>
                            </span>
                            <button class="removeTag" onclick={() => removeTag(tag)}>×</button>
                        </span>
                        {/each}
                    </div>
                </div>

                <div id="mediaContent">
                    <div class="path-header">{mediaFile.path}</div>
                    <div class="media-wrapper">
                        {#if mediaFile.media_type === 'image'}
                            <img class="content" src={srcPath} alt={mediaFile.path}>
                        {:else if mediaFile.media_type === 'video'}
                            <video class="content"
                                   class:landscape={isLandscape}
                                   class:portrait={!isLandscape}
                                   controls
                                   controlslist="nodownload"
                                   preload="metadata"
                                   muted
                                   disablepictureinpicture
                                   bind:this={videoElement}
                                   tabindex="-1"
                                   onfocus={(e) => e.currentTarget.blur()}
                                   onclick={(e) => e.currentTarget.blur()}>
                                <source src={srcPath}>
                                <track kind="captions" src="">
                            </video>
                        {:else}
                            <div class="content audio">
                                <img src={posterURL} alt="Album Art">
                                <audio src={srcPath} controls controlslist="nodownload" preload="metadata"></audio>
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
                        {#if resolution}<span>Size: {resolution} px</span>{/if}
                        {#if duration}<span>Duration: {duration}</span>{/if}
                    </div>

                    <div id="options" class="mediaData">
                        <span class="header">Options</span>
                        <button onclick={() => openPopup('RenameFile')}>
                            <img src="/assets/options/edit.svg" alt="">
                            <span>Rename</span>
                        </button>
                        <button onclick={() => openPopup('MoveFile')}>
                            <img src="/assets/options/move.svg" alt="">
                            <span>Move</span>
                        </button>
                        <button onclick={() => openPopup('DeleteFile')}>
                            <img src="/assets/options/delete.svg" alt="">
                            <span>Delete</span>
                        </button>
                        <button onclick={openFile}>
                            <img src="/assets/options/open.svg" alt="">
                            <span>Open</span>
                        </button>
                        <button onclick={flipFavorite}>
                            <img src={`/assets/options/${mediaFile.favorited ? 'un': ''}favorite.svg`} alt="">
                            <span>{`${!mediaFile.favorited ? 'Add to' : 'Delete from'} favorites`}</span>
                        </button>
                        <button onclick={importTags}>
                            <img src="/assets/options/import.svg" alt="">
                            <span>Import tags</span>
                        </button>
                        <button onclick={exportTags}>
                            <img src="/assets/options/export.svg" alt="">
                            <span>Export tags</span>
                        </button>
                    </div>
                </div>
            </div>
        </main>
    </div>
    {#if popup.mode && popup.visible}
        <PopupWindow bind:mode={popup.mode}
                     bind:filePath={mediaFile.path}
                     bind:deleted={deleted}
                     bind:visible={popup.visible}/>
    {/if}
{/if}

<!-- PORTAL DROPDOWN -->
{#if showDropdown && filteredTags.length > 0}
    <div
            class="tag-dropdown-portal"
            style:top="{dropdownPosition.top}px"
            style:left="{dropdownPosition.left}px"
            style:min-width="{dropdownPosition.minWidth}px"
    >
        {#each filteredTags as tag, i (tag.tag_id)}
            <button
                    type="button"
                    class="dropdown-item"
                    class:selected={i === selectedIndex}
                    onmousedown={(e) => { e.preventDefault(); selectTag(tag); }}
                    onmouseenter={() => selectedIndex = i}
            >
                {@html highlightMatch(upperFirstLetterInWords(tag.name), newTagInput)}
            </button>
        {/each}
    </div>
{/if}

{#if settingsState.isOpened}
    <SettingsWindow/>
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
    position: absolute;

    #menu {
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

          // Generic styling for direct children spans (Metadata, Header)
          // For #tags, the tags are no longer direct children, so we handle them in #tags selector
          & > span {
            padding: .25vw;
            box-sizing: border-box;
            font-size: clamp(10px, .95vw, 18px);
            line-height: 1.3;
            color: var(--color-data-text);
            flex-shrink: 0;
          }

          & > span {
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
          display: flex;
          flex-direction: column;
          overflow: hidden; // Parent prevents scroll of header/input

          #newTag {
            @include size(100%, 3.75cqh);
            display: flex;
            flex-direction: row;
            align-items: stretch;
            padding: .2vw 0;
            box-sizing: border-box;
            position: relative;
            margin-bottom: .25cqh;
            flex-shrink: 0;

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

              &:hover {
                background: linear-gradient(135deg, var(--color-primary-hover), var(--color-secondary-hover));
              }
            }
          }

          .tag-list {
            flex: 1;
            overflow-y: auto;
            min-height: 0;
            display: flex;
            flex-direction: column;
            //scrollbar-gutter: stable;

            // Apply the same styles that were previously on direct children of .mediaData
            & > span {
              padding: .25vw;
              box-sizing: border-box;
              font-size: clamp(10px, .95vw, 18px);
              line-height: 1.3;
              color: var(--color-data-text);
              flex-shrink: 0;
            }

            // Tag styling
            & > .tag {
              display: flex;
              flex-direction: row;
              line-height: 1.05;
              flex-shrink: 0;

              & > span:not(.removeTag) {
                flex: 1;

                & > .tagLink {
                  @include size(fit-content);
                  text-decoration: none;
                  cursor: pointer;

                  &:hover {
                    text-decoration: underline;
                  }

                  &:focus {
                    outline: 2px solid var(--color-accent);
                    outline-offset: -2px;
                  }
                }
              }

              & > .removeTag {
                @include size(fit-content);
                color: var(--color-accent);
                font-weight: bold;
                display: flex;
                justify-content: center;
                align-items: center;
                padding: 1px 2px;
                box-sizing: border-box;
                background: transparent;
                border: none;
                cursor: pointer;

                &:focus {
                  outline: none;
                }
              }
            }

            & > .noTags {
              font-style: italic;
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
            gap: 1cqh;

            & > button {
              width: auto;
              height: min(3cqh, 2rem);
              border-radius: .25vw;
              padding: .5cqw;
              box-sizing: border-box;
              border: none;
              text-align: start;
              display: flex;
              align-items: center;
              cursor: pointer;
              box-shadow: 0 0 .25cqw .0005cqw #0008;
              font-weight: bold;

              &:hover {
                filter: brightness(1.03);
              }

              &:focus {
                outline: 2px solid var(--color-accent);
                color: var(--color-accent);
              }

              & > img {
                @include size(1cqw);
                margin-right: min(.5cqw, .6rem);
              }
            }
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