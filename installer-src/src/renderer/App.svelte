<script>
    import "focus-visible";
    import {onMount} from "svelte";
    import {location} from "svelte-spa-router";

    import Titlebar from "./common/Titlebar.svelte";
    import Footer from "./common/Footer.svelte";
    import SocialLinks from "./common/SocialLinks.svelte";
    import Router from "svelte-spa-router";
    import routes from "./routes";

    let canvas;

    const OWNER_ID = "1562110903434879088";
    const OWNER_CACHE_KEY = "darkcord_owner_profile_v1";
    let ownerName = "Darko";
    let ownerHandle = "";
    let ownerAvatar = "";

    // Instantly restore cached profile so PFP appears immediately on startup
    try {
        const cachedRaw = window.localStorage.getItem(OWNER_CACHE_KEY);
        if (cachedRaw) {
            const cached = JSON.parse(cachedRaw);
            if (cached && cached.name) ownerName = cached.name;
            if (cached && cached.handle) ownerHandle = cached.handle;
            if (cached && cached.avatar) ownerAvatar = cached.avatar;
        }
    } catch (e) {}

    const steps = [
        { id: 1, title: "License" },
        { id: 2, title: "Mode" },
        { id: 3, title: "Client" },
        { id: 4, title: "Install" }
    ];

    function getStepIndex(loc) {
        if (!loc || loc === "/") return 1;
        if (loc === "/actions") return 2;
        if (loc.startsWith("/setup/")) return 3;
        if (
            loc.startsWith("/install") ||
            loc.startsWith("/repair") ||
            loc.startsWith("/uninstall") ||
            loc.startsWith("/uninject_thirdparty") ||
            loc.startsWith("/sync_plugins")
        ) return 4;
        return 0;
    }

    $: activeStep = getStepIndex($location);

    function httpGet(url, redirects) {
        if (redirects === undefined) redirects = 4;
        return new Promise(function (resolve, reject) {
            try {
                const mod = url.startsWith("http://") ? require("http") : require("https");
                const req = mod.get(url, {
                    headers: {
                        "User-Agent": "DarkcordInstaller/1.3.0",
                        "Accept": "*/*"
                    }
                }, function (res) {
                    const code = res.statusCode || 0;
                    if (code >= 300 && code < 400 && res.headers.location && redirects > 0) {
                        const nextUrl = res.headers.location.startsWith("http")
                            ? res.headers.location
                            : new URL(res.headers.location, url).toString();
                        res.resume();
                        httpGet(nextUrl, redirects - 1).then(resolve, reject);
                        return;
                    }
                    if (code < 200 || code >= 300) {
                        res.resume();
                        reject(new Error("HTTP " + code));
                        return;
                    }
                    const chunks = [];
                    res.on("data", function (c) { chunks.push(c); });
                    res.on("end", function () {
                        resolve({
                            buffer: Buffer.concat(chunks),
                            contentType: (res.headers["content-type"] || "").split(";")[0].trim()
                        });
                    });
                });
                req.on("error", reject);
                req.setTimeout(3500, function () {
                    req.abort();
                    reject(new Error("timeout"));
                });
            } catch (err) {
                reject(err);
            }
        });
    }

    async function getJson(url) {
        try {
            const res = await httpGet(url, 4);
            return JSON.parse(res.buffer.toString("utf8"));
        } catch (err) {
            try {
                const fres = await fetch(url);
                if (!fres.ok) return null;
                return await fres.json();
            } catch (e2) {
                return null;
            }
        }
    }

    async function loadAvatarDataUrl(url) {
        if (!url) return "";
        try {
            const res = await httpGet(url, 4);
            if (res && res.buffer && res.buffer.length > 0) {
                const mime = res.contentType && res.contentType.indexOf("image/") === 0
                    ? res.contentType
                    : (url.indexOf(".gif") !== -1 ? "image/gif" : "image/png");
                return "data:" + mime + ";base64," + res.buffer.toString("base64");
            }
        } catch (err) {}
        return url;
    }

    function cdnAvatar(hash) {
        if (!hash) return "";
        const h = String(hash);
        const ext = h.indexOf("a_") === 0 ? "gif" : "png";
        return "https://cdn.discordapp.com/avatars/" + OWNER_ID + "/" + h + "." + ext + "?size=128";
    }

    async function queryDiscordLookup() {
        const d = await getJson("https://discordlookup.mesalytic.moe/v1/user/" + OWNER_ID);
        if (!d) return null;
        let avatarUrl = "";
        if (d.avatar && d.avatar.id) avatarUrl = cdnAvatar(d.avatar.id);
        else if (d.avatar && d.avatar.link) avatarUrl = d.avatar.link + (d.avatar.link.indexOf("?") === -1 ? "?size=128" : "");
        return {
            name: d.global_name || d.username || "",
            handle: d.username ? "@" + d.username : "",
            avatarUrl: avatarUrl
        };
    }

    async function queryJapi() {
        const d = await getJson("https://japi.rest/discord/v1/user/" + OWNER_ID);
        const u = d && d.data ? d.data : null;
        if (!u) return null;
        let avatarUrl = "";
        if (u.avatar) avatarUrl = cdnAvatar(u.avatar);
        else if (u.avatarURL) avatarUrl = u.avatarURL + (u.avatarURL.indexOf("?") === -1 ? "?size=128" : "");
        return {
            name: u.global_name || u.username || "",
            handle: u.username ? "@" + u.username : "",
            avatarUrl: avatarUrl
        };
    }

    async function queryLanyard() {
        const d = await getJson("https://api.lanyard.rest/v1/users/" + OWNER_ID);
        const u = d && d.data ? d.data.discord_user : null;
        if (!u) return null;
        return {
            name: u.global_name || u.display_name || u.username || "",
            handle: u.username ? "@" + u.username : "",
            avatarUrl: u.avatar ? cdnAvatar(u.avatar) : ""
        };
    }

    function saveOwnerCache(name, handle, avatar) {
        try {
            window.localStorage.setItem(OWNER_CACHE_KEY, JSON.stringify({
                name: name,
                handle: handle,
                avatar: avatar
            }));
        } catch (e) {}
    }

    async function fetchOwnerProfile() {
        let appliedAvatar = false;
        let bestName = ownerName;
        let bestHandle = ownerHandle;

        const handleResult = async function (res) {
            if (!res) return;
            if (res.name && bestName === "Darko") {
                bestName = res.name;
                ownerName = res.name;
            }
            if (res.handle && !bestHandle) {
                bestHandle = res.handle;
                ownerHandle = res.handle;
            }
            if (res.avatarUrl && !appliedAvatar) {
                appliedAvatar = true;
                const dataUrl = await loadAvatarDataUrl(res.avatarUrl);
                if (dataUrl) {
                    ownerAvatar = dataUrl;
                    if (res.name) {
                        bestName = res.name;
                        ownerName = res.name;
                    }
                    if (res.handle) {
                        bestHandle = res.handle;
                        ownerHandle = res.handle;
                    }
                    saveOwnerCache(bestName, bestHandle, dataUrl);
                } else {
                    appliedAvatar = false;
                }
            }
        };

        await Promise.all([
            queryDiscordLookup().then(handleResult),
            queryJapi().then(handleResult),
            queryLanyard().then(handleResult)
        ]);
    }

    onMount(() => {
        fetchOwnerProfile();

        const ctx = canvas.getContext("2d");
        const resize = () => {
            canvas.width = canvas.offsetWidth || 840;
            canvas.height = canvas.offsetHeight || 540;
        };
        resize();
        window.addEventListener("resize", resize);

        const stars = [];
        const MAX = 16;

        function randomStar() {
            const angle = Math.random() * Math.PI * 0.22 + Math.PI * 0.12;
            const speed = Math.random() * 2.0 + 0.9;
            return {
                x: Math.random() * canvas.width,
                y: Math.random() * canvas.height * 0.65,
                len: Math.random() * 80 + 45,
                speed,
                dx: Math.cos(angle) * speed,
                dy: Math.sin(angle) * speed,
                opacity: Math.random() * 0.55 + 0.4,
                life: 0,
                maxLife: Math.floor(Math.random() * 100 + 60)
            };
        }

        let raf;
        function draw() {
            ctx.clearRect(0, 0, canvas.width, canvas.height);
            if (stars.length < MAX && Math.random() < 0.04) {
                stars.push(randomStar());
            }

            for (let i = stars.length - 1; i >= 0; i--) {
                const s = stars[i];
                const t = s.life / s.maxLife;
                const alpha = s.opacity * Math.sin(t * Math.PI);

                const x2 = s.x - s.dx * (s.len / s.speed);
                const y2 = s.y - s.dy * (s.len / s.speed);

                const grad = ctx.createLinearGradient(x2, y2, s.x, s.y);
                grad.addColorStop(0, "rgba(168, 85, 247, 0)");
                grad.addColorStop(1, `rgba(233, 213, 255, ${alpha})`);

                ctx.beginPath();
                ctx.moveTo(x2, y2);
                ctx.lineTo(s.x, s.y);
                ctx.strokeStyle = grad;
                ctx.lineWidth = 1.6;
                ctx.stroke();

                s.x += s.dx;
                s.y += s.dy;
                s.life++;

                if (s.life >= s.maxLife) stars.splice(i, 1);
            }

            raf = requestAnimationFrame(draw);
        }

        draw();
        return () => {
            cancelAnimationFrame(raf);
            window.removeEventListener("resize", resize);
        };
    });
