/*
 * Vencord, a modification for Discord's desktop app
 * Copyright (c) 2022 Vendicated and contributors
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
*/

import { Settings, SettingsStore } from "@api/Settings";
import { createAndAppendStyle } from "@utils/css";
import { ThemeStore } from "@vencord/discord-types";
import { PopoutWindowStore } from "@webpack/common";

import { userStyleRootNode, vencordRootNode } from "./Styles";

let style: HTMLStyleElement;
let themesStyle: HTMLStyleElement;

// Track active online theme <link> elements for non-blocking loading
const onlineThemeLinks = new Map<string, HTMLLinkElement>();

async function toggle(isEnabled: boolean) {
    if (!style) {
        if (isEnabled) {
            style = createAndAppendStyle("vencord-custom-css", userStyleRootNode);
            VencordNative.quickCss.addChangeListener(css => {
                style.textContent = css;
                // At the time of writing this, changing textContent resets the disabled state
                style.disabled = !Settings.useQuickCss;
                updatePopoutWindows();
            });
            style.textContent = await VencordNative.quickCss.get();
        }
    } else
        style.disabled = !isEnabled;
}

/**
 * Collect all active online theme URLs from both sources:
 * - Settings.enabledThemeLinks  (ThemeLibrary plugin)
 * - Settings.themeLinks         (Online Themes tab — manual URLs)
 *
 * Both are merged, deduplicated, and filtered by light/dark preference.
 */
function collectOnlineLinks(activeTheme: "light" | "dark" | undefined): string[] {
    const { enabledThemeLinks, themeLinks } = Settings;

    // Merge both arrays and deduplicate
    const allRawLinks = [...new Set([...enabledThemeLinks, ...themeLinks])];

    return allRawLinks
        .map(rawLink => {
            const match = /^@(light|dark) (.*)/.exec(rawLink);
            if (!match) return rawLink;
            const [, mode, link] = match;
            return mode === activeTheme ? link : null;
        })
        .filter((link): link is string => link !== null && link.trim().length > 0);
}

/**
 * Apply online themes using non-blocking <link rel="stylesheet"> elements
 * instead of synchronous @import, which causes Discord to freeze while
 * waiting for remote CSS to download.
 *
 * Each URL gets its own <link> element created/removed as needed, so
 * toggling a single theme only touches that one element — no full reload.
 */
function applyOnlineThemesNonBlocking(links: string[]) {
    const newSet = new Set(links);

    // Remove links no longer active
    for (const [url, el] of onlineThemeLinks.entries()) {
        if (!newSet.has(url)) {
            el.remove();
            onlineThemeLinks.delete(url);
        }
    }

    // Add new links
    for (const url of links) {
        if (onlineThemeLinks.has(url)) continue;
        const el = document.createElement("link");
        el.rel = "stylesheet";
        el.type = "text/css";
        el.href = url.trim();
        // Append to userStyleRootNode so it lives in our isolated style tree
        el.addEventListener("load", scheduleThemeSafetyCheck);
        userStyleRootNode.appendChild(el);
        onlineThemeLinks.set(url, el);
    }
}

async function initThemes() {
    themesStyle ??= createAndAppendStyle("vencord-themes", userStyleRootNode);

    const { enabledThemes } = Settings;

    const { ThemeStore } = require("@webpack/common/stores") as typeof import("@webpack/common/stores");

    // "darker" and "midnight" both count as dark
    // This function is first called on DOMContentLoaded, so ThemeStore may not have been loaded yet
    const activeTheme = ThemeStore == null
        ? undefined
        : ThemeStore.theme === "light" ? "light" : "dark";

    // --- Online themes: non-blocking <link> approach (no freeze on slow CDN) ---
    const onlineLinks = collectOnlineLinks(activeTheme);
    applyOnlineThemesNonBlocking(onlineLinks);

    // --- Local / desktop themes: @import is fine (vencord:// = local file, instant) ---
    const localImports: string[] = [];

    if (IS_WEB) {
        for (const theme of enabledThemes) {
            const themeData = await VencordNative.themes.getThemeData(theme);
            if (!themeData) continue;
            const blob = new Blob([themeData], { type: "text/css" });
            localImports.push(URL.createObjectURL(blob));
        }
    } else {
        const localThemes = enabledThemes.map(theme => `vencord:///themes/${theme}?v=${Date.now()}`);
        localImports.push(...localThemes);
    }

    themesStyle.textContent = localImports.map(link => `@import url("${link.trim()}");`).join("\n");
    updatePopoutWindows();
}

