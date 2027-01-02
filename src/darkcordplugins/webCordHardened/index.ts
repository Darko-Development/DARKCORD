/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { definePluginSettings } from "@api/Settings";
import { Logger } from "@utils/Logger";
import definePlugin, { OptionType, StartAt } from "@utils/types";

const logger = new Logger("WebCordHardened");

const DISCORD_HOSTS = [
    "discord.com",
    "discordapp.com",
    "discordapp.net",
    "discord.gg",
    "discord.media",
    "discordstatus.com",
] as const;

const TRACKER_HOSTS = [
    "sentry.io",
    "browser-intake-datadoghq.com",
    "amplitude.com",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "google-analytics.com",
    "googletagmanager.com",
    "doubleclick.net",
    "bugsnag.com",
    "rollbar.com",
    "branch.io",
] as const;

const TRACKING_QUERY_PARAMS = [
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "yclid",
    "msclkid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
] as const;

const SAFE_EXTERNAL_PROTOCOLS = new Set(["https:", "http:", "mailto:", "tel:", "sms:"]);

const settings = definePluginSettings({
    blockTelemetry: {
        type: OptionType.BOOLEAN,
        description: "Block Discord telemetry endpoints.",
        default: true,
    },
    blockSentry: {
        type: OptionType.BOOLEAN,
        description: "Block Sentry crash reporting requests.",
        default: true,
    },
    blockFingerprinting: {
        type: OptionType.BOOLEAN,
        description: "Block known browser fingerprinting endpoints.",
        default: true,
    },
    webRtcIcePolicy: {
        type: OptionType.SELECT,
        description: "Choose how WebRTC connections reveal network routes.",
        options: [
            { label: "Relay only", value: "relay", default: true },
            { label: "Public", value: "all" },
        ],
    },
    allowDeviceEnumeration: {
        type: OptionType.BOOLEAN,
        description: "Allow Discord to list media devices.",
        default: false,
    },
    blockNotifications: {
        type: OptionType.BOOLEAN,
        description: "Block notification permission prompts.",
        default: true,
    },
    blockUnsafeExternalProtocols: {
        type: OptionType.BOOLEAN,
        description: "Block unsafe external link protocols.",
        default: true,
    },
    hideDownloadNag: {
        type: OptionType.BOOLEAN,
        description: "Hide Discord desktop download prompts.",
        default: true,
    },
    stripTrackingParams: {
        type: OptionType.BOOLEAN,
        description: "Strip tracking query parameters (utm_*, fbclid, gclid) from external links.",
        default: true,
    },
    protectAuthHeaders: {
        type: OptionType.BOOLEAN,
        description: "Strip Authorization headers if a request targets a non-Discord domain.",
        default: true,
    },
    logBlockedRequests: {
        type: OptionType.BOOLEAN,
        description: "Log blocked privacy requests.",
        default: false,
    },
});

type XhrOpen = typeof XMLHttpRequest.prototype.open;
type XhrSend = typeof XMLHttpRequest.prototype.send;
type XhrSetRequestHeader = typeof XMLHttpRequest.prototype.setRequestHeader;

interface WebKitRTCWindow {
    webkitRTCPeerConnection?: typeof RTCPeerConnection;
}

let originalFetch: typeof window.fetch | null = null;
let originalXhrOpen: XhrOpen | null = null;
let originalXhrSend: XhrSend | null = null;
let originalXhrSetHeader: XhrSetRequestHeader | null = null;
let originalSendBeacon: Navigator["sendBeacon"] | null = null;
let originalWindowOpen: typeof window.open | null = null;
let originalEnumerateDevices: MediaDevices["enumerateDevices"] | null = null;
let originalGetBattery: (() => Promise<unknown>) | null = null;
let originalNotificationRequestPermission: typeof Notification.requestPermission | null = null;
let originalNotificationPermissionDescriptor: PropertyDescriptor | undefined;
let originalConnections: Array<{ name: keyof Window | "webkitRTCPeerConnection"; ctor: typeof RTCPeerConnection; }> = [];
let clickGuardListener: ((e: MouseEvent) => void) | null = null;

const blockedXhrUrls = new WeakMap<XMLHttpRequest, string>();
const xhrTargetUrls = new WeakMap<XMLHttpRequest, URL>();

function matchesHost(hostname: string, root: string): boolean {
    return hostname === root || hostname.endsWith(`.${root}`);
}

function isDiscordHost(hostname: string): boolean {
    return DISCORD_HOSTS.some(root => matchesHost(hostname, root));
}

function getUrl(input: RequestInfo | URL | string): URL | null {
    const rawUrl = input instanceof Request ? input.url : String(input);

    try {
        return new URL(rawUrl, location.href);
    } catch (error) {
        if (settings.store.logBlockedRequests) logger.warn("Could not parse request URL.", error);
        return null;
    }
}

