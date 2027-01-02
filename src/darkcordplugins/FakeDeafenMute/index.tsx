import { isAntiMoveDecoEnabled, setAntiMoveDecoEnabled, toggleAntiMoveDeco } from "../antiMoveDeco";
/*
 * Darko's Fake Deafen & Mute — based on gastrophobic's implementation
 * WebSocket hook approach: server sees you muted, you still hear/speak
 * + Follow in VC (right-click user → Follow in VC)
 */

import { Logger } from "@utils/Logger";
import definePlugin, { OptionType, PluginNative } from "@utils/types";
import { definePluginSettings } from "@api/Settings";
import { findGroupChildrenByChildId } from "@api/ContextMenu";
import { addMemberListDecorator, removeMemberListDecorator } from "@api/MemberListDecorators";
import { addMessageDecoration, removeMessageDecoration } from "@api/MessageDecorations";
import ErrorBoundary from "@components/ErrorBoundary";
import { findByPropsLazy } from "@webpack";
import { ChannelStore, FluxDispatcher, GuildStore, Menu, PermissionsBits, PermissionStore, React, SelectedChannelStore, showToast, UserStore, useStateFromStores, VoiceStateStore } from "@webpack/common";


function isValidHexColor(value: string) {
    return /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(String(value).trim());
}

function normalizeHexColor(value: unknown, fallback = "#FFFFFF") {
    const raw = String(value ?? "").trim();
    if (/^#[0-9a-f]{3}$/i.test(raw)) {
        return `#${raw.slice(1).split("").map(part => part + part).join("")}`.toUpperCase();
    }
    return /^#[0-9a-f]{6}$/i.test(raw) ? raw.toUpperCase() : fallback;
}

let legacyArrowStylesCleaned = false;
function applyActiveControlColors() {
    const body = document.body;
    if (!body) return;

    // Clean up inline arrow styles left by earlier builds once per renderer.
    if (!legacyArrowStylesCleaned) {
        document.querySelectorAll<HTMLElement>('[data-darko-related-arrow-painted="true"]').forEach(node => {
            node.style.removeProperty("color");
            node.style.removeProperty("background-color");
            node.querySelectorAll<SVGElement>("svg, svg *").forEach(part => {
                part.style.removeProperty("fill");
                part.style.removeProperty("stroke");
            });
            delete node.dataset.darkoRelatedArrowPainted;
        });
        legacyArrowStylesCleaned = true;
    }

    const fakeMuteColor = normalizeHexColor(pluginSettings.store.fakeMuteColor);
    const fakeDeafenColor = normalizeHexColor(pluginSettings.store.fakeDeafenColor);
    const realMuteColor = normalizeHexColor(pluginSettings.store.realMuteColor);
    const realDeafenColor = normalizeHexColor(pluginSettings.store.realDeafenColor);

    body.style.setProperty("--darko-fake-mute-active-color", fakeMuteColor);
    body.style.setProperty("--darko-fake-deafen-active-color", fakeDeafenColor);
    body.style.setProperty("--darko-real-mute-active-color", realMuteColor);
    body.style.setProperty("--darko-real-deafen-active-color", realDeafenColor);

    // Only clear inline styles that this plugin previously applied. This avoids
    // accidentally stripping Discord's own inline styling while a control is idle.
    const paint = (button: HTMLButtonElement | null, color: string, active: boolean) => {
        if (!button) return;
        if (active) {
            button.dataset.darkoColorPainted = "true";
            button.style.setProperty("--darko-active-color", color);
            button.style.setProperty("color", color, "important");
            button.style.setProperty("border-color", color, "important");
            button.style.setProperty("background-color", `${color}18`, "important");
            button.querySelectorAll<SVGElement>("svg, svg *").forEach(icon => {
                icon.style.setProperty("color", color, "important");
                icon.style.setProperty("fill", "currentColor", "important");
                icon.style.setProperty("stroke", "currentColor", "important");
            });
        } else if (button.dataset.darkoColorPainted === "true") {
            button.style.removeProperty("--darko-active-color");
            button.style.removeProperty("color");
            button.style.removeProperty("border-color");
            button.style.removeProperty("background-color");
            button.querySelectorAll<SVGElement>("svg, svg *").forEach(icon => {
                icon.style.removeProperty("color");
                icon.style.removeProperty("fill");
                icon.style.removeProperty("stroke");
            });
            delete button.dataset.darkoColorPainted;
        }
    };

    const paintAdjacentArrow = (button: HTMLButtonElement | null, _color: string, active: boolean, kind: "mute" | "deafen") => {
        const className = `darko-real-${kind}-arrow-active`;
        const clearAll = () => document.querySelectorAll<HTMLElement>(`.${className}`).forEach(node => node.classList.remove(className));
        if (!active) { clearAll(); return; }
        const parent = button?.parentElement;
        if (!button || !parent) { clearAll(); return; }
        const candidates = Array.from(parent.children).filter((node): node is HTMLElement => {
            if (!(node instanceof HTMLElement) || node === button || !node.querySelector("svg")) return false;
            const hint = `${node.className || ""} ${node.getAttribute("aria-label") || ""} ${node.getAttribute("title") || ""}`;
            return /arrow|caret|chevron|dropdown|device|input|output|audio|options|menu/i.test(hint)
                || node.hasAttribute("aria-haspopup") || node.hasAttribute("aria-expanded");
        });
        clearAll();
        if (!candidates.length) return;
        // Only tint an identifiable dropdown/device control adjacent to the
        // corresponding real button; never infer from every arbitrary sibling.
        const target = candidates[0];
        target.classList.add(className);
    };

    const fakeMuteButton = document.getElementById("darko-btn-mute") as HTMLButtonElement | null;
    const fakeDeafenButton = document.getElementById("darko-btn-deaf") as HTMLButtonElement | null;
    const fakeMuteActive = body.getAttribute("data-vc-fakemute") === "1" || fakeMuteButton?.getAttribute("aria-checked") === "true";
    const fakeDeafenActive = body.getAttribute("data-vc-fakedeafen") === "1" || fakeDeafenButton?.getAttribute("aria-checked") === "true";
    paint(fakeMuteButton, fakeMuteColor, fakeMuteActive);
    paint(fakeDeafenButton, fakeDeafenColor, fakeDeafenActive);

    // Native Discord controls use their own state, never the fake-state flags.
    const realMuteButton = qButton("Unmute") ?? qButton("Mute");
    const realDeafenButton = qButton("Undeafen") ?? qButton("Deafen");
    const realMuteActive = !!realMuteButton && (realMuteButton.getAttribute("aria-label") === "Unmute"
        || realMuteButton.getAttribute("aria-checked") === "true"
        || realMuteButton.getAttribute("aria-pressed") === "true");
    const realDeafenActive = !!realDeafenButton && (realDeafenButton.getAttribute("aria-label") === "Undeafen"
        || realDeafenButton.getAttribute("aria-checked") === "true"
        || realDeafenButton.getAttribute("aria-pressed") === "true");
    paint(realMuteButton, realMuteColor, realMuteActive);
    paint(realDeafenButton, realDeafenColor, realDeafenActive);
    // Discord renders the small device/dropdown chevron beside some voice
    // controls as a sibling element, not part of the button SVG itself.
    paintAdjacentArrow(realMuteButton, realMuteColor, realMuteActive, "mute");
    paintAdjacentArrow(realDeafenButton, realDeafenColor, realDeafenActive, "deafen");
}

const pluginSettings = definePluginSettings({
    enableContextMenuExtras: {
        type: OptionType.BOOLEAN,
        displayName: "Enable Extra's replacement menu",
        description: "Moves Fake Mute, Fake Deafen, Discord Accounts, and Follow in VC into Extra's. The three standalone toolbar buttons are hidden while this is enabled.",
        default: true,
        onChange: syncExtrasToolbarVisibility,
    },
    fakeMuteColor: {
        type: OptionType.STRING,
        displayName: "Fake Mute active color",
        description: "Hex color used while Fake Mute is active (for example #FF4040).",
        placeholder: "#FFFFFF",
        default: "#FFFFFF",
        isValid: isValidHexColor,
        onChange: applyActiveControlColors,
    },
    fakeDeafenColor: {
        type: OptionType.STRING,
        displayName: "Fake Deafen active color",
        description: "Hex color used while Fake Deafen is active (for example #4080FF).",
        placeholder: "#FFFFFF",
        default: "#FFFFFF",
        isValid: isValidHexColor,
        onChange: applyActiveControlColors,
    },
    realMuteColor: {
        type: OptionType.STRING,
        displayName: "Real Mute active color",
        description: "Hex color used when Discord's actual microphone is muted (for example #FF4040).",
        placeholder: "#ED4245",
        default: "#ED4245",
        isValid: isValidHexColor,
        onChange: applyActiveControlColors,
    },
    realDeafenColor: {
        type: OptionType.STRING,
        displayName: "Real Deafen active color",
        description: "Hex color used when Discord's actual deafen control is on (for example #FF4040).",
        placeholder: "#ED4245",
        default: "#ED4245",
        isValid: isValidHexColor,
        onChange: applyActiveControlColors,
    },
    enableVoiceBadges: {
        type: OptionType.BOOLEAN,
        displayName: "Enable voice activity badges",
        description: "Show a badge next to users who are currently in a voice channel.",
        default: false,
    },
    voiceBadgeColor: {
        type: OptionType.STRING,
        displayName: "Voice activity badge color",
        description: "Hex color for the voice activity badge (for example #5865F2).",
        placeholder: "#5865F2",
        default: "#5865F2",
        isValid: isValidHexColor,
    },
    voiceBadgeEmoji: {
        type: OptionType.STRING,
        displayName: "Voice activity badge emoji",
        description: "Paste or type any emoji or text to display on the voice activity badge.",
        placeholder: "🔊",
        default: "🔊",
    },
    enableMusicNotifications: {
        type: OptionType.BOOLEAN,
        displayName: "Enable Music Notifications",
        description: "Show the Music Notifications option in user right-click menus and play each enabled user's saved song when they message you.",
        default: false,
        onChange: (value: boolean) => {
            if (value) {
                if (DualDiscordNative && typeof DualDiscordNative.warmMusicPlayer === "function") {
                    void DualDiscordNative.warmMusicPlayer();
                }
            } else {
                stopMusicNotificationPlayback();
        cleanupVoiceThumbar();
            }
        },
    },
});

const DualDiscordNative = (VencordNative.pluginHelpers["Darkos Utility Plugin"] ?? VencordNative.pluginHelpers.FakeDeafenMute) as PluginNative<typeof import("./native")>;

const VoiceActions = findByPropsLazy("selectVoiceChannel", "selectChannel");
const VoiceActionsFallback = findByPropsLazy("selectVoiceChannel");
const VoiceStateStoreFallback = findByPropsLazy("getVoiceStateForUser");
const VoiceStateStoreFallback2 = findByPropsLazy("getVoiceStatesForChannel", "getCurrentClientVoiceChannelId");

type Kind = "mute" | "deafen";

const log = (t: string) => new Logger("Darkos Utility Plugin", "#ffffff").debug(t);
let nativeToastBroken = true;
let fallbackToastTimer: ReturnType<typeof setTimeout> | null = null;
function safeToast(opts: { text: string; variant?: "default" | "success" | "critical" }) {
    if (!nativeToastBroken) {
        try {
            showToast(opts);
            return;
        } catch {
            nativeToastBroken = true;
        }
    }
    try {
        let el = document.getElementById("darko-fallback-toast");
        if (!el) {
            el = document.createElement("div");
            el.id = "darko-fallback-toast";
            Object.assign(el.style, {
                position: "fixed", bottom: "24px", left: "50%", transform: "translateX(-50%)",
                zIndex: "100003", maxWidth: "min(440px, calc(100vw - 32px))",
                padding: "9px 14px", borderRadius: "9px",
                fontFamily: "var(--font-primary, Arial, sans-serif)",
                fontSize: "12px", fontWeight: "650", textAlign: "center",
                boxShadow: "0 12px 32px rgba(0,0,0,.55)", pointerEvents: "none"
            });
            document.body?.appendChild(el);
        }
        const palette = opts.variant === "critical"
            ? { bg: "#26181a", border: "#7f2f33", fg: "#fecaca" }
            : opts.variant === "success"
                ? { bg: "#17241c", border: "#2f6b45", fg: "#bbf7d0" }
                : { bg: "#17191d", border: "#3a3d43", fg: "#f2f3f5" };
        el.style.background = palette.bg;
        el.style.border = `1px solid ${palette.border}`;
        el.style.color = palette.fg;
        el.textContent = opts.text;
        if (fallbackToastTimer) clearTimeout(fallbackToastTimer);
        fallbackToastTimer = setTimeout(() => { document.getElementById("darko-fallback-toast")?.remove(); }, 2600);
    } catch { }
}
const sleep = (ms: number) => new Promise<void>(r => setTimeout(r, ms));
const qButton = (l: "Mute" | "Unmute" | "Deafen" | "Undeafen") =>
    document.querySelector<HTMLButtonElement>(`button[aria-label="${l}"]`);
const isChecked = (btn: HTMLButtonElement | null) => btn ? btn.getAttribute("aria-checked") === "true" : null;
const clickIf = async (btn: HTMLButtonElement | null) => (btn ? (btn.click(), await sleep(60), true) : false);

let sfxDepth = 0;
let origPlay: HTMLMediaElement["play"] | null = null;
async function withSilentUI<T>(fn: () => Promise<T> | T): Promise<T> {
    if (++sfxDepth === 1) {
        origPlay = (HTMLMediaElement.prototype as any).play;
        (HTMLMediaElement.prototype as any).play = function () { try { return Promise.resolve(); } catch { return; } };
        document.body.setAttribute("data-vc-suppress-sfx", "1");
    }
    try { await sleep(5); return await fn(); }
    finally {
        await sleep(5);
        if (--sfxDepth === 0) {
            if (origPlay) (HTMLMediaElement.prototype as any).play = origPlay;
            origPlay = null;
            document.body.removeAttribute("data-vc-suppress-sfx");
        }
    }
}

let fake = { mute: false, deafen: false };
let fakeMuteBeforeDeafen = false;
let wsHookInstalled = false;
let origWS: WebSocket["send"];
let prevVc: string | null = null;
let unsubSelected: (() => void) | null = null;
let ctxObs: MutationObserver | null = null;
let defObs: MutationObserver | null = null;
let btnObs: MutationObserver | null = null;
let tplOuterHTML: string | null = null;
let styleEl: HTMLStyleElement | null = null;

function setBodyFlags() {
    ensureStyle();
    const b = document.body;
    fake.mute ? b.setAttribute("data-vc-fakemute", "1") : b.removeAttribute("data-vc-fakemute");
    fake.deafen ? b.setAttribute("data-vc-fakedeafen", "1") : b.removeAttribute("data-vc-fakedeafen");
    applyActiveControlColors();
    scheduleVoiceThumbarSync(50);
}