function applyToPopout(popoutWindow: Window | undefined, key: string) {
    if (!popoutWindow?.document) return;
    // skip game overlay cuz it needs to stay transparent, themes broke it
    if (key === "DISCORD_OutOfProcessOverlay") return;

    const doc = popoutWindow.document;

    doc.querySelector("vencord-root")?.remove();

    doc.documentElement.appendChild(vencordRootNode.cloneNode(true));
}

function updatePopoutWindows() {
    if (!PopoutWindowStore) return;

    for (const key of PopoutWindowStore.getWindowKeys()) {
        applyToPopout(PopoutWindowStore.getWindow(key), key);
    }
}

let safetyTimers: number[] = [];

function scheduleThemeSafetyCheck() {
    for (const id of safetyTimers) clearTimeout(id);
    safetyTimers = [
        window.setTimeout(checkThemeBrokenUI, 800),
        window.setTimeout(checkThemeBrokenUI, 2500),
        window.setTimeout(checkThemeBrokenUI, 5000)
    ];
}

export function emergencyResetThemes(reason: string) {
    try {
        Settings.enabledThemeLinks = [];
        Settings.themeLinks = [];
        Settings.enabledThemes = [];
        if (Settings.useQuickCss) {
            Settings.useQuickCss = false;
        }
        for (const el of onlineThemeLinks.values()) {
            try { el.remove(); } catch {}
        }
        onlineThemeLinks.clear();
        if (themesStyle) themesStyle.textContent = "";
        if (style) {
            style.disabled = true;
        }
        updatePopoutWindows();
        console.warn(`[Darkcord] Disabled all themes (${reason}).`);
    } catch (e) {
        console.error("[Darkcord] Emergency theme reset failed:", e);
    }
}

(window as any).resetDarkcordThemes = () => emergencyResetThemes("manual console call");

function hasAnyActiveTheme() {
    return (
        (Settings.enabledThemeLinks?.length ?? 0) > 0 ||
        (Settings.themeLinks?.length ?? 0) > 0 ||
        (Settings.enabledThemes?.length ?? 0) > 0 ||
        Boolean(Settings.useQuickCss)
    );
}

function isElementBlocking(el: HTMLElement): string | null {
    const cs = getComputedStyle(el);
    const appRegion = (cs.getPropertyValue("-webkit-app-region") || (cs as any).webkitAppRegion || "").trim();
    if (appRegion === "drag") return "app-region: drag";
    if (cs.pointerEvents === "none") return "pointer-events: none";
    if (cs.display === "none") return "display: none";
    if (cs.visibility === "hidden") return "visibility: hidden";
    if (parseFloat(cs.opacity || "1") === 0) return "opacity: 0";
    return null;
}


const UI_CLICK_GUARD_ID = "darkcord-ui-click-guard";
const TITLEBAR_ATTR = "data-darkcord-titlebar";

const KNOWN_TITLEBAR_SELECTOR = [
    '[class*="titleBar_"]',
    '[class*="titleBar-"]',
    '[class*="typeWindows_"]',
    '[class*="typeMacOS_"]',
    '[class*="systemBar_"]',
    '[class*="bar_c38106"]',
    '[class*="bar_c38"]',
    '[class*="bar_3zSH5d"]'
].join(", ");

const TITLEBAR_NO_DRAG_SCOPES = [
    `[${TITLEBAR_ATTR}="true"]`,
    '[class*="titleBar_"]',
    '[class*="titleBar-"]',
    '[class*="typeWindows_"]',
    '[class*="typeMacOS_"]',
    '[class*="systemBar_"]',
    '[class*="bar_c38106"]',
    '[class*="bar_c38"]',
    '[class*="bar_3zSH5d"]'
];

