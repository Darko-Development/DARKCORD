<script>
    export let type = "secondary";

    const types = ["primary", "secondary"];
</script>

<button
    class="button {types.includes(type) ? `type-${type}` : "type-secondary"}"
    type="button"
    on:keypress
    on:click|preventDefault|stopPropagation
    {...$$restProps}
>
    <span>
        <slot></slot>
    </span>
</button>

<style>
    .button {
        width: auto;
        border: none;
        display: flex;
        align-items: center;
        justify-content: center;
        text-decoration: none;
        transition: all 180ms cubic-bezier(0.22, 1, 0.36, 1);
        cursor: pointer;
        padding: 0 22px;
        height: 38px;
        white-space: nowrap;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0.02em;
        border-radius: 10px;
    }

    .button[disabled] {
        opacity: 0.38;
        pointer-events: none;
    }

    .button span {
        max-width: 100%;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .button.type-primary {
        border: 1px solid rgba(233, 213, 255, 0.34);
        background: linear-gradient(135deg, rgba(124, 58, 237, 0.92), rgba(168, 85, 247, 0.92));
        color: #ffffff;
        box-shadow: 0 6px 20px rgba(139, 92, 246, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.25);
    }

    .button.type-primary:hover {
        transform: translateY(-1px);
        box-shadow: 0 8px 26px rgba(139, 92, 246, 0.58), inset 0 1px 0 rgba(255, 255, 255, 0.32);
        filter: brightness(1.06);
    }

    .button.type-secondary {
        background: rgba(255, 255, 255, 0.07);
        border: 1px solid rgba(255, 255, 255, 0.14);
        color: var(--text-normal);
        backdrop-filter: blur(10px);
    }

    .button.type-secondary:hover {
        background: rgba(255, 255, 255, 0.13);
        border-color: rgba(196, 181, 253, 0.42);
        color: #fff;
        transform: translateY(-1px);
    }
</style>