function getBlockedRequestKind(url: URL | null): string | null {
    if (!url) return null;

    const path = url.pathname;

    if (settings.store.blockTelemetry && isDiscordHost(url.hostname) && (
        path.endsWith("/science") ||
        path.endsWith("/track") ||
        path.endsWith("/tracing") ||
        path.endsWith("/metrics") ||
        path.endsWith("/error-reporting") ||
        path.endsWith("/analytics") ||
        path.endsWith("/diagnostics")
    )) {
        return "telemetry";
    }

    if (settings.store.blockSentry && (
        matchesHost(url.hostname, "sentry.io") ||
        (path.includes("/assets/sentry.") && path.endsWith(".js"))
    )) {
        return "sentry";
    }

    if (settings.store.blockFingerprinting && (
        path.startsWith("/cdn-cgi/") ||
        path.endsWith("/api.js") ||
        TRACKER_HOSTS.some(h => h !== "sentry.io" && matchesHost(url.hostname, h))
    )) {
        return "fingerprinting";
    }

    return null;
}

function stripTrackingFromUrl(urlLike: string | URL): string {
    if (!settings.store.stripTrackingParams) return String(urlLike);
    const parsed = getUrl(urlLike);
    if (!parsed || isDiscordHost(parsed.hostname)) return String(urlLike);

    let changed = false;
    for (const param of TRACKING_QUERY_PARAMS) {
        if (parsed.searchParams.has(param)) {
            parsed.searchParams.delete(param);
            changed = true;
        }
    }
    return changed ? parsed.toString() : String(urlLike);
}

function logBlocked(kind: string, url: URL): void {
    if (!settings.store.logBlockedRequests) return;
    logger.info(`Blocked ${kind}: ${url.hostname}${url.pathname}`);
}

function patchFetch(): void {
    if (originalFetch) return;

    originalFetch = window.fetch;

    window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
        const url = getUrl(input);
        const blockedKind = getBlockedRequestKind(url);

        if (blockedKind && url) {
            logBlocked(blockedKind, url);
            return Promise.resolve(new Response(null, {
                status: 204,
                statusText: "Blocked by WebCordHardened",
            }));
        }

        if (settings.store.protectAuthHeaders && url && !isDiscordHost(url.hostname) && url.origin !== location.origin) {
            if (init?.headers) {
                const headers = new Headers(init.headers);
                if (headers.has("authorization")) {
                    headers.delete("authorization");
                    init = { ...init, headers };
                    if (settings.store.logBlockedRequests) logger.warn(`Stripped Authorization header on external fetch to ${url.hostname}`);
                }
            }
            if (input instanceof Request && input.headers.has("authorization")) {
                const headers = new Headers(input.headers);
                headers.delete("authorization");
                input = new Request(input, { headers });
                if (settings.store.logBlockedRequests) logger.warn(`Stripped Authorization header on external Request to ${url.hostname}`);
            }
        }

        return originalFetch!.call(window, input, init);
    };
}

function patchXhr(): void {
    if (originalXhrOpen || originalXhrSend) return;

    originalXhrOpen = XMLHttpRequest.prototype.open;
    originalXhrSend = XMLHttpRequest.prototype.send;
    originalXhrSetHeader = XMLHttpRequest.prototype.setRequestHeader;

    XMLHttpRequest.prototype.open = function (method: string, urlLike: string | URL, async = true, username?: string | null, password?: string | null) {
        const url = getUrl(urlLike);
        if (url) xhrTargetUrls.set(this, url);
        const blockedKind = getBlockedRequestKind(url);

        if (blockedKind && url) {
            logBlocked(blockedKind, url);
            const blobUrl = URL.createObjectURL(new Blob([""], { type: "text/plain" }));
            blockedXhrUrls.set(this, blobUrl);
            return originalXhrOpen!.call(this, "GET", blobUrl, async, username, password);
        }

        return originalXhrOpen!.call(this, method, urlLike, async, username, password);
    };

    XMLHttpRequest.prototype.setRequestHeader = function (name: string, value: string) {
        if (settings.store.protectAuthHeaders && name.toLowerCase() === "authorization") {
            const url = xhrTargetUrls.get(this);
            if (url && !isDiscordHost(url.hostname) && url.origin !== location.origin) {
                if (settings.store.logBlockedRequests) logger.warn(`Blocked Authorization XHR header to ${url.hostname}`);
                return;
            }
        }
        return originalXhrSetHeader!.call(this, name, value);
    };

    XMLHttpRequest.prototype.send = function (body?: Document | XMLHttpRequestBodyInit | null) {
        const blockedUrl = blockedXhrUrls.get(this);

        if (!blockedUrl) return originalXhrSend!.call(this, body);

        this.addEventListener("loadend", () => {
            URL.revokeObjectURL(blockedUrl);
            blockedXhrUrls.delete(this);
        }, { once: true });

        return originalXhrSend!.call(this, null);
    };
}

