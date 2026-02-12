<script lang="ts">
    import Menu from "../../fragments/Menu.svelte";
    import Sidebar from "../../fragments/Sidebar.svelte";
    import {onMount} from "svelte";
    import {view} from "../../stores/general.svelte";
    import {addTag, getTagsWithCount} from "../../utilities/commands";
    import {upperFirstLetterInWords} from "../../utilities/util";

    let allTagsWithCount: Record<string, number> | undefined = $state()
    let newTagValue: string | undefined = $state()

    const groupedTagsWithCount: [string, [string, number][]][] | undefined = $derived.by(() => {
        if (!allTagsWithCount) return

        const grouped = Object.entries(allTagsWithCount).reduce((acc, [name, count]) => {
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

    const addNewTag = async () => {
        if (!newTagValue || newTagValue.length === 0) return
        await addTag(newTagValue.toLowerCase())
        newTagValue = ''
        await loadAllTagsWithCount()
    }

    const loadAllTagsWithCount = async () => {
        allTagsWithCount = await getTagsWithCount()
    }

    onMount(() => {
        view.setTags()
        loadAllTagsWithCount()
    })
</script>

<div id="container">
    <div id="menu">
        <Menu/>
    </div>
    <main>
        <Sidebar/>
        <div id="content">
            <div class="tags-controls">
                <div class="field">
                    <input type="text" placeholder="Search tags...">
                    <button><img src="/assets/search.svg" alt="s"></button>
                </div>
                <div class="field">
                    <input type="text" bind:value={newTagValue} placeholder="New tag...">
                    <button onclick={addNewTag}><img src="/assets/add.svg" alt="+"></button>
                </div>
            </div>
            <div class="tags-content">
                {#if groupedTagsWithCount}
                    {#each groupedTagsWithCount as [letter, tags]}
                        <div class="tags-group">
                            <h3>{letter}</h3>
                            <div class="tags">
                                {#each tags as [name, count]}
                                    <div class="tag">
                                        <span class="tag-name">{upperFirstLetterInWords(name)}</span>
                                        <span class="tag-count">({count})</span>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/each}
                {/if}
            </div>
        </div>
    </main>
</div>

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
        padding: 1vw;

        .tags-controls {
          @include size(100%, 5vh);
          @include flex(row, flex-start, center);
          gap: 1vw;
          flex-shrink: 0;

          .field {
            @include size(13vw, 80%);
            @include flex(row, center, center);
            border-radius: 25vw;
            box-shadow: 0 2px 4px rgba(0, 0, 0, 0.1);
            background: var(--color-sidebar);
            padding: .5vw;
            box-sizing: border-box;

            & > input[type=text] {
              @include size(10vw, 95%);
              padding: .25vw;
              box-sizing: border-box;
              border: none;
              background: transparent;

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

        .tags-content {
          @include flex(column);
          flex: 1;
          gap: 1vw;
          overflow-y: auto;
          padding: 1vw 0.25vw;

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
                padding: .5vw;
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
      }
    }
  }
</style>