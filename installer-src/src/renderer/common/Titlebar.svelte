<script>
    import {remote} from "electron";
    import quit from "../actions/quit";
    import {onMount} from "svelte";

    export let macButtons;

    const pkgVersion = remote.app.getVersion();
    let displayVersion = pkgVersion;

    onMount(async () => {
        const https = require("https");
        const options = {
            hostname: "", path: "",
            method: "GET",
            rejectUnauthorized: false,
            headers: {"User-Agent": "darkcord-installer"}
        };

        const req = https.request(options, (res) => {
            let data = "";
            res.on("data", chunk => { data += chunk; });
            res.on("end", () => {
                try {
                    const release = JSON.parse(data);
                    if (release && release.tag_name) {
                        displayVersion = release.tag_name.replace(/^v/, "");
                    }
                } catch (_) {}
            });
        });
        req.on("error", () => {});
        req.end();
    });

    function minimize() {
        remote.BrowserWindow.getFocusedWindow().minimize();
    }
</script>

<header class="titlebar {macButtons === true ? "type-mac" : "type-standard"}">
    <div class="window-controls">
        {#if macButtons === true}
            <button tabindex="-1" on:click={quit} id="close" aria-label="Close">
                <svg width="12" height="12" viewBox="0 0 12 12">
                    <path stroke="#4c0000" fill="none" d="M8.5,3.5 L6,6 L3.5,3.5 L6,6 L3.5,8.5 L6,6 L8.5,8.5 L6,6 L8.5,3.5 Z"></path>
                </svg>
            </button>
            <button tabindex="-1" on:click={minimize} id="minimize" aria-label="Minimize">
                <svg width="12" height="12" viewBox="0 0 12 12">
                    <rect fill="#975500" width="6" height="1" x="3" y="5.5" fill-rule="evenodd"></rect>
                </svg>
            </button>
            <button id="maximize" disabled aria-label="Maximize"></button>
        {:else}
            <button tabindex="-1" on:click={minimize} id="minimize" aria-label="Minimize">
                <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20" fill="none">
                    <path d="M2 9.75C2 9.33579 2.33579 9 2.75 9H17.25C17.6642 9 18 9.33579 18 9.75C18 10.1642 17.6642 10.5 17.25 10.5H2.75C2.33579 10.5 2 10.1642 2 9.75Z"/>
                </svg>
            </button>
            <button tabindex="-1" on:click={quit} id="close" aria-label="Close">
                <svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 28 28" fill="none">
                    <path d="M3.52499 3.71761L3.61612 3.61612C4.07173 3.1605 4.79155 3.13013 5.28239 3.52499L5.38388 3.61612L14 12.233L22.6161 3.61612C23.1043 3.12796 23.8957 3.12796 24.3839 3.61612C24.872 4.10427 24.872 4.89573 24.3839 5.38388L15.767 14L24.3839 22.6161C24.8395 23.0717 24.8699 23.7915 24.475 24.2824L24.3839 24.3839C23.9283 24.8395 23.2085 24.8699 22.7176 24.475L22.6161 24.3839L14 15.767L5.38388 24.3839C4.89573 24.872 4.10427 24.872 3.61612 24.3839C3.12796 23.8957 3.12796 23.1043 3.61612 22.6161L12.233 14L3.61612 5.38388C3.1605 4.92827 3.13013 4.20845 3.52499 3.71761L3.61612 3.61612L3.52499 3.71761Z"/>
                </svg>
            </button>
        {/if}
    </div>
</header>

<style>
    .titlebar {
        position: relative;
        z-index: 5;
        height: 34px;
        padding: 0 12px;
        display: flex;
        align-items: center;
        background: transparent;
        -webkit-app-region: drag;
    }

    .window-controls {
        display: flex;
        align-items: center;
        gap: 6px;
        margin-left: auto;
        -webkit-app-region: no-drag;
    }

    .window-controls button {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 0;
        border: none;
        cursor: pointer;
    }

    .type-standard button {
        height: 24px;
        width: 30px;
        border-radius: 7px;
        transition: 140ms ease;
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.08);
        color: var(--text-normal);
    }

    .type-standard button svg {
        width: 10px;
        height: 10px;
        fill: currentColor;
    }

    .type-standard button:hover {
        background: rgba(255, 255, 255, 0.14);
        color: #fff;
    }

    .type-standard button#close:hover {
        background: rgba(244, 63, 94, 0.85);
        border-color: rgba(244, 63, 94, 0.9);
        color: #fff;
    }

    .type-mac {
        justify-content: flex-start;
    }

    .type-mac .window-controls {
        margin-left: 0;
    }

    .type-mac .window-controls button {
        width: 12px;
        height: 12px;
        border-radius: 50%;
    }

    .type-mac button#close { background-color: #ff5f57; }
    .type-mac button#minimize { background-color: #febc2e; }
    .type-mac button#maximize { background-color: rgba(255, 255, 255, 0.18); }
</style>
