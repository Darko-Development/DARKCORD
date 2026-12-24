<script>
    import page from "../transitions/page.js";
    import PageHeader from "../common/PageHeader.svelte";
    import Multiselect from "../common/Multiselect.svelte";
    import {canGoBack, canGoForward, nextPage} from "../stores/navigation";
    import {action, platforms, paths} from "../stores/installation";
    import {platforms as platformLabels, validatePath, getBrowsePath} from "../actions/paths";
    import {remote} from "electron";
    import getStatic from "../getstatic";

    const isWindows = process.platform === "win32";
    const showPhoenix = isWindows && $action === "install";

    function hasSelection() {
        return Object.values($platforms).some(function (r) { return r; });
    }

    if (hasSelection()) canGoForward.set(true);
    else canGoForward.set(false);
    canGoBack.set(true);
    nextPage.set(`/${$action}`);

    function updateInstallButtonState() {
        if (hasSelection()) canGoForward.set(true);
        else canGoForward.set(false);
    }

    function change({target}) {
        platforms.update(s => {
            s[target.value] = target.checked;
            return s;
        });
        updateInstallButtonState();
    }

    function togglePhoenix({target}) {
        if (!isWindows || $action !== "install") return;
        const checked = Boolean(target.checked);
        paths.update(obj => {
            obj.phoenix = checked ? "phoenix/project-phoenix-main/install.bat" : "";
            return obj;
        });
        platforms.update(s => {
            s.phoenix = checked;
            return s;
        });
        updateInstallButtonState();
    }

    async function click(event) {
        const platform = event.detail;
        const result = await remote.dialog.showOpenDialog(remote.getCurrentWindow(), {
            title: `Browsing to ${platformLabels[platform]}`,
            defaultPath: getBrowsePath(platform),
            properties: ["openDirectory", "treatPackageAsDirectory"]
        });
        if (result.canceled || !result.filePaths[0]) return;

        const resourcesPath = validatePath(platform, result.filePaths[0]);
        paths.update(obj => {
            obj[platform] = resourcesPath;
            return obj;
        });
        platforms.update(obj => {
            obj[platform] = Boolean(resourcesPath);
            return obj;
        });
        updateInstallButtonState();
    }
</script>

<section class="page" in:page out:page="{{out: true}}">
    <PageHeader>
        <svg slot="icon" xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none">
            <path d="M17.75 3C19.5449 3 21 4.45507 21 6.25V12.0218C20.5368 11.7253 20.0335 11.4858 19.5 11.3135V8.5H4.5V17.75C4.5 18.7165 5.2835 19.5 6.25 19.5H11.3135C11.4858 20.0335 11.7253 20.5368 12.0218 21H6.25C4.45507 21 3 19.5449 3 17.75V6.25C3 4.45507 4.45507 3 6.25 3H17.75ZM17.75 4.5H6.25C5.2835 4.5 4.5 5.2835 4.5 6.25V7H19.5V6.25C19.5 5.2835 18.7165 4.5 17.75 4.5Z"/>
            <path d="M23 17.5C23 20.5376 20.5376 23 17.5 23C14.4624 23 12 20.5376 12 17.5C12 14.4624 14.4624 12 17.5 12C20.5376 12 23 14.4624 23 17.5ZM20.8536 15.1464C20.6583 14.9512 20.3417 14.9512 20.1464 15.1464L16.5 18.7929L14.8536 17.1464C14.6583 16.9512 14.3417 16.9512 14.1464 17.1464C13.9512 17.3417 13.9512 17.6583 14.1464 17.8536L16.1464 19.8536C16.3417 20.0488 16.6583 20.0488 16.8536 19.8536L20.8536 15.8536C21.0488 15.6583 21.0488 15.3417 20.8536 15.1464Z"/>
        </svg>
        Choose Discord Versions
    </PageHeader>

    {#each Object.entries(platformLabels) as [channel, label]}
        <Multiselect
            on:change={change}
            on:click={click}
            description={$paths[channel] || "Not Found"}
            value={channel}
            checked={$paths[channel] && $platforms[channel]}
            disabled={!$paths[channel]}
        >
            <img src={getStatic(`images/${channel}.png`)} slot="icon" alt="Platform Icon" />
            {label}
        </Multiselect>
    {/each}

    <label class="phoenix-container">
        <input
            type="checkbox"
            hidden
            disabled={!showPhoenix}
            checked={showPhoenix && Boolean($platforms.phoenix)}
            on:change={togglePhoenix}
            value="phoenix"
        />
        <div class="phoenix-card" class:disabled={!showPhoenix}>
            <div class="phoenix-icon">
                <img src={getStatic("images/phoenix.png")} alt="Discord Phoenix Icon" />
            </div>
            <div class="phoenix-content">
                <h5>
                    Discord Phoenix
                    <span class="phoenix-tag">Windows only</span>
                </h5>
                <span class="phoenix-sub">
                    {showPhoenix ? "Bundled Phoenix build (runs install.bat with live logs)" : "Available on Windows Install mode"}
                </span>
            </div>
        </div>
    </label>
</section>

<style>
    .phoenix-container {
        display: block;
        margin: 0;
    }

    .phoenix-card {
        display: flex;
        align-items: center;
        border-radius: 3px;
        background-color: var(--bg3);
        padding: 12px;
        user-select: none;
        box-shadow: 0 4px 8px rgba(0, 0, 0, 0.1);
        cursor: pointer;
        transition: 100ms ease;
        position: relative;
        overflow: hidden;
    }

    .phoenix-card.disabled {
        background-color: var(--bg2-alt);
        cursor: not-allowed;
        opacity: 0.72;
    }

    .phoenix-container input:checked + .phoenix-card {
        background-color: var(--accent);
    }

    .phoenix-card:not(.disabled):hover .phoenix-content h5,
    .phoenix-card:not(.disabled):hover .phoenix-sub {
        color: var(--text-light);
    }

    .phoenix-container input:checked + .phoenix-card .phoenix-content h5,
    .phoenix-container input:checked + .phoenix-card .phoenix-sub,
    .phoenix-container input:checked + .phoenix-card .phoenix-tag {
        color: #fff;
    }

    .phoenix-icon {
        flex: 0 0 auto;
        display: flex;
        align-items: center;
        justify-content: center;
    }

    .phoenix-icon img {
        width: 32px;
        height: 32px;
    }

    .phoenix-content {
        display: flex;
        flex-direction: column;
        margin: 0 10px;
        overflow: hidden;
        flex: 1 1 auto;
    }

    .phoenix-content h5 {
        display: flex;
        align-items: center;
        gap: 6px;
        color: var(--text-normal);
        font-weight: 600;
        font-size: 13px;
        margin: 0;
        line-height: normal;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .phoenix-tag {
        font-size: 9px;
        font-weight: 500;
        color: var(--text-muted);
        opacity: 0.85;
        letter-spacing: 0.2px;
        text-transform: uppercase;
    }

    .phoenix-sub {
        color: var(--text-muted);
        font-size: 12px;
        font-weight: 400;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }
</style>