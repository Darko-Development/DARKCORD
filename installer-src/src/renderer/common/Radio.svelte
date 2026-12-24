<script>
    export let group;
    export let value;

    let checkbox;
</script>

<label class="radio-container">
    <input bind:this={checkbox} type="radio" hidden bind:group on:change {value}>
    <div tabindex="-1" class="radio-item" {...$$restProps}>
        <div class="radio-inner">
            <slot name="icon"></slot>
            <slot></slot>
        </div>
    </div>
</label>

<style>
    .radio-container {
        position: relative;
        display: block;
        margin: 0;
    }

    .radio-item {
        display: flex;
        align-items: center;
        border-radius: 11px;
        background: rgba(12, 9, 24, 0.42);
        text-shadow: 0 1px 4px rgba(0, 0, 0, 0.5);
        border: 1px solid rgba(255, 255, 255, 0.14);
        padding: 12px 16px;
        color: var(--text-normal);
        font-weight: 500;
        font-size: 13.5px;
        user-select: none;
        cursor: pointer;
        transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
    }

    .radio-inner {
        display: flex;
        align-items: center;
        position: relative;
        z-index: 1;
    }

    .radio-item:hover {
        color: #fff;
        background: rgba(255, 255, 255, 0.12);
        border-color: rgba(196, 181, 253, 0.42);
    }

    :global(.radio-item svg) {
        width: 18px;
        height: 18px;
        flex: 0 0 18px;
        margin-right: 12px;
    }

    .radio-container input:checked + .radio-item {
        color: #ffffff;
        border-color: rgba(196, 181, 253, 0.72);
        background: rgba(124, 58, 237, 0.36);
        box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22);
    }
</style>
