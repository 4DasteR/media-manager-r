<script lang="ts">
    import "../../global.scss"
    import type {FileFilter, MediaFile, SortOption} from "../../constants/types"
    import MediaCard from "./MediaCard.svelte"
    import {listen, type UnlistenFn} from "@tauri-apps/api/event"
    import {onMount} from 'svelte'
    import * as CMD from "../../utilities/commands"
    import {convertIntoFilter, filterToggle, galleryState, settingsState, view} from "../../stores/general.svelte"
    import {createDebounce, makeBlobURL} from "../../utilities/util"
    import {LAYOUT, SORT_OPTIONS} from "../../constants/gallery"
    import SettingsWindow from "../../fragments/SettingsWindow.svelte";
    import {syncState} from "../../stores/sync.svelte";

    //Logic
    let mediaFileDataArr: MediaFile[] | undefined = $state()
    let totalFiles: number = $state(0)
    let thumbnailsLoaded: boolean = $state(false);

    //UI
    let dropdownOpen = $state(false)
    let menuPosition = $state({top: 0, left: 0, width: 0})
    let thumbnailUrls: Record<string, string> = $state({})
    let isFiltered: boolean = $state(false)
    let goToPageInput: number = $derived(galleryState.pageNum)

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
    const debouncedPageNav = createDebounce((action: () => void) => action(), 50)

    const getMediaFiles = async (page: number, size: number, sort: SortOption, filter: FileFilter) => {
        mediaFileDataArr = await CMD.getPage(page, size, sort, filter)
    }

    const getTotalFilesData = async () => {
        const result = await CMD.getAdditionalData(galleryState.fileFilter)
        if (result.success) {
            totalFiles = result.data[0]
            isFiltered = result.data[1]
        }
    }

    const syncThumbnails = async () => {
        const result = await CMD.syncThumbnails()
        if (!result.success) console.error(result.error)
    }

    const loadThumbnails = async () => {
        if (!mediaFileDataArr) return
        if (mediaFileDataArr.length === 0) return
        const result = await CMD.readThumbnails(mediaFileDataArr.map(f => f.hash))
        if (result.success) {
            const newUrls: Record<string, string> = {}

            for (const [hash, bytes] of Object.entries(result.data)) {
                if (thumbnailUrls[hash]) {
                    newUrls[hash] = thumbnailUrls[hash]
                    continue
                }

                newUrls[hash] = makeBlobURL(bytes)
            }

            for (const [hash, url] of Object.entries(thumbnailUrls)) {
                if (!newUrls[hash]) URL.revokeObjectURL(url)
            }

            thumbnailUrls = newUrls
            thumbnailsLoaded = true
        }
    }

    const loadInitialData = async () => {
        await getTotalFilesData()
    }

    const setPage = (page: number) => {
        thumbnailsLoaded = false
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

    const applyFilter = (action: () => void) => {
        action();
        setPage(1);
    }

    const toggleFavorite = () => {
        applyFilter(() => {
            galleryState.fileFilter.only_favorites = !galleryState.fileFilter.only_favorites
        })
    }

    const toggleType = (type: 'image' | 'video' | 'audio') => {
        applyFilter(() => filterToggle(type))
    }

    const submitSearch = () => {
        applyFilter(() => convertIntoFilter(galleryState.filterContent))
    }

    const handleSearchInput = (e: Event) => {
        const target = e.currentTarget as HTMLInputElement;
        if (target.value === '') {
            applyFilter(() => convertIntoFilter(''))
        }
    }

    const handleFilterKeydown = (e: KeyboardEvent) => {
        switch (e.key) {
            case 'Enter':
                submitSearch()
                break
            case 'Escape':
                if (galleryState.filterContent.length === 0) {
                    galleryState.filterExpanded = false;
                    galleryDiv?.focus()
                }
                break
        }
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
        const _ = syncState.areFilesSynced
        getMediaFiles(galleryState.pageNum, galleryState.pageSize, galleryState.sortOption, galleryState.fileFilter).then(() => getTotalFilesData())
    })

    $effect(() => {
        if (mediaFileDataArr && mediaFileDataArr.length > 0) {
            loadThumbnails()
        }
    })

    $effect(() => {
        return () => {
            Object.values(thumbnailUrls).forEach(url => URL.revokeObjectURL(url))
        }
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
        let unlistenThumbnail: UnlistenFn | undefined

        const setup = async () => {
            unlistenThumbnail = await listen('thumbnail-generation', async (event) => {
                if (!mounted || event.payload !== 'finish') return
                syncState.areThumbnailsSynced = true
                await loadThumbnails()
            })
        }

        setup()

        return () => {
            mounted = false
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

{#if mediaFileDataArr}
    <div id="gallery" bind:this={galleryDiv}>
        <div id="gallery-settings">
            <div id="gallery-settings-file">
                <span class="file-count">
                    {#if !isFiltered && !galleryState.fileFilter.only_favorites}
                        All files
                    {:else if galleryState.fileFilter.only_favorites}
                        Favorites
                    {:else}
                        Filtered
                    {/if}
                    ({totalFiles})
                </span>
                <div class="file-filter" class:expanded={galleryState.filterExpanded}>
                    <div class="type-filter">
                        <button onclick={toggleFavorite}>
                            <img src="/assets/favorite{galleryState.fileFilter.only_favorites ? '-selected' : ''}.svg"
                                 alt="a">
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('image')}>
                            <img src="/assets/image{galleryState.fileFilter.image ? '-selected' : ''}.svg" alt="i"
                                 class:selectedType={galleryState.fileFilter.image}>
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('video')}>
                            <img src="/assets/video{galleryState.fileFilter.video ? '-selected' : ''}.svg" alt="v"
                                 class:selectedType={galleryState.fileFilter.video}>
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('audio')}>
                            <img src="/assets/audio{galleryState.fileFilter.audio ? '-selected' : ''}.svg" alt="a"
                                 class:selectedType={galleryState.fileFilter.audio}>
                        </button>
                    </div>
                    <div class="content-filter">
                        <input type="search"
                               autocomplete="off"
                               bind:value={galleryState.filterContent}
                               placeholder="Various filters..."
                               onkeydown={handleFilterKeydown}
                               spellcheck="false"
                               oninput={handleSearchInput}>
                        <button onclick={submitSearch}>
                            <img src="/assets/search.svg" alt="s">
                        </button>
                    </div>
                    <button class="file-filter-arrow"
                            onclick={() => galleryState.filterExpanded = !galleryState.filterExpanded}
                            aria-label={galleryState.filterExpanded ? "Collapse filter" : "Expand filter"}
                            aria-expanded={galleryState.filterExpanded}>
                        <svg viewBox="10 7 5 10">
                            <path d="M10 7l5 5-5 5V7z"/>
                        </svg>
                    </button>
                </div>
                {#if !syncState.areFilesSynced}
                    <div class="syncing-process">Syncing...</div>
                {/if}
                {#if syncState.areFilesSynced && !syncState.areThumbnailsSynced}
                    <div class="syncing-process">Generating thumbnails</div>
                {/if}
            </div>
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

        {#if mediaFileDataArr.length !== 0}
            <div id="gallery-container" style:grid-template-columns="repeat({galleryState.columns}, minmax(0, 1fr))"
                 style:grid-template-rows="repeat({galleryState.rows}, auto)">
                {#each mediaFileDataArr as mediaFile (mediaFile.path)}
                    <MediaCard {mediaFile} srcUrl={thumbnailUrls[mediaFile.hash]} {thumbnailsLoaded}/>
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
                <input id="goto" name="goto" class="goto-input" type="number" min="1" max={totalPages}
                       bind:value={goToPageInput}
                       onkeydown={handleGoToKeydown} onblur={goToPage}>
            </div>
        {:else}
            <div id="no-files">{isFiltered ? 'No files matching criteria' : 'Select directories to watch'}</div>
        {/if}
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

{#if settingsState.isOpened}
    <SettingsWindow/>
{/if}

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  @mixin flex($direction: row, $justify: flex-start, $align: stretch) {
    display: flex;
    flex-direction: $direction;
    justify-content: $justify;
    align-items: $align;
  }

  @mixin reset-button {
    @include no-outline;
    padding: 0;
    margin: 0;
    border: none;
    background: none;
    cursor: pointer;
  }

  @mixin no-outline {
    &:focus {
      outline: none;
    }
  }

  #gallery {
    @include size(auto);
    @include flex(column, flex-start, center);
    @include no-outline;
    container-type: inline-size;
    container-name: gallery;
    flex: 1;
    overflow-y: auto;

    &-settings {
      @include size(100%, 5.5vh);
      @include flex(row, space-between, center);
      flex-shrink: 0;
      padding: 0 1.5vw;
      box-sizing: border-box;

      &-file {
        @include size(auto, 5vh);
        @include flex(row, flex-start, center);
        font-size: 1.1cqw;

        .file-count {
          min-width: 7.75vw;
          font-weight: bold;
        }

        .file-filter {
          @include size(calc(10.75vw + 2px), 2.1vw);
          @include flex(row, flex-start, center);
          max-width: 38.05vw;
          margin-left: 1vw;
          background: var(--color-sidebar);
          padding-left: .875vw;
          border-radius: 1.75vw;
          box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
          box-sizing: border-box;
          transition: width 0.5s ease-in-out;
          overflow: hidden;

          &.expanded {
            width: 38.05vw;

            .file-filter-arrow {
              margin-right: .21875vw;

              & > svg {
                transform: rotate(180deg);
              }
            }

            .content-filter {
              opacity: 1;
              padding-left: 0.5vw;
              pointer-events: all;
              transform: translateX(0);
            }
          }

          .type-filter {
            @include size(calc(2.1vw + 1px), 2.1vw);
            @include flex(row, center, center);
            position: relative;
            box-sizing: border-box;
            flex-shrink: 0;


            & > button {
              @include size(75%);
              @include reset-button;
              margin: 0 2px 0 0;

              .selectedType {
                filter: invert(.05);
              }

              & > img {
                @include size(100%);
                filter: invert(.2);
              }
            }

            &:first-child {
              width: calc(2.1vw + 2px);
            }

            &:first-child > button {
              margin-right: 0;
            }

            &::after,
            &:first-child::before {
              @include size(2px, 80%);
              content: '';
              position: absolute;
              top: 50%;
              transform: translateY(-50%);
              background: #0002;
            }

            &::after {
              right: 0;
            }

            &:first-child::before {
              left: 0;
            }
          }

          &-arrow {
            @include size(1.275vw, 100%);
            @include flex(row, center, center);
            @include reset-button;
            flex-shrink: 0;
            margin-right: .875vw;

            svg {
              @include size(.65vw);
              transition: transform 0.3s ease;
            }
          }

          .content-filter {
            @include size(auto, 100%);
            @include flex(row, flex-start, center);
            flex: 1;
            min-width: 0;
            overflow: hidden;
            opacity: 0;
            padding-left: 0;
            transform: translateX(-10px);
            transition: opacity 0.3s ease 0.1s,
            transform 0.3s ease 0.1s,
            padding-left 0.3s ease;
            pointer-events: none;

            input[type=search] {
              @include size(100%);
              min-width: 0;
              background: transparent;
              border: none;
              outline: none;
              margin: 0;
              padding: 0;
              font-family: inherit;
              font-size: 0.9vw;
              appearance: none;

              &::placeholder {
                opacity: 0.6;
              }
            }

            & > button {
              @include size(1.5vw);
              @include flex(row, center, center);
              @include reset-button;

              & > img {
                @include size(80%);
                transform: scaleX(-1);
              }
            }
          }
        }
      }

      .dropdown {
        @include size(7vw, auto);
        position: relative;
        border-radius: 1.75vw;
        box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
        transition: border-radius 0.2s ease;

        &.open {
          border-bottom-left-radius: 0;
          border-bottom-right-radius: 0;
        }

        &-trigger {
          @include size(100%, 2.5vw);
          @include flex(row, space-between, center);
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
          @include flex(column, flex-start, flex-start);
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
          @include size(1.2vw);
          @include flex(row, center, center);
          color: #666;
          margin-left: 0.3vw;
          transition: transform 0.4s ease;

          &.rotated {
            transform: rotate(180deg);
          }

          svg {
            @include size(100%);
          }
        }
      }
    }

    &-container {
      @include size(100%, auto);
      display: grid;
      gap: 1vw;
      padding: 0 1vw 1vw;
      flex: 1 0 auto;
      box-sizing: border-box;
    }

    & > #no-files {
      @include size(100%);
      @include flex(column, center, center);
      font-size: 5vw;
      color: #ccc;
    }

    &-page-controls {
      @include size(100%, 5cqh);
      @include flex(row, center, center);
      padding: 0;
      flex-shrink: 0;
      gap: 0.5cqw;
      user-select: none;

      & > button {
        @include size(auto, 3.5cqh);
        @include flex(row, center, center);
        @include no-outline;
        min-width: 3.5cqh;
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

        &:hover:not(:disabled) {
          border-color: var(--color-primary);
        }

        &.active {
          border-color: var(--color-primary);
          color: var(--color-primary);
        }

        &:disabled {
          opacity: .45;
          cursor: initial;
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
        @include size(4cqh, 3.5cqh);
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
      @include flex(row, space-between, center);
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
        @include size(1vw);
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

  .syncing-process {
    $spinner-color: var(--color-text);
    @include flex(row, flex-start, center);
    margin-left: 1vw;
    padding: 0.4vw 0.8vw;
    background: rgba(59, 130, 246, 0.1);
    border: 1px solid rgba(59, 130, 246, 0.3);
    border-radius: 1vw;
    font-size: 0.9vw;
    font-weight: 500;
    color: $spinner-color;
    gap: 0.5vw;

    &::before {
      content: '';
      @include size(1vw);
      border: 2px solid rgba(59, 130, 246, 0.2);
      border-top-color: $spinner-color;
      border-radius: 50%;
      animation: spin 0.8s linear infinite;
    }
  }

  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
</style>