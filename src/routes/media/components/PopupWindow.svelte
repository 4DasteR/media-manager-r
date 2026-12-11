<script lang="ts">
    import type {PopupMode} from "../../../constants/types";
    import {onMount} from "svelte";
    import {_, formatPath, fakeProcessing} from "../../../utilities/util";
    import {open} from '@tauri-apps/plugin-dialog'
    import {deleteFile, moveRenameFile} from "../../../utilities/commands";
    import {join} from "@tauri-apps/api/path";
    let {mode = $bindable(), filePath = $bindable(), deleted = $bindable(), visible = $bindable()}: {
        mode: PopupMode,
        filePath?: string | undefined,
        deleted?: boolean
        visible: boolean
    } = $props()

    let popupElement: HTMLDivElement | undefined = $state()

    let pathName: string | undefined = $state()
    let pathDir: string | undefined = $state()
    let pathExt: string | undefined = $state()

    let newName: string | undefined = $state()
    let newDir: string | null = $state(null)

    const display = $derived(visible ? 'flex' : 'none')

    const hidePopup = () => {
        visible = false
    }

    const handleKeydown = (e: KeyboardEvent) => {
        switch (e.key) {
            case 'Escape':
                e.preventDefault()
                visible = false
                break
        }
    }

    const handleSelectDir = async () => {
        const selected = await open({
            directory: true,
            multiple: false,
            defaultPath: pathDir
        });

        if (selected) newDir = selected as string;
    }

    const renameFile = async () => {
        if (!filePath || !newName || !pathDir || !pathExt) return
        const newPathWithNewName = await join(pathDir, `${newName}.${pathExt}`)
        await fakeProcessing(async () => moveRenameFile(filePath!, newPathWithNewName))
        filePath = newPathWithNewName
        hidePopup()
    }

    const moveFile = async () => {
        if (!filePath || !newDir || !pathDir || !pathExt || !pathName) return
        const newPathWithDir = await join(newDir, `${pathName}.${pathExt}`)
        await fakeProcessing(async () => moveRenameFile(filePath!, newPathWithDir))
        filePath = newPathWithDir
        hidePopup()
    }

    const deleteCurrentFile = async () => {
        if (!filePath || deleted) return
        await fakeProcessing(async () => deleteFile(filePath!))
        deleted = true
        hidePopup()
    }

    onMount(() => {
            popupElement?.focus()
            if (filePath) {
                const pathData = formatPath(filePath)
                pathName = pathData.name
                pathDir = pathData.directory
                pathExt = pathData.extension
            }
        }
    )

</script>

{#if mode}
    <div id="popupBackdrop" style:display={display} onclick={hidePopup} role="button" tabindex="0"
         onkeydown={_}></div>
    <div id="popup" class={mode} bind:this={popupElement} style:display={display} onkeydown={handleKeydown}
         role="alertdialog"
         tabindex="-1">
        {#if mode === 'RenameFile' && pathName && pathDir && pathExt}
            <label>Old name<input type="text" bind:value={pathName} disabled></label>
            <label>New name<input type="text" bind:value={newName} placeholder="Some cool new name..."></label>
            <div class="buttons">
                <button onclick={renameFile}><img src="/assets/options/edit.svg" alt="">Rename</button>
                <button onclick={hidePopup}>Cancel</button>
            </div>
        {:else if mode === 'MoveFile' && pathDir}
            <label>Old directory<input type="text" bind:value={pathDir} disabled></label>
            <label>New directory
                <input type="text" class="dirPicker" value={newDir} placeholder="Select destination..." readonly
                       onclick={handleSelectDir}>
            </label>
            <div class="buttons">
                <button onclick={moveFile}><img src="/assets/options/move.svg" alt="">Move file</button>
                <button onclick={hidePopup}>Cancel</button>
            </div>
        {:else if mode === 'DeleteFile'}
            <span>Are you sure you want to delete this file?</span>
            <div class="buttons">
                <button onclick={deleteCurrentFile}><img src="/assets/options/delete.svg" alt="">Delete</button>
                <button onclick={hidePopup}>Cancel</button>
            </div>
        {/if}
    </div>
{/if}

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  #popupBackdrop {
    @include size(100%);
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 999999;
    background: #0005;
  }

  #popup {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 1000000;
    background: var(--color-sidebar);
    @include size(min(25vw, 27rem), min(20vh, 12rem));
    border-radius: .25vw;
    box-shadow: 0 0 .25vw .05vw #0002;
    flex-direction: column;
    padding: 1vw;
    box-sizing: border-box;
    gap: .75vw;
    user-select: none;

    label {
      display: flex;
      flex-direction: column;
      color: var(--color-primary);
      font-weight: 500;

      input[type=text] {
        padding: .25vw;
        box-sizing: border-box;
        font-size: clamp(10px, 1vw, 16px);

        &.dirPicker {
          cursor: pointer;
        }

        &:focus, &.dirPicker:hover {
          outline: 2px solid var(--color-accent);
          outline-offset: -2px;
        }
      }
    }

    .buttons {
      container-type: inline-size;
      container-name: buttons;
      flex: 1;
      display: flex;
      flex-direction: row;
      justify-content: space-evenly;
      align-items: center;

      button {
        @include size(35%, min(70%, 2.2rem));
        font-size: clamp(10px, 1vw, 16px);
        padding: .25vw;
        box-sizing: border-box;
        border-radius: .25vw;
        border: 2px solid var(--color-primary);
        box-shadow: 0 0 .25vw .005vw #0002;
        cursor: pointer;
        display: flex;
        justify-content: space-evenly;
        align-items: center;
        flex-direction: row;

        img {
          @include size(min(1.1vw, 1.1rem));
        }

        &:focus {
          outline: 2px solid var(--color-accent);
          outline-offset: -2px;
        }

        &:hover {
          background: #fff;
        }
      }
    }

    &.RenameFile, &.MoveFile {
      height: min(25vh, 17rem) !important;
    }

    &.DeleteFile {
      height: min(15vh, 9rem) !important;
      font-size: clamp(10px, 1.1vw, 18px);
      text-align: center;

      img {
        width: min(1.3vw, 1.3rem) !important;
        height: min(1.3vw, 1.3rem) !important;
      }

      .buttons > button:first-child {
        background: #e32f1d;
        color: #fff;

        &:hover {
          filter: brightness(0.9);
        }

        img {
          filter: invert(1);
        }
      }
    }
  }
</style>
