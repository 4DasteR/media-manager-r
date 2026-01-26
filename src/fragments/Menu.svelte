<script lang="ts">
    import '../global.scss'
    import {flipHideSidebarSwitch} from "../stores/hideMenu.svelte";
</script>

<div>
    <div id="logo">
        <button onclick={flipHideSidebarSwitch}>
            <img src="menu.svg" alt="-">
        </button>
    </div>
    <div class="elem">
        <span>MMR</span>
<!--        <div id="search"><input name="filter" type="search" placeholder="$tag:red_hair"></div>-->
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
      background: linear-gradient(to right, var(--color-primary), var(--color-primaryGradient));
      display: flex;
      flex-direction: row;
      position: relative;
      align-items: center;

      span{
        margin-left: 1rem;
        font-size: clamp(1rem, .9vw, 2.2rem);
        font-weight: bold;
        color: var(--color-sidebar)
      }


      /*#search {
        height: 100%;
        width: 17vw;
        position: absolute;
        right: 0;
        display: flex;
        justify-content: center;
        align-content: center;

        input[type="search"] {
          margin-top: .75vw;
          width: 75%;
          height: 50%;
          padding: 0 .25vw;
          box-sizing: border-box;
          font-size: .85vw;
          border-radius: .25vw;
          background: #222;
          color: #ddd;
          outline: none;
          border: none;

          &:hover {
            cursor: pointer;
          }
        }
      }*/
    }

  }
</style>