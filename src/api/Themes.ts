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

/**
 * Keeps root UI containers clickable and non-draggable even if a theme or
 * plugin accidentally sets -webkit-app-region: drag or pointer-events: none
 * on html, body, or #app-mount. Never disables the user's themes automatically.
 */
function ensureUiClickGuard() {
    try {
        let guard = document.getElementById(UI_CLICK_GUARD_ID) as HTMLStyleElement | null;
        const css = `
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
            if ((el.style as any).webkitAppRegion === "drag") (el.style as any).webkitAppRegion = "no-drag";
        }
    } catch {}
}

let _clickGuardObserverStarted = false;
function neutralizeTransparentBlockers() {
    try {
        const w = window.innerWidth;
        const h = window.innerHeight;
        if (w < 200 || h < 200) return;
        const fixedEls = document.querySelectorAll<HTMLElement>("body > div, #app-mount > div");
        for (const el of fixedEls) {
            if (el.getAttribute("role") === "dialog" || el.querySelector("[role='dialog']")) continue;
            const cs = getComputedStyle(el);
            if (cs.position !== "fixed") continue;
            if (cs.pointerEvents === "none") continue;
            const rect = el.getBoundingClientRect();
            const coversViewport = rect.width >= w * 0.9 && rect.height >= h * 0.9;
            if (!coversViewport) continue;
            const isFullyTransparent = parseFloat(cs.opacity || "1") === 0 || (cs.backgroundColor === "rgba(0, 0, 0, 0)" && el.childElementCount === 0);
            if (isFullyTransparent) {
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
    window.setInterval(() => {
        if (document.visibilityState === "hidden") return;
        ensureUiClickGuard();
        neutralizeTransparentBlockers();
    }, 10000);
}

function checkThemeBrokenUI() {
    ensureUiClickGuard();
    neutralizeTransparentBlockers();
    startClickGuardObserver();
}

window.addEventListener("keydown", e => {
    if (e.ctrlKey && e.shiftKey && e.altKey && e.code === "KeyT") {
        e.preventDefault();
        e.stopPropagation();
        emergencyResetThemes("Ctrl+Shift+Alt+T pressed");
    }
}, true);

document.addEventListener("DOMContentLoaded", () => {
    if (IS_USERSCRIPT) return;

    initThemes();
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