function ensureStyle() {
    if (styleEl) return;
    styleEl = document.createElement("style");
    styleEl.id = "vc-fake-mute-deafen-style";
    styleEl.textContent = `
#darko-btn-mute[aria-checked="true"] {
    color: var(--darko-fake-mute-active-color, #FFFFFF) !important;
    border-color: var(--darko-fake-mute-active-color, #FFFFFF) !important;
    background-color: color-mix(in srgb, var(--darko-fake-mute-active-color, #FFFFFF) 10%, transparent) !important;
    filter: none !important;
}
#darko-btn-deaf[aria-checked="true"] {
    color: var(--darko-fake-deafen-active-color, #FFFFFF) !important;
    border-color: var(--darko-fake-deafen-active-color, #FFFFFF) !important;
    background-color: color-mix(in srgb, var(--darko-fake-deafen-active-color, #FFFFFF) 10%, transparent) !important;
    filter: none !important;
}
#darko-btn-mute[aria-checked="true"] svg,
#darko-btn-mute[aria-checked="true"] svg *,
#darko-btn-deaf[aria-checked="true"] svg,
#darko-btn-deaf[aria-checked="true"] svg * {
    color: inherit !important;
    fill: currentColor !important;
    stroke: currentColor !important;
}
button[aria-label="Unmute"],
button[aria-label="Mute"][aria-checked="true"],
button[aria-label="Mute"][aria-pressed="true"] {
    color: var(--darko-real-mute-active-color, #ED4245) !important;
    border-color: var(--darko-real-mute-active-color, #ED4245) !important;
    background-color: color-mix(in srgb, var(--darko-real-mute-active-color, #ED4245) 10%, transparent) !important;
}
button[aria-label="Undeafen"],
button[aria-label="Deafen"][aria-checked="true"],
button[aria-label="Deafen"][aria-pressed="true"] {
    color: var(--darko-real-deafen-active-color, #ED4245) !important;
    border-color: var(--darko-real-deafen-active-color, #ED4245) !important;
    background-color: color-mix(in srgb, var(--darko-real-deafen-active-color, #ED4245) 10%, transparent) !important;
}
button[aria-label="Unmute"] svg, button[aria-label="Unmute"] svg *,
button[aria-label="Mute"][aria-checked="true"] svg, button[aria-label="Mute"][aria-checked="true"] svg *,
button[aria-label="Mute"][aria-pressed="true"] svg, button[aria-label="Mute"][aria-pressed="true"] svg * {
    color: inherit !important;
    fill: currentColor !important;
    stroke: currentColor !important;
}
button[aria-label="Undeafen"] svg, button[aria-label="Undeafen"] svg *,
button[aria-label="Deafen"][aria-checked="true"] svg, button[aria-label="Deafen"][aria-checked="true"] svg *,
button[aria-label="Deafen"][aria-pressed="true"] svg, button[aria-label="Deafen"][aria-pressed="true"] svg * {
    color: inherit !important;
    fill: currentColor !important;
    stroke: currentColor !important;
}
.darko-real-mute-arrow-active {
    color: var(--darko-real-mute-active-color, #ED4245) !important;
    border-color: var(--darko-real-mute-active-color, #ED4245) !important;
    background-color: color-mix(in srgb, var(--darko-real-mute-active-color, #ED4245) 12%, transparent) !important;
}
.darko-real-mute-arrow-active svg, .darko-real-mute-arrow-active svg * {
    color: inherit !important; fill: currentColor !important; stroke: currentColor !important;
}
.darko-real-deafen-arrow-active {
    color: var(--darko-real-deafen-active-color, #ED4245) !important;
    border-color: var(--darko-real-deafen-active-color, #ED4245) !important;
    background-color: color-mix(in srgb, var(--darko-real-deafen-active-color, #ED4245) 12%, transparent) !important;
}
.darko-real-deafen-arrow-active svg, .darko-real-deafen-arrow-active svg * {
    color: inherit !important; fill: currentColor !important; stroke: currentColor !important;
}
.vc-menu-hoverable.item_c1e9c4.labelContainer_c1e9c4.colorDefault_c1e9c4 { border-radius: 4px; cursor: pointer; }
.vc-menu-hoverable.item_c1e9c4.labelContainer_c1e9c4.colorDefault_c1e9c4:hover { background: var(--background-modifier-hover); }
.vc-menu-hoverable.item_c1e9c4.labelContainer_c1e9c4.colorDefault_c1e9c4:active { background: var(--background-modifier-active); }
body[data-vc-suppress-sfx="1"] button[aria-label="Mute"],
body[data-vc-suppress-sfx="1"] button[aria-label="Unmute"],
body[data-vc-suppress-sfx="1"] button[aria-label="Deafen"],
body[data-vc-suppress-sfx="1"] button[aria-label="Undeafen"] { transition: none !important; animation: none !important; }
#darko-btn-mute, #darko-btn-deaf {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    color: #d6d6d6;
    opacity: .72;
    filter: grayscale(1);
    transition: opacity .15s, color .15s, border-color .15s;
    cursor: pointer;
}
#darko-btn-mute svg, #darko-btn-deaf svg {
    display: block;
    width: 16px !important;
    height: 16px !important;
    min-width: 16px;
    pointer-events: none;
}
#darko-btn-mute:hover, #darko-btn-deaf:hover { opacity: 1; color: #fff; }

/* Compact four-square launcher and centered, well-proportioned monochrome account manager. */
#darko-btn-dual-discord {
    display: inline-flex !important; align-items: center !important; justify-content: center !important;
    flex: 0 0 36px !important; width: 36px !important; min-width: 36px !important;
    height: 36px !important; min-height: 36px !important; padding: 0 !important; margin: 0 4px !important;
    border: 0 !important; border-radius: 8px !important; background: transparent !important;
    color: var(--interactive-normal, #b9bbbe) !important; box-shadow: none !important;
    cursor: pointer !important; opacity: .92; transition: background .14s ease, color .14s ease, opacity .14s ease !important;
}
#darko-btn-dual-discord:hover, #darko-btn-dual-discord[aria-expanded="true"] {
    color: var(--header-primary, #fff) !important; background: var(--background-modifier-hover, rgba(255,255,255,.1)) !important; opacity: 1;
}
#darko-btn-dual-discord:focus-visible { outline: 2px solid var(--text-link, #fff) !important; outline-offset: 2px; }
#darko-btn-dual-discord svg { width: 22px !important; height: 22px !important; display: block; pointer-events: none; }
#darko-dual-discord-panel {
    position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%);
    z-index: 100000; box-sizing: border-box;
    width: min(470px, calc(100vw - 32px));
    max-height: min(620px, calc(100vh - 32px));
    display: flex; flex-direction: column; overflow: hidden;
    padding: 18px; gap: 12px; color: #f2f2f2; background: rgba(12,12,14,.985);
    border: 1px solid rgba(255,255,255,.2); border-radius: 13px;
    box-shadow: 0 22px 64px rgba(0,0,0,.78), 0 4px 14px rgba(0,0,0,.55);
    font-family: var(--font-primary, inherit); font-size: 13px; line-height: 1.45;
}
#darko-dual-discord-panel * { box-sizing: border-box; }
#darko-dual-discord-panel .darko-dual-header { display:flex; align-items:center; gap:12px; padding-bottom:12px; border-bottom:1px solid rgba(255,255,255,.13); }
#darko-dual-discord-panel .darko-dual-mark { display:grid; place-items:center; flex:0 0 38px; width:38px; height:38px; border:1px solid #555; border-radius:8px; color:#fff; }
#darko-dual-discord-panel .darko-dual-mark svg { width:20px; height:20px; display:block; }
#darko-dual-discord-panel .darko-dual-heading { min-width:0; flex:1; display:flex; flex-direction:column; gap:3px; }
#darko-dual-discord-panel .darko-dual-heading strong { color:#fff; font-size:13px; letter-spacing:.12em; font-weight:700; }
#darko-dual-discord-panel .darko-dual-heading span, #darko-dual-discord-panel .darko-dual-footer { color:#9a9da3; font-size:10px; letter-spacing:.08em; }
#darko-dual-discord-panel .darko-dual-close { flex:0 0 32px; width:32px; height:32px; border:1px solid #444; border-radius:7px; color:#ddd; background:#1b1d22; font-size:20px; line-height:1; cursor:pointer; }
#darko-dual-discord-panel .darko-dual-close:hover { background:#2a2d34; color:#fff; }
#darko-dual-discord-panel .darko-dual-section-head { display:flex; justify-content:space-between; align-items:center; color:#aeb2b8; font-size:10px; font-weight:700; letter-spacing:.12em; }
#darko-dual-discord-panel .darko-dual-count { color:#eee; font-variant-numeric:tabular-nums; }
#darko-dual-discord-panel .darko-dual-create-row { display:flex; gap:8px; min-width:0; }
#darko-dual-discord-panel .darko-dual-input { min-width:0; flex:1; height:36px; padding:0 11px; border:1px solid #42454c; border-radius:6px; outline:none; background:#181a1f; color:#fff; font-family:inherit; font-size:13px; }
#darko-dual-discord-panel .darko-dual-input:focus { border-color:#b5b8c0; }
#darko-dual-discord-panel .darko-dual-input::placeholder { color:#7a7e86; }
#darko-dual-discord-panel .darko-dual-action { display:inline-flex; align-items:center; justify-content:center; min-height:32px; padding:0 10px; border:1px solid #484b53; border-radius:6px; background:#1d2026; color:#e4e6eb; font-size:11px; font-weight:700; letter-spacing:.04em; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; cursor:pointer; }
#darko-dual-discord-panel .darko-dual-action:hover:not(:disabled) { border-color:#9da1aa; background:#292d35; color:#fff; }
#darko-dual-discord-panel .darko-dual-action-primary { background:#f2f3f5; border-color:#f2f3f5; color:#111; }
#darko-dual-discord-panel .darko-dual-action-primary:hover:not(:disabled) { background:#fff; border-color:#fff; color:#000; }
#darko-dual-discord-panel .darko-dual-action-danger { border-color:#6b2d30; background:#26181a; color:#fca5a5; }
#darko-dual-discord-panel .darko-dual-action-danger:hover:not(:disabled) { border-color:#b91c1c; background:#3b1a1e; color:#fecaca; }
#darko-dual-discord-panel .darko-dual-action:disabled { opacity:.5; cursor:wait; }
#darko-dual-discord-panel .darko-dual-create { flex:0 0 auto; min-width:74px; height:36px; }
#darko-dual-discord-panel .darko-dual-account-list { display:flex; flex:1 1 auto; flex-direction:column; gap:8px; min-height:84px; max-height:min(320px, 44vh); overflow-y:auto; overscroll-behavior:contain; padding:1px 3px 2px 1px; }
#darko-dual-discord-panel .darko-dual-account { padding:11px 12px; border:1px solid #33363d; border-radius:8px; background:#16181d; }
#darko-dual-discord-panel .darko-dual-account-top { display:flex; align-items:center; justify-content:space-between; gap:10px; margin-bottom:9px; }
#darko-dual-discord-panel .darko-dual-account-name { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:#fff; font-size:13px; font-weight:700; }
#darko-dual-discord-panel .darko-dual-account-meta { flex:0 0 auto; color:#8d9199; font-size:10px; letter-spacing:.08em; }
#darko-dual-discord-panel .darko-dual-rename-row { display:flex; align-items:center; gap:6px; margin-bottom:9px; }
#darko-dual-discord-panel .darko-dual-rename-input { min-width:0; flex:1; height:32px; padding:0 9px; border:1px solid #6b7280; border-radius:5px; outline:none; background:#101216; color:#fff; font-family:inherit; font-size:13px; }
#darko-dual-discord-panel .darko-dual-rename-input:focus { border-color:#e5e7eb; }
#darko-dual-discord-panel .darko-dual-account-actions { display:grid; grid-template-columns:repeat(5, minmax(0, 1fr)); gap:6px; }
#darko-dual-discord-panel .darko-dual-account-actions button { width:100%; min-width:0; }
#darko-dual-discord-panel .darko-dual-empty { margin:0; padding:18px 12px; border:1px dashed #444; border-radius:7px; color:#aeb2b8; text-align:center; font-size:12px; }
#darko-dual-discord-panel .darko-dual-status { display:none; margin:0; padding:8px 10px; border-left:2px solid #aaa; background:#1b1d22; color:#e2e4e9; font-size:11px; overflow-wrap:anywhere; }
#darko-dual-discord-panel .darko-dual-status:not(:empty) { display:block; }
#darko-dual-discord-panel .darko-dual-status[data-error="true"] { border-left-color:#ef4444; color:#fecaca; }
#darko-dual-discord-panel .darko-dual-hint { margin:0; color:#9da1a8; font-size:11px; line-height:1.45; }
#darko-dual-discord-panel .darko-dual-footer { padding-top:9px; border-top:1px solid #2b2e35; font-size:10px; line-height:1.45; }
@media (max-width: 480px) {
    #darko-dual-discord-panel { padding:14px; gap:10px; }
    #darko-dual-discord-panel .darko-dual-account-actions { grid-template-columns:repeat(2, minmax(0, 1fr)); }
}

`;
    document.head.appendChild(styleEl);
}

function updateWSHook() {
    const need = fake.mute || fake.deafen;
    if (need && !wsHookInstalled) {
        WebSocket.prototype.send = function (data) {
            if (!fake.mute && !fake.deafen) return origWS.apply(this, [data]);
            try {
                const t = Object.prototype.toString.call(data);
                if (t === "[object String]") {
                    const o = JSON.parse(data as string);
                    if (o?.d !== undefined) {
                        // Voice-state frames (gateway op 4) carry the join / channel-switch too.
                        // Dropping them stops the join from ever reaching the server, so Discord
                        // retries -> endless leave/rejoin. Rewrite the flags instead of dropping.
                        if (o.op === 4) {
                            let edited = false;
                            if (fake.deafen && o.d.self_deaf === false) { o.d.self_deaf = true; edited = true; }
                            if (fake.mute && o.d.self_mute === false) { o.d.self_mute = true; edited = true; }
                            return origWS.apply(this, [edited ? JSON.stringify(o) : (data as string)]);
                        }
                        if (fake.deafen && o.d.self_deaf === false) return;
                        if (fake.mute && o.d.self_mute === false) return;
                    }
                } else if (t === "[object ArrayBuffer]") {
                    const s = new TextDecoder().decode(data as ArrayBuffer);
                    if (fake.deafen && s.includes("self_deafs\x05false")) return;
                    if (fake.mute && s.includes("self_mutes\x05false")) return;
                }
            } catch { }
            return origWS.apply(this, [data]);
        };
        wsHookInstalled = true;
        log("WebSocket hook installed");
    } else if (!need && wsHookInstalled) {
        WebSocket.prototype.send = origWS;
        wsHookInstalled = false;
        log("WebSocket hook removed");
    }
    setBodyFlags();
    syncPanelButtons();
}

async function ensureThenUn(what: Kind) {
    await withSilentUI(async () => {
        const btn = what === "mute" ? (qButton("Mute") ?? qButton("Unmute")) : (qButton("Deafen") ?? qButton("Undeafen"));
        const cur = isChecked(btn);
        if (cur === false) await clickIf(btn);
    });
    fake[what] = true; updateWSHook();
    await withSilentUI(async () => {
        const un = what === "mute" ? (qButton("Unmute") ?? qButton("Mute")) : (qButton("Undeafen") ?? qButton("Deafen"));
        await clickIf(un);
    });
}

async function clearFakeWithRealUn(what: Kind) {
    await withSilentUI(async () => {
        const on = what === "mute" ? (qButton("Mute") ?? qButton("Unmute")) : (qButton("Deafen") ?? qButton("Undeafen"));
        await clickIf(on);
    });
    fake[what] = false; updateWSHook();
    await withSilentUI(async () => {
        const un = what === "mute" ? (qButton("Unmute") ?? qButton("Mute")) : (qButton("Undeafen") ?? qButton("Deafen"));
        await clickIf(un);
    });
}

