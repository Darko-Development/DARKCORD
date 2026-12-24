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
    '[class*="bar_c38"]'
].join(", ");

const TITLEBAR_NO_DRAG_SCOPES = [
    `[${TITLEBAR_ATTR}="true"]`,
    '[class*="titleBar_"]',
    '[class*="titleBar-"]',
    '[class*="typeWindows_"]',
    '[class*="typeMacOS_"]',
    '[class*="systemBar_"]',
    '[class*="bar_c38106"]',
    '[class*="bar_c38"]'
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
            selectors.push(`${scope} ${part}`);
        }
    }
    selectors.push(
        '[class*="winButton_"]',
        '[class*="winButton-"]',
        '[class*="winButtons_"]',
        '[class*="winButtons-"]',
        "#darkcord-titlebar-btn",
        ".vc-header-bar-btns button",
        ".vc-header-bar-btns a",
        ".vc-header-bar-btns [role=\"button\"]",
        "#macos-window-controls"
    );
    return selectors.join(",\n");
}

function isMainShellContainer(el: HTMLElement): boolean {
    if (el === document.body || el === document.documentElement || el.id === "app-mount") return true;
    return Boolean(el.querySelector('[class*="chat_"], [class*="guilds_"], [class*="sidebar_"], [class*="layers_"]'));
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
                el.style.setProperty("-webkit-app-region", "drag", "important");
                el.style.setProperty("app-region", "drag", "important");
            }
            if (el.style.pointerEvents === "none") {
                el.style.pointerEvents = "auto";
            }
        }

        const w = window.innerWidth;
        if (w < 200) return;

        const sampleXs = [Math.floor(w * 0.5), Math.floor(w * 0.25), Math.floor(w * 0.75)];
        for (const x of sampleXs) {
            let el = document.elementFromPoint(x, 14) as HTMLElement | null;
            let depth = 0;
            while (el && depth < 10) {
                if (isMainShellContainer(el)) break;
                const rect = el.getBoundingClientRect();
                if (
                    rect.top >= -4 &&
                    rect.top <= 12 &&
                    rect.height >= 18 &&
                    rect.height <= 64 &&
                    rect.width >= w * 0.5
                ) {
                    if (el.getAttribute(TITLEBAR_ATTR) !== "true") {
                        el.setAttribute(TITLEBAR_ATTR, "true");
                    }
                    if ((el.style as any).webkitAppRegion !== "drag") {
                        el.style.setProperty("-webkit-app-region", "drag", "important");
                        el.style.setProperty("app-region", "drag", "important");
                    }
                    if (el.style.pointerEvents === "none") {
                        el.style.pointerEvents = "auto";
                    }
                    break;
                }
                el = el.parentElement;
                depth++;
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
        if (el.closest(STRICT_INTERACTIVE_SELECTOR)) return false;
        const roleEl = el.closest(ROLE_INTERACTIVE_SELECTOR) as HTMLElement | null;
        if (roleEl) {
            const r = roleEl.getBoundingClientRect();
            // Ignore wide accidental role="button" wrappers spanning the middle of maximized/fullscreen headers
            if (r.width <= 260) return false;
        }
        if (el.closest(HEADER_DRAG_ZONE_SELECTOR)) return true;
        // Fallback strip at the very top of the window even if theme renamed/replaced Discord's titlebar classes
        return clientY >= 0 && clientY <= 44;
    };

    const onPointerDown = (e: PointerEvent) => {
        if (e.button !== 0 || e.detail >= 2 || e.ctrlKey || e.altKey || e.metaKey) return;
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
        const el = e.target instanceof Element ? e.target : (e.target instanceof Node ? e.target.parentElement : null);
        // Never double-toggle when native CSS app-region: drag already handles WM_NCHITTEST double-click
        if (el?.closest(HEADER_DRAG_ZONE_SELECTOR)) return;
        if (!isInDraggableHeader(e.target, e.clientY)) return;
        getWinApi()?.toggleMaximize?.();
    };

    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("pointermove", onPointerMove, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("pointercancel", onPointerUp, true);
    window.addEventListener("blur", onPointerUp);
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
/* Explicitly keep Discord's title bar draggable (child drag overrides parent no-drag) */
[${TITLEBAR_ATTR}="true"],
[class*="titleBar_"],
[class*="titleBar-"],
[class*="typeWindows_"],
[class*="typeMacOS_"],
[class*="systemBar_"],
[class*="bar_c38106"],
[class*="bar_c38"],
[${TITLEBAR_ATTR}="true"] > div,
[class*="bar_c38"] > div,
[class*="bar_c38106"] > div,
[class*="titleBar_"] > div,
[class*="leading_c38"],
[class*="title_c38"],
[class*="trailing_c38"],
[${TITLEBAR_ATTR}="true"] div:not([role="button"]):not([role="link"]):not([role="menuitem"]):not([role="tab"]):not(#darkcord-titlebar-btn):not(#macos-window-controls):not(.vc-header-bar-btns),
[class*="bar_c38"] div:not([role="button"]):not([role="link"]):not([role="menuitem"]):not([role="tab"]):not(#darkcord-titlebar-btn):not(#macos-window-controls):not(.vc-header-bar-btns),
[class*="bar_c38"] span,
[class*="title_c38"] span,
[class*="titleBar_"] span,
[class*="bar_c38"] header,
[class*="bar_c38"] nav,
[class*="bar_c38"] section,
[class*="bar_c38"] h1,
[class*="bar_c38"] h2,
[class*="bar_c38"] p,
[class*="titleBar_"] header,
[class*="titleBar_"] h1,
[class*="titleBar_"] h2,
[class*="titleBar_"] p,
[${TITLEBAR_ATTR}="true"] > *,
[class*="bar_c38"] > * {
    -webkit-app-region: drag !important;
    app-region: drag !important;
    pointer-events: auto !important;
}
/* Keep only actual interactive controls inside the title bar clickable */
${buildTitlebarInteractiveSelectors()} {
    -webkit-app-region: no-drag !important;
    app-region: no-drag !important;
    pointer-events: auto !important;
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
        for (const rootSel of ['html', 'body', '#app-mount', '[class*="app_"]', '[class*="appAsidePanelWrapper_"]', '[class*="layers_"]', '[class*="layer_"]', '[class*="base_"]']) {
            for (const rEl of document.querySelectorAll<HTMLElement>(rootSel)) {
                if (rEl.hasAttribute("inert")) rEl.removeAttribute("inert");
                if (rEl.style.pointerEvents === "none") rEl.style.pointerEvents = "auto";
            }
        }
        const hasVisibleDialog = Array.from(document.querySelectorAll<HTMLElement>("[role='dialog'], [aria-modal='true']"))
            .some(d => {
                const dcs = getComputedStyle(d);
                return dcs.display !== "none" && dcs.visibility !== "hidden" && parseFloat(dcs.opacity || "1") > 0.05;
            });
        const fixedEls = document.querySelectorAll<HTMLElement>('body > div, #app-mount > div, [class*="layerContainer_"] > div, [class*="backdrop_"]');
        for (const el of fixedEls) {
            if (hasVisibleDialog && (el.getAttribute("role") === "dialog" || el.querySelector("[role='dialog'], [aria-modal='true']"))) continue;
            const cs = getComputedStyle(el);
            if (cs.position !== "fixed" && cs.position !== "absolute") continue;
            if (cs.pointerEvents === "none") continue;
            const rect = el.getBoundingClientRect();
            const coversViewport = rect.width >= w * 0.85 && rect.height >= h * 0.85;
            if (!coversViewport) continue;
            const op = parseFloat(cs.opacity || "1");
            const isInvisible = op < 0.02 || cs.visibility === "hidden" || (cs.backgroundColor === "rgba(0, 0, 0, 0)" && el.childElementCount === 0);
            const isOrphanBackdrop = !hasVisibleDialog && String(el.className || "").toLowerCase().includes("backdrop");
            if (isInvisible || isOrphanBackdrop) {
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
    window.addEventListener("pointerup", () => {
        window.setTimeout(neutralizeTransparentBlockers, 180);
    }, true);
    window.setInterval(() => {
        if (document.visibilityState === "hidden") return;
        ensureUiClickGuard();
        neutralizeTransparentBlockers();
    }, 1500);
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
