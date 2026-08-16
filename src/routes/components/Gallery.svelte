<script lang="ts">
    import "../../global.scss"
    import type {FileFilter, MediaFile, SortOption} from "../../constants/types"
    import MediaCard from "./MediaCard.svelte"
    import {listen, type UnlistenFn} from "@tauri-apps/api/event"
    import {onMount, untrack} from 'svelte'
    import * as CMD from "../../utilities/commands"
    import {
        convertIntoFilter,
        filterBuilderState,
        filterToggle,
        gallery,
        settingsState,
        updateFilter,
        view
    } from "../../stores/general.svelte"
    import {_, createDebounce, makeBlobURL} from "../../utilities/util"
    import {LAYOUT, SORT_OPTIONS} from "../../constants/gallery"
    import SettingsWindow from "../../fragments/SettingsWindow.svelte";
    import {syncState} from "../../stores/sync.svelte";
    import FilterBuilderWindow from "./FilterBuilderWindow.svelte";
    import {navigationHistory} from "../../utilities/memento";
    import {createFileFilterBuilder} from "../../utilities/fileFilterBuilder";

    //Logic
    let mediaFileDataArr: MediaFile[] | undefined = $state()
    let totalFiles: number = $state(0)
    let thumbnailsLoaded: boolean = $state(false);

    //UI
    let dropdownOpen: boolean = $state(false)
    let menuPosition = $state({top: 0, left: 0, width: 0})
    let thumbnailUrls: Record<string, string> = $state({})
    let isFiltered: boolean = $state(false)
    let goToPageInput: number = $derived(gallery.pageNum)

    // Filter chips
    let filterInputText: string = $state("")
    let filterInputRef: HTMLInputElement | undefined = $state()
    let editingChipIndex: number | null = $state(null)
    let editingChipValue: string = $state("")
    let editChipInputRef: HTMLInputElement | undefined = $state()
    let focusedChipIndex: number | null = $state(null)
    let chipRefs: HTMLSpanElement[] = $state([])
    let filterAreaRef: HTMLDivElement | undefined = $state()

    // Preloading & Cache
    const objectUrlCache = new Map<string, string>()
    const pageDataCache = new Map<number, MediaFile[]>()
    let isPreloading = false

    const isInsideFilterArea = (target: EventTarget | null) =>
        target instanceof Node && !!filterAreaRef?.contains(target)

    const filterParts = $derived.by(() => {
        const text = gallery.filterContent.trim()
        if (!text) return []
        return text.split(";").map(p => p.trim()).filter(p => p.length > 0)
    })

    const rebuildFilterContent = (parts: string[]) => {
        gallery.filterContent = parts.length > 0 ? parts.join(";") + ";" : ""
    }

    const removeFilterPart = (index: number) => {
        const parts = [...filterParts]
        parts.splice(index, 1)
        rebuildFilterContent(parts)
        if (editingChipIndex === index) {
            editingChipIndex = null
            editingChipValue = ""
        } else if (editingChipIndex !== null && editingChipIndex > index) {
            editingChipIndex--
        }

        if (focusedChipIndex !== null) {
            if (parts.length === 0) {
                focusedChipIndex = null
                requestAnimationFrame(() => filterInputRef?.focus())
            } else if (focusedChipIndex >= parts.length) {
                focusedChipIndex = parts.length - 1
                requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
            } else {
                requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
            }
        }

        applyFilter(() => convertIntoFilter(gallery.filterContent))
    }

    const startEditingChip = (index: number) => {
        editingChipIndex = index
        focusedChipIndex = null
        editingChipValue = filterParts[index]
        requestAnimationFrame(() => editChipInputRef?.focus())
    }

    const confirmChipEdit = () => {
        if (editingChipIndex === null) return
        const parts = [...filterParts]
        const trimmed = editingChipValue.trim()
        if (trimmed) {
            parts[editingChipIndex] = trimmed
        } else {
            parts.splice(editingChipIndex, 1)
        }
        rebuildFilterContent(parts)
        editingChipIndex = null
        editingChipValue = ""
        applyFilter(() => convertIntoFilter(gallery.filterContent))
    }

    const cancelChipEdit = () => {
        editingChipIndex = null
        editingChipValue = ""
    }

    const handleChipEditKeydown = (e: KeyboardEvent) => {
        if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
            e.stopPropagation()
        }

        if (e.key === 'Enter') {
            e.preventDefault()
            confirmChipEdit()
        } else if (e.key === 'Escape') {
            e.preventDefault()
            cancelChipEdit()
        }
    }

    const addFilterInputAsPart = () => {
        const val = filterInputText.trim()
        if (!val) return
        let current = gallery.filterContent.trim()
        if (current && !current.endsWith(";")) {
            current += ";"
        }
        gallery.filterContent = current + (current ? " " : "") + val + ";"
        filterInputText = ""
        applyFilter(() => convertIntoFilter(gallery.filterContent))
    }

    const handleFilterChipInput = (e: Event) => {
        const input = e.target as HTMLInputElement
        const value = input.value

        const semicolonIndex = value.indexOf(';')
        if (semicolonIndex !== -1) {
            const before = value.substring(0, semicolonIndex).trim()
            const after = value.substring(semicolonIndex + 1)

            if (before) {
                let current = gallery.filterContent.trim()
                if (current && !current.endsWith(";")) {
                    current += ";"
                }
                gallery.filterContent = current + (current ? " " : "") + before + ";"
                applyFilter(() => convertIntoFilter(gallery.filterContent))
            }

            filterInputText = after
        }
    }

    const handleFilterChipInputKeydown = (e: KeyboardEvent) => {
        if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
            e.stopPropagation()
        }

        if (e.key === 'Enter') {
            e.preventDefault()
            addFilterInputAsPart()
        } else if (e.key === 'ArrowLeft' && filterInputRef?.selectionStart === 0 && filterParts.length > 0) {
            e.preventDefault()
            focusedChipIndex = filterParts.length - 1
            requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
        } else if (e.key === 'Backspace' && filterInputText === '' && filterParts.length > 0) {
            e.preventDefault()
            focusedChipIndex = filterParts.length - 1
            requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
        } else if (e.key === 'Escape') {
            if (filterInputText === '' && gallery.filterContent.length === 0) {
                gallery.filterExpanded = false
                galleryDiv?.focus()
            }
        }
    }

    const handleChipKeydown = (e: KeyboardEvent, index: number) => {
        if (e.key === 'ArrowLeft') {
            e.preventDefault()
            e.stopPropagation()
            if (index > 0) {
                focusedChipIndex = index - 1
                requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
            }
        } else if (e.key === 'ArrowRight') {
            e.preventDefault()
            e.stopPropagation()
            if (index < filterParts.length - 1) {
                focusedChipIndex = index + 1
                requestAnimationFrame(() => chipRefs[focusedChipIndex!]?.focus())
            } else {
                focusedChipIndex = null
                requestAnimationFrame(() => filterInputRef?.focus())
            }
        } else if (e.key === 'Backspace' || e.key === 'Delete') {
            e.preventDefault()
            removeFilterPart(index)
        } else if (e.key === 'Enter' || e.key === 'F2') {
            e.preventDefault()
            startEditingChip(index)
        } else if (e.key === 'Escape') {
            e.preventDefault()
            focusedChipIndex = null
            requestAnimationFrame(() => filterInputRef?.focus())
        }
    }

    const handleChipBlur = () => {
        requestAnimationFrame(() => {
            const active = document.activeElement
            const isChipFocused = chipRefs.some(ref => ref === active)
            const isInputFocused = active === filterInputRef || active === editChipInputRef
            if (!isChipFocused && !isInputFocused) {
                focusedChipIndex = null
            }
        })
    }

    const handleFilterInputFocus = () => {
        focusedChipIndex = null
    }

    const clearAllFilterParts = () => {
        gallery.filterContent = ""
        filterInputText = ""
        editingChipIndex = null
        editingChipValue = ""
        focusedChipIndex = null
        applyFilter(() => convertIntoFilter(gallery.filterContent))
    }

    const focusFilterInput = () => {
        filterInputRef?.focus()
    }

    //HTML References
    let galleryDiv: HTMLDivElement | undefined = $state()
    let dropdownRef: HTMLDivElement | undefined = $state()
    let dropdownTriggerRef: HTMLButtonElement | undefined = $state()

    //Pages
    const totalPages: number = $derived(Math.ceil(totalFiles / gallery.pageSize))
    const showFirstPage = $derived(totalPages > 7 && gallery.pageNum > 4);
    const showLastPage = $derived(totalPages > 7 && gallery.pageNum < totalPages - 3);
    const visiblePages = $derived.by(() => {
        if (totalPages <= 7) return Array.from({length: totalPages}, (_, i) => i + 1)
        const pageNum = gallery.pageNum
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
        if (size === gallery.pageSize && cols === gallery.columns) return

        invalidatePageCache()

        const firstElementIndex = (gallery.pageNum - 1) * gallery.pageSize
        gallery.pageSize = size
        gallery.columns = cols
        gallery.rows = rows

        const newPage = Math.floor(firstElementIndex / size) + 1;
        gallery.pageNum = newPage
        goToPageInput = newPage
    }

    const debouncedResize = createDebounce(handleResize, LAYOUT.DEBOUNCE_MS)
    const debouncedPageNav = createDebounce((action: () => void) => action(), 50)

    const getMediaFiles = async (page: number, size: number, sort: SortOption, filter: FileFilter) => {
        if (pageDataCache.has(page)) {
            mediaFileDataArr = pageDataCache.get(page)
        } else {
            const data = await CMD.getPage(page, size, sort, filter)
            pageDataCache.set(page, data)
            mediaFileDataArr = data
        }
        maintainPageCache(page)
    }

    const getTotalFilesData = async () => {
        const result = await CMD.getAdditionalData(gallery.fileFilter)
        if (result.success) {
            totalFiles = result.data[0]
            isFiltered = result.data[1]
        }
    }

    const maintainPageCache = (currentPage: number) => {
        const MAX_DISTANCE = 4;
        for (const key of pageDataCache.keys()) {
            if (Math.abs(key - currentPage) > MAX_DISTANCE) {
                pageDataCache.delete(key);
            }
        }
    }

    const invalidatePageCache = () => {
        pageDataCache.clear();
    }

    const fetchAndCacheThumbnails = async (hashes: string[], keepHashes: Set<string>) => {
        const missingHashes = hashes.filter(h => !objectUrlCache.has(h))

        if (missingHashes.length > 0) {
            const result = await CMD.readThumbnails(missingHashes)
            if (result.success) {
                for (const [hash, bytes] of Object.entries(result.data)) {
                    objectUrlCache.set(hash, makeBlobURL(bytes))
                }
            }
        }

        if (objectUrlCache.size > LAYOUT.MAX_THUMBNAILS_CACHE) {
            for (const [hash, url] of objectUrlCache.entries()) {
                if (!keepHashes.has(hash)) {
                    URL.revokeObjectURL(url)
                    objectUrlCache.delete(hash)
                }
            }
        }
    }

    const loadThumbnails = async () => {
        if (!mediaFileDataArr || mediaFileDataArr.length === 0) return

        const currentHashes = mediaFileDataArr.map(f => f.hash)
        const keepHashes = new Set(currentHashes)

        await fetchAndCacheThumbnails(currentHashes, keepHashes)

        const newUrls: Record<string, string> = {}
        for (const hash of currentHashes) {
            if (objectUrlCache.has(hash)) {
                newUrls[hash] = objectUrlCache.get(hash)!
            }
        }

        thumbnailUrls = newUrls
        thumbnailsLoaded = true

        preloadAdjacentPages(keepHashes).then()
    }

    const preloadAdjacentPages = async (keepHashes: Set<string>) => {
        if (isPreloading) return
        isPreloading = true

        try {
            const RANGE_AHEAD = 2
            const RANGE_BEHIND = 2

            const pagesToPreload = Array.from({length: RANGE_AHEAD + RANGE_BEHIND + 1})
                .reduce<number[]>((validPages, _, i) => {
                    const targetPage = gallery.pageNum + i - RANGE_BEHIND

                    if (targetPage !== gallery.pageNum && targetPage >= 1 && targetPage <= totalPages) {
                        validPages.push(targetPage)
                    }
                    return validPages
                }, [])
                .sort((a, b) => {
                    const distA = Math.abs(a - gallery.pageNum)
                    const distB = Math.abs(b - gallery.pageNum)

                    return distA === distB ? b - a : distA - distB
                })

            for (const page of pagesToPreload) {
                let data = pageDataCache.get(page)
                if (!data) {
                    data = await CMD.getPage(page, gallery.pageSize, gallery.sortOption, gallery.fileFilter)
                    if (data && data.length > 0) {
                        pageDataCache.set(page, data)
                    }
                }
                if (data && data.length > 0) {
                    const hashes = data.map(f => f.hash)
                    hashes.forEach(h => keepHashes.add(h))
                    await fetchAndCacheThumbnails(hashes, keepHashes)
                }
            }
        } finally {
            isPreloading = false
        }
    }

    const loadInitialData = async () => {
        await getTotalFilesData()
    }

    const setPage = (page: number) => {
        thumbnailsLoaded = false
        gallery.pageNum = page
        goToPageInput = page
    }

    const prevPage = () => {
        if (gallery.pageNum > 1) setPage(gallery.pageNum - 1)
    }

    const nextPage = () => {
        if (gallery.pageNum < totalPages) setPage(gallery.pageNum + 1)
    }

    const goToPage = () => setPage(Math.max(1, Math.min(totalPages || 1, goToPageInput)))

    const handleGoToKeydown = (e: KeyboardEvent) => {
        if (e.key === 'Enter') goToPage()
    }

    const applyFilter = (action: () => void) => {
        invalidatePageCache()
        action()
        setPage(1)
    }

    const toggleFavorite = () => {
        applyFilter(() => updateFilter(builder => builder.toggleFavorites()))
    }

    const toggleType = (type: 'image' | 'video' | 'audio') => {
        applyFilter(() => filterToggle(type))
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
        invalidatePageCache()
        gallery.sortOption = option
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
                const idx = SORT_OPTIONS.indexOf(gallery.sortOption as typeof SORT_OPTIONS[number])
                const delta = e.key === 'ArrowDown' ? 1 : -1
                gallery.sortOption = SORT_OPTIONS[(idx + delta + SORT_OPTIONS.length) % SORT_OPTIONS.length]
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
        const currentFileFilter = createFileFilterBuilder(gallery.fileFilter).build();
        const currentItemIndex = (gallery.pageNum - 1) * gallery.pageSize;
        const currentFilterContent = gallery.filterContent;
        const currentSortOption = gallery.sortOption;

        if (!untrack(() => navigationHistory.isRestoring)) {
            navigationHistory.push({
                navigationUrl: '/',
                navigationWindowType: 'gallery',
                firstItemIndex: currentItemIndex,
                filterContent: currentFilterContent,
                fileFilter: currentFileFilter,
                sortOption: currentSortOption
            });
        }
    });

    $effect(() => {
        if (navigationHistory.isRestoring && navigationHistory.current?.navigationWindowType === 'gallery') {
            goToPageInput = gallery.pageNum;
        }
    })

    $effect(() => {
        const _ = syncState.areFilesSynced
        invalidatePageCache()
        getMediaFiles(gallery.pageNum, gallery.pageSize, gallery.sortOption, gallery.fileFilter).then(() => getTotalFilesData())
    })

    $effect(() => {
        if (mediaFileDataArr && mediaFileDataArr.length > 0) {
            loadThumbnails()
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
            const target = e.target

            if (
                target instanceof HTMLInputElement ||
                target instanceof HTMLTextAreaElement ||
                (target instanceof HTMLElement && target.isContentEditable) ||
                isInsideFilterArea(target) ||
                focusedChipIndex !== null ||
                editingChipIndex !== null
            ) {
                return
            }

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
                objectUrlCache.clear()
                thumbnailUrls = {}
                await loadThumbnails()
            })
        }

        setup()

        return () => {
            mounted = false
            unlistenThumbnail?.()
        }
    })

    // onDestroy
    $effect(() => {
        return () => {
            for (const url of objectUrlCache.values()) {
                URL.revokeObjectURL(url)
            }
            objectUrlCache.clear()
        }
    })