async function toggleFake(what: Kind, next: boolean) {
    if (next) {
        await ensureThenUn(what);
        safeToast({ text: `Fake ${what} ON — server ${what}ed, you can still ${what === "mute" ? "speak" : "hear"}.`, variant: "success" });
    } else {
        await clearFakeWithRealUn(what);
        safeToast({ text: `Fake ${what} OFF.`, variant: "success" });
    }
    scheduleVoiceThumbarSync(60);
}

function watchVC() {
    if (unsubSelected) return;
    const handler = async () => {
        const cur = ((VoiceStateStore as any).getCurrentClientVoiceChannelId?.() as string | undefined) ?? SelectedChannelStore.getVoiceChannelId();
        if (cur !== prevVc) {
            if (fake.mute) await clearFakeWithRealUn("mute");
            if (fake.deafen) await clearFakeWithRealUn("deafen");
            fake = { mute: false, deafen: false }; updateWSHook();
            prevVc = cur ?? null;
        }
    };
    SelectedChannelStore.addChangeListener(handler);
    void handler();
    unsubSelected = () => { try { SelectedChannelStore.removeChangeListener(handler); } catch { } unsubSelected = null; };
}

function startDeafenObserver() {
    if (defObs) return;
    defObs = new MutationObserver(async (recs) => {
        for (const r of recs) {
            const el = r.target as HTMLElement;
            if (!el || !("getAttribute" in el)) continue;
            const label = el.getAttribute("aria-label");
            if (label === "Mute" || label === "Unmute" || label === "Deafen" || label === "Undeafen") {
                // Refresh native-state colors and the matching compact icon as soon
                // as Discord changes the actual toolbar state.
                applyActiveControlColors();
                syncPanelButtonIcons();
            }
            if (label !== "Deafen" && label !== "Undeafen") continue;
            const now = el.getAttribute("aria-checked");
            if (now === "true") fakeMuteBeforeDeafen = fake.mute;
            if (now === "false" && fakeMuteBeforeDeafen) {
                fakeMuteBeforeDeafen = false;
                await clearFakeWithRealUn("mute");
                await ensureThenUn("mute");
            }
        }
    });
    const install = () => {
        const muteBtn = qButton("Mute") ?? qButton("Unmute");
        const deafBtn = qButton("Deafen") ?? qButton("Undeafen");
        const options = { attributes: true, attributeFilter: ["aria-label", "aria-checked", "aria-pressed"] };
        if (muteBtn) defObs!.observe(muteBtn, options);
        if (deafBtn) defObs!.observe(deafBtn, options);
    };
    install();
    const retry = setInterval(() => {
        if (!defObs) return clearInterval(retry);
        if (document.visibilityState === "hidden") return;
        const muteBtn = qButton("Mute") ?? qButton("Unmute");
        const deafBtn = qButton("Deafen") ?? qButton("Undeafen");
        if (muteBtn?.isConnected && deafBtn?.isConnected) return;
        defObs.disconnect();
        install();
    }, 5000);
}

function stopDeafenObserver() { defObs?.disconnect(); defObs = null; }

// ─── Panel toggle buttons (native mic / deafen icons) ─────────────────────────

function createFallbackToolbarIcon(kind: "mute" | "deafen"): SVGSVGElement {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    const path = document.createElementNS(ns, "path");
    path.setAttribute("fill", "currentColor");
    path.setAttribute("d", kind === "mute"
        ? "M12 2a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Zm7 9a1 1 0 0 0-2 0 5 5 0 0 1-10 0 1 1 0 0 0-2 0 7 7 0 0 0 6 6.93V21H8a1 1 0 0 0 0 2h8a1 1 0 0 0 0-2h-3v-3.07A7 7 0 0 0 19 11Z"
        : "M3 11a9 9 0 0 1 18 0v7a3 3 0 0 1-3 3h-2v-8h3v-2a7 7 0 0 0-14 0v2h3v8H6a3 3 0 0 1-3-3v-7Z");
    svg.append(path);
    return svg;
}

function syncOneToolbarIcon(target: HTMLButtonElement | null, source: HTMLButtonElement | null, kind: "mute" | "deafen") {
    if (!target) return;
    const sourceSvg = source?.querySelector("svg");
    const icon = sourceSvg ? sourceSvg.cloneNode(true) as SVGSVGElement : createFallbackToolbarIcon(kind);
    icon.setAttribute("aria-hidden", "true");
    icon.setAttribute("focusable", "false");
    icon.removeAttribute("aria-label");
    icon.style.setProperty("width", "16px", "important");
    icon.style.setProperty("height", "16px", "important");
    icon.style.setProperty("min-width", "16px", "important");
    icon.style.setProperty("display", "block", "important");
    icon.style.setProperty("pointer-events", "none", "important");
    if (target.firstElementChild instanceof SVGElement && target.childElementCount === 1
        && target.firstElementChild.outerHTML === icon.outerHTML) return;
    target.replaceChildren(icon);
}

function syncPanelButtonIcons() {
    syncOneToolbarIcon(
        document.getElementById("darko-btn-mute") as HTMLButtonElement | null,
        qButton("Unmute") ?? qButton("Mute"),
        "mute",
    );
    syncOneToolbarIcon(
        document.getElementById("darko-btn-deaf") as HTMLButtonElement | null,
        qButton("Undeafen") ?? qButton("Deafen"),
        "deafen",
    );
}

function syncPanelButtons() {
    syncPanelButtonIcons();
    const mBtn = document.getElementById("darko-btn-mute") as HTMLButtonElement | null;
    const dBtn = document.getElementById("darko-btn-deaf") as HTMLButtonElement | null;
    if (mBtn) {
        mBtn.setAttribute("aria-checked", fake.mute ? "true" : "false");
        mBtn.title = fake.mute
            ? "Fake Mute ON — click to disable"
            : "Fake Mute — server sees you muted, you still speak";
    }
    if (dBtn) {
        dBtn.setAttribute("aria-checked", fake.deafen ? "true" : "false");
        dBtn.title = fake.deafen
            ? "Fake Deafen ON — click to disable"
            : "Fake Deafen — server sees you deafened, you still hear";
    }
    applyActiveControlColors();
}

function createPanelButton(
    id: string,
    label: string,
    title: string,
    checked: boolean,
    onClick: () => void,
): HTMLButtonElement {
    const btn = document.createElement("button");
    btn.id = id;
    btn.setAttribute("aria-label", label);
    btn.setAttribute("aria-checked", checked ? "true" : "false");
    btn.title = title;

    // Inherit Discord's own panel button classes so sizing/spacing match
    const refBtn = qButton("Mute") ?? qButton("Unmute") ?? qButton("Deafen") ?? qButton("Undeafen");
    if (refBtn) btn.className = refBtn.className;

    const iconSource = id === "darko-btn-mute"
        ? (qButton("Mute") ?? qButton("Unmute"))
        : (qButton("Deafen") ?? qButton("Undeafen"));
    syncOneToolbarIcon(btn, iconSource, id === "darko-btn-mute" ? "mute" : "deafen");
    btn.addEventListener("click", (e) => { e.stopPropagation(); onClick(); });
    return btn;
}


// ─── Multi-account Discord launcher ──────────────────────────────────────────

interface SavedDiscordAccount {
    id: string;
    name: string;
    createdAt: string;
}

let dualDiscordPanel: HTMLDivElement | null = null;
let dualDiscordAnchor: HTMLButtonElement | null = null;
let dualDiscordOutsideHandler: ((event: MouseEvent) => void) | null = null;
let dualDiscordEscapeHandler: ((event: KeyboardEvent) => void) | null = null;

function closeDualDiscordPanel() {
    if (dualDiscordPanel?.isConnected) dualDiscordPanel.remove();
    dualDiscordPanel = null;
    const oldAnchor = dualDiscordAnchor;
    oldAnchor?.setAttribute("aria-expanded", "false");
    dualDiscordAnchor = null;
    if (oldAnchor?.id === "darko-context-launcher-anchor") oldAnchor.remove();
    if (dualDiscordOutsideHandler) document.removeEventListener("pointerdown", dualDiscordOutsideHandler, true);
    if (dualDiscordEscapeHandler) document.removeEventListener("keydown", dualDiscordEscapeHandler, true);
    dualDiscordOutsideHandler = null;
    dualDiscordEscapeHandler = null;
}

function launcherActionButton(label: string, primary = false): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = primary ? "darko-dual-action darko-dual-action-primary" : "darko-dual-action";
    button.textContent = label;
    return button;
}

function setLauncherStatus(status: HTMLElement, message: string, isError = false) {
    status.textContent = message;
    status.setAttribute("data-error", isError ? "true" : "false");
}

