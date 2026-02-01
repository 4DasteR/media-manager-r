<script lang="ts">
    import '../global.scss'
    import {galleryState, isHidden, view} from "../stores/general.svelte.js";

    const resetPage = () => galleryState.pageNum = 1
</script>

<div id="sidebar-wrapper" class:hidden={isHidden()}>
    <div id="sidebar">
        <nav>
            <a href="/" class="sidebar-btn" id="gallery-btn" class:selected={view.isGallery()} onclick={resetPage}>
                <img src="/all.svg" alt="all"/>
            </a>
            <a class="sidebar-btn" id="tags-btn" class:selected={view.isTags()}>
                <img src="/tags.svg" alt="tag"/>
            </a>
            <a class="sidebar-btn" id="settings-btn" class:selected={view.isSettings()}>
                <img src="/settings.svg" alt="set"/>
            </a>
        </nav>
    </div>
</div>

<style lang="scss">
  #sidebar-wrapper {
    width: min(3.4vw, 4rem);
    height: 100%;
    flex-shrink: 0;
    overflow: hidden;
    transition: width 0.2s cubic-bezier(0.4, 0, 0.2, 1),
    box-shadow 0.2s cubic-bezier(0.4, 0, 0.2, 1);
    box-shadow: min(.25vw, .3rem) 0 min(.6vw, .7rem) min(.1vw, .12rem) #00000045;
    position: relative;
    z-index: 10;

    &.hidden {
      width: 0;
      box-shadow: none;

      #sidebar {
        transform: translateX(-100%);
      }
    }

    #sidebar {
      width: 100%;
      height: 100%;
      transform: translateX(0);
      transition: transform 0.2s cubic-bezier(0.4, 0, 0.2, 1);

      $hoverFilter: brightness(0) invert(0.87);

      @keyframes rotate {
        from {
          transform: rotate(0deg)
        }
        to {
          transform: rotate(360deg)
        }
      }

      nav {
        position: relative;
        display: flex;
        flex-direction: column;
        width: 100%;
        height: 100%;
        background: var(--color-sidebar);

        .sidebar-btn {
          display: flex;
          justify-content: center;
          width: min(3.4vw, 4rem);
          height: min(3.4vw, 4rem);
          position: relative;
          cursor: pointer;
          background: transparent;
          border: none;
          transition: background-color 250ms ease-in-out;

          &.selected {
            filter: invert(17%) sepia(86%) saturate(2596%) hue-rotate(345deg) brightness(93%) contrast(90%) !important;

            &:hover {
              background-color: var(--color-sidebar-btn-selected-background-hover);
            }
          }

          &:focus {
            outline: none;
          }

          img {
            margin: auto;
            width: min(2.25vw, 2.65rem);
            height: min(2.25vw, 2.65rem);
            filter: blur(.3px);
            opacity: 1;
            transition: opacity 0.2s cubic-bezier(0.4, 0, 0.2, 1);
          }

          &:hover {
            filter: invert(14%) sepia(91%) saturate(2000%) hue-rotate(15deg) brightness(95%) contrast(100%);
            background-color: var(--color-sidebar-btn-background-hover);
          }
        }

        #tags-btn > img {
          width: min(2.75vw, 3.24rem) !important;
          height: min(2.75vw, 3.24rem) !important;
          transform: translate(min(0.05vw, 0.06rem), 0);
        }

        #settings-btn {
          top: auto;
          position: absolute;
          bottom: 0;

          img {
            filter: blur(.45px) !important;
          }

          &:hover {
            img {
              animation: rotate 3s linear infinite;
            }
          }
        }
      }
    }
  }
</style>