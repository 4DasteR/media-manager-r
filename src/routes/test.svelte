<script>
    // let {content, files} = $props()
    import {convertFileSrc} from '@tauri-apps/api/core';
    import {invoke} from "@tauri-apps/api/core";

    let pageNum = $state(1)
    let files = $state()
    let sett = $state()

    const getFilesByPageNum = async () => {
        files = await invoke('get_files_by_page', {num: pageNum})
    }

    const setl = async () => {
        sett = await invoke('get_settings')
    }

    $effect(() => {
        getFilesByPageNum()
    })

    $effect(() => {
        setl()
    })

</script>

<style lang="scss">
  main {
    display: flex;
    flex-direction: column;
  }
</style>

<main>
    {#if sett}
        <p>{sett.directories}</p>
    {/if}
    <input type="number" min="1" bind:value={pageNum}>
    <ol>
        {#each files as file}
            <!--            <img src={convertFileSrc(file)} alt={file}>-->
            <li>{file}</li>
        {/each}
    </ol>
</main>