function openDualDiscordPanel(anchor: HTMLButtonElement) {
    ensureStyle();
    if (dualDiscordPanel && !dualDiscordPanel.isConnected) closeDualDiscordPanel();
    if (dualDiscordPanel && dualDiscordAnchor === anchor) {
        closeDualDiscordPanel();
        return;
    }
    if (dualDiscordPanel) closeDualDiscordPanel();
    if (!anchor.isConnected) return;

    const panel = document.createElement("div");
    dualDiscordAnchor = anchor;
    anchor.setAttribute("aria-expanded", "true");
    panel.id = "darko-dual-discord-panel";
    panel.className = "darko-dual-discord-panel";
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-label", "Discord account profiles");
    panel.style.visibility = "hidden";

    const header = document.createElement("div");
    header.className = "darko-dual-header";
    const mark = document.createElement("div");
    mark.className = "darko-dual-mark";
    mark.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="1" y="1" width="10" height="10" rx="2" fill="currentColor"/><rect x="13" y="1" width="10" height="10" rx="2" fill="currentColor"/><rect x="1" y="13" width="10" height="10" rx="2" fill="currentColor"/><rect x="13" y="13" width="10" height="10" rx="2" fill="currentColor"/></svg>`;
    const heading = document.createElement("div");
    heading.className = "darko-dual-heading";
    const title = document.createElement("strong");
    title.textContent = "DISCORD PROFILES";
    const subtitle = document.createElement("span");
    subtitle.textContent = "MULTI-ACCOUNT DESKTOP LAUNCHER";
    heading.append(title, subtitle);
    const close = document.createElement("button");
    close.type = "button";
    close.className = "darko-dual-close";
    close.textContent = "×";
    close.title = "Close launcher";
    close.setAttribute("aria-label", "Close launcher");
    close.addEventListener("click", closeDualDiscordPanel);
    header.append(mark, heading, close);

    const sectionHead = document.createElement("div");
    sectionHead.className = "darko-dual-section-head";
    const sectionLabel = document.createElement("span");
    sectionLabel.textContent = "SAVED ACCOUNTS";
    const count = document.createElement("span");
    count.className = "darko-dual-count";
    count.textContent = "—";
    sectionHead.append(sectionLabel, count);

    const createRow = document.createElement("div");
    createRow.className = "darko-dual-create-row";
    const accountInput = document.createElement("input");
    accountInput.className = "darko-dual-input";
    accountInput.type = "text";
    accountInput.maxLength = 32;
    accountInput.placeholder = "New account name (optional)";
    accountInput.setAttribute("aria-label", "New Discord profile name");
    const addButton = launcherActionButton("+ ADD");
    addButton.classList.add("darko-dual-create", "darko-dual-action-primary");
    createRow.append(accountInput, addButton);

    const accountList = document.createElement("div");
    accountList.className = "darko-dual-account-list";
    accountList.setAttribute("aria-live", "polite");
    const status = document.createElement("p");
    status.className = "darko-dual-status";
    status.setAttribute("role", "status");
    const hint = document.createElement("p");
    hint.className = "darko-dual-hint";
    hint.textContent = "Create a profile for each Discord login. Sign in once; each profile keeps its own session on this PC.";
    const footer = document.createElement("div");
    footer.className = "darko-dual-footer";
    footer.textContent = "LOCAL PROFILE DATA · INDEPENDENT LOGINS · VENCORD ENABLED";

    const refreshAccounts = async () => {
        accountList.replaceChildren();
        count.textContent = "LOADING";
        try {
            if (!DualDiscordNative || typeof DualDiscordNative.listAccounts !== "function") {
                throw new Error("The native launcher helper is not loaded. Re-run the installer and restart Discord fully.");
            }
            const response = await DualDiscordNative.listAccounts();
            const accounts = Array.isArray(response) ? response as SavedDiscordAccount[] : [];
            count.textContent = `${accounts.length} PROFILE${accounts.length === 1 ? "" : "S"}`;
            if (!accounts.length) {
                const empty = document.createElement("p");
                empty.className = "darko-dual-empty";
                empty.textContent = "No secondary profiles yet. Add one above to create your first separate Discord login.";
                accountList.appendChild(empty);
                return;
            }

            accounts.forEach((account, index) => {
                const card = document.createElement("div");
                card.className = "darko-dual-account";

                const top = document.createElement("div");
                top.className = "darko-dual-account-top";
                const name = document.createElement("strong");
                name.className = "darko-dual-account-name";
                name.textContent = account.name;
                name.title = account.name;
                const meta = document.createElement("span");
                meta.className = "darko-dual-account-meta";
                meta.textContent = `PROFILE ${(index + 1).toString().padStart(2, "0")}`;
                top.append(name, meta);

                const renameRow = document.createElement("div");
                renameRow.className = "darko-dual-rename-row";
                renameRow.style.display = "none";
                const renameInput = document.createElement("input");
                renameInput.className = "darko-dual-rename-input";
                renameInput.type = "text";
                renameInput.maxLength = 32;
                renameInput.value = account.name;
                renameInput.setAttribute("aria-label", `Rename ${account.name}`);
                const saveRenameBtn = launcherActionButton("SAVE", true);
                const cancelRenameBtn = launcherActionButton("CANCEL");
                renameRow.append(renameInput, saveRenameBtn, cancelRenameBtn);

                const actions = document.createElement("div");
                actions.className = "darko-dual-account-actions";
                const launch = launcherActionButton("LAUNCH", true);
                const folder = launcherActionButton("FOLDER");
                const renameBtn = launcherActionButton("RENAME");
                const resetBtn = launcherActionButton("RESET");
                resetBtn.title = "Clear saved login & cache for this profile";
                const deleteBtn = launcherActionButton("DELETE");
                deleteBtn.classList.add("darko-dual-action-danger");

                let confirmDelete = false;
                let confirmTimer: ReturnType<typeof setTimeout> | null = null;
                const resetDeleteConfirm = () => {
                    confirmDelete = false;
                    if (confirmTimer) { clearTimeout(confirmTimer); confirmTimer = null; }
                    deleteBtn.textContent = "DELETE";
                };

                const openRenameMode = () => {
                    resetDeleteConfirm();
                    top.style.display = "none";
                    renameRow.style.display = "flex";
                    renameInput.value = account.name;
                    renameInput.focus();
                    renameInput.select();
                };
                const closeRenameMode = () => {
                    renameRow.style.display = "none";
                    top.style.display = "flex";
                };
                const commitRename = async () => {
                    const nextName = renameInput.value.trim();
                    if (!nextName) {
                        setLauncherStatus(status, "Enter a valid profile name.", true);
                        renameInput.focus();
                        return;
                    }
                    saveRenameBtn.disabled = true;
                    cancelRenameBtn.disabled = true;
                    saveRenameBtn.textContent = "SAVING…";
                    try {
                        if (typeof DualDiscordNative.renameAccount !== "function") {
                            throw new Error("Native helper out of date. Re-run installer and restart Discord.");
                        }
                        const result = await DualDiscordNative.renameAccount(account.id, nextName);
                        if (result?.ok) {
                            setLauncherStatus(status, result.message || `Renamed to ${nextName}.`);
                            await refreshAccounts();
                        } else {
                            setLauncherStatus(status, result?.message || "Could not rename profile.", true);
                        }
                    } catch (error) {
                        const message = error instanceof Error ? error.message : String(error);
                        setLauncherStatus(status, message, true);
                    } finally {
                        saveRenameBtn.disabled = false;
                        cancelRenameBtn.disabled = false;
                        saveRenameBtn.textContent = "SAVE";
                    }
                };
                saveRenameBtn.addEventListener("click", () => void commitRename());
                cancelRenameBtn.addEventListener("click", closeRenameMode);
                renameInput.addEventListener("keydown", event => {
                    if (event.key === "Enter") {
                        event.preventDefault();
                        void commitRename();
                    } else if (event.key === "Escape") {
                        event.preventDefault();
                        event.stopPropagation();
                        closeRenameMode();
                    }
                });

                launch.addEventListener("click", async () => {
                    launch.disabled = true;
                    launch.textContent = "STARTING…";
                    try {
                        const result = await DualDiscordNative.launchAccount(account.id);
                        if (result?.ok) {
                            safeToast({ text: result.message || `${account.name} is starting.`, variant: "success" });
                            setLauncherStatus(status, `${account.name} launch requested.`);
                        } else {
                            setLauncherStatus(status, result?.message || `Could not launch ${account.name}.`, true);
                            safeToast({ text: result?.message || `Could not launch ${account.name}.`, variant: "critical" });
                        }
                    } catch (error) {
                        const message = error instanceof Error ? error.message : String(error);
                        setLauncherStatus(status, message, true);
                        safeToast({ text: `Discord launch failed: ${message}`, variant: "critical" });
                    } finally {
                        launch.disabled = false;
                        launch.textContent = "LAUNCH";
                    }
                });
                folder.addEventListener("click", async () => {
                    folder.disabled = true;
                    folder.textContent = "OPENING…";
                    try {
                        const result = await DualDiscordNative.openAccountFolder(account.id);
                        setLauncherStatus(status, result?.message || "Opened the profile folder.", !result?.ok);
                        if (!result?.ok) safeToast({ text: result?.message || "Could not open the profile folder.", variant: "critical" });
                    } catch (error) {
                        const message = error instanceof Error ? error.message : String(error);
                        setLauncherStatus(status, message, true);
                        safeToast({ text: `Could not open the profile folder: ${message}`, variant: "critical" });
                    } finally {
                        folder.disabled = false;
                        folder.textContent = "FOLDER";
                    }
                });
                renameBtn.addEventListener("click", openRenameMode);
                deleteBtn.addEventListener("click", async () => {
                    if (!confirmDelete) {
                        confirmDelete = true;
                        deleteBtn.textContent = "CONFIRM?";
                        confirmTimer = setTimeout(resetDeleteConfirm, 3500);
                        return;
                    }
                    resetDeleteConfirm();
                    deleteBtn.disabled = true;
                    deleteBtn.textContent = "DELETING…";
                    try {
                        if (typeof DualDiscordNative.deleteAccount !== "function") {
                            throw new Error("Native helper out of date. Re-run installer and restart Discord.");
                        }
                        const result = await DualDiscordNative.deleteAccount(account.id);
                        if (result?.ok) {
                            setLauncherStatus(status, result.message || `Deleted "${account.name}".`);
                            safeToast({ text: result.message || `Deleted "${account.name}".`, variant: "success" });
                            await refreshAccounts();
                        } else {
                            setLauncherStatus(status, result?.message || `Could not delete ${account.name}.`, true);
                        }
                    } catch (error) {
                        const message = error instanceof Error ? error.message : String(error);
                        setLauncherStatus(status, message, true);
                    } finally {
                        deleteBtn.disabled = false;
                        deleteBtn.textContent = "DELETE";
                    }
                });

                resetBtn.addEventListener("click", async () => {
                    resetBtn.disabled = true;
                    resetBtn.textContent = "RESETTING…";
                    try {
                        if (typeof DualDiscordNative.resetAccountSession !== "function") {
                            throw new Error("Native helper out of date. Re-run installer and restart Discord.");
                        }
                        const result = await DualDiscordNative.resetAccountSession(account.id);
                        setLauncherStatus(status, result?.message || "Cleared profile session.", !result?.ok);
                        safeToast({ text: result?.message || "Cleared profile session.", variant: result?.ok ? "success" : "critical" });
                    } catch (error) {
                        const message = error instanceof Error ? error.message : String(error);
                        setLauncherStatus(status, message, true);
                    } finally {
                        resetBtn.disabled = false;
                        resetBtn.textContent = "RESET";
                    }
                });
                actions.append(launch, folder, renameBtn, resetBtn, deleteBtn);
                card.append(top, renameRow, actions);
                accountList.appendChild(card);
            });
        } catch (error) {
            const message = error instanceof Error ? error.message : String(error);
            count.textContent = "ERROR";
            setLauncherStatus(status, `Could not load saved profiles: ${message}`, true);
            const empty = document.createElement("p");
            empty.className = "darko-dual-empty";
            empty.textContent = "The saved profile list could not be loaded. Restart Discord and try again.";
            accountList.appendChild(empty);
        }
    };

    const createProfile = async () => {
        addButton.disabled = true;
        addButton.textContent = "ADDING…";
        try {
            const requestedName = accountInput.value.trim();
            if (!DualDiscordNative || typeof DualDiscordNative.createAccount !== "function") {
                throw new Error("The native launcher helper is not loaded. Re-run the installer and restart Discord fully.");
            }
            const result = await DualDiscordNative.createAccount(requestedName);
            if (result?.ok) {
                accountInput.value = "";
                setLauncherStatus(status, result.message || "Discord profile added.");
                await refreshAccounts();
            } else {
                setLauncherStatus(status, result?.message || "Could not add this profile.", true);
            }
        } catch (error) {
            const message = error instanceof Error ? error.message : String(error);
            setLauncherStatus(status, `Could not add profile: ${message}`, true);
        } finally {
            addButton.disabled = false;
            addButton.textContent = "+ ADD";
        }
    };
    addButton.addEventListener("click", () => void createProfile());
    accountInput.addEventListener("keydown", event => {
        if (event.key === "Enter") {
            event.preventDefault();
            void createProfile();
        }
    });

    panel.append(header, sectionHead, createRow, accountList, status, hint, footer);
    document.body.appendChild(panel);
    dualDiscordPanel = panel;

    const viewportHeight = document.documentElement.clientHeight || window.innerHeight;
    const margin = 16;
    panel.style.maxHeight = `${Math.max(220, viewportHeight - margin * 2)}px`;
    const list = panel.querySelector<HTMLElement>(".darko-dual-account-list");
    if (list) {
        const availableListHeight = Math.max(84, Math.min(320, viewportHeight - 260));
        list.style.maxHeight = `${availableListHeight}px`;
        list.style.minHeight = `${Math.min(84, availableListHeight)}px`;
    }
    panel.style.visibility = "visible";

    dualDiscordOutsideHandler = event => {
        const target = event.target as Node | null;
        if (target && !panel.contains(target) && !anchor.contains(target)) closeDualDiscordPanel();
    };
    dualDiscordEscapeHandler = event => { if (event.key === "Escape") closeDualDiscordPanel(); };
    setTimeout(() => {
        if (dualDiscordOutsideHandler) document.addEventListener("pointerdown", dualDiscordOutsideHandler, true);
        if (dualDiscordEscapeHandler) document.addEventListener("keydown", dualDiscordEscapeHandler, true);
    }, 0);

    void refreshAccounts();
}


function openDualDiscordPanelFromContextMenu() {
    let anchor = document.getElementById("darko-btn-dual-discord") as HTMLButtonElement | null;
    if (!anchor || getComputedStyle(anchor).display === "none") {
        // In replacement mode there is deliberately no visible 2× toolbar
        // button. Use a tiny, non-interactive anchor so the same account panel
        // can be opened from Extra's without resurrecting the toolbar control.
        anchor = document.createElement("button");
        anchor.type = "button";
        anchor.id = "darko-context-launcher-anchor";
        anchor.setAttribute("aria-hidden", "true");
        Object.assign(anchor.style, {
            position: "fixed", left: "50vw", top: "50vh", width: "1px", height: "1px",
            opacity: "0", pointerEvents: "none", border: "0", padding: "0"
        });
        document.body.appendChild(anchor);
    }
    setTimeout(() => {
        if (anchor?.isConnected) openDualDiscordPanel(anchor);
    }, 40);
}

function injectDualDiscordButton() {
    ensureStyle();
    if (pluginSettings.store.enableContextMenuExtras) {
        document.getElementById("darko-btn-dual-discord")?.remove();
        return;
    }
    if (document.getElementById("darko-btn-dual-discord")) {
        syncExtrasToolbarVisibility();
        return;
    }
    const settingsButton = document.querySelector<HTMLButtonElement>('button[aria-label="User Settings"]')
        ?? document.querySelector<HTMLButtonElement>('button[aria-label="User settings"]')
        ?? document.querySelector<HTMLButtonElement>('button[aria-label="Settings"]');
    const anchor = settingsButton
        ?? (document.getElementById("darko-btn-deaf") as HTMLButtonElement | null)
        ?? (document.getElementById("darko-btn-mute") as HTMLButtonElement | null)
        ?? qButton("Deafen") ?? qButton("Undeafen") ?? qButton("Mute") ?? qButton("Unmute");
    if (!anchor?.parentElement) return;

    // Do not clone Discord's mute/deafen button classes here: those classes
    // carry voice-toggle behavior and can swallow or restyle this menu trigger.
    const button = document.createElement("button");
    button.type = "button";
    button.id = "darko-btn-dual-discord";
    button.className = "darko-dual-discord-button";
    button.title = "Discord Account Profiles";
    button.setAttribute("aria-label", "Discord Account Profiles");
    button.setAttribute("aria-haspopup", "dialog");
    button.setAttribute("aria-expanded", "false");
    button.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><rect x="1" y="1" width="10" height="10" rx="2.2" fill="currentColor"/><rect x="13" y="1" width="10" height="10" rx="2.2" fill="currentColor"/><rect x="1" y="13" width="10" height="10" rx="2.2" fill="currentColor"/><rect x="13" y="13" width="10" height="10" rx="2.2" fill="currentColor"/></svg>`;
    button.addEventListener("click", event => {
        event.preventDefault();
        event.stopPropagation();
        openDualDiscordPanel(button);
    }, true);
    if (settingsButton?.parentElement) settingsButton.parentElement.insertBefore(button, settingsButton.nextSibling);
    else anchor.parentElement.insertBefore(button, anchor.nextSibling);
}

function syncExtrasToolbarVisibility() {
    const replacementMode = !!pluginSettings.store.enableContextMenuExtras;
    const ids = ["darko-btn-mute", "darko-btn-deaf", "darko-btn-dual-discord"];
    for (const id of ids) {
        const button = document.getElementById(id) as HTMLButtonElement | null;
        if (!button) continue;
        if (replacementMode) {
            button.style.setProperty("display", "none", "important");
            button.setAttribute("aria-hidden", "true");
            button.tabIndex = -1;
        } else {
            button.style.removeProperty("display");
            button.removeAttribute("aria-hidden");
            button.tabIndex = 0;
        }
    }
    if (!replacementMode && !document.getElementById("darko-btn-dual-discord")) injectDualDiscordButton();
    syncFollowBanner();
}

function injectPanelButtons() {
    const muteBtn = qButton("Mute") ?? qButton("Unmute");
    const deafBtn = qButton("Deafen") ?? qButton("Undeafen");
    // The account launcher belongs beside User Settings and should exist even
    // when the user is not currently connected to voice.
    injectDualDiscordButton();
    if (!muteBtn && !deafBtn) return;

    if (muteBtn && !document.getElementById("darko-btn-mute")) {
        const fmBtn = createPanelButton(
            "darko-btn-mute",
            "Fake Mute",
            fake.mute ? "Fake Mute ON — click to disable" : "Fake Mute — server sees you muted, you still speak",
            fake.mute,
            () => void toggleFake("mute", !fake.mute),
        );
        // Insert immediately before the real Mute button so they sit together
        muteBtn.parentElement?.insertBefore(fmBtn, muteBtn);
    }

    if (deafBtn && !document.getElementById("darko-btn-deaf")) {
        const fdBtn = createPanelButton(
            "darko-btn-deaf",
            "Fake Deafen",
            fake.deafen ? "Fake Deafen ON — click to disable" : "Fake Deafen — server sees you deafened, you still hear",
            fake.deafen,
            () => void toggleFake("deafen", !fake.deafen),
        );
        deafBtn.parentElement?.insertBefore(fdBtn, deafBtn);
    }
    syncExtrasToolbarVisibility();
    applyActiveControlColors();
}

let btnObsDebounce: ReturnType<typeof setTimeout> | null = null;

function startBtnObserver() {
    if (btnObs) return;
    injectPanelButtons(); // Try immediately — panel may already be in the DOM.

    // The fake buttons live in the voice toolbar, but the four-square launcher
    // is beside User Settings. Observe the app root so React replacing either
    // toolbar/footer can never strand the launcher without its click handler.
    const target = document.getElementById("app-mount") ?? document.documentElement;
    btnObs = new MutationObserver(() => {
        if (document.visibilityState === "hidden" || btnObsDebounce) return;
        btnObsDebounce = setTimeout(() => {
            btnObsDebounce = null;
            const launcherReady = !!document.getElementById("darko-btn-dual-discord");
            if (launcherReady && !replacementMode) {
                syncExtrasToolbarVisibility();
                return;
            }
            const needsMute = !!(qButton("Mute") || qButton("Unmute")) && !document.getElementById("darko-btn-mute");
            const needsDeafen = !!(qButton("Deafen") || qButton("Undeafen")) && !document.getElementById("darko-btn-deaf");
            if ((launcherReady || pluginSettings.store.enableContextMenuExtras) && !needsMute && !needsDeafen) {
                syncExtrasToolbarVisibility();
                return;
            }
            injectPanelButtons();
        }, 1200);
    });
    btnObs.observe(target, { childList: true, subtree: true });
}

function stopBtnObserver() {
    closeDualDiscordPanel();
    if (btnObsDebounce) { clearTimeout(btnObsDebounce); btnObsDebounce = null; }
    btnObs?.disconnect();
    btnObs = null;
    document.querySelectorAll("#darko-btn-mute, #darko-btn-deaf, #darko-btn-dual-discord").forEach(n => n.remove());
}


function closeExtrasPanel() {
    document.getElementById("darko-extras-overlay")?.remove();
}

