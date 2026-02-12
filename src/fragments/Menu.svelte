<script lang="ts">
    import '../global.scss'
    import {flipHideSidebarSwitch, galleryState, resetFilter, view} from "../stores/general.svelte.js";

    const resetPage = () => {
        if (view.isGallery()) {
            galleryState.pageNum = 1
            resetFilter()
        }
    }
</script>

<div id="menuMain">
    <div id="logo">
        <button onclick={flipHideSidebarSwitch}>
            <img src="/assets/menu.svg" alt="-">
        </button>
    </div>
    <div class="elem">
        <a href="/" onclick={resetPage}><img src="/favicon.svg" alt="MMR"></a>
    </div>
</div>

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  #menuMain {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: row;

    #logo {
      width: 3.4vw;
      max-width: 4rem;
      height: 100%;
      background: var(--color-primary);
      display: flex;
      justify-content: center;
      align-items: center;
      flex-shrink: 0;

      & > button {
        @include size(min(2.25vw, 2.65rem));
        border-radius: 50%;
        padding: .2vw;
        cursor: pointer;
        background: transparent;
        border: none;

        &:focus {
          outline: none;
        }

        &:hover {
          background: #fff5;
        }

        & > img {
          width: 100%;
          height: 100%;
        }
      }
    }

    .elem {
      flex: 1;
      min-width: 0;
      height: 100%;
      background: linear-gradient(to right, var(--color-primary), var(--color-primary-gradient));
      display: flex;
      flex-direction: row;
      position: relative;
      align-items: center;

      a {
        @include size(min(2.4vw, 2.827rem));
        margin-left: .25rem;
        font-size: clamp(1rem, .9vw, 2.2rem);
        font-weight: bold;
        color: var(--color-sidebar);

        img {
          @include size(100%);
        }
      }
    }
  }
</style>