<script>
    import {handleArrowKeys} from "../stores/controls.js";
    export let index = 0;

    let container;
</script>

<div
    on:keydown={handleArrowKeys(container)}
    bind:this={container}
    tabindex="0"
    selected-index={index}
    class="radio-group"
    {...$$restProps}
>
    <slot />
</div>

<style>
    .radio-group {
        position: relative;
        display: flex;
        flex-direction: column;
        gap: 8px;
        outline: none;
    }
</style>