</script>

{#snippet pageButton(page: number)}
    <button class="page-btn" class:active={page === gallery.pageNum} onclick={() => setPage(page)}>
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
                    {#if !isFiltered && !gallery.fileFilter.only_favorites}
                        All files
                    {:else if gallery.fileFilter.only_favorites}
                        Favorites
                    {:else}
                        Filtered
                    {/if}
                    ({totalFiles})
                </span>
                <div class="file-filter" class:expanded={gallery.filterExpanded}>
                    <div class="type-filter">
                        <button onclick={toggleFavorite}>
                            <img src="/assets/favorite{gallery.fileFilter.only_favorites ? '-selected' : ''}.svg"
                                 alt="a">
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('image')}>
                            <img src="/assets/image{gallery.fileFilter.image ? '-selected' : ''}.svg" alt="i"
                                 class:selectedType={gallery.fileFilter.image}>
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('video')}>
                            <img src="/assets/video{gallery.fileFilter.video ? '-selected' : ''}.svg" alt="v"
                                 class:selectedType={gallery.fileFilter.video}>
                        </button>
                    </div>
                    <div class="type-filter">
                        <button onclick={() => toggleType('audio')}>
                            <img src="/assets/audio{gallery.fileFilter.audio ? '-selected' : ''}.svg" alt="a"
                                 class:selectedType={gallery.fileFilter.audio}>
                        </button>
                    </div>
                    <div class="content-filter" bind:this={filterAreaRef} role="button" tabindex="-1"
                         onclick={focusFilterInput} onkeydown={_}>
                        <div class="filter-chips-area">
                            {#each filterParts as part, i (i)}
                                {#if editingChipIndex === i}
                                    <span class="inline-chip editing">
                                        <input type="text"
                                               class="chip-edit-input"
                                               bind:this={editChipInputRef}
                                               bind:value={editingChipValue}
                                               onkeydown={handleChipEditKeydown}
                                               onblur={confirmChipEdit}/>
                                    </span>
                                {:else}
                                    <span class="inline-chip"
                                          class:focused={focusedChipIndex === i}
                                          bind:this={chipRefs[i]}
                                          ondblclick={() => startEditingChip(i)}
                                          onkeydown={(e) => handleChipKeydown(e, i)}
                                          onblur={handleChipBlur}
                                          title="Double-click to edit"
                                          role="button"
                                          tabindex="0">
                                        <span class="chip-label">{part.replace(/×/g, "x")}</span>
                                        <button class="chip-remove"
                                                onclick={(e) => { e.stopPropagation(); removeFilterPart(i); }}
                                                tabindex="-1"
                                                title="Remove">×</button>
                                    </span>
                                {/if}
                            {/each}
                            <input type="text"
                                   class="filter-inline-input"
                                   bind:this={filterInputRef}
                                   bind:value={filterInputText}
                                   placeholder={filterParts.length === 0 ? "Various filters..." : ""}
                                   onkeydown={handleFilterChipInputKeydown}
                                   oninput={handleFilterChipInput}
                                   onfocus={handleFilterInputFocus}
                                   spellcheck="false"/>
                        </div>
                        {#if filterParts.length > 0}
                            <button class="clear-all-inline"
                                    onclick={(e) => { e.stopPropagation(); clearAllFilterParts(); }}
                                    title="Clear all filters">
                                <svg viewBox="0 0 24 24">
                                    <path d="M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/>
                                </svg>
                            </button>
                        {/if}
                        <button class="option-btn"
                                onclick={(e) => { e.stopPropagation(); filterBuilderState.toggle(); }}>
                            <img src="/assets/options.svg" alt="o">
                        </button>
                        <button onclick={(e) => { e.stopPropagation(); addFilterInputAsPart(); }}>
                            <img src="/assets/search.svg" alt="s">
                        </button>
                    </div>
                    <button class="file-filter-arrow"
                            onclick={() => gallery.filterExpanded = !gallery.filterExpanded}
                            aria-label={gallery.filterExpanded ? "Collapse filter" : "Expand filter"}
                            aria-expanded={gallery.filterExpanded}>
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
                        <span class="dropdown-value">{gallery.sortOption}</span>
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
            <div id="gallery-container" style:grid-template-columns="repeat({gallery.columns}, minmax(0, 1fr))"
                 style:grid-template-rows="repeat({gallery.rows}, auto)">
                {#each mediaFileDataArr as mediaFile (mediaFile.path)}
                    <MediaCard {mediaFile} srcUrl={thumbnailUrls[mediaFile.hash]} {thumbnailsLoaded}/>
                {/each}
            </div>


            <div id="gallery-page-controls">
                <button class="nav-btn" onclick={prevPage} disabled={gallery.pageNum <= 1}>◄</button>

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

                <button class="nav-btn" onclick={nextPage} disabled={gallery.pageNum >= totalPages}>►</button>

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
            <div class="dropdown-option" class:selected={option === gallery.sortOption}
                 onclick={() => selectOption(option)}
                 onkeydown={(e) => handleOptionKeydown(e, option)} role="option"
                 aria-selected={option === gallery.sortOption}
                 tabindex="0">
                <span class="option-label">{option}</span>
                {#if option === gallery.sortOption}
                    <svg class="check-icon" viewBox="0 0 24 24">
                        <path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/>
                    </svg>
                {/if}
            </div>
        {/each}
    </div>
{/if}

{#if filterBuilderState.isOpened}
    <FilterBuilderWindow/>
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

            .filter-chips-area {
              @include flex(row, flex-start, center);
              flex: 1;
              min-width: 0;
              overflow-x: auto;
              overflow-y: hidden;
              gap: 0.25vw;
              scrollbar-width: none;

              &::-webkit-scrollbar {
                display: none;
              }

              .inline-chip {
                @include flex(row, flex-start, center);
                background: var(--color-background);
                border: 1px solid var(--color-gallery-tag);
                border-radius: 1vw;
                padding: 0.2vw 0.25vw 0.2vw 0.5vw;
                font-size: 0.85vw;
                font-family: monospace;
                color: var(--color-primary);
                white-space: nowrap;
                flex-shrink: 0;
                max-width: 10vw;
                cursor: default;
                transition: border-color 0.15s, box-shadow 0.15s;
                font-weight: 600;

                &:hover {
                  border-color: var(--color-primary);
                }

                &:focus {
                  outline: none;
                  border-color: var(--color-primary);
                }

                &.focused {
                  border-color: var(--color-primary);
                }

                &.editing {
                  padding: 0.1vw 0.3vw;
                  border-color: var(--color-primary);

                  .chip-edit-input {
                    border: none;
                    outline: none;
                    background: transparent;
                    color: var(--color-primary);
                    font-family: monospace;
                    font-size: 0.85vw;
                    padding: 0;
                    margin: 0;
                    min-width: 2vw;
                    width: 5vw;
                  }
                }

                .chip-label {
                  overflow: hidden;
                  text-overflow: ellipsis;
                }

                .chip-remove {
                  @include reset-button;
                  @include flex(row, center, center);
                  font-size: 0.95vw;
                  color: var(--color-data-text);
                  padding: 0 0.2vw;
                  margin-left: 0.2vw;
                  border-radius: 50%;
                  line-height: 1;
                  transition: color 0.15s, background 0.15s;
                  flex-shrink: 0;
                  font-weight: bold;

                  &:hover {
                    color: #ef4444;
                    background: rgba(30, 64, 175, 0.12);
                  }
                }
              }

              .filter-inline-input {
                min-width: 3vw;
                flex: 1;
                background: transparent;
                border: none;
                outline: none;
                margin: 0;
                padding: 0;
                font-family: inherit;
                font-size: 0.9vw;
                appearance: none;
                color: inherit;

                &::placeholder {
                  opacity: 0.6;
                }
              }
            }

            .clear-all-inline {
              @include size(1.2vw);
              @include flex(row, center, center);
              @include reset-button;
              flex-shrink: 0;
              margin-right: 0.15vw;

              svg {
                @include size(65%);
                fill: var(--color-data-text);
                stroke: var(--color-data-text);
                stroke-width: 0.5;
                transition: fill 0.15s, stroke 0.15s, stroke-width 0.15s;
              }

              &:hover svg {
                fill: #1e3a8a;
                stroke: #1e3a8a;
                stroke-width: 2;
              }
            }

            & > button:is(.option-btn) {
              @include size(2vw);
              @include flex(row, center, center);
              @include reset-button;
              flex-shrink: 0;

              & > img {
                @include size(80%);
                filter: invert(.3);
              }
            }

            & > button:last-child {
              @include size(1.5vw);
              @include flex(row, center, center);
              @include reset-button;
              flex-shrink: 0;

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
    cursor: progress;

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