function openExtrasPanel(userId: string) {
    closeExtrasPanel();
    const overlay = document.createElement("div");
    overlay.id = "darko-extras-overlay";
    Object.assign(overlay.style, {
        position: "fixed", inset: "0", zIndex: "100001", display: "grid",
        placeItems: "center", padding: "18px", boxSizing: "border-box",
        background: "rgba(0,0,0,.42)", backdropFilter: "blur(2px)"
    });
    overlay.addEventListener("click", e => {
        if (e.target === overlay) closeExtrasPanel();
    });
    const onEsc = (e: KeyboardEvent) => {
        if (e.key === "Escape") {
            window.removeEventListener("keydown", onEsc, true);
            closeExtrasPanel();
        }
    };
    window.addEventListener("keydown", onEsc, true);

    const panel = document.createElement("section");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-modal", "true");
    panel.setAttribute("aria-labelledby", "darko-extras-title");
    Object.assign(panel.style, {
        width: "min(390px, calc(100vw - 36px))", maxHeight: "min(560px, calc(100vh - 36px))",
        overflowY: "auto", boxSizing: "border-box", padding: "18px",
        border: "1px solid #3a3d43", borderRadius: "13px", background: "#17191d",
        color: "#f2f3f5", boxShadow: "0 20px 64px rgba(0,0,0,.66)",
        fontFamily: "var(--font-primary, Arial, sans-serif)", colorScheme: "dark"
    });

    const header = document.createElement("header");
    Object.assign(header.style, { display: "flex", alignItems: "center", gap: "12px", paddingBottom: "14px", borderBottom: "1px solid #303238" });
    const headingWrap = document.createElement("div");
    Object.assign(headingWrap.style, { flex: "1", minWidth: "0" });
    const title = document.createElement("div");
    title.id = "darko-extras-title";
    title.textContent = "EXTRA'S";
    Object.assign(title.style, { fontSize: "13px", letterSpacing: ".16em", fontWeight: "800", color: "#fff" });
    const subtitle = document.createElement("div");
    subtitle.textContent = "VOICE CONTROLS & ACCOUNT PROFILES";
    Object.assign(subtitle.style, { marginTop: "4px", fontSize: "9px", letterSpacing: ".1em", color: "#a1a4aa" });
    headingWrap.append(title, subtitle);
    const closeButton = document.createElement("button");
    closeButton.type = "button";
    closeButton.textContent = "×";
    closeButton.setAttribute("aria-label", "Close Extra's");
    Object.assign(closeButton.style, {
        width: "30px", height: "30px", border: "1px solid #42454c", borderRadius: "7px",
        color: "#f2f3f5", background: "#22252a", fontSize: "20px", lineHeight: "1", cursor: "pointer"
    });
    closeButton.addEventListener("click", closeExtrasPanel);
    header.append(headingWrap, closeButton);
    panel.appendChild(header);

    const sectionLabel = (value: string) => {
        const label = document.createElement("div");
        label.textContent = value;
        Object.assign(label.style, { margin: "15px 2px 8px", color: "#92969e", fontSize: "9px", fontWeight: "800", letterSpacing: ".14em" });
        panel.appendChild(label);
    };

    const makeToggle = (labelText: string, description: string, initial: boolean, onToggle: (next: boolean) => void | Promise<void>) => {
        const row = document.createElement("button");
        row.type = "button";
        row.setAttribute("role", "switch");
        row.setAttribute("aria-checked", initial ? "true" : "false");
        Object.assign(row.style, {
            width: "100%", display: "flex", alignItems: "center", gap: "12px", padding: "11px 12px",
            margin: "0 0 7px", border: "1px solid #34373e", borderRadius: "8px",
            color: "#f2f3f5", background: "#202329", textAlign: "left", cursor: "pointer"
        });
        const textWrap = document.createElement("span");
        Object.assign(textWrap.style, { flex: "1", minWidth: "0", display: "flex", flexDirection: "column", gap: "3px" });
        const label = document.createElement("strong");
        label.textContent = labelText;
        Object.assign(label.style, { fontSize: "12px", fontWeight: "650", color: "#f3f4f6" });
        const hint = document.createElement("span");
        hint.textContent = description;
        Object.assign(hint.style, { fontSize: "10px", lineHeight: "1.35", color: "#a1a5ad" });
        textWrap.append(label, hint);
        const track = document.createElement("span");
        Object.assign(track.style, { flex: "0 0 36px", width: "36px", height: "20px", padding: "2px", borderRadius: "20px", background: "#484c55", transition: "background .14s ease" });
        const knob = document.createElement("span");
        Object.assign(knob.style, { display: "block", width: "16px", height: "16px", borderRadius: "50%", background: "#f3f4f6", transform: "translateX(0)", transition: "transform .14s ease" });
        track.appendChild(knob);
        let checked = initial;
        const render = () => {
            row.setAttribute("aria-checked", checked ? "true" : "false");
            track.style.background = checked ? "#e9eaec" : "#484c55";
            knob.style.background = checked ? "#17191d" : "#f3f4f6";
            knob.style.transform = checked ? "translateX(16px)" : "translateX(0)";
        };
        row.append(textWrap, track);
        row.addEventListener("click", async () => {
            const next = !checked;
            row.disabled = true;
            try {
                await onToggle(next);
                checked = next;
                render();
            } catch (error) {
                safeToast({ text: error instanceof Error ? error.message : String(error), variant: "critical" });
            } finally { row.disabled = false; }
        });
        render();
        panel.appendChild(row);
        return { setChecked(value: boolean) { checked = value; render(); } };
    };

    sectionLabel("VOICE CONTROLS");
    const followToggle = makeToggle(
        "Follow in VC", "Automatically follow this user between voice channels.",
        followingUserId === userId,
        () => {
            handleFollowUser(userId);
            setTimeout(() => followToggle.setChecked(followingUserId === userId), 0);
        }
    );
    const followStatusNotice = document.createElement("div");
    Object.assign(followStatusNotice.style, {
        display: "none", margin: "-2px 0 8px", padding: "8px 10px",
        border: "1px solid #6b2d30", borderRadius: "7px",
        background: "#26181a", color: "#fca5a5",
        fontSize: "11px", lineHeight: "1.35", fontWeight: "600"
    });
    panel.appendChild(followStatusNotice);
    const muteToggle = makeToggle(
        "Fake Mute", "Appear muted to others while keeping your microphone usable.",
        fake.mute,
        async next => { await toggleFake("mute", next); }
    );
    const deafenToggle = makeToggle(
        "Fake Deafen", "Appear deafened to others while you can still hear.",
        fake.deafen,
        async next => { await toggleFake("deafen", next); }
    );

    const syncFollowExtrasNotice = () => {
        const msg = followingUserId && followStatusText ? followStatusText : "";
        if (msg) {
            followStatusNotice.textContent = msg;
            followStatusNotice.style.display = "block";
        } else {
            followStatusNotice.textContent = "";
            followStatusNotice.style.display = "none";
        }
    };
    syncFollowExtrasNotice();

    // Refresh switches when the corresponding asynchronous action completes.
    const stateSync = window.setInterval(() => {
        if (!overlay.isConnected) { window.clearInterval(stateSync); return; }
        followToggle.setChecked(followingUserId === userId);
        syncFollowExtrasNotice();
        muteToggle.setChecked(fake.mute);
        deafenToggle.setChecked(fake.deafen);
    }, 250);

    sectionLabel("ACCOUNT PROFILES");
    const accountsButton = document.createElement("button");
    accountsButton.type = "button";
    accountsButton.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true" width="17" height="17"><rect x="1" y="1" width="10" height="10" rx="2" fill="currentColor"/><rect x="13" y="1" width="10" height="10" rx="2" fill="currentColor"/><rect x="1" y="13" width="10" height="10" rx="2" fill="currentColor"/><rect x="13" y="13" width="10" height="10" rx="2" fill="currentColor"/></svg><span>Manage Discord Accounts</span><span aria-hidden="true">›</span>`;
    Object.assign(accountsButton.style, {
        display: "flex", alignItems: "center", gap: "11px", width: "100%", minHeight: "44px",
        padding: "10px 12px", border: "1px solid #4a4e56", borderRadius: "8px",
        color: "#f4f4f5", background: "#24272d", fontSize: "12px", fontWeight: "650", cursor: "pointer"
    });
    accountsButton.querySelector("span:nth-child(2)")!.setAttribute("style", "flex:1;text-align:left");
    accountsButton.addEventListener("click", () => {
        closeExtrasPanel();
        setTimeout(openDualDiscordPanelFromContextMenu, 50);
    });
    panel.appendChild(accountsButton);

    const footer = document.createElement("div");
    footer.textContent = "Changes apply immediately · reopen Extra's to switch the followed user";
    Object.assign(footer.style, { marginTop: "13px", paddingTop: "11px", borderTop: "1px solid #303238", color: "#858a93", fontSize: "9px", lineHeight: "1.4" });
    panel.appendChild(footer);

    overlay.appendChild(panel);
    overlay.addEventListener("pointerdown", event => { if (event.target === overlay) closeExtrasPanel(); });
    overlay.addEventListener("keydown", event => { if (event.key === "Escape") closeExtrasPanel(); });
    document.body.appendChild(overlay);
    closeButton.focus();
}

// ─── Context-menu injection ───────────────────────────────────────────────────

function cloneCheckbox(src: HTMLElement, id: string, label: string, checked: boolean, onToggle: (n: boolean) => void | Promise<void>) {
    const node = src.cloneNode(true) as HTMLElement;
    node.id = id;
    node.classList.add("vc-fake-item", "vc-menu-hoverable");
    node.setAttribute("role", "menuitemcheckbox");
    node.setAttribute("aria-checked", checked ? "true" : "false");
    node.setAttribute("aria-disabled", "false");
    node.setAttribute("data-menu-item", "true");
    node.tabIndex = -1;
    const lbl = node.querySelector<HTMLElement>(".label_c1e9c4");
    if (lbl) lbl.textContent = label;
    const path = node.querySelector<SVGPathElement>("svg path");
    if (path) path.setAttribute("fill", checked ? "currentColor" : "var(--transparent)");
    const apply = async () => {
        const next = node.getAttribute("aria-checked") !== "true";
        node.setAttribute("aria-checked", next ? "true" : "false");
        if (path) path.setAttribute("fill", next ? "currentColor" : "var(--transparent)");
        await onToggle(next);
    };
    node.addEventListener("click", (e) => { e.preventDefault(); e.stopPropagation(); void apply(); });
    node.addEventListener("keydown", (e) => { if (e.key === " " || e.key === "Enter") { e.preventDefault(); void apply(); } });
    return node;
}

function fromCachedTemplate(opts: { id: string; label: string; checked: boolean; onToggle: (n: boolean) => void | Promise<void>; }) {
    if (!tplOuterHTML) return null;
    const div = document.createElement("div"); div.innerHTML = tplOuterHTML;
    const t = div.firstElementChild as HTMLElement | null; if (!t) return null;
    return cloneCheckbox(t, opts.id, opts.label, opts.checked, opts.onToggle);
}

function inject(menu: HTMLElement, kind: Kind) {
    const ptt = menu.querySelector<HTMLElement>("#audio-device-context-input-mode");
    if (ptt) tplOuterHTML = ptt.outerHTML;
    const id = kind === "mute" ? "vc-fake-mute" : "vc-fake-deafen";
    if (menu.querySelector("#" + id)) return;
    const anchor = kind === "mute"
        ? (menu.querySelector<HTMLElement>("#audio-device-context-input-mode") || menu.querySelector<HTMLElement>(".checkboxContainer_c1e9c4.labelContainer_c1e9c4"))
        : menu.querySelector<HTMLElement>("#audio-device-context-voice-settings");
    if (!anchor) return;
    const node = (ptt && kind === "mute"
        ? cloneCheckbox(ptt, id, "Fake mute", fake.mute, n => toggleFake("mute", n))
        : fromCachedTemplate({ id, label: kind === "mute" ? "Fake mute" : "Fake deafen", checked: fake[kind], onToggle: n => toggleFake(kind, n) }))
        ?? (() => {
            const any = menu.querySelector<HTMLElement>(".checkboxContainer_c1e9c4.labelContainer_c1e9c4");
            return any ? cloneCheckbox(any, id, kind === "mute" ? "Fake mute" : "Fake deafen", fake[kind], n => toggleFake(kind, n)) : null;
        })();
    if (node) anchor.parentElement?.insertBefore(node, anchor);
}

function startCtxObserver() {
    if (ctxObs) return;
    ensureStyle();
    ctxObs = new MutationObserver(muts => {
        for (const m of muts) for (const n of Array.from(m.addedNodes)) {
            if (!(n instanceof HTMLElement)) continue;
            const menus: HTMLElement[] = [];
            if (n.getAttribute?.("role") === "menu") menus.push(n);
            else { const maybe = n.querySelector<HTMLElement>('[role="menu"]'); if (maybe) menus.push(maybe); }
            if (!menus.length) continue;
            queueMicrotask(() => {
                for (const menu of menus) {
                    const isMute = !!(menu.querySelector("#audio-device-context-audioinput-devices") || menu.querySelector("#audio-device-context-input-mode"));
                    const isDeafen = !!menu.querySelector("#audio-device-context-audiooutput-devices");
                    if (isMute) inject(menu, "mute");
                    if (isDeafen) inject(menu, "deafen");
                }
            });
        }
    });
    // Discord portals context menus as direct children of document.body (or a
    // single portal-layer div that is itself a direct child of body), so
    // subtree:false is sufficient and avoids scanning the entire DOM on every
    // mutation.  We also watch one level of portal wrappers just in case.
    ctxObs.observe(document.body, { childList: true, subtree: false });
    // Some Discord builds wrap portals in a single div; cover that layer too.
    const portalLayer = document.querySelector<HTMLElement>("#app-mount > [class*='layerContainer'], #app-mount > [class*='layers']");
    if (portalLayer) ctxObs.observe(portalLayer, { childList: true, subtree: false });
}

function stopCtxObserver() {
    ctxObs?.disconnect(); ctxObs = null;
    document.querySelectorAll("#vc-fake-mute, #vc-fake-deafen").forEach(n => n.remove());
    styleEl?.remove(); styleEl = null;
    setBodyFlags();
}

// ─── Follow in VC ─────────────────────────────────────────────────────────────
// Only acts when the TARGET changes channel. A single join request is sent
// (no duplicate dispatch / guild navigation), and failed joins are retried
// slowly, so it can never fall into a rapid leave/rejoin loop.

let followingUserId: string | null = null;
let followFluxHandler: ((...a: any[]) => void) | null = null;
let followInterval: ReturnType<typeof setInterval> | null = null;
let followLastChannelId: string | null = null; // channel the target was last seen in
let followJoinAttempts = 0;
let followLastJoinAt = 0;
let followDeferTimer: ReturnType<typeof setTimeout> | null = null;
let followVerifyTimer: ReturnType<typeof setTimeout> | null = null;
let followStatusText: string | null = null;
const FOLLOW_MIN_GAP_MS = 600; // never send two joins closer together than this
const FOLLOW_RETRY_MS = 1000;
const FOLLOW_VERIFY_MS = 900;

