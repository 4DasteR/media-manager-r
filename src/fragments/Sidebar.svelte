<script lang="ts">
    import '../global.scss'
    import {galleryState, resetFilter, settingsState, sidebar, view} from "../stores/general.svelte";

    const resetPage = () => {
        if (view.isGallery) {
            galleryState.pageNum = 1
            resetFilter()
        }
    }
</script>

<div id="sidebar-wrapper" class:hidden={sidebar.isHidden}>
    <div id="sidebar">
        <nav>
            <a href="/" class="sidebar-btn" id="gallery-btn" class:selected={view.isGallery} onclick={resetPage}>
                <img src="/assets/sidebar/all.svg" alt="all"/>
            </a>
            <a href="/tags" class="sidebar-btn" id="tags-btn" class:selected={view.isTags}>
                <img src="/assets/sidebar/tags.svg" alt="tag"/>
            </a>
            <a href="/containers" class="sidebar-btn" id="containers-btn" class:selected={view.isContainers}>
                <img src="/assets/sidebar/containers.svg" alt="container"/>
            </a>
            <button class="sidebar-btn" id="settings-btn" class:selected={settingsState.isOpened} onclick={settingsState.toggle}>
                <img src="/assets/sidebar/settings.svg" alt="set"/>
            </button>
        </nav>
    </div>
</div>

<style lang="scss">
  @mixin size($width, $height: $width) {
    width: $width;
    height: $height;
  }

  @mixin size-important($width, $height: $width) {
    width: $width !important;
    height: $height !important;
  }

  #sidebar-wrapper {
    @include size(min(3.4vw, 4rem), 100%);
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
      @include size(100%);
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
        @include size(100%);
        background: var(--color-sidebar);

        .sidebar-btn {
          display: flex;
          justify-content: center;
          @include size(min(3.4vw, 4rem));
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
            @include size(min(2.25vw, 2.65rem));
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
          @include size-important(min(2.75vw, 3.24rem));
          transform: translate(min(0.05vw, 0.06rem), 0);
        }

        #containers-btn > img {
          @include size-important(min(2.15vw, 2.53rem));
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