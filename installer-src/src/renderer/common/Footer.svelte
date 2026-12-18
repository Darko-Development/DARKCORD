<script>
    const electron = require("electron");

    import Button from "./Button.svelte";
    import ButtonGroup from "./ButtonGroup.svelte";
    import {canGoForward, canGoBack, nextPage, state} from "../stores/navigation";
    import {push, pop, location} from "svelte-spa-router";

    let nextButtonContent = "Next";

    async function goToNext() {
        state.direction = 1;
        if ($nextPage) push($nextPage);
        else electron.remote.app.exit();
    }

    function goBack() {
        state.direction = -1;
        pop();
    }

    $: if ($location.startsWith("/setup/")) {
        const action = $location.slice(7);
        const actionText = action[0].toUpperCase() + action.slice(1);
        nextButtonContent = actionText;
    }
    else {
        nextButtonContent = "Next";
    }

    function navigatePage() {
        if ((event.key === "ArrowRight" && event.ctrlKey) && $canGoForward) {
            goToNext();
        }
        else if ((event.key === "ArrowLeft" && event.ctrlKey) && $canGoBack) {
            goBack();
        }
    }
</script>

<svelte:window on:keydown={navigatePage} />

<footer class="install-footer">
    <ButtonGroup>
        <Button type="secondary" disabled={!$canGoBack} on:click={goBack}>Back</Button>
        <Button type="primary" disabled={!$canGoForward} on:click={goToNext}>{#if $nextPage}{nextButtonContent}{:else}Close{/if}</Button>
    </ButtonGroup>
</footer>

<style>
    .install-footer {
        width: 100%;
        display: flex;
        flex-direction: row;
        align-items: center;
        justify-content: flex-end;
        flex: 0 0 auto;
        margin-top: 16px;
        padding-top: 14px;
        border-top: 1px solid rgba(255, 255, 255, 0.09);
    }
</style>
