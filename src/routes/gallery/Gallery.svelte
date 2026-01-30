<script lang="ts">
    import "../../global.scss"
    import type {MediaFile, Settings, SortOption} from "../../constants/types"
    import MediaCard from "./MediaCard.svelte"
    import {listen, type UnlistenFn} from "@tauri-apps/api/event"
    import {appDataDir} from '@tauri-apps/api/path'
    import {onMount} from 'svelte'
    import * as CMD from "../../utilities/commands"
    import {galleryState, view} from "../../stores/general.svelte";
    import {createDebounce} from "../../utilities/util";
    import {LAYOUT, SORT_OPTIONS} from "../../constants/gallery";

    //Logic
    let mediaFileDataArr: MediaFile[] = $state([])
    let settings: Settings | undefined = $state()
    let totalFiles: number = $state(0)
    let defaultThumbnailDir: string = $state('')
    const thumbnailDir: string = $derived(settings?.thumbnails_dir ?? defaultThumbnailDir)

    //UI
    let goToPageInput: number = $state(1)
    let dropdownOpen = $state(false)
    let menuPosition = $state({top: 0, left: 0, width: 0})
    let thumbnailsExist: Record<string, boolean> = $state({})

    //HTML References
    let galleryDiv: HTMLDivElement | undefined = $state()
    let dropdownRef: HTMLDivElement | undefined = $state()
    let dropdownTriggerRef: HTMLButtonElement | undefined = $state()

    //Pages
    const totalPages: number = $derived(Math.ceil(totalFiles / galleryState.pageSize))
    const showFirstPage = $derived(totalPages > 7 && galleryState.pageNum > 4);
    const showLastPage = $derived(totalPages > 7 && galleryState.pageNum < totalPages - 3);
    const visiblePages = $derived.by(() => {
        if (totalPages <= 7) return Array.from({length: totalPages}, (_, i) => i + 1)
        const pageNum = galleryState.pageNum
        if (pageNum <= 4) return [1, 2, 3, 4, 5]
        if (pageNum >= totalPages - 3) return [totalPages - 4, totalPages - 3, totalPages - 2, totalPages - 1, totalPages]
        return [pageNum - 2, pageNum - 1, pageNum, pageNum + 1, pageNum + 2]
    })

    const calculateLayout = (width: number, height: number) => {
        const availableHeight = height - LAYOUT.SETTINGS_HEIGHT - LAYOUT.PAGE_CONTROLS_HEIGHT

        const rawCols = Math.floor((width + 2 * LAYOUT.GAP) / (LAYOUT.CARD_WIDTH + LAYOUT.GAP))
        const rawRows = Math.floor((availableHeight + LAYOUT.GAP) / (LAYOUT.CARD_HEIGHT + LAYOUT.GAP))

        const cols = Math.min(LAYOUT.MAX_COLUMNS, Math.max(LAYOUT.MIN_COLUMNS, rawCols))
        const rows = Math.min(LAYOUT.MAX_ROWS, Math.max(LAYOUT.MIN_ROWS, rawRows))
        const size = Math.min(LAYOUT.MAX_PAGE_SIZE, cols * rows)

        return {size, cols, rows}
    }

    const handleResize = (width: number, height: number) => {
        const {size, cols, rows} = calculateLayout(width, height)
        if (size === galleryState.pageSize && cols === galleryState.columns) return

        const firstElementIndex = (galleryState.pageNum - 1) * galleryState.pageSize
        galleryState.pageSize = size
        galleryState.columns = cols
        galleryState.rows = rows
        galleryState.pageNum = Math.floor(firstElementIndex / size) + 1
    }

    const debouncedResize = createDebounce(handleResize, LAYOUT.DEBOUNCE_MS)
    const debouncedPageNav = createDebounce((action: () => void) => action(), 100)

    const getMediaFiles = async (page: number, size: number, sort: SortOption) => {
        mediaFileDataArr = await CMD.getPage(page, size, sort)
    }

    const getTotalFilesData = async () => {
        const result = await CMD.getAdditionalData()
        if (result.success) totalFiles = result.data
    }

    const syncThumbnails = async () => {
        const result = await CMD.syncThumbnails()
        if (!result.success) console.error(result.error)
    }

    const checkThumbnailsExist = async () => {
        if (mediaFileDataArr.length === 0) return
        /*const hashes = mediaFileDataArr.map(f => f.hash)
        const currentHashes = Object.keys(thumbnailsExist)
        const absent = hashes.map(h => currentHashes.includes(h)).includes(false)
        if (absent) {
            const result = await CMD.thumbnailsExist(mediaFileDataArr.map(f => f.hash))
            if (result.success) cacheThumbnailsExist(result.data)
        }*/
        const result = await CMD.thumbnailsExist(mediaFileDataArr.map(f => f.hash))
        if (result.success) thumbnailsExist = result.data//cacheThumbnailsExist(result.data)
    }

    const loadInitialData = async () => {
        const [settingsResult, defaultThumbnailDirectory] = await Promise.all([
            CMD.getSettings(),
            appDataDir(),
            getTotalFilesData(),
            checkThumbnailsExist()
        ])

        if (settingsResult.success) settings = settingsResult.data
        defaultThumbnailDir = defaultThumbnailDirectory
    }

    const cacheThumbnailsExist = (exists: Record<string, boolean>) => {
        if (Object.keys(thumbnailsExist).length >= galleryState.pageSize * 5) thumbnailsExist = exists
        else thumbnailsExist = {...thumbnailsExist, ...exists}
    }

    const setPage = (page: number) => {
        galleryState.pageNum = page
        goToPageInput = page
    }

    const prevPage = () => {
        if (galleryState.pageNum > 1) setPage(galleryState.pageNum - 1)
    }

    const nextPage = () => {
        if (galleryState.pageNum < totalPages) setPage(galleryState.pageNum + 1)
    }

    const goToPage = () => setPage(Math.max(1, Math.min(totalPages || 1, goToPageInput)))

    const handleGoToKeydown = (e: KeyboardEvent) => {
        if (e.key === 'Enter') goToPage()
    }

    const updateMenuPosition = () => {
        if (dropdownTriggerRef) {
            const rect = dropdownTriggerRef.getBoundingClientRect()
            menuPosition = {top: rect.bottom, left: rect.left, width: rect.width}
        }
    }

    const toggleDropdown = () => {
        if (!dropdownOpen) updateMenuPosition()
        dropdownOpen = !dropdownOpen
    }

    const selectOption = (option: SortOption) => {
        galleryState.sortOption = option
        dropdownOpen = false
    }

    const handleDropdownKeydown = (e: KeyboardEvent) => {
        switch (e.key) {
            case 'Escape':
                dropdownOpen = false
                break
            case 'Enter':
            case ' ':
                e.preventDefault()
                toggleDropdown()
                break
            case 'ArrowDown':
            case 'ArrowUp':
                if (!dropdownOpen) return
                e.preventDefault()
                const idx = SORT_OPTIONS.indexOf(galleryState.sortOption as typeof SORT_OPTIONS[number])
                const delta = e.key === 'ArrowDown' ? 1 : -1
                galleryState.sortOption = SORT_OPTIONS[(idx + delta + SORT_OPTIONS.length) % SORT_OPTIONS.length]
                break
        }
    }

    const handleOptionKeydown = (e: KeyboardEvent, option: SortOption) => {
        if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault()
            selectOption(option)
        }
    }

    onMount(async () => {
        view.setGallery()
        await loadInitialData()
    })

    $effect(() => {
        getMediaFiles(galleryState.pageNum, galleryState.pageSize, galleryState.sortOption)
    })

    $effect(() => {
        checkThumbnailsExist()
    })

    $effect(() => {
        if (!galleryDiv) return

        const resizeObserver = new ResizeObserver(entries => {
            const rect = entries[0]?.contentRect
            if (rect) debouncedResize(rect.width, rect.height)
        })

        resizeObserver.observe(galleryDiv)

        const {width, height} = galleryDiv.getBoundingClientRect()
        handleResize(width, height)

        return () => {
            resizeObserver.disconnect()
            debouncedResize.cancel()
        }
    })

    $effect(() => {
        if (!dropdownOpen) return

        const handleClickOutside = (e: MouseEvent) => {
            const target = e.target as Node
            if (dropdownRef?.contains(target)) return
            if (document.querySelector('.dropdown-menu-portal')?.contains(target)) return
            dropdownOpen = false
        }

        const handleScroll = () => updateMenuPosition()
        const handleWindowResize = () => {
            dropdownOpen = false
        }

        const frameId = requestAnimationFrame(() => {
            document.addEventListener('click', handleClickOutside)
            window.addEventListener('scroll', handleScroll, true)
            window.addEventListener('resize', handleWindowResize)
        })

        return () => {
            cancelAnimationFrame(frameId)
            document.removeEventListener('click', handleClickOutside)
            window.removeEventListener('scroll', handleScroll, true)
            window.removeEventListener('resize', handleWindowResize)
        }
    })

    $effect(() => {
        const handleKeydown = (e: KeyboardEvent) => {
            if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return

            if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
                e.preventDefault()
                debouncedPageNav(e.key === 'ArrowLeft' ? prevPage : nextPage)
            }
        }

        window.addEventListener('keydown', handleKeydown)
        return () => {
            window.removeEventListener('keydown', handleKeydown)
            debouncedPageNav.cancel()
        }
    })

    $effect(() => {
        let mounted = true
        let unlistenSync: UnlistenFn | undefined
        let unlistenThumbnail: UnlistenFn | undefined

        const setup = async () => {
            unlistenSync = await listen('sync-completed', async (event) => {
                if (!mounted || !event.payload) return
                await Promise.all([
                    getMediaFiles(galleryState.pageNum, galleryState.pageSize, galleryState.sortOption),
                    syncThumbnails(),
                    getTotalFilesData()
                ])
            })

            unlistenThumbnail = await listen('thumbnail-generation', async (event) => {
                if (!mounted || event.payload !== 'finish') return
                await checkThumbnailsExist()
            })
        }

        setup()

        return () => {
            mounted = false
            unlistenSync?.()
            unlistenThumbnail?.()
        }
    })