function patchBeacon(): void {
    if (originalSendBeacon || typeof navigator.sendBeacon !== "function") return;

    originalSendBeacon = navigator.sendBeacon;

    navigator.sendBeacon = function (urlLike: string | URL, data?: BodyInit | null) {
        const url = getUrl(urlLike);
        const blockedKind = getBlockedRequestKind(url);

        if (blockedKind && url) {
            logBlocked(blockedKind, url);
            return true;
        }

        return originalSendBeacon!.call(this, urlLike, data);
    };
}

function patchMediaDevices(): void {
    const { mediaDevices } = navigator;
    if (!mediaDevices) return;

    if (!originalEnumerateDevices && typeof mediaDevices.enumerateDevices === "function") {
        originalEnumerateDevices = mediaDevices.enumerateDevices;

        mediaDevices.enumerateDevices = function () {
            if (!settings.store.allowDeviceEnumeration) return Promise.resolve([]);
            return originalEnumerateDevices!.call(this);
        };
    }
}

function patchNotifications(): void {
    if (typeof Notification === "undefined" || originalNotificationRequestPermission) return;

    originalNotificationRequestPermission = Notification.requestPermission;
    originalNotificationPermissionDescriptor = Object.getOwnPropertyDescriptor(Notification, "permission");

    Notification.requestPermission = (deprecatedCallback?: NotificationPermissionCallback) => {
        if (!settings.store.blockNotifications) {
            return originalNotificationRequestPermission!.call(Notification, deprecatedCallback);
        }

        deprecatedCallback?.("denied");
        return Promise.resolve("denied");
    };

    Object.defineProperty(Notification, "permission", {
        configurable: true,
        get() {
            if (settings.store.blockNotifications) return "denied";

            const getter = originalNotificationPermissionDescriptor?.get;
            if (getter) return getter.call(Notification) as NotificationPermission;

            return originalNotificationPermissionDescriptor?.value as NotificationPermission ?? "default";
        },
    });
}

function isSafeWindowOpenUrl(urlLike: string | URL | undefined): boolean {
    if (!urlLike) return true;

    const url = getUrl(urlLike);
    if (!url) return false;
    if (url.origin === location.origin) return true;

    return SAFE_EXTERNAL_PROTOCOLS.has(url.protocol);
}

function patchWindowOpen(): void {
    if (originalWindowOpen) return;

    originalWindowOpen = window.open;

    window.open = function (url?: string | URL, target?: string, features?: string) {
        if (settings.store.blockUnsafeExternalProtocols && !isSafeWindowOpenUrl(url)) {
            if (settings.store.logBlockedRequests) logger.warn("Blocked unsafe external link.", url);
            return null;
        }

        const cleanedUrl = url ? stripTrackingFromUrl(url) : url;
        const safeFeatures = features
            ? (features.includes("noopener") ? features : `${features},noopener,noreferrer`)
            : "noopener,noreferrer";

        return originalWindowOpen!.call(this, cleanedUrl, target, safeFeatures);
    };
}

function patchFingerprintApis(): void {
    const nav = navigator as Navigator & { getBattery?: () => Promise<unknown>; };
    if (!originalGetBattery && typeof nav.getBattery === "function") {
        originalGetBattery = nav.getBattery;
        nav.getBattery = function () {
            if (settings.store.blockFingerprinting) {
                return Promise.reject(new DOMException("Battery Status API blocked by WebCordHardened", "NotAllowedError"));
            }
            return originalGetBattery!.call(this);
        };
    }
}

function patchLinkClickGuard(): void {
    if (clickGuardListener) return;
    clickGuardListener = (e: MouseEvent) => {
        const target = e.target instanceof Element ? e.target.closest("a[href]") as HTMLAnchorElement | null : null;
        if (!target) return;
        const href = target.getAttribute("href");
        if (!href) return;

        if (target.hasAttribute("ping")) {
            target.removeAttribute("ping");
        }

        if (settings.store.blockUnsafeExternalProtocols && !isSafeWindowOpenUrl(href)) {
            e.preventDefault();
            e.stopPropagation();
            if (settings.store.logBlockedRequests) logger.warn("Blocked unsafe anchor link.", href);
            return;
        }

        if (settings.store.stripTrackingParams && /^https?:/i.test(href)) {
            const cleaned = stripTrackingFromUrl(href);
            if (cleaned !== href) target.setAttribute("href", cleaned);
        }
    };
    document.addEventListener("click", clickGuardListener, true);
}