function syncFollowBanner() {
    const existing = document.getElementById("darko-follow-notice-banner");
    const shouldShow = !!(followingUserId && followStatusText && !pluginSettings.store.enableContextMenuExtras);
    if (!shouldShow) {
        existing?.remove();
        return;
    }
    const banner = existing ?? (() => {
        const el = document.createElement("div");
        el.id = "darko-follow-notice-banner";
        Object.assign(el.style, {
            position: "fixed", top: "16px", left: "50%", transform: "translateX(-50%)",
            zIndex: "100002", maxWidth: "min(440px, calc(100vw - 32px))",
            padding: "9px 14px", borderRadius: "9px",
            border: "1px solid #7f2f33", background: "#1f1517", color: "#fecaca",
            boxShadow: "0 12px 32px rgba(0,0,0,.55)",
            fontFamily: "var(--font-primary, Arial, sans-serif)",
            fontSize: "12px", fontWeight: "650", textAlign: "center",
            pointerEvents: "none"
        });
        document.body?.appendChild(el);
        return el;
    })();
    banner.textContent = followStatusText!;
}

function stopFollow() {
    if (followDeferTimer) { clearTimeout(followDeferTimer); followDeferTimer = null; }
    if (followVerifyTimer) { clearTimeout(followVerifyTimer); followVerifyTimer = null; }
    if (followFluxHandler) {
        try { FluxDispatcher.unsubscribe("VOICE_STATE_UPDATES", followFluxHandler); } catch { }
        followFluxHandler = null;
    }
    if (followInterval) { clearInterval(followInterval); followInterval = null; }
    followingUserId = null;
    followLastChannelId = null;
    followJoinAttempts = 0;
    followLastJoinAt = 0;
    followStatusText = null;
    syncFollowBanner();
}

(window as any).__fdmStopFollow = () => stopFollow();

function getVoiceStateStores(): any[] {
    const stores: any[] = [];
    for (const s of [VoiceStateStore, VoiceStateStoreFallback, VoiceStateStoreFallback2]) {
        if (s && !stores.includes(s)) stores.push(s);
    }
    return stores;
}

function getMyVoiceChannelId(): string | null {
    try { const c = SelectedChannelStore.getVoiceChannelId?.(); if (c) return c; } catch { }
    try {
        const me = UserStore.getCurrentUser()?.id;
        if (me) {
            for (const store of getVoiceStateStores()) {
                try {
                    const ch = store.getVoiceStateForUser?.(me)?.channelId;
                    if (ch) return ch;
                } catch { }
            }
        }
    } catch { }
    return null;
}

function setFollowRetryStatus(message: string) {
    followStatusText = message;
    syncFollowBanner();
}

function clearFollowRetryStatus() {
    if (followStatusText !== null) {
        followStatusText = null;
        syncFollowBanner();
    }
}

function getTargetVoiceChannelId(userId: string): string | null {
    for (const store of getVoiceStateStores()) {
        try {
            const direct = store.getVoiceStateForUser?.(userId)?.channelId;
            if (direct) return direct;
        } catch { }
        try {
            const disc = store.getDiscoverableVoiceStateForUser?.(userId)?.channelId;
            if (disc) return disc;
        } catch { }
        try {
            const all = store.getAllVoiceStates?.();
            if (all && typeof all === "object") {
                for (const guildStates of Object.values(all) as any[]) {
                    const ch = guildStates?.[userId]?.channelId;
                    if (ch) return ch;
                }
            }
        } catch { }
        try {
            const guilds = GuildStore.getGuilds?.() ?? {};
            for (const gid of Object.keys(guilds)) {
                const states = store.getVoiceStates?.(gid);
                const ch = states?.[userId]?.channelId;
                if (ch) return ch;
            }
        } catch { }
    }
    return null;
}

function getSelectVoiceChannelFn(): ((channelId: string) => void) | null {
    try {
        if (typeof VoiceActions?.selectVoiceChannel === "function") {
            return (cid: string) => VoiceActions.selectVoiceChannel(cid);
        }
    } catch { }
    try {
        if (typeof VoiceActionsFallback?.selectVoiceChannel === "function") {
            return (cid: string) => VoiceActionsFallback.selectVoiceChannel(cid);
        }
    } catch { }
    return null;
}

function doFollowCheck(userId: string, hint?: string | null, forceImmediate = false) {
    if (followingUserId !== userId) return;
    const targetChannelId: string | null = hint !== undefined
        ? hint
        : getTargetVoiceChannelId(userId);

    if (!targetChannelId) {
        if (followVerifyTimer) { clearTimeout(followVerifyTimer); followVerifyTimer = null; }
        if (followLastChannelId !== null) {
            followLastChannelId = null;
            followJoinAttempts = 0;
        }
        clearFollowRetryStatus();
        return;
    }

    const ch = ChannelStore.getChannel(targetChannelId) as any;
    const gid = ch?.guild_id || ch?.guildId;

    const changed = targetChannelId !== followLastChannelId;
    if (changed) {
        // Target hopped right after we joined somewhere: wait out the minimum gap
        const wait = FOLLOW_MIN_GAP_MS - (Date.now() - followLastJoinAt);
        if (followLastJoinAt && wait > 0 && getMyVoiceChannelId() !== targetChannelId) {
            if (followDeferTimer) clearTimeout(followDeferTimer);
            followDeferTimer = setTimeout(() => { followDeferTimer = null; doFollowCheck(userId); }, wait + 50);
            return;
        }
        followLastChannelId = targetChannelId;
        followJoinAttempts = 0;
        followLastJoinAt = 0;
        clearFollowRetryStatus();
    }

    if (getMyVoiceChannelId() === targetChannelId) {
        if (changed || forceImmediate) {
            log(`Follow: already in ${targetChannelId}`);
        }
        if (followVerifyTimer) { clearTimeout(followVerifyTimer); followVerifyTimer = null; }
        followJoinAttempts = 0;
        clearFollowRetryStatus();
        return;
    }

    if (!changed) {
        if (forceImmediate) {
            const gap = 400 - (Date.now() - followLastJoinAt);
            if (followLastJoinAt && gap > 0) {
                if (followDeferTimer) clearTimeout(followDeferTimer);
                followDeferTimer = setTimeout(() => { followDeferTimer = null; doFollowCheck(userId, undefined, true); }, gap + 20);
                return;
            }
        } else if (Date.now() - followLastJoinAt < FOLLOW_RETRY_MS) {
            return;
        }
    }

    const isRetry = followJoinAttempts >= 1;
    followJoinAttempts++;
    followLastJoinAt = Date.now();

    const selectVC = getSelectVoiceChannelFn();
    if ((gid && !GuildStore.getGuild(gid)) || !selectVC) {
        log(`Follow: cannot join ${targetChannelId} (gid=${gid ?? "dm"}, hasGuild=${gid ? !!GuildStore.getGuild(gid) : true}, hasSelectVC=${!!selectVC})`);
        setFollowRetryStatus("Unable to join right now — retrying...");
        return;
    }

    if (isRetry) {
        setFollowRetryStatus("Unable to join right now — retrying...");
    }

    try {
        log(`Follow: joining ${targetChannelId} (attempt ${followJoinAttempts})`);
        selectVC(targetChannelId);
    } catch (err) {
        log(`Follow: selectVoiceChannel threw: ${err}`);
        setFollowRetryStatus("Unable to join right now — retrying...");
        return;
    }

    if (!isRetry && !pluginSettings.store.enableContextMenuExtras) {
        safeToast({ text: `Following → ${ch?.name ?? "channel"}`, variant: "default" });
    }

    if (followVerifyTimer) clearTimeout(followVerifyTimer);
    followVerifyTimer = setTimeout(() => {
        followVerifyTimer = null;
        if (followingUserId === userId && followLastChannelId === targetChannelId && getMyVoiceChannelId() !== targetChannelId) {
            setFollowRetryStatus("Unable to join right now — retrying...");
        }
    }, FOLLOW_VERIFY_MS);
}

function onFollowVoiceStateUpdates(event: any) {
    const userId = followingUserId;
    if (!userId) return;
    const states: any[] = event?.voiceStates;
    if (!Array.isArray(states)) return;

    const targetState = states.find((s: any) => String(s?.userId ?? s?.user_id ?? "") === String(userId));
    if (targetState) {
        const ch: string | null = targetState.channelId ?? targetState.channel_id ?? null;
        if (ch !== followLastChannelId) {
            log(`Follow: VOICE_STATE_UPDATES target=${userId} channel=${ch ?? "null"}`);
            doFollowCheck(userId, ch);
            return;
        }
    }

    const myId = UserStore.getCurrentUser()?.id;
    if (myId && followLastChannelId) {
        const myState = states.find((s: any) => String(s?.userId ?? s?.user_id ?? "") === String(myId));
        if (myState) {
            const myCh: string | null = myState.channelId ?? myState.channel_id ?? null;
            if (myCh !== followLastChannelId) {
                log(`Follow: self moved/disconnected (now=${myCh ?? "null"}), rejoining ${followLastChannelId}`);
                doFollowCheck(userId, undefined, true);
            }
        }
    }
}

function handleFollowUser(userId: string) {
    if (followingUserId === userId) {
        stopFollow();
        if (!pluginSettings.store.enableContextMenuExtras) {
            safeToast({ text: "Follow: terminated.", variant: "success" });
        }
        return;
    }

    if (userId === UserStore.getCurrentUser()?.id) {
        safeToast({ text: "Follow: cannot follow yourself.", variant: "critical" });
        return;
    }

    stopFollow();
    // Make sure OSINTUtilities' follower isn't also chasing someone
    try { (window as any).__osintStopFollow?.(); } catch { }
    followingUserId = userId;
    const initialCh = getTargetVoiceChannelId(userId);
    log(`Follow: target locked (${userId}), initialChannel=${initialCh ?? "null"}, stores=${getVoiceStateStores().length}, hasSelectVC=${!!getSelectVoiceChannelFn()}`);
    if (!pluginSettings.store.enableContextMenuExtras) {
        safeToast({ text: "Follow: target locked.", variant: "success" });
    }

    followFluxHandler = onFollowVoiceStateUpdates;
    try { FluxDispatcher.subscribe("VOICE_STATE_UPDATES", followFluxHandler); } catch { }

    // Continuous safety net for missed events and persistent retries
    followInterval = setInterval(() => { if (followingUserId === userId) doFollowCheck(userId); else stopFollow(); }, FOLLOW_RETRY_MS);

    // Follow right away if target is already in a VC
    doFollowCheck(userId, initialCh ?? undefined);
}

// ─── Music Notifications ──────────────────────────────────────────────────────

interface MusicNotificationEntry {
    enabled: boolean;
    url: string;
    updatedAt: string;
}

type MusicPlaybackState = "idle" | "resolving" | "playing" | "paused";

let musicNotifMap: Record<string, MusicNotificationEntry> = {};
let musicPlaybackState: MusicPlaybackState = "idle";
let musicPollTimer: ReturnType<typeof setInterval> | null = null;
let musicAudioEl: HTMLAudioElement | null = null;
let musicActiveBlobUrl: string | null = null;
const localAudioCache = new Map<string, { base64: string; mimeType: string }>();

function isSupportedMusicUrl(rawUrl: string): boolean {
    try {
        const u = new URL(rawUrl.trim());
        if (u.protocol !== "http:" && u.protocol !== "https:") return false;
        const host = u.hostname.toLowerCase().replace(/^www\./, "");
        if (host === "youtu.be") return u.pathname.split("/").filter(Boolean).length >= 1;
        if (host === "youtube.com" || host === "m.youtube.com" || host === "music.youtube.com") {
            return Boolean(u.searchParams.get("v")) || /^\/(shorts|live|embed)\/[a-zA-Z0-9_-]{11}/.test(u.pathname);
        }
        return host === "soundcloud.com" || host === "m.soundcloud.com" || host === "on.soundcloud.com";
    } catch {
        return false;
    }
}

async function loadMusicNotifications() {
    try {
        if (DualDiscordNative && typeof DualDiscordNative.getMusicNotifications === "function") {
            const loaded = await DualDiscordNative.getMusicNotifications();
            if (loaded && typeof loaded === "object") {
                musicNotifMap = loaded;
                // Preload uploaded local audio files into memory for instant playback
                if (typeof DualDiscordNative.getLocalMusicAudio === "function") {
                    for (const [uid, entry] of Object.entries(loaded)) {
                        if (entry?.enabled && typeof entry.url === "string" && entry.url.startsWith("local:") && !localAudioCache.has(uid)) {
                            DualDiscordNative.getLocalMusicAudio(uid).then(res => {
                                if (res?.ok && res.base64) {
                                    localAudioCache.set(uid, { base64: res.base64, mimeType: res.mimeType || "audio/mpeg" });
                                }
                            }).catch(() => { });
                        }
                    }
                }
            }
        }
        if (pluginSettings.store.enableMusicNotifications && DualDiscordNative && typeof DualDiscordNative.warmMusicPlayer === "function") {
            void DualDiscordNative.warmMusicPlayer();
        }
    } catch (err) {
        log(`Music notifications load failed: ${err}`);
    }
}