</script>

{#snippet pageButton(page: number)}
    <button class="page-btn" class:active={page === galleryState.pageNum} onclick={() => setPage(page)}>
        {page}
    </button>
{/snippet}

{#snippet ellipsis()}
    <span class="ellipsis">...</span>
{/snippet}

{#if settings}
    <div id="gallery" bind:this={galleryDiv}>
        <div id="gallery-settings">
            <span class="file-count">All files ({totalFiles})</span>

            <div class="dropdown" class:open={dropdownOpen} bind:this={dropdownRef}>
                <button class="dropdown-trigger" class:open={dropdownOpen} bind:this={dropdownTriggerRef}
                        onclick={toggleDropdown} onkeydown={handleDropdownKeydown}>
                    <span class="dropdown-content">
                        <span class="dropdown-label">Sort by</span>
                        <span class="dropdown-value">{galleryState.sortOption}</span>
                    </span>
                    <span class="dropdown-arrow" class:rotated={dropdownOpen}>
                        <svg viewBox="0 0 24 24">
                            <path d="M7 10l5 5 5-5H7z"/>
                        </svg>
                    </span>
                </button>
            </div>
        </div>

        <div id="gallery-container" style:grid-template-columns="repeat({galleryState.columns}, minmax(0, 1fr))"
             style:grid-template-rows="repeat({galleryState.rows}, 1fr)">
            {#each mediaFileDataArr as mediaFile (mediaFile.hash)}
                <MediaCard {mediaFile} {thumbnailDir} thumbnailExists={thumbnailsExist[mediaFile.hash] ?? false}/>
            {/each}
        </div>

        <div id="gallery-page-controls">
            <button class="nav-btn" onclick={prevPage} disabled={galleryState.pageNum <= 1}>◄</button>

            {#if totalPages <= 7}
                {#each visiblePages as page (page)}
                    {@render pageButton(page)}
                {/each}
            {:else}
                {#if showFirstPage}
                    {@render pageButton(1)}
                    {@render ellipsis()}
                {/if}

                {#each visiblePages as page (page)}
                    {@render pageButton(page)}
                {/each}

                {#if showLastPage}
                    {@render ellipsis()}
                    {@render pageButton(totalPages)}
                {/if}
            {/if}

            <button class="nav-btn" onclick={nextPage} disabled={galleryState.pageNum >= totalPages}>►</button>

            <label for="goto" class="goto-label">Go to</label>
            <input name="goto" class="goto-input" type="number" min="1" max={totalPages} bind:value={goToPageInput}
                   onkeydown={handleGoToKeydown} onblur={goToPage}>
        </div>
    </div>
{/if}

{#if dropdownOpen}
    <div class="dropdown-menu-portal" style:top="{menuPosition.top}px" style:left="{menuPosition.left}px"
         style:width="{menuPosition.width}px" role="listbox">
        {#each SORT_OPTIONS as option (option)}
            <div class="dropdown-option" class:selected={option === galleryState.sortOption}
                 onclick={() => selectOption(option)}
                 onkeydown={(e) => handleOptionKeydown(e, option)} role="option"
                 aria-selected={option === galleryState.sortOption}
                 tabindex="0">
                <span class="option-label">{option}</span>
                {#if option === galleryState.sortOption}
                    <svg class="check-icon" viewBox="0 0 24 24">
                        <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/>
                    </svg>
                {/if}
            </div>
        {/each}
    </div>
{/if}

<style lang="scss">
  #gallery {
    container-type: inline-size;
    container-name: gallery;
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;

    &-settings {
      width: 100%;
      height: 5.5cqh;
      flex-shrink: 0;
      display: flex;
      flex-direction: row;
      align-items: center;
      justify-content: space-between;
      padding: 0 1.5vw;
      box-sizing: border-box;

      .file-count {
        font-size: 1.1cqw;
        font-weight: bold;
      }

      .dropdown {
        position: relative;
        width: 7vw;
        box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
        border-radius: 1.75vw;
        transition: border-radius 0.2s ease;

        &.open {
          border-bottom-left-radius: 0;
          border-bottom-right-radius: 0;
        }

        &-trigger {
          width: 100%;
          height: 2.5vw;
          display: flex;
          align-items: center;
          justify-content: space-between;
          padding: 0 0.8vw;
          background: rgba(255, 255, 255, 0.95);
          border: 2px solid transparent;
          border-radius: 1.75vw;
          cursor: pointer;
          transition: all 0.2s ease;
          box-sizing: border-box;


          &:hover {
            background: #fff;
            border-color: #333;
          }

          &:focus {
            outline: none;
            border-color: var(--color-primary);
          }

          &.open {
            border-color: var(--color-primary);
            border-bottom-left-radius: 0;
            border-bottom-right-radius: 0;
          }
        }

        &-content {
          display: flex;
          flex-direction: column;
          align-items: flex-start;
          flex: 1;
          overflow: hidden;
        }

        &-label {
          color: #888;
          font-size: 0.65vw;
          font-weight: 500;
          line-height: 1;
          margin-bottom: 0.1vw;
        }

        &-value {
          color: #222;
          font-size: 0.85vw;
          font-weight: 600;
          line-height: 1;
          white-space: nowrap;
        }

        &-arrow {
          display: flex;
          align-items: center;
          justify-content: center;
          width: 1.2vw;
          height: 1.2vw;
          color: #666;
          margin-left: 0.3vw;
          transition: transform 0.2s ease;

          &.rotated {
            transform: rotate(180deg);
          }

          svg {
            width: 100%;
            height: 100%;
          }
        }
      }
    }

    &-container {
      display: grid;
      gap: 1vw;
      padding: 0 1vw 1vw;
      width: 100%;
      flex: 1 0 auto;
      box-sizing: border-box;
    }

    &-page-controls {
      width: 100%;
      height: 5cqh;
      padding: 0;
      flex-shrink: 0;
      display: flex;
      justify-content: center;
      align-items: center;
      gap: 0.5cqw;
      user-select: none;

      & > button {
        height: 3.5cqh;
        min-width: 3.5cqh;
        width: auto;
        padding: 0 0.5cqh;
        border: .2cqw solid transparent;
        background: #fff;
        box-shadow: 0 0 .05vw .05vw #0002;
        border-radius: 0.5cqh;
        box-sizing: border-box;
        font-size: .9cqw;
        font-weight: bold;
        cursor: pointer;
        transition: all 0.15s ease;
        display: flex;
        align-items: center;
        justify-content: center;

        &:hover:not(:disabled) {
          border-color: var(--color-primary);
        }

        &:focus {
          outline: none;
        }

        &.active {
          border-color: var(--color-primary);
          color: var(--color-primary);
        }

        &:disabled {
          opacity: .45;
        }
      }

      .ellipsis {
        color: var(--color-secondary);
        font-weight: bold;
        font-size: 0.875rem;
        padding: 0 0.25rem;
      }

      .goto-label {
        font-size: 1.1cqw;
        margin-left: .2cqw;
      }

      .goto-input {
        width: 4cqh;
        height: 3.5cqh;
        padding: 0 0.5rem;
        border: .15cqw solid rgba(255, 255, 255, 0.12);
        border-radius: 0.5cqh;
        background: rgba(0, 0, 0, 0.3);
        color: #fff;
        font-size: .9cqw;
        font-weight: bold;
        text-align: center;
        transition: all 0.15s ease;
        user-select: text;

        &:focus {
          outline: none;
          border-color: var(--color-secondary);
          box-shadow: 0 0 .1vw .1vw var(--color-secondary-shadow);
        }

        &::-webkit-outer-spin-button,
        &::-webkit-inner-spin-button {
          -webkit-appearance: none;
          margin: 0;
        }
      }
    }
  }

  // Portal menu - rendered outside the component tree
  :global(.dropdown-menu-portal) {
    position: fixed;
    margin: 0;
    padding: 0.4vw 0;
    list-style: none;
    background: #fff;
    border: 2px solid var(--color-primary);
    border-top: 1px solid #eee;
    border-bottom-left-radius: 1vw;
    border-bottom-right-radius: 1vw;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.15);
    z-index: 99999;
    overflow: hidden;
    animation: dropdownSlide 0.15s ease-out;
    box-sizing: border-box;

    .dropdown-option {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 0.5vw 0.8vw;
      font-size: 0.8vw;
      font-weight: 500;
      color: #333;
      cursor: pointer;
      transition: all 0.15s ease;

      &:hover {
        background: rgba(var(--color-primary-rgb, 59, 130, 246), 0.1);
        color: var(--color-primary);
      }

      &:focus {
        outline: none;
        background: rgba(var(--color-primary-rgb, 59, 130, 246), 0.15);
      }

      &.selected {
        color: var(--color-primary);
        font-weight: 600;
        background: rgba(var(--color-primary-rgb, 59, 130, 246), 0.08);
      }

      .option-label {
        flex: 1;
      }

      .check-icon {
        width: 1vw;
        height: 1vw;
        color: var(--color-primary);
        margin-left: 0.5vw;
      }
    }
  }

  @keyframes dropdownSlide {
    from {
      opacity: 0;
      transform: translateY(-0.5vw);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
</style>