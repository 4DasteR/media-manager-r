<script lang="ts">
    import '../global.scss'
    import {flipHideSidebarSwitch} from "../stores/general.svelte.js";
</script>

<div>
    <div id="logo">
        <button onclick={flipHideSidebarSwitch}>
            <img src="/menu.svg" alt="-">
        </button>
    </div>
    <div class="elem">
        <img src="/favicon.svg" alt="MMR">
    </div>
</div>

<style lang="scss">
  div {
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

      & > button {
        width: 2.25vw;
        height: 2.25vw;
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
      width: calc(100% - 3.4vw);
      max-width: calc(100% - 4rem);
      height: 100%;
      background: linear-gradient(to right, var(--color-primary), var(--color-primary-gradient));
      display: flex;
      flex-direction: row;
      position: relative;
      align-items: center;

      img {
        width: 2.4vw;
        height: 2.4vw;
        margin-left: .25rem;
        font-size: clamp(1rem, .9vw, 2.2rem);
        font-weight: bold;
        color: var(--color-sidebar)
      }
    }
  }
</style>