</script>

<div class="main-window platform-{process.platform || "win32"}">
    <div class="slime-bg" aria-hidden="true"></div>
    <div class="ambient-glow" aria-hidden="true"></div>
    <canvas bind:this={canvas} class="star-canvas" aria-hidden="true"></canvas>

    <Titlebar macButtons={process.platform === "darwin"} />

    <div class="shell">
        <aside class="sidebar">
            <div class="brand">
                <div class="brand-name">DARKCORD</div>
            </div>

            <nav class="step-rail" aria-label="Setup steps">
                {#each steps as step}
                    <div
                        class="step-item"
                        class:active={activeStep === step.id}
                        class:done={activeStep > step.id}
                    >
                        <div class="step-num">
                            {#if activeStep > step.id}
                                <svg width="10" height="10" viewBox="0 0 16 16" fill="none">
                                    <path d="M3 8.5L6.5 12L13 4.5" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>
                                </svg>
                            {:else}
                                {step.id}
                            {/if}
                        </div>
                        <div class="step-title">{step.title}</div>
                    </div>
                {/each}
            </nav>

            <div class="sidebar-bottom">
                <div class="owner-card">
                    {#if ownerAvatar}
                        <img class="owner-avatar" src={ownerAvatar} alt={ownerName} on:error={() => { ownerAvatar = ""; }} />
                    {:else}
                        <div class="owner-avatar owner-fallback">{ownerName ? ownerName.charAt(0).toUpperCase() : "D"}</div>
                    {/if}
                    <div class="owner-meta">
                        <div class="owner-name">{ownerName}</div>
                        {#if ownerHandle}
                            <div class="owner-handle">{ownerHandle}</div>
                        {/if}
                    </div>
                </div>
                <SocialLinks />
            </div>
        </aside>

        <main class="content-pane">
            <div class="sections">
                <Router {routes} />
            </div>
            <Footer />
        </main>
    </div>
</div>

<style>
    @import url("https://rsms.me/inter/inter.css");

    :global([data-focus-visible-added]) {
        box-shadow: 0 0 0 3px var(--accent-faded) !important;
    }

    :root {
        --bg1: #07060d;
        --bg2: #0d0a1a;
        --bg2-alt: #120d26;
        --bg3: rgba(255, 255, 255, 0.06);
        --bg3-alt: rgba(255, 255, 255, 0.11);
        --bg4: rgba(255, 255, 255, 0.16);

        --text-light: #ffffff;
        --text-normal: #ece8f8;
        --text-muted: #b0a8cb;
        --text-link: #c4b5fd;

        --accent: #8b5cf6;
        --accent-2: #c084fc;
        --accent-hover: #7c3aed;
        --accent-faded: rgba(139, 92, 246, 0.45);

        --danger: #f43f5e;
        --danger-hover: #e11d48;
        --danger-faded: rgba(244, 63, 94, 0.4);
    }

    :global(html),
    :global(body),
    :global(#app) {
        overflow: hidden;
        margin: 0;
        height: 100%;
        width: 100%;
        background: var(--bg1);
    }

    :global(*),
    :global(*::after),
    :global(*::before) {
        box-sizing: border-box;
        -webkit-user-drag: none;
        font-family: "Inter", "Segoe UI", system-ui, sans-serif;
        user-select: none;
        outline: none;
    }

    :global(a) {
        color: var(--text-link);
        text-decoration: none;
    }

    :global(::selection) {
        background-color: var(--accent-faded);
        color: #fff;
    }

    :global(::-webkit-scrollbar) {
        width: 5px;
        height: 5px;
    }

    :global(::-webkit-scrollbar-thumb) {
        background-color: rgba(255, 255, 255, 0.22);
        border-radius: 999px;
    }

    :global(::-webkit-scrollbar-thumb:hover) {
        background-color: rgba(255, 255, 255, 0.36);
    }

    :global(::-webkit-scrollbar-corner) {
        display: none;
    }

    @keyframes slimeFloat {
        0%   { opacity: 0.94; }
        50%  { opacity: 1; }
        100% { opacity: 0.94; }
    }

    @keyframes glowPulse {
        0%   { opacity: 0.14; }
        50%  { opacity: 0.26; }
        100% { opacity: 0.14; }
    }

    .main-window {
        position: relative;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        width: 100%;
        height: 100%;
        word-break: break-word;
        background: #07060d;
        border: 1px solid rgba(255, 255, 255, 0.14);
    }

    .main-window.platform-darwin {
        border: none;
    }

    .slime-bg {
        position: absolute;
        inset: 0;
        background-image: var(--background);
        background-size: cover;
        background-position: center;
        background-repeat: no-repeat;
        opacity: 1;
        animation: slimeFloat 8s ease-in-out infinite;
        pointer-events: none;
        z-index: 0;
    }

    .ambient-glow {
        position: absolute;
        inset: 0;
        background:
            radial-gradient(circle at 22% 80%, rgba(139, 92, 246, 0.16), transparent 46%),
            radial-gradient(circle at 80% 18%, rgba(192, 132, 252, 0.12), transparent 45%);
        animation: glowPulse 9s ease-in-out infinite;
        pointer-events: none;
        z-index: 0;
    }

    .star-canvas {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        pointer-events: none;
        z-index: 1;
    }

    .shell {
        position: relative;
        z-index: 2;
        isolation: isolate;
        flex: 1;
        display: flex;
        gap: 14px;
        padding: 4px 16px 16px;
        min-height: 0;
    }

    /* Left Smoked Glass Sidebar */
    .sidebar {
        width: 212px;
        flex: 0 0 212px;
        display: flex;
        flex-direction: column;
        padding: 22px 16px 16px;
        border-radius: 16px;
        background: rgba(6, 4, 14, 0.24);
        border: 1px solid rgba(255, 255, 255, 0.18);
        box-shadow:
            0 8px 20px rgba(0, 0, 0, 0.28),
            inset 0 1px 0 rgba(255, 255, 255, 0.18);
    }

    .brand {
        padding: 0 6px 18px;
        border-bottom: 1px solid rgba(255, 255, 255, 0.1);
        margin-bottom: 18px;
    }

    .brand-name {
        font-size: 23px;
        font-weight: 800;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        background: linear-gradient(90deg, #ffffff 0%, #ffffff 62%, #e9d5ff 78%, #7e22ce 94%, #4c1d95 100%);
        -webkit-background-clip: text;
        background-clip: text;
        -webkit-text-fill-color: transparent;
        line-height: 1.05;
        filter: drop-shadow(0 2px 10px rgba(0, 0, 0, 0.72));
    }

    .step-rail {
        display: flex;
        flex-direction: column;
        gap: 8px;
        flex: 1;
    }

    .step-item {
        display: flex;
        align-items: center;
        gap: 11px;
        padding: 10px 11px;
        border-radius: 10px;
        border: 1px solid transparent;
        transition: all 160ms ease;
        opacity: 0.62;
    }

    .step-item.done {
        opacity: 0.9;
    }

    .step-item.active {
        opacity: 1;
        background: rgba(139, 92, 246, 0.28);
        border-color: rgba(216, 180, 254, 0.45);
        box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25), inset 0 1px 0 rgba(255, 255, 255, 0.18);
    }

    .step-num {
        width: 24px;
        height: 24px;
        flex: 0 0 24px;
        border-radius: 8px;
        display: flex;
        align-items: center;
        justify-content: center;
        font-size: 11px;
        font-weight: 700;
        color: #f3effc;
        background: rgba(255, 255, 255, 0.1);
        border: 1px solid rgba(255, 255, 255, 0.16);
    }

    .step-item.active .step-num {
        color: #fff;
        background: linear-gradient(135deg, #7c3aed, #a855f7);
        border-color: rgba(233, 213, 255, 0.55);
    }

    .step-item.done .step-num {
        color: #fff;
        background: rgba(139, 92, 246, 0.5);
        border-color: rgba(216, 180, 254, 0.45);
    }

    .step-title {
        font-size: 12.5px;
        font-weight: 800;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        background: linear-gradient(90deg, #ffffff 0%, #ffffff 55%, #e9d5ff 74%, #7e22ce 93%, #4c1d95 100%);
        -webkit-background-clip: text;
        background-clip: text;
        -webkit-text-fill-color: transparent;
        filter: drop-shadow(0 1px 6px rgba(0, 0, 0, 0.85));
    }

    .sidebar-bottom {
        padding-top: 12px;
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
    }

    .owner-card {
        display: flex;
        align-items: center;
        gap: 9px;
        min-width: 0;
        flex: 1;
    }

    .owner-avatar {
        width: 32px;
        height: 32px;
        flex: 0 0 32px;
        border-radius: 999px;
        object-fit: cover;
        border: 1.5px solid rgba(216, 180, 254, 0.5);
        box-shadow: 0 2px 10px rgba(0, 0, 0, 0.45);
    }

    .owner-fallback {
        display: flex;
        align-items: center;
        justify-content: center;
        background: rgba(139, 92, 246, 0.45);
        color: #fff;
        font-size: 13px;
        font-weight: 700;
    }

    .owner-meta {
        min-width: 0;
    }

    .owner-name {
        font-size: 12.5px;
        font-weight: 700;
        color: #fff;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        text-shadow: 0 1px 4px rgba(0, 0, 0, 0.6);
    }

    .owner-handle {
        font-size: 10.5px;
        color: var(--text-muted);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        text-shadow: 0 1px 4px rgba(0, 0, 0, 0.6);
    }

    /* Right Smoked Glass Content Panel */
    .content-pane {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        padding: 24px 26px 16px;
        border-radius: 16px;
        background: rgba(6, 4, 14, 0.14);
        border: 1px solid rgba(255, 255, 255, 0.16);
        box-shadow:
            0 8px 20px rgba(0, 0, 0, 0.28),
            inset 0 1px 0 rgba(255, 255, 255, 0.18);
    }

    .sections {
        flex: 1 1 auto;
        overflow: hidden;
        position: relative;
        min-height: 0;
    }

    :global(.page) {
        flex: 1 1 auto;
        overflow: visible;
        display: flex;
        flex-direction: column;
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
    }
</style>