function onMusicSpacebarStop(event: KeyboardEvent) {
    if (musicPlaybackState === "idle") return;
    if (event.code !== "Space" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    stopMusicNotificationPlayback();
    safeToast({ text: "Music notification stopped.", variant: "default" });
}

function stopMusicNotificationPlayback() {
    if (musicPollTimer) {
        clearInterval(musicPollTimer);
        musicPollTimer = null;
    }
    const audio = musicAudioEl;
    const blobUrl = musicActiveBlobUrl;
    musicAudioEl = null;
    musicActiveBlobUrl = null;
    musicPlaybackState = "idle";
    if (audio) {
        try {
            audio.onended = null;
            audio.onerror = null;
            audio.onpause = null;
            audio.onplay = null;
            audio.pause();
            audio.src = "";
        } catch { }
    }
    if (blobUrl) {
        try { URL.revokeObjectURL(blobUrl); } catch { }
    }
    try {
        if (DualDiscordNative && typeof DualDiscordNative.stopMusicPlayback === "function") {
            void DualDiscordNative.stopMusicPlayback();
        }
    } catch { }
}

async function playAudioFromBase64(userId: string, base64: string, mimeType: string) {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    const blob = new Blob([bytes], { type: mimeType || "audio/mpeg" });
    const blobUrl = URL.createObjectURL(blob);

    const audio = new Audio(blobUrl);
    audio.volume = 0.7;
    musicAudioEl = audio;
    musicActiveBlobUrl = blobUrl;
    musicPlaybackState = "playing";

    const finish = () => {
        if (musicAudioEl === audio) {
            musicAudioEl = null;
            musicPlaybackState = "idle";
        }
        if (musicActiveBlobUrl === blobUrl) {
            musicActiveBlobUrl = null;
        }
        try { URL.revokeObjectURL(blobUrl); } catch { }
    };
    audio.onended = finish;
    audio.onerror = () => {
        log(`Music notification blob playback error for ${userId}`);
        finish();
    };
    audio.onpause = () => {
        if (musicAudioEl === audio && !audio.ended) musicPlaybackState = "paused";
    };
    audio.onplay = () => {
        if (musicAudioEl === audio) musicPlaybackState = "playing";
    };
    try {
        const playCall = origPlay ? origPlay.call(audio) : audio.play();
        await Promise.resolve(playCall);
        log(`Music notification: playing audio for ${userId}`);
    } catch (blobErr) {
        // Fallback to direct data: URI if blob: playback fails
        try {
            const fallbackAudio = new Audio(`data:${mimeType || "audio/mpeg"};base64,${base64}`);
            fallbackAudio.volume = 0.7;
            musicAudioEl = fallbackAudio;
            fallbackAudio.onended = finish;
            fallbackAudio.onerror = finish;
            const fbPlay = origPlay ? origPlay.call(fallbackAudio) : fallbackAudio.play();
            await Promise.resolve(fbPlay);
            log(`Music notification: playing audio via data URI fallback for ${userId}`);
        } catch {
            finish();
            throw blobErr;
        }
    }
}

async function playMusicNotificationForUser(userId: string, url: string) {
    if (!pluginSettings.store.enableMusicNotifications) return;
    if (musicPlaybackState !== "idle") return;

    musicPlaybackState = "resolving";
    log(`Music notification: starting playback for ${userId} -> ${url}`);
    try {
        if (url.startsWith("local:")) {
            let cached = localAudioCache.get(userId);
            if (!cached) {
                if (!DualDiscordNative || typeof DualDiscordNative.getLocalMusicAudio !== "function") {
                    musicPlaybackState = "idle";
                    return;
                }
                const res = await DualDiscordNative.getLocalMusicAudio(userId);
                if (!res?.ok || !res.base64) {
                    musicPlaybackState = "idle";
                    safeToast({ text: res?.message || "Saved audio file not found.", variant: "critical" });
                    return;
                }
                cached = { base64: res.base64, mimeType: res.mimeType || "audio/mpeg" };
                localAudioCache.set(userId, cached);
            }
            if (!pluginSettings.store.enableMusicNotifications || musicPlaybackState !== "resolving") {
                stopMusicNotificationPlayback();
                return;
            }
            await playAudioFromBase64(userId, cached.base64, cached.mimeType);
            return;
        }

        if (!DualDiscordNative || typeof DualDiscordNative.startMusicPlayback !== "function") {
            musicPlaybackState = "idle";
            return;
        }
        const started = await DualDiscordNative.startMusicPlayback(url, userId);
        if (!pluginSettings.store.enableMusicNotifications || musicPlaybackState !== "resolving") {
            stopMusicNotificationPlayback();
            return;
        }
        if (!started?.ok) {
            musicPlaybackState = "idle";
            if (!started?.busy) {
                log(`Music notification playback failed for ${userId}: ${started?.message ?? "unknown error"}`);
                safeToast({ text: started?.message || "Could not play that user's notification song.", variant: "critical" });
            }
            return;
        }

        if (started.mode === "blob" && started.base64) {
            await playAudioFromBase64(userId, started.base64, started.mimeType || "audio/mpeg");
            return;
        }

        musicPlaybackState = "playing";
        log(`Music notification: playing for ${userId}`);
        if (musicPollTimer) clearInterval(musicPollTimer);
        let pollCount = 0;
        musicPollTimer = setInterval(async () => {
            if (musicPlaybackState === "idle" || !pluginSettings.store.enableMusicNotifications) {
                stopMusicNotificationPlayback();
                return;
            }
            try {
                const status = await DualDiscordNative.getMusicPlaybackStatus();
                pollCount++;
                if ((pollCount === 2 || pollCount === 5) && status?.debug) {
                    log(`Music notification status: paused=${status.debug.paused} muted=${status.debug.muted} t=${status.debug.currentTime}s ready=${status.debug.readyState} src=${status.debug.hasSrc} audible=${status.debug.audible} err="${status.debug.ytpError}" url=${status.debug.url}`);
                }
                if (!status?.playing) {
                    stopMusicNotificationPlayback();
                }
            } catch {
                stopMusicNotificationPlayback();
            }
        }, 1000);
    } catch (err) {
        log(`Music notification playback threw: ${err}`);
        stopMusicNotificationPlayback();
    }
}

function onMusicNotificationMessageCreate(event: any) {
    if (!pluginSettings.store.enableMusicNotifications) return;
    if (event?.optimistic) return;
    const msg = event?.message;
    const authorId = msg?.author?.id ? String(msg.author.id) : "";
    if (!authorId) return;

    // Only trigger on direct 1-on-1 DMs, never on server channels or group chats.
    if (event?.guildId || msg?.guild_id) return;
    const channel = msg?.channel_id ? ChannelStore.getChannel(msg.channel_id) as any : null;
    if (!channel || channel.guild_id || channel.guildId || (channel.type !== 1 && !channel.isDM?.())) return;

    const myId = UserStore.getCurrentUser()?.id;
    if (myId && authorId === String(myId)) return;

    // Anti-spam lock: never restart or overlap if a song is resolving, playing, or paused.
    if (musicPlaybackState !== "idle") return;

    const entry = musicNotifMap[authorId];
    if (!entry || !entry.enabled || !entry.url) return;

    void playMusicNotificationForUser(authorId, entry.url);
}

function closeMusicNotifModal() {
    document.getElementById("darko-music-notif-overlay")?.remove();
}

function openMusicNotificationModal(user: any) {
    closeMusicNotifModal();
    const userId = String(user.id);
    const displayName = user.globalName || user.username || userId;
    const existingUrl = musicNotifMap[userId]?.url ?? "";

    const overlay = document.createElement("div");
    overlay.id = "darko-music-notif-overlay";
    Object.assign(overlay.style, {
        position: "fixed", inset: "0", zIndex: "100002", display: "grid",
        placeItems: "center", padding: "18px", boxSizing: "border-box",
        background: "rgba(0,0,0,.48)", backdropFilter: "blur(2px)"
    });

    const panel = document.createElement("section");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-modal", "true");
    panel.setAttribute("aria-label", "Enable Music Notifications");
    Object.assign(panel.style, {
        width: "min(440px, calc(100vw - 36px))", boxSizing: "border-box", padding: "18px",
        border: "1px solid #3a3d43", borderRadius: "13px", background: "#17191d",
        color: "#f2f3f5", boxShadow: "0 20px 64px rgba(0,0,0,.68)",
        fontFamily: "var(--font-primary, Arial, sans-serif)", colorScheme: "dark"
    });

    const title = document.createElement("div");
    title.textContent = "MUSIC NOTIFICATIONS";
    Object.assign(title.style, { fontSize: "13px", letterSpacing: ".14em", fontWeight: "800", color: "#fff" });

    const subtitle = document.createElement("div");
    subtitle.textContent = `Set a YouTube/SoundCloud link or upload an audio file for ${displayName}`;
    Object.assign(subtitle.style, { marginTop: "5px", fontSize: "12px", color: "#a1a5ad" });

    const input = document.createElement("input");
    input.type = "url";
    input.value = existingUrl.startsWith("local:") ? "" : existingUrl;
    input.placeholder = "https://www.youtube.com/watch?v=... or https://soundcloud.com/...";
    input.setAttribute("aria-label", "YouTube or SoundCloud song link");
    Object.assign(input.style, {
        width: "100%", height: "38px", marginTop: "13px", padding: "0 11px",
        boxSizing: "border-box", border: "1px solid #454952", borderRadius: "7px",
        outline: "none", background: "#101216", color: "#fff",
        fontFamily: "inherit", fontSize: "13px"
    });

    const uploadRow = document.createElement("div");
    Object.assign(uploadRow.style, {
        display: "flex", alignItems: "center", gap: "10px", marginTop: "10px"
    });

    const fileInput = document.createElement("input");
    fileInput.type = "file";
    fileInput.accept = "audio/*,.mp3,.wav,.ogg,.m4a,.flac,.webm,.aac";
    fileInput.style.display = "none";

    const uploadBtn = document.createElement("button");
    uploadBtn.type = "button";
    uploadBtn.textContent = "Upload Audio File";
    Object.assign(uploadBtn.style, {
        minHeight: "32px", padding: "0 12px", border: "1px solid #484b53", borderRadius: "6px",
        background: "#22252c", color: "#e4e6eb", fontSize: "12px", fontWeight: "650", cursor: "pointer",
        whiteSpace: "nowrap"
    });
    uploadBtn.addEventListener("click", () => fileInput.click());

    const fileStatus = document.createElement("span");
    fileStatus.textContent = existingUrl.startsWith("local:")
        ? `Saved file: ${existingUrl.slice(6)}`
        : "MP3, WAV, OGG, M4A (instant playback)";
    Object.assign(fileStatus.style, {
        flex: "1", minWidth: "0", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap",
        fontSize: "11px", color: "#9ca3af"
    });

    let pendingFile: { name: string; base64: string; mimeType: string } | null = null;
    fileInput.addEventListener("change", () => {
        const file = fileInput.files?.[0];
        if (!file) return;
        if (file.size > 50 * 1024 * 1024) {
            errorEl.textContent = "Audio file must be 50 MB or smaller.";
            errorEl.style.display = "block";
            return;
        }
        errorEl.style.display = "none";
        pendingFile = null;
        fileStatus.textContent = `Reading: ${file.name}…`;
        saveBtn.disabled = true;
        saveBtn.textContent = "Reading file…";
        const reader = new FileReader();
        reader.onload = () => {
            const dataUrl = String(reader.result || "");
            const comma = dataUrl.indexOf(",");
            if (comma !== -1) {
                pendingFile = {
                    name: file.name,
                    base64: dataUrl.slice(comma + 1),
                    mimeType: file.type || "audio/mpeg"
                };
                fileStatus.textContent = `Ready: ${file.name} (${(file.size / 1024 / 1024).toFixed(2)} MB)`;
            } else {
                fileStatus.textContent = "Could not read file.";
                errorEl.textContent = "Failed to read audio file data.";
                errorEl.style.display = "block";
            }
            saveBtn.disabled = false;
            saveBtn.textContent = "Save & Enable";
        };
        reader.onerror = () => {
            fileStatus.textContent = "Could not read file.";
            errorEl.textContent = "Failed to read selected audio file.";
            errorEl.style.display = "block";
            saveBtn.disabled = false;
            saveBtn.textContent = "Save & Enable";
        };
        reader.readAsDataURL(file);
    });
    uploadRow.append(fileInput, uploadBtn, fileStatus);

    const errorEl = document.createElement("div");
    Object.assign(errorEl.style, {
        display: "none", marginTop: "8px", fontSize: "11px", fontWeight: "600", color: "#fca5a5"
    });

    const btnRow = document.createElement("div");
    Object.assign(btnRow.style, {
        display: "flex", justifyContent: "flex-end", gap: "8px", marginTop: "15px"
    });

    const cancelBtn = document.createElement("button");
    cancelBtn.type = "button";
    cancelBtn.textContent = "Cancel";
    Object.assign(cancelBtn.style, {
        minHeight: "34px", padding: "0 14px", border: "1px solid #484b53", borderRadius: "6px",
        background: "#202329", color: "#e4e6eb", fontSize: "12px", fontWeight: "700", cursor: "pointer"
    });
    cancelBtn.addEventListener("click", closeMusicNotifModal);

    const saveBtn = document.createElement("button");
    saveBtn.type = "button";
    saveBtn.textContent = "Save & Enable";
    Object.assign(saveBtn.style, {
        minHeight: "34px", padding: "0 14px", border: "1px solid #f2f3f5", borderRadius: "6px",
        background: "#f2f3f5", color: "#111", fontSize: "12px", fontWeight: "700", cursor: "pointer"
    });

    const submit = async () => {
        saveBtn.disabled = true;
        saveBtn.textContent = "Saving…";
        try {
            if (pendingFile) {
                if (!DualDiscordNative || typeof DualDiscordNative.saveMusicAudioFile !== "function") {
                    throw new Error("Native helper out of date. Re-run installer and restart Discord.");
                }
                const result = await DualDiscordNative.saveMusicAudioFile(
                    userId,
                    pendingFile.name,
                    pendingFile.base64,
                    pendingFile.mimeType
                );
                if (result?.ok) {
                    localAudioCache.set(userId, { base64: pendingFile.base64, mimeType: pendingFile.mimeType });
                    musicNotifMap = result.map;
                    closeMusicNotifModal();
                    safeToast({ text: `Saved "${pendingFile.name}" for ${displayName}.`, variant: "success" });
                } else {
                    errorEl.textContent = result?.message || "Could not save audio file.";
                    errorEl.style.display = "block";
                }
                return;
            }

            const typedUrl = input.value.trim();
            if (!typedUrl && existingUrl.startsWith("local:")) {
                const result = await DualDiscordNative.setMusicNotification(userId, true, existingUrl);
                if (result?.ok) {
                    musicNotifMap = result.map;
                    closeMusicNotifModal();
                    safeToast({ text: `Music notifications enabled for ${displayName}.`, variant: "success" });
                } else {
                    errorEl.textContent = result?.message || "Could not enable saved audio file.";
                    errorEl.style.display = "block";
                }
                return;
            }

            if (!isSupportedMusicUrl(typedUrl)) {
                errorEl.textContent = "Enter a valid YouTube/SoundCloud link or upload an audio file.";
                errorEl.style.display = "block";
                input.focus();
                return;
            }
            if (!DualDiscordNative || typeof DualDiscordNative.setMusicNotification !== "function") {
                throw new Error("Native helper out of date. Re-run installer and restart Discord.");
            }
            const result = await DualDiscordNative.setMusicNotification(userId, true, typedUrl);
            if (result?.ok) {
                localAudioCache.delete(userId);
                musicNotifMap = result.map;
                closeMusicNotifModal();
                safeToast({ text: `Music notifications enabled for ${displayName}.`, variant: "success" });
            } else {
                errorEl.textContent = result?.message || "Could not save song link.";
                errorEl.style.display = "block";
            }
        } catch (err) {
            errorEl.textContent = err instanceof Error ? err.message : String(err);
            errorEl.style.display = "block";
        } finally {
            saveBtn.disabled = false;
            saveBtn.textContent = "Save & Enable";
        }
    };

    saveBtn.addEventListener("click", () => void submit());
    input.addEventListener("keydown", event => {
        if (event.key === "Enter") {
            event.preventDefault();
            void submit();
        } else if (event.key === "Escape") {
            event.preventDefault();
            closeMusicNotifModal();
        }
    });

    btnRow.append(cancelBtn, saveBtn);
    panel.append(title, subtitle, input, uploadRow, errorEl, btnRow);
    overlay.appendChild(panel);
    overlay.addEventListener("pointerdown", event => { if (event.target === overlay) closeMusicNotifModal(); });
    overlay.addEventListener("keydown", event => { if (event.key === "Escape") closeMusicNotifModal(); });
    document.body.appendChild(overlay);
    input.focus();
    input.select();
}

async function handleToggleMusicNotification(user: any) {
    const userId = String(user.id);
    const displayName = user.globalName || user.username || userId;
    const current = musicNotifMap[userId];
    if (current?.enabled) {
        try {
            if (!DualDiscordNative || typeof DualDiscordNative.setMusicNotification !== "function") {
                throw new Error("Native helper out of date. Re-run installer and restart Discord.");
            }
            const result = await DualDiscordNative.setMusicNotification(userId, false);
            if (result?.ok) {
                localAudioCache.delete(userId);
                musicNotifMap = result.map;
                safeToast({ text: `Music notifications disabled for ${displayName}.`, variant: "success" });
            } else {
                safeToast({ text: result?.message || "Could not update music notifications.", variant: "critical" });
            }
        } catch (err) {
            safeToast({ text: err instanceof Error ? err.message : String(err), variant: "critical" });
        }
        return;
    }
    openMusicNotificationModal(user);
}

function injectUserMenuItem(children: any[], user: any, suffix: string, groupKey: string) {
    if (!user?.id) return;
    const item = pluginSettings.store.enableContextMenuExtras
        ? <Menu.MenuItem id={`fdm-extras-${suffix}`} label="Extra's" action={() => openExtrasPanel(user.id)} />
        : <Menu.MenuItem id={`fdm-follow-${suffix}`} label={followingUserId === user.id ? "Stop Following in VC" : "Follow in VC"} action={() => handleFollowUser(user.id)} />;

    const musicItem = pluginSettings.store.enableMusicNotifications
        ? (
            <Menu.MenuItem
                id={`fdm-music-notif-${suffix}`}
                label={musicNotifMap[String(user.id)]?.enabled ? "Disable Music Notifications" : "Enable Music Notifications"}
                action={() => void handleToggleMusicNotification(user)}
            />
        )
        : null;

    const copyIdGroup = findGroupChildrenByChildId("devmode-copy-id", children, true);
    if (copyIdGroup) {
        copyIdGroup.push(item);
        if (musicItem) copyIdGroup.push(musicItem);
    } else {
        children.push(
            <Menu.MenuGroup key={groupKey}>
                {item}
                {musicItem}
            </Menu.MenuGroup>
        );
    }
}

// ─── Voice Activity Badges ────────────────────────────────────────────────────

const VoiceActivityBadge = ErrorBoundary.wrap(({ userId, isMessage, isProfile, isActionButton }: {
    userId?: string;
    isMessage?: boolean;
    isProfile?: boolean;
    isActionButton?: boolean;
}) => {
    const { enableVoiceBadges, voiceBadgeColor, voiceBadgeEmoji } = pluginSettings.use([
        "enableVoiceBadges",
        "voiceBadgeColor",
        "voiceBadgeEmoji",
    ]);

    const stores = getVoiceStateStores().filter(s => typeof s?.addChangeListener === "function");
    const channelId = useStateFromStores(stores, () => {
        if (!enableVoiceBadges || !userId) return null;
        if (userId === UserStore.getCurrentUser()?.id) return null;
        return getTargetVoiceChannelId(userId);
    });

    if (!enableVoiceBadges || !userId || userId === UserStore.getCurrentUser()?.id || !channelId) {
        return null;
    }

    const ch = ChannelStore.getChannel(channelId) as any;
    if (!ch) return null;
    const isDM = ch.isDM?.() || ch.isMultiUserDM?.() || ch.type === 1 || ch.type === 3;
    if (!isDM && PermissionStore?.can && PermissionsBits?.VIEW_CHANNEL && !PermissionStore.can(PermissionsBits.VIEW_CHANNEL, ch)) {
        return null;
    }

    const gid = ch?.guild_id || ch?.guildId;
    const guild = gid ? GuildStore.getGuild(gid) : null;
    const chName = ch?.name || (gid ? "Voice Channel" : "Call");
    const color = normalizeHexColor(voiceBadgeColor, "#5865F2");
    const label = String(voiceBadgeEmoji ?? "").trim() || "🔊";

    const targetVs = (VoiceStateStore as any)?.getVoiceStateForUser?.(userId);
    const isTargetDeaf = Boolean(targetVs?.deaf || targetVs?.selfDeaf);
    const isTargetMute = !isTargetDeaf && Boolean(targetVs?.mute || targetVs?.selfMute);
    const stateTag = isTargetDeaf ? " [Deafened]" : isTargetMute ? " [Muted]" : "";
    const channelStates = (VoiceStateStore as any)?.getVoiceStatesForChannel?.(channelId);
    const memberCount = channelStates ? Object.keys(channelStates).length : 0;
    const countTag = memberCount > 0 ? ` • ${memberCount} in VC` : "";
    const canConnect = isDM || !PermissionStore?.can || !PermissionsBits?.CONNECT || PermissionStore.can(PermissionsBits.CONNECT, ch);

    const title = (guild?.name
        ? `In VC: ${guild.name} — ${chName}${stateTag}${countTag}`
        : `In VC: ${chName}${stateTag}${countTag}`) + (canConnect ? " (Click to join)" : " (Locked)");

    const onClick = (e: React.MouseEvent<HTMLSpanElement>) => {
        e.preventDefault();
        e.stopPropagation();
        const selectVC = getSelectVoiceChannelFn();
        if (!canConnect) {
            safeToast({ text: "You don't have permission to connect to this voice channel.", variant: "critical" });
            return;
        }
        if ((gid && !guild) || !selectVC) {
            safeToast({ text: "You cannot join this voice channel.", variant: "critical" });
            return;
        }
        try {
            selectVC(channelId);
        } catch {
            safeToast({ text: "Failed to join voice channel.", variant: "critical" });
        }
    };

    return (
        <span
            className="darko-vc-badge"
            role="button"
            tabIndex={0}
            title={title}
            onClick={onClick}
            style={{
                display: "inline-flex",
                alignItems: "center",
                justifyContent: "center",
                marginLeft: isMessage ? "5px" : "4px",
                marginRight: isActionButton ? "4px" : undefined,
                padding: "1px 5px",
                borderRadius: "999px",
                border: `1px solid ${color}`,
                backgroundColor: `${color}24`,
                color,
                fontSize: isProfile ? "12px" : "11px",
                fontWeight: 700,
                lineHeight: 1.15,
                verticalAlign: "middle",
                flexShrink: 0,
                userSelect: "none",
                cursor: "pointer",
            }}
        >
            {label}
        </span>
    );
}, { noop: true });

// ─── Plugin ───────────────────────────────────────────────────────────────────


// ── Windows Taskbar Hover Toolbar (7 Buttons: Cam, Mute, Fake Mute, Deafen, Fake Deafen, AntiMove&Deco, Disconnect) ──
let voiceThumbarTimer: ReturnType<typeof setTimeout> | null = null;
let lastSyncedThumbarKey = "";

function queryButtonByLabel(label: string): HTMLButtonElement | null {
    return document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"], button[aria-label^="${label}"]`);
}

function syncVoiceThumbar(force = false) {
    try {
        const win = (VencordNative as any)?.window;
        if (!win?.setThumbarButtons) return;
        const inVoice = Boolean(SelectedChannelStore?.getVoiceChannelId?.());
        const meStore = (Vencord as any)?.Webpack?.Common?.MediaEngineStore
            ?? (Vencord as any)?.Webpack?.findStore?.("MediaEngineStore");
        const camera = Boolean(meStore?.isVideoEnabled?.());
        const muted = Boolean(meStore?.isSelfMute?.());
        const deafened = Boolean(meStore?.isSelfDeaf?.());
        const fakeMute = Boolean(fake.mute);
        const fakeDeafen = Boolean(fake.deafen);
        const antiMove = Boolean(isAntiMoveDecoEnabled?.());
        const key = inVoice ? `1:${+camera}:${+muted}:${+fakeMute}:${+deafened}:${+fakeDeafen}:${+antiMove}` : "0";
        if (!force && key === lastSyncedThumbarKey) return;
        lastSyncedThumbarKey = key;
        win.setThumbarButtons({
            inVoice,
            camera,
            muted,
            deafened,
            fakeMute,
            fakeDeafen,
            antiMove,
        }).catch((err: any) => {
            lastSyncedThumbarKey = "";
            console.warn("[FakeDeafenMute] setThumbarButtons failed:", err);
        });
    } catch (err) {
        console.warn("[FakeDeafenMute] syncVoiceThumbar error:", err);
    }
}

function scheduleVoiceThumbarSync(delayMs = 80, force = false) {
    if (voiceThumbarTimer) clearTimeout(voiceThumbarTimer);
    voiceThumbarTimer = setTimeout(() => {
        voiceThumbarTimer = null;
        syncVoiceThumbar(force);
    }, delayMs);
}

let lastThumbarAction = "";
let lastThumbarTs = 0;

function handleVoiceThumbarAction(action: string) {
    const now = Date.now();
    if (action === lastThumbarAction && now - lastThumbarTs < 80) return;
    lastThumbarAction = action;
    lastThumbarTs = now;
    try {
        if (action === "camera") {
            const meActions = (Vencord as any)?.Webpack?.findByProps?.("setVideoEnabled");
            const meStore = (Vencord as any)?.Webpack?.Common?.MediaEngineStore
                ?? (Vencord as any)?.Webpack?.findStore?.("MediaEngineStore");
            if (typeof meActions?.setVideoEnabled === "function" && typeof meStore?.isVideoEnabled === "function") {
                meActions.setVideoEnabled(!meStore.isVideoEnabled());
            } else {
                const labels = ["Turn Off Camera", "Turn On Camera", "Turn off Camera", "Turn on Camera", "Share Camera", "Stop Video", "Start Video", "Camera"];
                for (const lbl of labels) {
                    const btn = queryButtonByLabel(lbl);
                    if (btn) { btn.click(); break; }
                }
            }
        } else if (action === "mute") {
            const muteBtn = qButton("Mute") ?? qButton("Unmute");
            if (muteBtn) {
                muteBtn.click();
            } else {
                FluxDispatcher.dispatch({
                    type: "AUDIO_TOGGLE_SELF_MUTE",
                    syncRemote: true,
                    playSoundEffect: true,
                    context: "default"
                });
            }
        } else if (action === "deafen") {
            const deafBtn = qButton("Deafen") ?? qButton("Undeafen");
            if (deafBtn) {
                deafBtn.click();
            } else {
                FluxDispatcher.dispatch({
                    type: "AUDIO_TOGGLE_SELF_DEAF",
                    syncRemote: true,
                    playSoundEffect: true,
                    context: "default"
                });
            }
        } else if (action === "fakeMute") {
            void toggleFake("mute", !fake.mute);
        } else if (action === "fakeDeafen") {
            void toggleFake("deafen", !fake.deafen);
        } else if (action === "antiMove") {
            toggleAntiMoveDeco?.();
        } else if (action === "disconnect") {
            setAntiMoveDecoEnabled?.(false);
            if (typeof VoiceActions?.selectVoiceChannel === "function") {
                VoiceActions.selectVoiceChannel(null);
            } else if (typeof VoiceActionsFallback?.selectVoiceChannel === "function") {
                VoiceActionsFallback.selectVoiceChannel(null);
            }
            FluxDispatcher.dispatch({
                type: "VOICE_CHANNEL_SELECT",
                channelId: null
            });
            const discBtn = queryButtonByLabel("Disconnect");
            if (discBtn) discBtn.click();
        }
    } catch (err) {
        console.warn("[FakeDeafenMute] thumbar click error:", action, err);
    }
    scheduleVoiceThumbarSync(120);
}

function initVoiceThumbar() {
    try {
        lastSyncedThumbarKey = "";
        (window as any).__darkcordThumbarClick = handleVoiceThumbarAction;
        const win = (VencordNative as any)?.window;
        if (!win?.setThumbarButtons) return;
        win.removeThumbarClickListener?.();
        win.onThumbarClick?.((action: string) => handleVoiceThumbarAction(action));
        scheduleVoiceThumbarSync(400, true);
    } catch { }
}

const onAntiMoveThumbarSync = () => scheduleVoiceThumbarSync(40);

function cleanupVoiceThumbar() {
    try {
        lastSyncedThumbarKey = "";
        delete (window as any).__darkcordThumbarClick;
        if (voiceThumbarTimer) {
            clearTimeout(voiceThumbarTimer);
            voiceThumbarTimer = null;
        }
        const win = (VencordNative as any)?.window;
        win?.removeThumbarClickListener?.();
        win?.setThumbarButtons?.({ inVoice: false, camera: false, muted: false, deafened: false, fakeMute: false, fakeDeafen: false, antiMove: false }).catch?.(() => { });
    } catch { }
}

export default definePlugin({
    name: "Darkos Utility Plugin",
    enabledByDefault: true,
    description: "Use the microphone/deafen icon buttons (or right-click Mute/Deafen) to toggle. Use the four-square button beside User Settings to manage unlimited separate Discord account profiles. Others see you muted/deafened while you still speak and hear. Right-click a user to Follow in VC. Made by DARKO.",
    authors: [{ name: "DARKO", id: 1562110903434879088n }],
    dependencies: ["MemberListDecoratorsAPI", "MessageDecorationsAPI"],
    settings: pluginSettings,

    patches: [
        // User Popout, User Profile Modal, Direct Messages Side Profile
        {
            find: "#{intl::USER_PROFILE_PRONOUNS}",
            replacement: {
                match: /(user:(\i).{0,100}onClickDisplayName:\i,trailing:)(\i)/,
                replace: "$1[$self.VoiceActivityBadge({userId:$2.id,isProfile:true}),$3]"
            },
        },
        // Friends List
        {
            find: "null!=this.peopleListItemRef.current",
            replacement: {
                match: /\.isProvisional.{0,50}?className:\i\.\i,children:\[(?<=isFocused:(\i).+?)/,
                replace: "$&$self.VoiceActivityBadge({userId:this?.props?.user?.id,isActionButton:true}),"
            },
        },
    ],

    start() {
        origWS = WebSocket.prototype.send;
        wsHookInstalled = false;
        fake = { mute: false, deafen: false };
        fakeMuteBeforeDeafen = false;
        ensureStyle(); setBodyFlags();
        watchVC(); startCtxObserver(); startDeafenObserver(); startBtnObserver();
        addMemberListDecorator("Darkos Utility Plugin", ({ user }) => user == null ? null : <VoiceActivityBadge userId={user.id} />);
        addMessageDecoration("Darkos Utility Plugin", ({ message }) => message?.author == null ? null : <VoiceActivityBadge userId={message.author.id} isMessage />);
        void loadMusicNotifications();
        window.addEventListener("keydown", onMusicSpacebarStop, true);
        window.addEventListener("darkcord:antimove-changed", onAntiMoveThumbarSync);
        initVoiceThumbar();

        log("Ready");
    },

    stop() {
        if (wsHookInstalled) { WebSocket.prototype.send = origWS; wsHookInstalled = false; }
        fake = { mute: false, deafen: false }; setBodyFlags();
        unsubSelected?.(); unsubSelected = null;
        stopCtxObserver(); stopDeafenObserver(); stopBtnObserver();
        removeMemberListDecorator("Darkos Utility Plugin");
        removeMessageDecoration("Darkos Utility Plugin");
        sfxDepth = 0;
        if (origPlay) { (HTMLMediaElement.prototype as any).play = origPlay; origPlay = null; }
        document.body.removeAttribute("data-vc-suppress-sfx");

        // Follow & Music Notifications cleanup
        window.removeEventListener("keydown", onMusicSpacebarStop, true);
        window.removeEventListener("darkcord:antimove-changed", onAntiMoveThumbarSync);
        cleanupVoiceThumbar();
        stopFollow();
        closeMusicNotifModal();
        stopMusicNotificationPlayback();

        log("Disarmed");
    },

    flux: {
        VOICE_STATE_UPDATES(event: any) {
            onFollowVoiceStateUpdates(event);
            scheduleVoiceThumbarSync(100);
        },
        MESSAGE_CREATE(event: any) {
            onMusicNotificationMessageCreate(event);
        },
    },

    VoiceActivityBadge,

    contextMenus: {
        "user-context": (children: any[], { user }: { user: any }) => {
            injectUserMenuItem(children, user, "user-context", "fdm-user-extra-group");
        },
        "user-profile-actions": (children: any[], { user }: { user: any }) => {
            injectUserMenuItem(children, user, "profile-actions", "fdm-profile-extra-group");
        },
        "user-profile-overflow-menu": (children: any[], { user }: { user: any }) => {
            injectUserMenuItem(children, user, "profile-overflow", "fdm-profile-overflow-extra-group");
        },
    },
});
