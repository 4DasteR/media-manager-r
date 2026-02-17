<script lang="ts">
    import Menu from "../../fragments/Menu.svelte";
    import Sidebar from "../../fragments/Sidebar.svelte";
    import {onMount} from "svelte";
    import {view} from "../../stores/general.svelte";

    onMount(() => {
        view.setContainers()
    })
</script>

<div id="container">
    <div id="menu">
        <Menu/>
    </div>
    <main>
        <Sidebar/>
        <div id="content">
            <div class="containers-controls">
                <span class="container-total">All containers</span>
                <div class="field">
                    <input type="search" placeholder="Search containers...">
                    <button><img src="/assets/search.svg" alt="s"></button>
                </div>
                <div class="field">
                    <input type="text" placeholder="New containers...">
                    <button><img src="/assets/add.svg" alt="+"></button>
                </div>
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

      #content {
        @include flex(column);
        flex: 1;
        box-sizing: border-box;
        padding: .25vw 1vw 1vw 1vw;
        container-type: inline-size;
        container-name: tags;

        .containers-controls {
          @include size(100%, 5vh);
          @include flex(row, flex-start, center);
          padding-left: .5vw;
          gap: 1vw;
          flex-shrink: 0;

          .container-total {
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
      }
    }
  }
</style>