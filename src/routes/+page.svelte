<script lang="ts">
    import '../global.scss'
    import Gallery from "./components/Gallery.svelte"
    import Sidebar from "../fragments/Sidebar.svelte";
    import Menu from "../fragments/Menu.svelte"

    import {setupSync} from "../stores/sync.svelte";
    import {getThumbnailsDir} from "../utilities/commands";
    import {settingsState} from "../stores/general.svelte";

    $effect(() => {
        getThumbnailsDir().then(r => {
            if (r.success) settingsState.thumbnailsDir = r.data
        })

        const cleanupPromise = setupSync()

        return () => {
            cleanupPromise.then(cleanupFn => {
                if (cleanupFn) cleanupFn()
            }).catch(console.error)
        }
    })

</script>

<div id="container">
    <div id="menu">
        <Menu/>
    </div>
    <main>
        <Sidebar/>
        <Gallery/>
    </main>
</div>

<style lang="scss">
  #container {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100vh;
    overflow: hidden;
    user-select: none;

    #menu {
      flex: 1;
    }

    main {
      display: flex;
      width: 100%;
      height: calc(100% - min(3vw, 4rem));
      flex-direction: row;
      overflow: hidden;
    }
  }
</style>
