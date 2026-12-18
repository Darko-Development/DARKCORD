<script>
    export let value = 0;
    export let max = 100;
    let className;
    export {className as class};
</script>

<div class="progress-bar {className}" {...$$restProps}>
    <div class="progress-fill" style="width: {(value / max) * 100}%;"></div>
</div>

<style>
    @keyframes progressShimmer {
        0% { background-position: 0% 50%; }
        100% { background-position: 200% 50%; }
    }

    .progress-bar {
        width: 100%;
        height: 8px;
        border-radius: 999px;
        overflow: hidden;
        background: rgba(15, 13, 27, 0.85);
        border: 1px solid rgba(167, 139, 250, 0.18);
        box-shadow: inset 0 1px 3px rgba(0, 0, 0, 0.5);
    }

    .progress-fill {
        height: 100%;
        border-radius: 999px;
        overflow: hidden;
        transition: 500ms cubic-bezier(0.22, 1, 0.36, 1) width, 180ms ease background-color;
        transform-origin: left;
        background: linear-gradient(90deg, #7c3aed, #a855f7, #c084fc, #7c3aed);
        background-size: 200% 100%;
        animation: progressShimmer 2.8s linear infinite;
        box-shadow: 0 0 14px rgba(168, 85, 247, 0.65);
    }

    :global(.progress-bar.error .progress-fill) {
        background: linear-gradient(90deg, #e11d48, #f43f5e);
        box-shadow: 0 0 14px rgba(244, 63, 94, 0.6);
        animation: none;
    }

    :global(.progress-bar.success .progress-fill) {
        background: linear-gradient(90deg, #16a34a, #22c55e);
        box-shadow: 0 0 14px rgba(34, 197, 94, 0.6);
        animation: none;
    }
</style>