const TITLEBAR_INTERACTIVE_PARTS = [
    "button",
    "a",
    "input",
    "select",
    "textarea",
    '[role="button"]',
    '[role="link"]',
    '[role="menuitem"]',
    '[role="tab"]',
    '[class*="winButton_"]',
    '[class*="winButton-"]',
    '[class*="winButtons_"]',
    '[class*="winButtons-"]',
    "#darkcord-titlebar-btn",
    ".vc-header-bar-btns button",
    ".vc-header-bar-btns a",
    ".vc-header-bar-btns [role=\"button\"]"
];

function buildTitlebarInteractiveSelectors(): string {
    const selectors: string[] = [];
    for (const scope of TITLEBAR_NO_DRAG_SCOPES) {
        for (const part of TITLEBAR_INTERACTIVE_PARTS) {
            selectors.push(`${scope} ${part}`, `${scope} ${part} *`);
        }
    }
    selectors.push(
        '[class*="winButton_"]',
        '[class*="winButton_"] *',
        '[class*="winButton-"]',
        '[class*="winButton-"] *',
        '[class*="winButtons_"]',
        '[class*="winButtons-"]',
        '[class*="toolbar_"] > button',
        '[class*="toolbar_"] > a',
        '[class*="toolbar_"] > [role="button"]',
        '[class*="toolbar_"] > .vc-header-bar-btns',
        "#darkcord-titlebar-btn",
        "#darkcord-titlebar-btn *",
        ".vc-header-bar-btns",
        ".vc-header-bar-btns *",
        "#macos-window-controls",
        "#macos-window-controls *"
    );
    return selectors.join(",\n");
}

function isMainShellContainer(el: HTMLElement): boolean {
    if (el === document.body || el === document.documentElement || el.id === "app-mount") return true;
    if (el.closest('[role="dialog"], [aria-modal="true"], [role="menu"], [class*="popout"], #darko-dual-discord-panel, #darko-extras-overlay')) return true;
    return Boolean(el.querySelector('[class*="chat_"], [class*="guilds_"], [class*="sidebar_"], [class*="layers_"], [role="dialog"], [aria-modal="true"]'));
}

/**
 * Hash-proof dynamic tagger for Discord's top title bar (works across both the
 * main client and --multi-instance profiles even when CSS class hashes change).
 */
function markDiscordTitlebarDraggable() {
    try {
        for (const el of document.querySelectorAll<HTMLElement>(KNOWN_TITLEBAR_SELECTOR)) {
            if (isMainShellContainer(el)) continue;
            if (el.getAttribute(TITLEBAR_ATTR) !== "true") {
                el.setAttribute(TITLEBAR_ATTR, "true");
            }
            if ((el.style as any).webkitAppRegion !== "drag") {
                el.style.setProperty("-webkit-app-region", "drag");
                el.style.setProperty("app-region", "drag");
            }
            if (el.style.pointerEvents === "none") {
                el.style.pointerEvents = "auto";
            }
        }
    } catch {}
}

/**
 * Keeps root UI containers clickable and non-draggable even if a theme or
 * plugin accidentally sets -webkit-app-region: drag or pointer-events: none
 * on html, body, or #app-mount. Never disables the user's themes automatically.
 */

const STRICT_INTERACTIVE_SELECTOR = [
    "button",
    "a",
    "input",
    "select",
    "textarea",
    '[contenteditable="true"]',
    '[class*="winButton_"]',
    '[class*="winButton-"]',
    "#darkcord-titlebar-btn",
    "#macos-window-controls"
].join(", ");

const ROLE_INTERACTIVE_SELECTOR = [
    '[role="button"]',
    '[role="link"]',
    '[role="menuitem"]',
    '[role="tab"]',
    '[role="textbox"]',
    '[role="combobox"]',
    '[role="checkbox"]',
    '[role="switch"]'
].join(", ");

const HEADER_DRAG_ZONE_SELECTOR = [
    `[${TITLEBAR_ATTR}="true"]`,
    '[class*="bar_c38"]',
    '[class*="bar_c38106"]',
    '[class*="bar_3zSH5d"]',
    '[class*="titleBar_"]',
    '[class*="titleBar-"]',
    '[class*="typeWindows_"]',
    '[class*="typeMacOS_"]',
    '[class*="systemBar_"]'
].join(", ");