function getWebRtcConfiguration(configuration?: RTCConfiguration): RTCConfiguration | undefined {
    if (settings.store.webRtcIcePolicy !== "relay") return configuration;

    return {
        ...configuration,
        iceTransportPolicy: "relay",
    };
}

function createPatchedConnection(OriginalConnection: typeof RTCPeerConnection): typeof RTCPeerConnection {
    return class extends OriginalConnection {
        constructor(configuration?: RTCConfiguration) {
            super(getWebRtcConfiguration(configuration));
        }

        setConfiguration(configuration: RTCConfiguration): void {
            super.setConfiguration(getWebRtcConfiguration(configuration));
        }
    };
}

function patchWebRtc(): void {
    if (originalConnections.length) return;

    if (typeof RTCPeerConnection !== "undefined") {
        originalConnections.push({ name: "RTCPeerConnection", ctor: RTCPeerConnection });
        window.RTCPeerConnection = createPatchedConnection(RTCPeerConnection);
    }

    const win = window as Window & WebKitRTCWindow;
    if (typeof win.webkitRTCPeerConnection !== "undefined") {
        originalConnections.push({ name: "webkitRTCPeerConnection", ctor: win.webkitRTCPeerConnection });
        win.webkitRTCPeerConnection = createPatchedConnection(win.webkitRTCPeerConnection);
    }
}

function setHideNag(): void {
    if (!settings.store.hideDownloadNag) return;

    try {
        localStorage.setItem("hideNag", "true");
    } catch (error) {
        logger.warn("Could not hide Discord download prompts.", error);
    }
}

function restoreNetwork(): void {
    if (originalFetch) {
        window.fetch = originalFetch;
        originalFetch = null;
    }

    if (originalXhrOpen) {
        XMLHttpRequest.prototype.open = originalXhrOpen;
        originalXhrOpen = null;
    }

    if (originalXhrSend) {
        XMLHttpRequest.prototype.send = originalXhrSend;
        originalXhrSend = null;
    }

    if (originalXhrSetHeader) {
        XMLHttpRequest.prototype.setRequestHeader = originalXhrSetHeader;
        originalXhrSetHeader = null;
    }

    if (originalSendBeacon) {
        navigator.sendBeacon = originalSendBeacon;
        originalSendBeacon = null;
    }
}

function restorePermissions(): void {
    const { mediaDevices } = navigator;

    if (mediaDevices && originalEnumerateDevices) {
        mediaDevices.enumerateDevices = originalEnumerateDevices;
        originalEnumerateDevices = null;
    }

    if (typeof Notification !== "undefined" && originalNotificationRequestPermission) {
        Notification.requestPermission = originalNotificationRequestPermission;
        originalNotificationRequestPermission = null;

        if (originalNotificationPermissionDescriptor) {
            Object.defineProperty(Notification, "permission", originalNotificationPermissionDescriptor);
        } else {
            Reflect.deleteProperty(Notification, "permission");
        }
    }
}

function restoreWindowOpen(): void {
    if (originalWindowOpen) {
        window.open = originalWindowOpen;
        originalWindowOpen = null;
    }
    if (originalGetBattery) {
        (navigator as Navigator & { getBattery?: () => Promise<unknown>; }).getBattery = originalGetBattery;
        originalGetBattery = null;
    }
    if (clickGuardListener) {
        document.removeEventListener("click", clickGuardListener, true);
        clickGuardListener = null;
    }
}

function restoreWebRtc(): void {
    if (!originalConnections.length) return;

    const win = window as Window & WebKitRTCWindow;

    for (const { name, ctor } of originalConnections) {
        if (name === "webkitRTCPeerConnection") {
            win.webkitRTCPeerConnection = ctor;
        } else {
            window.RTCPeerConnection = ctor;
        }
    }

    originalConnections = [];
}

export default definePlugin({
    name: "WebCordHardened",
    description: "Adds WebCord privacy & security hardening with telemetry blocking, token header protection, tracking-param stripping, permission guards, and WebRTC protections.",
    authors: [{ name: ".zp", id: 1020801845490356245n }],
    tags: ["Privacy", "Utility", "Voice"],
    enabledByDefault: true,
    required: true,
    settings,
    startAt: StartAt.Init,

    start() {
        patchFetch();
        patchXhr();
        patchBeacon();
        patchMediaDevices();
        patchNotifications();
        patchWindowOpen();
        patchFingerprintApis();
        patchLinkClickGuard();
        patchWebRtc();
        setHideNag();
    },

    stop() {
        restoreNetwork();
        restorePermissions();
        restoreWindowOpen();
        restoreWebRtc();
    },
});
