<script lang="ts">
    import {convertIntoFilter, filterBuilderState, gallery} from "../../stores/general.svelte"
    import {_} from "../../utilities/util"
    import {FILTER_PREFIXES} from "../../constants/gallery"
    import {onMount} from "svelte"

    const FILTER_OPTIONS = ["Name", "Tags", "Containers", "Duration", "Extension", "Resolution", "Date"] as const

    let currentFilterOption = $state("Name")
    let intermediateFilterText = $state("")

    // Save Filter State
    let saveFilterName = $state("")

    // Name, Tags, Containers, Ext
    let filterName = $state("")
    let filterTag = $state("")
    let filterTagExclude = $state(false)
    let filterContainer = $state("")
    let filterExt = $state("")

    // Duration State
    let filterDurOp = $state("=")
    let filterDurVal1 = $state("")
    let filterDurVal2 = $state("")

    // Resolution State
    let filterResType = $state("res")
    let filterResOp = $state("=")
    let filterResVal = $state("")
    let filterResTol = $state("")

    // Date State
    let filterDateType = $state("date")
    let filterDateOp = $state("=")
    let filterDateVal1 = $state("")
    let filterDateVal2 = $state("")

    // Editing state
    let editingIndex = $state<number | null>(null)
    let editingValue = $state("")

    const display = $derived(filterBuilderState.isOpened ? 'flex' : 'none')

    const filterParts = $derived.by(() => {
        if (!intermediateFilterText.trim()) return []
        return intermediateFilterText
            .split(";")
            .map(p => p.trim())
            .filter(p => p.length > 0)
    })

    const rebuildFilterText = (parts: string[]) => {
        intermediateFilterText = parts.length > 0 ? parts.join("; ") + ";" : ""
    }

    const removeFilterPart = (index: number) => {
        const parts = [...filterParts]
        parts.splice(index, 1)
        rebuildFilterText(parts)
        if (editingIndex === index) {
            editingIndex = null
            editingValue = ""
        } else if (editingIndex !== null && editingIndex > index) {
            editingIndex--
        }
    }

    const startEditing = (index: number) => {
        editingIndex = index
        editingValue = filterParts[index]
    }

    const confirmEdit = () => {
        if (editingIndex === null) return
        const parts = [...filterParts]
        const trimmed = editingValue.trim()
        if (trimmed) {
            parts[editingIndex] = trimmed
        } else {
            parts.splice(editingIndex, 1)
        }
        rebuildFilterText(parts)
        editingIndex = null
        editingValue = ""
    }

    const cancelEdit = () => {
        editingIndex = null
        editingValue = ""
    }

    const handleEditKeydown = (e: KeyboardEvent) => {
        if (e.key === 'Enter') confirmEdit()
        else if (e.key === 'Escape') cancelEdit()
    }

    const clearAllParts = () => {
        intermediateFilterText = ""
        editingIndex = null
        editingValue = ""
    }

    const appendToFilter = (str: string) => {
        if (!str) return
        let current = intermediateFilterText.trim()
        if (current && !current.endsWith(";")) {
            current += ";"
        }
        intermediateFilterText = current + (current ? " " : "") + str + ";"
    }

    const getVal = (val: any) => (val === null || val === undefined) ? "" : String(val).trim()

    const normalizeDuration = (input: string): string => {
        const trimmed = input.trim()
        if (!trimmed) return trimmed

        const durationRegex = /^(?:(\d+)h)?(?:(\d+)m)?(\d+)?$/i
        const match = trimmed.match(durationRegex)

        if (!match) return trimmed

        const [, hStr, mStr, sStr] = match
        if (!hStr && !mStr && !sStr) return trimmed

        const hours = hStr ? parseInt(hStr, 10) : 0
        const minutes = mStr ? parseInt(mStr, 10) : 0
        const seconds = sStr ? parseInt(sStr, 10) : 0

        const totalSeconds = hours * 3600 + minutes * 60 + seconds

        const normH = Math.floor(totalSeconds / 3600)
        const normM = Math.floor((totalSeconds % 3600) / 60)
        const normS = totalSeconds % 60

        let result = ""
        if (normH > 0) result += `${normH}h`
        if (normM > 0) result += `${normM}m`
        if (normS > 0) result += `${normS}`
        if (!result) result = "0"

        return result
    }

    const addFilterOption = () => {
        switch (currentFilterOption) {
            case 'Name': {
                const val = getVal(filterName)
                if (val) appendToFilter(val)
                filterName = ''
                break
            }
            case 'Tags': {
                const val = getVal(filterTag)
                if (val) {
                    const prefix = filterTagExclude ? `-${FILTER_PREFIXES.tag}` : FILTER_PREFIXES.tag
                    appendToFilter(`${prefix}${val}`)
                }
                filterTag = ''
                filterTagExclude = false
                break
            }
            case 'Containers': {
                const val = getVal(filterContainer)
                if (val) appendToFilter(`${FILTER_PREFIXES.container}${val}`)
                filterContainer = ''
                break
            }
            case 'Duration': {
                const v1 = normalizeDuration(getVal(filterDurVal1))
                const v2 = normalizeDuration(getVal(filterDurVal2))
                if (filterDurOp === 'range') {
                    if (v1 && v2) {
                        appendToFilter(`${FILTER_PREFIXES.dur}${v1}-${v2}`)
                        filterDurVal1 = ''
                        filterDurVal2 = ''
                    }
                } else {
                    if (v1) {
                        const op = filterDurOp === "=" ? "" : filterDurOp
                        appendToFilter(`${FILTER_PREFIXES.dur}${op}${v1}`)
                        filterDurVal1 = ''
                    }
                }
                break
            }
            case 'Extension': {
                const val = getVal(filterExt)
                if (val) appendToFilter(`${FILTER_PREFIXES.ext}${val}`)
                filterExt = ''
                break
            }
            case 'Resolution': {
                const val = getVal(filterResVal)
                if (val) {
                    let prefix = ""
                    let op = ""
                    if (filterResType === 'res') prefix = FILTER_PREFIXES.res
                    else if (filterResType === 'w') {
                        prefix = FILTER_PREFIXES.w
                        op = filterResOp === "=" ? "" : filterResOp
                    } else if (filterResType === 'h') {
                        prefix = FILTER_PREFIXES.h
                        op = filterResOp === "=" ? "" : filterResOp
                    } else if (filterResType === 'asp') {
                        prefix = FILTER_PREFIXES.asp
                    }

                    const tolStr = getVal(filterResTol)
                    const isDefaultApprox = tolStr !== "" && Number(tolStr) === 5

                    const approxPrefix = isDefaultApprox ? "~" : ""
                    const tolSuffix = tolStr && !isDefaultApprox ? `~${tolStr}` : ""

                    appendToFilter(`${prefix}${op}${approxPrefix}${val}${tolSuffix}`)
                }
                filterResVal = ''
                filterResTol = ''
                break
            }
            case 'Date': {
                const d1 = getVal(filterDateVal1)
                const d2 = getVal(filterDateVal2)
                if (filterDateType === 'month') {
                    if (d1) {
                        appendToFilter(`${FILTER_PREFIXES.date}${d1}`)
                        filterDateVal1 = ''
                    }
                } else {
                    if (filterDateOp === 'range') {
                        if (d1 && d2) {
                            appendToFilter(`${FILTER_PREFIXES.date}${d1}..${d2}`)
                            filterDateVal1 = ''
                            filterDateVal2 = ''
                        }
                    } else {
                        if (d1) {
                            const op = filterDateOp === "=" ? "" : filterDateOp
                            appendToFilter(`${FILTER_PREFIXES.date}${op}${d1}`)
                            filterDateVal1 = ''
                        }
                    }
                }
                break
            }
        }
    }

    const applyFilter = () => {
        gallery.filterContent = intermediateFilterText
        closeFilterBuilderWindow()
        convertIntoFilter(gallery.filterContent)
    }

    const closeFilterBuilderWindow = () => {
        filterBuilderState.toggle()
    }

    const handleEnterKey = (e: KeyboardEvent) => {
        if (e.key === 'Enter') addFilterOption()
    }

    const preventNegative = (e: KeyboardEvent) => {
        if (e.key === '-' || e.key === 'e') e.preventDefault()
    }

    const clampNegative = (e: Event) => {
        const input = e.target as HTMLInputElement
        if (input.value && Number(input.value) < 0) {
            input.value = '0'
            input.dispatchEvent(new Event('input', {bubbles: true}))
        }
    }

    const saveFilterToDynamicCollection = () => {
        if (saveFilterName.trim().length === 0 || intermediateFilterText.trim().length === 0) return

    }

    onMount(() => {
        appendToFilter(gallery.filterContent)
    })