let _ipcDragInstalled = false;
function installHeaderDragFallback() {
    if (_ipcDragInstalled) return;
    _ipcDragInstalled = true;

    let dragging = false;
    let moved = false;
    let startClientX = 0;
    let startClientY = 0;
    let rafPending = false;

    const getWinApi = () => (window as any).VencordNative?.window;

    const isInDraggableHeader = (target: EventTarget | null, clientY: number): boolean => {
        const el = target instanceof Element ? target : (target instanceof Node ? target.parentElement : null);
        if (!el) return false;
        if (el.closest('[role="dialog"], [aria-modal="true"], [role="menu"], [class*="popout"], #darko-dual-discord-panel, #darko-extras-overlay')) return false;
        if (el.closest('.vc-header-bar-btns')) return false;
        if (el.closest(STRICT_INTERACTIVE_SELECTOR)) return false;
        const roleEl = el.closest(ROLE_INTERACTIVE_SELECTOR) as HTMLElement | null;
        if (roleEl) {
            const r = roleEl.getBoundingClientRect();
            // Ignore wide accidental role="button" wrappers spanning the middle of maximized/fullscreen headers
            if (r.width <= 320) return false;
        }
        if (el.closest(HEADER_DRAG_ZONE_SELECTOR)) return true;
        if (el.closest('[class*="upperContainer_"]') && clientY <= 92) return true;
        // Fallback strip at the very top of the window even if theme renamed/replaced Discord's titlebar classes
        return clientY >= 0 && clientY <= 48;
    };

    const isMaximizedOrFullscreen = () =>
        window.outerWidth >= window.screen.availWidth - 16 && window.outerHeight >= window.screen.availHeight - 16;

    const onPointerDown = (e: PointerEvent) => {
        if (e.button !== 0 || e.detail >= 2 || e.ctrlKey || e.altKey || e.metaKey) return;
        // If native -webkit-app-region: drag works, Windows consumes the click in WM_NCHITTEST and
        // pointerdown never reaches the renderer. Reaching here means native drag missed, so engage fallback.
        if (!isInDraggableHeader(e.target, e.clientY)) return;
        const api = getWinApi();
        if (!api?.startDrag) return;
        dragging = true;
        moved = false;
        startClientX = e.clientX;
        startClientY = e.clientY;
    };

    const onPointerMove = (e: PointerEvent) => {
        if (!dragging) return;
        if ((e.buttons & 1) === 0) {
            dragging = false;
            moved = false;
            getWinApi()?.endDrag?.();
            return;
        }
        const api = getWinApi();
        if (!api?.dragMove) return;
        if (!moved) {
            if (Math.abs(e.clientX - startClientX) + Math.abs(e.clientY - startClientY) < 5) return;
            moved = true;
            api.startDrag?.();
        }
        if (e.cancelable) e.preventDefault();
        if (!rafPending) {
            rafPending = true;
            requestAnimationFrame(() => {
                rafPending = false;
                if (dragging && moved) api.dragMove?.();
            });
        }
    };

    const onPointerUp = () => {
        if (!dragging) return;
        dragging = false;
        if (moved) {
            moved = false;
            getWinApi()?.endDrag?.();
        }
    };

    const onDblClick = (e: MouseEvent) => {
        if (e.button !== 0) return;
        if (!isInDraggableHeader(e.target, e.clientY)) return;
        const el = e.target instanceof Element ? e.target : (e.target instanceof Node ? e.target.parentElement : null);
        if (el && (getComputedStyle(el) as any).webkitAppRegion === "drag") return;
        // Fallback for non-native drag regions only (avoids reversing native SC_MAXIMIZE 3ms later).
        getWinApi()?.toggleMaximize?.();
    };

    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("pointermove", onPointerMove, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("pointercancel", onPointerUp, true);
    window.addEventListener("blur", onPointerUp);
    document.addEventListener("visibilitychange", () => { if (document.hidden) onPointerUp(); });
    window.addEventListener("dblclick", onDblClick, true);
}

function ensureUiClickGuard() {
    try {
        installHeaderDragFallback();
        markDiscordTitlebarDraggable();
        let guard = document.getElementById(UI_CLICK_GUARD_ID) as HTMLStyleElement | null;
        const css = true
            ? `
html, body, #app-mount {
    pointer-events: auto !important;
    visibility: visible !important;
    opacity: 1 !important;
}
/* Keep only the bare Discord title bar draggable (children inherit drag unless marked no-drag) */
[${TITLEBAR_ATTR}="true"],
[class*="titleBar_"],
[class*="titleBar-"],
[class*="typeWindows_"],
[class*="typeMacOS_"],
[class*="systemBar_"],
[class*="bar_c38106"],
[class*="bar_c38"],
[class*="bar_3zSH5d"],
[class*="trailing_3zSH5d"],
[class*="trailing_c38"],
[class*="title_3zSH5d"],
[class*="title_LnjVAX"],
[class*="title_c38"] {
    -webkit-app-region: drag !important;
    app-region: drag !important;
}
/* Keep interactive controls, plugin buttons, modals, menus, and popouts clickable and non-draggable
   WITHOUT forcing pointer-events: auto !important on arbitrary nested descendants (which breaks backdrops & hover). */
${buildTitlebarInteractiveSelectors()},
[role="dialog"], [role="dialog"] *,
[aria-modal="true"], [aria-modal="true"] *,
[role="menu"], [role="menu"] *,
[class*="popout"], [class*="popout"] *,
#darko-dual-discord-panel, #darko-dual-discord-panel *,
#darko-extras-overlay, #darko-extras-overlay * {
    -webkit-app-region: no-drag !important;
    app-region: no-drag !important;
}
`
            : `
html, body, #app-mount {
    pointer-events: auto !important;
    visibility: visible !important;
    opacity: 1 !important;
}
`;
        if (!guard) {
            guard = document.createElement("style");
            guard.id = UI_CLICK_GUARD_ID;
            guard.textContent = css;
            (document.head || document.documentElement).appendChild(guard);
        } else {
            if (guard.textContent !== css) {
                guard.textContent = css;
            }
            if (guard.parentElement && guard.parentElement.lastElementChild !== guard) {
                // Keep guard at the very end of <head> so it always wins specificity/order
                guard.parentElement.appendChild(guard);
            }
        }

        const rootEls = [document.documentElement, document.body, document.getElementById("app-mount")].filter(Boolean) as HTMLElement[];
        for (const el of rootEls) {
            if (el.style.pointerEvents === "none") el.style.pointerEvents = "auto";
            if ((el.style as any).webkitAppRegion === "drag") (el.style as any).webkitAppRegion = "";
        }
    } catch {}
}

let _clickGuardObserverStarted = false;
function neutralizeTransparentBlockers() {
    try {
        const w = window.innerWidth;
        const h = window.innerHeight;
        if (w < 200 || h < 200) return;
        const hasVisibleOverlay = Array.from(
            document.querySelectorAll<HTMLElement>(
                "[role='dialog'], [aria-modal='true'], [role='menu'], [class*='popout'], [class*='standardSidebarView_'], [class*='backdrop_'], [class*='scrim_'], [class*='layer_']:not([class*='baseLayer_'])"
            )
        ).some(d => {
            const dcs = getComputedStyle(d);
            if (dcs.display === "none" || dcs.visibility === "hidden" || parseFloat(dcs.opacity || "1") <= 0.02) {
                return false;
            }
            // Ignore layers that were previously disabled by us when checking if an overlay is genuinely active
            if (dcs.pointerEvents === "none" && d.getAttribute("data-darkcord-neutralized") !== "true") {
                return false;
            }
            const dr = d.getBoundingClientRect();
            return dr.width > 10 && dr.height > 10;
        });

        // Always unlock root containers so stuck inert or pointer-events:none never locks the entire app.
        for (const rootSel of ['html', 'body', '#app-mount']) {
            for (const rEl of document.querySelectorAll<HTMLElement>(rootSel)) {
                if (rEl.hasAttribute("inert")) rEl.removeAttribute("inert");
                if (rEl.style.pointerEvents === "none") rEl.style.pointerEvents = "auto";
            }
        }

        const isEmptyTransparentBlocker = (el: HTMLElement | null): boolean => {
            if (!el || el === document.body || el === document.documentElement || el.id === "app-mount") return false;
            if (el.getAttribute("role") === "dialog" || el.getAttribute("aria-modal") === "true") return false;
            const cs = getComputedStyle(el);
            if (cs.pointerEvents === "none") return false;
            if (cs.position !== "fixed" && cs.position !== "absolute") return false;
            const r = el.getBoundingClientRect();
            if (r.width < w * 0.85 || r.height < h * 0.85) return false;
            const isEmpty = !el.querySelector("button, a, input, select, textarea, [role='dialog'], [aria-modal='true'], [role='menu'], [class*='standardSidebarView_']") && (el.innerText || "").trim() === "";
            const isClear = parseFloat(cs.opacity || "1") < 0.05 || cs.visibility === "hidden" || cs.backgroundColor === "rgba(0, 0, 0, 0)" || cs.backgroundColor === "transparent";
            return isEmpty && isClear;
        };

        if (hasVisibleOverlay) {
            // Sample 5 points across the viewport for an empty transparent full-screen layer blocking clicks.
            let unblockedAny = false;
            const samplePoints = [[w / 2, h / 2], [w * 0.2, h / 2], [w * 0.8, h / 2], [w / 2, h * 0.25], [w / 2, h * 0.75]];
            for (const [px, py] of samplePoints) {
                const topEl = document.elementFromPoint(px, py) as HTMLElement | null;
                if (isEmptyTransparentBlocker(topEl)) {
                    topEl!.setAttribute("data-darkcord-neutralized", "true");
                    topEl!.style.pointerEvents = "none";
                    unblockedAny = true;
                }
            }
            if (unblockedAny) return;
            // Otherwise a real overlay/settings view is open — restore previously neutralized backdrops so click-outside works.
            for (const el of document.querySelectorAll<HTMLElement>('[data-darkcord-neutralized="true"]')) {
                el.removeAttribute("data-darkcord-neutralized");
                if (el.style.pointerEvents === "none") el.style.pointerEvents = "";
            }
            return;
        }

        const fixedEls = document.querySelectorAll<HTMLElement>('body > div, #app-mount > div');
        for (const el of fixedEls) {
            if (el.getAttribute("role") === "dialog" || el.getAttribute("aria-modal") === "true") continue;
            const cs = getComputedStyle(el);
            if (cs.position !== "fixed" && cs.position !== "absolute") continue;
            if (cs.pointerEvents === "none") continue;
            const rect = el.getBoundingClientRect();
            const coversViewport = rect.width >= w * 0.85 && rect.height >= h * 0.85;
            if (!coversViewport) continue;
            const op = parseFloat(cs.opacity || "1");
            const hasInteractiveContent = Boolean(el.querySelector("button, a, input, select, textarea, [role='button'], [role='dialog'], [aria-modal='true']"));
            const isInvisible = (op < 0.02 || cs.visibility === "hidden") && !hasInteractiveContent && (el.innerText || "").trim() === "";
            if (isInvisible) {
                el.setAttribute("data-darkcord-neutralized", "true");
                el.style.pointerEvents = "none";
            }
        }
    } catch {}
}

function startClickGuardObserver() {
    if (_clickGuardObserverStarted) return;
    _clickGuardObserverStarted = true;
    try {
        const head = document.head || document.documentElement;
        if (head && typeof MutationObserver !== "undefined") {
            let scheduled = false;
            const obs = new MutationObserver(() => {
                if (scheduled) return;
                scheduled = true;
                requestAnimationFrame(() => {
                    scheduled = false;
                    const guard = document.getElementById(UI_CLICK_GUARD_ID);
                    if (!guard || head.lastElementChild !== guard) {
                        ensureUiClickGuard();
                    }
                });
            });
            obs.observe(head, { childList: true });
        }
    } catch {}
    // Run fast during initial load (covers FakeDeafenMute multi-client & theme injection races)
    for (const ms of [300, 1000, 2500, 5000]) {
        window.setTimeout(() => {
            ensureUiClickGuard();
            markDiscordTitlebarDraggable();
        }, ms);
    }
    window.addEventListener("keydown", e => {
        if (e.key === "Escape") window.setTimeout(neutralizeTransparentBlockers, 120);
    }, true);
    window.addEventListener("pointerdown", e => {
        try {
            const el = e.target instanceof HTMLElement ? e.target : null;
            if (!el || el === document.body || el === document.documentElement || el.id === "app-mount") return;
            if (el.getAttribute("role") === "dialog" || el.getAttribute("aria-modal") === "true") return;
            const cs = getComputedStyle(el);
            if (cs.position !== "fixed" && cs.position !== "absolute") return;
            const r = el.getBoundingClientRect();
            const isFull = r.width >= window.innerWidth * 0.85 && r.height >= window.innerHeight * 0.85;
            const isEmpty = !el.querySelector("button, a, input, select, textarea, [role='dialog'], [aria-modal='true'], [role='menu'], [class*='standardSidebarView_']") && (el.innerText || "").trim() === "";
            const isClear = parseFloat(cs.opacity || "1") < 0.05 || cs.visibility === "hidden" || cs.backgroundColor === "rgba(0, 0, 0, 0)" || cs.backgroundColor === "transparent";
            if (isFull && isEmpty && isClear) {
                el.setAttribute("data-darkcord-neutralized", "true");
                el.style.pointerEvents = "none";
            }
        } catch {}
    }, true);
    let pointerUpTimer: number | null = null;
    window.addEventListener("pointerup", () => {
        if (pointerUpTimer !== null) return;
        pointerUpTimer = window.setTimeout(() => {
            pointerUpTimer = null;
            neutralizeTransparentBlockers();
        }, 400);
    }, true);
    // Do NOT apply transform hacks to -webkit-app-region: drag bars (promotes a compositor layer that breaks WM_NCHITTEST on Windows).
    window.setInterval(() => {
        if (document.visibilityState === "hidden") return;
        const run = () => {
            if (!document.querySelector(`[${TITLEBAR_ATTR}="true"]`)) {
                markDiscordTitlebarDraggable();
            }
            neutralizeTransparentBlockers();
        };
        if (typeof (window as any).requestIdleCallback === "function") {
            (window as any).requestIdleCallback(run, { timeout: 2000 });
        } else {
            run();
        }
    }, 10000);
}

function checkThemeBrokenUI() {
    ensureUiClickGuard();
    neutralizeTransparentBlockers();
    startClickGuardObserver();
}

window.addEventListener("load", () => {
    installHeaderDragFallback();
    ensureUiClickGuard();
    markDiscordTitlebarDraggable();
}, { once: true });

window.addEventListener("keydown", e => {
    if (e.ctrlKey && e.shiftKey && e.altKey && e.code === "KeyT") {
        e.preventDefault();
        e.stopPropagation();
        emergencyResetThemes("Ctrl+Shift+Alt+T pressed");
    } else if (e.ctrlKey && e.shiftKey && e.altKey && e.code === "KeyR") {
        e.preventDefault();
        e.stopPropagation();
        ensureUiClickGuard();
        neutralizeTransparentBlockers();
        emergencyResetThemes("Ctrl+Shift+Alt+R pressed");
    }
}, true);

document.addEventListener("DOMContentLoaded", () => {
    if (IS_USERSCRIPT) return;

    initThemes();
    checkThemeBrokenUI();
    scheduleThemeSafetyCheck();

    toggle(Settings.useQuickCss);
    SettingsStore.addChangeListener("useQuickCss", v => {
        toggle(v);
        if (v) scheduleThemeSafetyCheck();
    });

    // Listen to ALL theme-related settings so any change triggers a reload & safety check
    SettingsStore.addChangeListener("enabledThemeLinks", () => { initThemes(); scheduleThemeSafetyCheck(); });
    SettingsStore.addChangeListener("themeLinks", () => { initThemes(); scheduleThemeSafetyCheck(); });
    SettingsStore.addChangeListener("enabledThemes", () => { initThemes(); scheduleThemeSafetyCheck(); });

    window.addEventListener("message", event => {
        const { discordPopoutEvent } = event.data || {};
        if (discordPopoutEvent?.type !== "loaded") return;

        applyToPopout(PopoutWindowStore.getWindow(discordPopoutEvent.key), discordPopoutEvent.key);
    });

    if (!IS_WEB) {
        VencordNative.quickCss.addThemeChangeListener(initThemes);
    }
}, { once: true });

export function initQuickCssThemeStore(themeStore: ThemeStore) {
    if (IS_USERSCRIPT) return;

    initThemes();

    let currentTheme = themeStore.theme;
    themeStore.addChangeListener(() => {
        if (currentTheme === themeStore.theme) return;

        currentTheme = themeStore.theme;
        initThemes();
    });
}
