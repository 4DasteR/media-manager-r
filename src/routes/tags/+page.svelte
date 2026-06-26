<script lang="ts">
    import Menu from "../../fragments/Menu.svelte";
    import Sidebar from "../../fragments/Sidebar.svelte";
    import {onMount} from "svelte";
    import {goto} from "$app/navigation";
    import {gallery, settingsState, tags, updateFilter, view} from "../../stores/general.svelte";
    import {addTag, getTagsWithCountPaged, getTotalTagsCount} from "../../utilities/commands";
    import {createDebounce, upperFirstLetterInWords} from "../../utilities/util";
    import {TAG_LAYOUT} from "../../constants/tags";
    import SettingsWindow from "../../fragments/SettingsWindow.svelte";
    import {setupSync} from "../../stores/sync.svelte";
    import {navigationHistory} from "../../utilities/memento";

    let allTagsWithCount: Record<string, number> | undefined = $state()
    let newTagValue: string | undefined = $state()
    let searchValue: string = $state('')
    let activeSearch: string = $state('')
    let totalTags: number = $state(0)
    let goToPageInput: number = $state(1)
    let contentDiv: HTMLDivElement | undefined = $state()
    let lastContentHeight = 0
    let lastContentWidth = 0

    const totalPages: number = $derived(Math.ceil(totalTags / tags.pageSize))
    const showFirstPage = $derived(totalPages > 7 && tags.pageNum > 4)
    const showLastPage = $derived(totalPages > 7 && tags.pageNum < totalPages - 3)
    const visiblePages = $derived.by(() => {
        if (totalPages <= 7) return Array.from({length: totalPages}, (_, i) => i + 1)
        const pageNum = tags.pageNum
        if (pageNum <= 4) return [1, 2, 3, 4, 5]
        if (pageNum >= totalPages - 3) return [totalPages - 4, totalPages - 3, totalPages - 2, totalPages - 1, totalPages]
        return [pageNum - 2, pageNum - 1, pageNum, pageNum + 1, pageNum + 2]
    })

    const groupedTagsWithCount: [string, [string, number][]][] | undefined = $derived.by(() => {
        if (!allTagsWithCount) return

        const entries = Object.entries(allTagsWithCount)

        const grouped = entries.reduce((acc, [name, count]) => {
            const key = name[0].toUpperCase()
            if (!acc[key]) acc[key] = []
            acc[key].push([name, count])
            return acc
        }, {} as Record<string, [string, number][]>)

        return Object.entries(grouped)
            .sort(([a], [b]) => a.localeCompare(b))
            .map(([letter, tags]) => {
                tags.sort(([nameA], [nameB]) => nameA.localeCompare(nameB))
                return [letter, tags]
            })
    })

    const calculatePageSize = (width: number, height: number) => {
        const availableHeight = height - TAG_LAYOUT.CONTROLS_HEIGHT - TAG_LAYOUT.PAGE_CONTROLS_HEIGHT
        const tagsPerRow = Math.floor((width + TAG_LAYOUT.GAP) / (TAG_LAYOUT.TAG_WIDTH + TAG_LAYOUT.GAP))
        const rows = Math.floor((availableHeight + TAG_LAYOUT.GAP) / (TAG_LAYOUT.TAG_HEIGHT + TAG_LAYOUT.GAP))
        return Math.max(TAG_LAYOUT.MIN_PAGE_SIZE, Math.min(TAG_LAYOUT.MAX_PAGE_SIZE, tagsPerRow * rows))
    }

    const handleResize = (width: number, height: number) => {
        const roundedHeight = Math.round(height)
        const roundedWidth = Math.round(width)
        if (roundedHeight === lastContentHeight && roundedWidth === lastContentWidth) return
        lastContentHeight = roundedHeight
        lastContentWidth = roundedWidth

        const size = calculatePageSize(roundedWidth, roundedHeight)
        if (size === tags.pageSize) return

        const firstElementIndex = (tags.pageNum - 1) * tags.pageSize
        tags.pageSize = size
        const newPage = Math.max(1, Math.floor(firstElementIndex / size) + 1)
        tags.pageNum = newPage
        goToPageInput = newPage
    }

    const debouncedResize = createDebounce(handleResize, TAG_LAYOUT.DEBOUNCE_MS)
    const debouncedPageNav = createDebounce((action: () => void) => action(), 100)

    const loadTagsPage = async (page: number, size: number, search: string) => {
        const searchTerm = search.trim() || undefined
        allTagsWithCount = await getTagsWithCountPaged(page, size, searchTerm)
    }

    const loadTotalCount = async (search: string) => {
        const searchTerm = search.trim() || undefined
        totalTags = await getTotalTagsCount(searchTerm)
    }

    const applySearch = () => {
        const trimmed = searchValue.trim()
        if (trimmed === activeSearch) return
        activeSearch = trimmed
        setPage(1)
    }

    const clearSearch = () => {
        searchValue = ''
        activeSearch = ''
        setPage(1)
    }

    const handleSearchKeydown = (e: KeyboardEvent) => {
        if (e.key === 'Enter') {
            applySearch()
        } else if (e.key === 'Escape') {
            if (searchValue.length === 0 && activeSearch.length === 0) {
                (e.target as HTMLInputElement)?.blur()
            } else {
                clearSearch()
            }
        }
    }

    const handleSearchInput = (e: Event) => {
        const value = (e.target as HTMLInputElement).value
        if (value === '') {
            clearSearch()
        }
    }

    const addNewTag = async () => {
        if (!newTagValue || newTagValue.length === 0) return
        await addTag(newTagValue.toLowerCase())
        newTagValue = ''
        await Promise.all([
            loadTagsPage(tags.pageNum, tags.pageSize, activeSearch),
            loadTotalCount(activeSearch)
        ])
    }

    const setPage = (page: number) => {
        tags.pageNum = page
        goToPageInput = page
    }

    const prevPage = () => {
        if (tags.pageNum > 1) setPage(tags.pageNum - 1)
    }

    const nextPage = () => {
        if (tags.pageNum < totalPages) setPage(tags.pageNum + 1)
    }

    const goToPage = () => setPage(Math.max(1, Math.min(totalPages || 1, goToPageInput)))

    const handleGoToKeydown = (e: KeyboardEvent) => {
        if (e.key === 'Enter') goToPage()
    }

    const clickTagBtn = (tag: string) => {
        updateFilter(builder => builder.withTags([tag]))
        gallery.filterContent = `$tag:${tag}`
        gallery.filterExpanded = true
        goto('/')
    }

    onMount(() => {
        view.setTags()
    })

    $effect(() => {
        const currentItemIndex = (tags.pageNum - 1) * tags.pageSize;
        const _ = activeSearch;

        if (!navigationHistory.isRestoring) {
            navigationHistory.push({
                navigationUrl: '/tags',
                navigationWindowType: 'tags',
                firstItemIndex: currentItemIndex,
                activeSearch: activeSearch
            });
        }
    });

    $effect(() => {
        if (navigationHistory.isRestoring && navigationHistory.current?.navigationWindowType === 'tags') {
            if (navigationHistory.current.activeSearch !== undefined) {
                activeSearch = navigationHistory.current.activeSearch;
                searchValue = activeSearch;
            }
            goToPageInput = tags.pageNum;
        }
    })

    $effect(() => {
        const page = tags.pageNum
        const size = tags.pageSize
        const search = activeSearch
        loadTagsPage(page, size, search)
        loadTotalCount(search)
    })

    $effect(() => {
        if (!contentDiv) return

        const resizeObserver = new ResizeObserver(entries => {
            const rect = entries[0]?.contentRect
            if (rect) debouncedResize(rect.width, rect.height)
        })

        resizeObserver.observe(contentDiv)

        const {width, height} = contentDiv.getBoundingClientRect()
        handleResize(width, height)

        return () => {
            resizeObserver.disconnect()
            debouncedResize.cancel()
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
        console.log(window.location.pathname)
        const cleanupPromise = setupSync()

        return () => {
            cleanupPromise.then(cleanupFn => {
                if (cleanupFn) cleanupFn()
            }).catch(console.error)
        }
    })
</script>

{#snippet pageButton(page: number)}
    <button class="page-btn" class:active={page === tags.pageNum} onclick={() => setPage(page)}>
        {page}
    </button>
{/snippet}

{#snippet ellipsis()}
    <span class="ellipsis">...</span>
{/snippet}

<div id="container">
    <div id="menu">
        <Menu/>
    </div>
    <main>
        <Sidebar/>
        <div id="content" bind:this={contentDiv}>
            <div class="tags-content">
                <div class="tags-controls">
                    <span class="tag-total">{activeSearch ? 'Filtered' : 'All tags'} ({totalTags})</span>
                    <div class="field">
                        <input type="search" placeholder="Search tags..." bind:value={searchValue}
                               onkeydown={handleSearchKeydown} oninput={handleSearchInput}>
                        <button onclick={applySearch}><img src="/assets/search.svg" alt="s"></button>
                    </div>
                    <div class="field">
                        <input type="text" bind:value={newTagValue} placeholder="New tag...">
                        <button onclick={addNewTag}><img src="/assets/add.svg" alt="+"></button>
                    </div>
                </div>

                {#if groupedTagsWithCount}
                    <div class="tags-groups">
                        {#each groupedTagsWithCount as [letter, tags]}
                            <div class="tags-group">
                                <h3>{letter}</h3>
                                <div class="tags">
                                    {#each tags as [name, count]}
                                        <button class="tag" onclick={() => clickTagBtn(name)}>
                                            <span class="tag-name">{upperFirstLetterInWords(name)}</span>
                                            <span class="tag-count">({count})</span>
                                        </button>
                                    {/each}
                                </div>
                            </div>
                        {/each}
                    </div>
                {/if}

                <div id="tags-page-controls">
                    <button class="nav-btn" onclick={prevPage} disabled={tags.pageNum <= 1}>◄</button>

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

                    <button class="nav-btn" onclick={nextPage} disabled={tags.pageNum >= totalPages}>►</button>

                    <label for="goto" class="goto-label">Go to</label>
                    <input id="goto" name="goto" class="goto-input" type="number" min="1" max={totalPages}
                           bind:value={goToPageInput}
                           onkeydown={handleGoToKeydown} onblur={goToPage}>
                </div>
            </div>
        </div>
    </main>
</div>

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

  @mixin no-outline {
    &:focus {
      outline: none;
    }
  }

  #container {
    @include size(100%, 100vh);
    @include flex(column);
    overflow: hidden;
    user-select: none;

    #menu {
      flex: 1;
    }

    main {
      @include size(100%, calc(100% - min(3vw, 4rem)));
      @include flex(row);
      overflow: hidden;

      #content {
        @include flex(column);
        flex: 1;
        box-sizing: border-box;
        padding: .25vw 1vw 1vw 1vw;
        container-type: inline-size;
        container-name: tags;

        .tags-content {
          @include size(auto);
          @include flex(column, flex-start, center);
          @include no-outline;
          flex: 1;
          overflow-y: auto;

          .tags-controls {
            @include size(100%, 5.5vh);
            @include flex(row, flex-start, center);
            padding-left: .5vw;
            gap: 1vw;
            flex-shrink: 0;

            .tag-total {
              font-weight: bold;
              font-size: 1.1cqw;
              min-width: 7.75vw;
            }

            .field {
              @include size(13vw, 2.1vw);
              @include flex(row, center, center);
              border-radius: 25vw;
              box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
              background: var(--color-sidebar);
              padding: .5vw;
              box-sizing: border-box;

              & > input {
                @include size(10vw, 95%);
                padding: .25vw;
                box-sizing: border-box;
                border: none;
                background: transparent;
                font-size: .85vw;

                &:focus {
                  outline: none;
                }
              }

              & > button {
                @include size(1.25vw);
                @include flex(row, center, center);
                background: none;
                border: none;
                cursor: pointer;

                &:focus {
                  outline-color: var(--color-accent);
                }

                & > img {
                  @include size(100%);
                  transform: scaleX(-1);
                  filter: blur(.3px);
                }
              }
            }
          }

          .tags-groups {
            @include size(100%, auto);
            @include flex(column);
            flex: 1 0 auto;
            gap: 1vw;
            padding: 0 .25vw 1vw .25vw;
            box-sizing: border-box;

            .tags-group {
              @include size(100%, fit-content);
              @include flex(column);
              flex-shrink: 0;

              h3 {
                border-bottom: 1px solid #aaa;
                margin-bottom: 0.5rem;
              }

              .tags {
                @include flex(row);
                flex-wrap: wrap;
                gap: 1vw;

                .tag {
                  @include size(fit-content);
                  @include flex(row, center, center);
                  padding: .5cqw;
                  border-radius: .25vw;
                  white-space: nowrap;
                  font-size: clamp(8px, 6.5cqw, 14px);
                  background: var(--color-gallery-tag);
                  border: none;
                  box-sizing: border-box;
                  cursor: pointer;
                  gap: .5vw;

                  &:hover {
                    filter: brightness(1.04);
                  }

                  &:focus {
                    outline: none;
                  }

                  &-count {
                    color: var(--color-accent);
                  }
                }
              }
            }
          }

          #tags-page-controls {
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
      }
    }
  }
</style>