</script>

{#if filterBuilderState.isOpened}
    <div id="filterBackdrop" style:display={display} onclick={closeFilterBuilderWindow} role="button"
         tabindex="0" onkeydown={_}></div>
    <div id="filter">
        <fieldset>
            <legend>Current filter</legend>
            {#if filterParts.length === 0}
                <span class="empty-placeholder"><i>Empty - add filter parts below</i></span>
            {:else}
                <div class="filter-chips">
                    {#each filterParts as part, i (i)}
                        {#if editingIndex === i}
                            <div class="chip editing">
                                <input type="text"
                                       class="chip-edit-input"
                                       bind:value={editingValue}
                                       onkeydown={handleEditKeydown}
                                       onblur={confirmEdit}
                                />
                            </div>
                        {:else}
                            <div class="chip" ondblclick={() => startEditing(i)} title="Double-click to edit"
                                 role="button" tabindex="0" onkeydown={_}>
                                <span class="chip-text">{part}</span>
                                <button class="chip-remove" onclick={() => removeFilterPart(i)}
                                        title="Remove this filter part">×
                                </button>
                            </div>
                        {/if}
                    {/each}
                    <button class="clear-all-btn" onclick={clearAllParts} title="Clear all filters">Clear all</button>
                </div>
            {/if}
        </fieldset>

        <div id="filter-options">
            <div id="filter-options-selection">
                {#each FILTER_OPTIONS as option (option)}
                    <div class="filter-option" class:active={currentFilterOption === option}
                         onclick={() => currentFilterOption = option} role="button" tabindex="0" onkeydown={_}>
                        {option}
                    </div>
                {/each}
            </div>
            <div id="filter-options-fields">
                <div class="fields-content">
                    {#if currentFilterOption === 'Name'}
                        <div class="input-group">
                            <label for="name-input">Filename / Segment</label>
                            <input type="text" id="name-input" bind:value={filterName} onkeydown={handleEnterKey}
                                   placeholder="vacation" autocomplete="off">
                        </div>

                    {:else if currentFilterOption === 'Tags'}
                        <div class="input-group row">
                            <div class="col flex-2">
                                <label for="tag-input">Tag Name</label>
                                <input type="text" id="tag-input" bind:value={filterTag} onkeydown={handleEnterKey}
                                       placeholder="armor" autocomplete="off">
                            </div>
                            <div class="col checkbox-col">
                                <input type="checkbox" id="tag-exclude" bind:checked={filterTagExclude}>
                                <label for="tag-exclude">Exclude</label>
                            </div>
                        </div>

                    {:else if currentFilterOption === 'Containers'}
                        <div class="input-group">
                            <label for="container-input">Container Name</label>
                            <input type="text" id="container-input" bind:value={filterContainer}
                                   onkeydown={handleEnterKey} placeholder="container1" autocomplete="off">
                        </div>

                    {:else if currentFilterOption === 'Duration'}
                        <div class="input-group row">
                            <div class="col">
                                <label for="dur-op">Operator</label>
                                <select id="dur-op" bind:value={filterDurOp}>
                                    <option value="=">=</option>
                                    <option value=">">&gt;</option>
                                    <option value="<">&lt;</option>
                                    <option value=">=">&ge;</option>
                                    <option value="<=">&le;</option>
                                    <option value="range">Range</option>
                                </select>
                            </div>

                            {#if filterDurOp === 'range'}
                                <div class="col flex-2">
                                    <label for="dur-val1">From</label>
                                    <input type="text" id="dur-val1" bind:value={filterDurVal1}
                                           onkeydown={handleEnterKey} placeholder="1m" autocomplete="off">
                                </div>
                                <div class="col flex-2">
                                    <label for="dur-val2">To</label>
                                    <input type="text" id="dur-val2" bind:value={filterDurVal2}
                                           onkeydown={handleEnterKey} placeholder="5m" autocomplete="off">
                                </div>
                            {:else}
                                <div class="col flex-2">
                                    <label for="dur-val">Time</label>
                                    <input type="text" id="dur-val" bind:value={filterDurVal1}
                                           onkeydown={handleEnterKey} placeholder="1h30m" autocomplete="off">
                                </div>
                            {/if}
                        </div>

                    {:else if currentFilterOption === 'Extension'}
                        <div class="input-group">
                            <label for="ext-input">File Extension</label>
                            <input type="text" id="ext-input" bind:value={filterExt} onkeydown={handleEnterKey}
                                   placeholder="jpg, png" autocomplete="off">
                        </div>

                    {:else if currentFilterOption === 'Resolution'}
                        <div class="input-group row">
                            <div class="col">
                                <label for="res-type">Type</label>
                                <select id="res-type" bind:value={filterResType}>
                                    <option value="res">Resolution</option>
                                    <option value="w">Width</option>
                                    <option value="h">Height</option>
                                    <option value="asp">Aspect</option>
                                </select>
                            </div>

                            {#if filterResType === 'w' || filterResType === 'h'}
                                <div class="col">
                                    <label for="res-op">Operator</label>
                                    <select id="res-op" bind:value={filterResOp}>
                                        <option value="=">=</option>
                                        <option value=">">&gt;</option>
                                        <option value="<">&lt;</option>
                                        <option value=">=">&ge;</option>
                                        <option value="<=">&le;</option>
                                    </select>
                                </div>
                            {/if}

                            <div class="col flex-2">
                                <label for="res-val">Value</label>
                                <input type="text" id="res-val" bind:value={filterResVal} onkeydown={handleEnterKey}
                                       placeholder={filterResType === 'asp' ? "16:9" : (filterResType === 'res' ? "Full HD or 1920x1080" : "1920")}
                                       autocomplete="off">
                            </div>

                            {#if filterResType === 'res' || filterResType === 'asp' || ((filterResType === 'w' || filterResType === 'h') && filterResOp === '=')}
                                <div class="col" style="flex: 1.5">
                                    <label for="res-tol">Tolerance % (Optional)</label>
                                    <input type="number" id="res-tol" bind:value={filterResTol}
                                           onkeydown={(e) => { preventNegative(e); handleEnterKey(e); }}
                                           onpaste={clampNegative}
                                           min="0"
                                           placeholder="5">
                                </div>
                            {/if}
                        </div>

                    {:else if currentFilterOption === 'Date'}
                        <div class="input-group row">
                            <div class="col">
                                <label for="date-type">Format</label>
                                <select id="date-type" bind:value={filterDateType} onchange={() => filterDateOp = '='}>
                                    <option value="date">Date</option>
                                    <option value="month">Month</option>
                                    <option value="year">Year</option>
                                </select>
                            </div>

                            {#if filterDateType !== 'month'}
                                <div class="col">
                                    <label for="date-op">Operator</label>
                                    <select id="date-op" bind:value={filterDateOp}>
                                        <option value="=">=</option>
                                        {#if filterDateType === 'date' || filterDateType === 'year'}
                                            <option value="<">&lt;</option>
                                            <option value=">">&gt;</option>
                                        {/if}
                                        <option value="range">Range</option>
                                    </select>
                                </div>
                            {/if}

                            {#if filterDateOp === 'range' && filterDateType !== 'month'}
                                <div class="col flex-2">
                                    <label for="date-val1">Start</label>
                                    <input type={filterDateType === 'year' ? 'number' : 'date'} id="date-val1"
                                           bind:value={filterDateVal1}
                                           onkeydown={(e) => { if (filterDateType === 'year') preventNegative(e); handleEnterKey(e) }}
                                           min={filterDateType === 'year' ? '0' : undefined}
                                           placeholder="YYYY">
                                </div>
                                <div class="col flex-2">
                                    <label for="date-val2">End</label>
                                    <input type={filterDateType === 'year' ? 'number' : 'date'} id="date-val2"
                                           bind:value={filterDateVal2}
                                           onkeydown={(e) => { if (filterDateType === 'year') preventNegative(e); handleEnterKey(e) }}
                                           min={filterDateType === 'year' ? '0' : undefined}
                                           placeholder="YYYY">
                                </div>
                            {:else}
                                <div class="col flex-2">
                                    <label for="date-val">Value</label>
                                    <input type={filterDateType === 'year' ? 'number' : (filterDateType === 'month' ? 'month' : 'date')}
                                           id="date-val" bind:value={filterDateVal1}
                                           onkeydown={(e) => { if (filterDateType === 'year') preventNegative(e); handleEnterKey(e) }}
                                           min={filterDateType === 'year' ? '0' : undefined}
                                           placeholder="YYYY">
                                </div>
                            {/if}
                        </div>
                    {/if}
                </div>

                <button class="add-btn" onclick={addFilterOption}>Add</button>
            </div>
        </div>

        <div class="actions">
            <div class="save-group">
                <input type="text" bind:value={saveFilterName} placeholder="Preset name...">
                <button class="save-btn" onclick={saveFilterToDynamicCollection}>Save
                    Filter
                </button>
            </div>
            <button class="apply-btn" onclick={applyFilter}>Apply Filter</button>
        </div>
    </div>
{/if}

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  #filterBackdrop {
    @include size(100%);
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 999999;
    background: #0005;
  }

  #filter {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 1000000;
    background: var(--color-sidebar);
    color: var(--color-text);

    @include size(min(45vw, 42rem), auto);
    min-height: min(45vh, 26rem);

    border-radius: .35vw;
    box-shadow: 0 0 .5vw .1vw #0002;
    display: flex;
    flex-direction: column;
    padding: 1vw;
    box-sizing: border-box;
    gap: 1.25vw;

    fieldset {
      padding: .4vw .6vw .6vw;
      margin: 0;
      display: flex;
      flex-direction: column;
      border: 1px solid var(--color-gallery-tag);
      border-radius: .25vw;

      legend {
        font-weight: bold;
        color: var(--color-data-text);
        padding: 0 .4vw;
        font-size: clamp(0.75rem, 0.9em, 1.2rem);
      }

      .empty-placeholder {
        color: var(--color-data-text);
        opacity: 0.6;
        font-size: clamp(0.75rem, 0.9em, 1.2rem);
        padding: .2vw 0;
      }

      .filter-chips {
        display: flex;
        flex-wrap: wrap;
        gap: .4vw;
        align-items: center;
        min-height: 1.8rem;

        .chip {
          display: flex;
          align-items: center;
          background: var(--color-background);
          border: 1px solid var(--color-gallery-tag);
          border-radius: .25vw;
          padding: .2vw .2vw .2vw .5vw;
          font-family: monospace;
          font-size: clamp(0.75rem, 0.88em, 1.15rem);
          color: var(--color-primary);
          cursor: default;
          transition: border-color 0.15s, background 0.15s;
          max-width: 100%;

          &:hover {
            border-color: var(--color-primary);
            background: var(--color-sidebar-btn-background-hover);
          }

          &.editing {
            padding: .15vw;
            border-color: var(--color-primary);

            .chip-edit-input {
              border: none;
              outline: none;
              background: transparent;
              color: var(--color-primary);
              font-family: monospace;
              font-size: clamp(0.85rem, 1em, 1.3rem);
              padding: .1vw .3vw;
              min-width: 4rem;
              width: auto;
            }
          }

          .chip-text {
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
            user-select: none;
          }

          .chip-remove {
            display: flex;
            align-items: center;
            justify-content: center;
            background: none;
            border: none;
            color: var(--color-data-text);
            font-size: clamp(0.95rem, 1.15em, 1.5rem);
            cursor: pointer;
            padding: 0 .25vw;
            margin-left: .25vw;
            border-radius: .15vw;
            line-height: 1;
            transition: color 0.15s, background 0.15s;
            font-weight: normal;

            &:hover {
              color: #ef4444;
              background: #ef44441a;
            }
          }
        }

        .clear-all-btn {
          background: none;
          border: 1px dashed var(--color-gallery-tag);
          color: var(--color-data-text);
          font-size: clamp(0.6rem, 0.78em, 1rem);
          padding: .2vw .5vw;
          border-radius: .25vw;
          cursor: pointer;
          font-weight: normal;
          transition: color 0.15s, border-color 0.15s;
          white-space: nowrap;

          &:hover {
            color: #ef4444;
            border-color: #ef4444;
          }
        }
      }
    }

    #filter-options {
      display: flex;
      flex-direction: column;
      flex: 1;

      #filter-options-selection {
        @include size(100%, 2.2rem);
        display: flex;
        flex-direction: row;
        border-bottom: 1px solid var(--color-gallery-tag);
        overflow-x: auto;

        scrollbar-width: none;

        &::-webkit-scrollbar {
          display: none;
        }

        .filter-option {
          width: fit-content;
          height: 100%;
          display: flex;
          justify-content: center;
          align-items: center;
          padding: 0 1vw;
          background: var(--color-background);
          border: 1px solid var(--color-gallery-tag);
          border-bottom: none;
          margin-right: .25vw;
          border-radius: .25vw .25vw 0 0;
          cursor: pointer;
          font-size: clamp(0.7rem, 0.85em, 1.1rem);
          color: var(--color-data-text);
          transition: background 0.15s;
          white-space: nowrap;

          &:hover:not(.active) {
            background: var(--color-sidebar-btn-background-hover);
            color: var(--color-primary);
          }

          &.active {
            background: var(--color-sidebar);
            color: var(--color-text);
            font-weight: bold;
            border-bottom: 1px solid var(--color-sidebar) !important;
            margin-bottom: -1px;
            z-index: 2;
          }
        }
      }

      #filter-options-fields {
        flex: 1;
        background: var(--color-sidebar);
        border: 1px solid var(--color-gallery-tag);
        border-top: none;
        border-radius: 0 0 .25vw .25vw;
        padding: 1vw;
        display: flex;
        flex-direction: column;
        box-sizing: border-box;

        .fields-content {
          flex: 1;
          display: flex;
          flex-direction: column;
        }

        .input-group {
          display: flex;
          flex-direction: column;
          gap: .4vw;

          &.row {
            flex-direction: row;
            align-items: flex-end;
            gap: .75vw;
            flex-wrap: wrap;

            .col {
              display: flex;
              flex-direction: column;
              gap: .4vw;
              flex: 1;
              min-width: 0;

              &.flex-2 {
                flex: 2;
              }
            }
          }

          .checkbox-col {
            flex-direction: row !important;
            align-items: center;
            padding-bottom: .4vw;

            input {
              width: auto;
              cursor: pointer;
              margin-right: .35vw;
            }

            label {
              cursor: pointer;
              margin: 0;
            }
          }

          label {
            font-size: clamp(0.65rem, 0.8em, 1.05rem);
            color: var(--color-data-text);
            font-weight: bold;
            white-space: nowrap;
          }

          input[type="text"], input[type="number"], input[type="date"], input[type="month"], select {
            padding: .4vw .6vw;
            border: 1px solid var(--color-gallery-tag);
            border-radius: .2vw;
            color: var(--color-text);
            font-size: clamp(0.8rem, 0.95em, 1.25rem);
            outline: none;
            width: 100%;
            box-sizing: border-box;

            &:focus {
              border-color: var(--color-primary);
            }
          }
        }
      }
    }

    button {
      cursor: pointer;
      border: none;
      border-radius: .25vw;
      transition: background 0.15s;

      &.add-btn {
        background: var(--color-background);
        border: 1px solid var(--color-gallery-tag);
        color: var(--color-text);
        padding: .45vw 1.25vw;
        align-self: flex-end;
        margin-top: 1vw;

        &:hover {
          background: #fff;
        }
      }

      &.apply-btn {
        padding: .6vw 2vw;
        font-size: clamp(0.8rem, 0.95em, 1.25rem);
        box-sizing: border-box;
        border-radius: .25vw;
        border: 2px solid var(--color-primary);
        box-shadow: 0 0 .25vw .005vw #0002;
        cursor: pointer;
        display: flex;
        justify-content: space-evenly;
        align-items: center;
        flex-direction: row;

        &:focus {
          outline: 2px solid var(--color-accent);
          outline-offset: -2px;
        }

        &:hover {
          background: #fff;
        }
      }

      &.save-btn {
        padding: .6vw 2vw;
        font-size: clamp(0.8rem, 0.95em, 1.25rem);
        box-sizing: border-box;
        border-radius: .25vw;
        border: 2px solid #3b82f6;
        box-shadow: 0 0 .25vw .005vw #0002;
        cursor: pointer;
        display: flex;
        justify-content: space-evenly;
        align-items: center;
        flex-direction: row;

        &:focus {
          border: 2px solid #2455a2;
          outline-offset: -2px;
        }

        &:hover {
          background: #fff;
        }
      }
    }

    .actions {
      display: flex;
      justify-content: space-between;
      align-items: center;

      .save-group {
        display: flex;
        align-items: center;
        gap: .5vw;

        input {
          padding: .55vw .6vw;
          border: 1px solid var(--color-gallery-tag);
          border-radius: .25vw;
          background: var(--color-background);
          color: var(--color-text);
          font-size: clamp(0.8rem, 0.95em, 1.25rem);
          outline: none;
          box-sizing: border-box;

          &::placeholder {
            color: var(--color-data-text);
            opacity: 0.6;
          }

          &:focus {
            border-color: #3b82f6;
          }
        }
      }
    }

    input:read-only:focus {
      outline: none;
    }
  }
</style>
