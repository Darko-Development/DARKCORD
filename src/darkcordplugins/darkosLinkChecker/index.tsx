/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { findGroupChildrenByChildId, NavContextMenuPatchCallback } from "@api/ContextMenu";
import { DataStore } from "@api/index";
import { definePluginSettings } from "@api/Settings";
import { Button } from "@components/Button";
import definePlugin, { OptionType, PluginNative } from "@utils/types";
import { Menu, React, showToast, Toasts } from "@webpack/common";
import type { FileCheckResult, LinkCheckResult } from "./native";

const Native = (
    VencordNative.pluginHelpers["Darko's Link & File Checker"] ??
    VencordNative.pluginHelpers["Darko's Link Checker"] ??
    VencordNative.pluginHelpers.DarkosLinkChecker
) as PluginNative<typeof import("./native")>;

const STORE_KEY = "DarkosLinkChecker_badLinks_v1";
const FILE_STORE_KEY = "DarkosLinkChecker_badFiles_v1";

interface FlaggedLinkRecord {
    url: string;
    finalUrl: string;
    hostname: string;
    finalHostname: string;
    severity: "suspicious" | "dangerous";
    reasons: string[];
    vtReportUrl?: string;
    flaggedAt: number;
}

interface FlaggedFileRecord {
    url: string;
    filename: string;
    sha256?: string;
    severity: "suspicious" | "dangerous";
    reasons: string[];
    vtReportUrl?: string;
    flaggedAt: number;
}

interface MessageAttachmentInfo {
    url: string;
    filename: string;
    contentType?: string;
    size?: number;
}

const flaggedByUrl = new Map<string, FlaggedLinkRecord>();
const flaggedByHost = new Map<string, FlaggedLinkRecord>();
const flaggedFilesByUrl = new Map<string, FlaggedFileRecord>();
let observer: MutationObserver | null = null;
let rafId: number | null = null;

function safeToast(message: string, type: number) {
    try {
        showToast(message, type);
    } catch {
        console.log("[Darko's Link & File Checker]", message);
    }
}

function normalizeUrl(raw: string): string {
    try {
        const u = new URL(raw.trim());
        u.hash = "";
        return u.toString().replace(/\/$/, "");
    } catch {
        return raw.trim().replace(/\/$/, "");
    }
}

function normalizeHost(hostname: string): string {
    return (hostname || "").toLowerCase().replace(/^www\./, "").replace(/\.$/, "");
}

function openExternalUrl(url: string) {
    if (!url || !/^https?:\/\//i.test(url)) return;
    try {
        window.open(url, "_blank", "noopener,noreferrer");
    } catch (e) {
        console.error("[Darko's Link & File Checker] Failed to open URL:", url, e);
    }
}

function extractUrlsFromMessage(message: any): string[] {
    const found = new Set<string>();
    const urlRegex = /https?:\/\/[^\s<>"'`)\]]+/gi;

    if (typeof message?.content === "string") {
        const matches = message.content.match(urlRegex);
        if (matches) {
            for (const m of matches) {
                found.add(m.replace(/[.,;:!?]+$/, ""));
            }
        }
    }

    if (Array.isArray(message?.embeds)) {
        for (const embed of message.embeds) {
            if (typeof embed?.url === "string" && /^https?:\/\//i.test(embed.url)) {
                found.add(embed.url);
            }
        }
    }

    return Array.from(found);
}

function extractAttachmentsFromMessage(message: any): MessageAttachmentInfo[] {
    const list: MessageAttachmentInfo[] = [];
    const seen = new Set<string>();

    if (Array.isArray(message?.attachments)) {
        for (const att of message.attachments) {
            const url = att?.url || att?.proxy_url || "";
            if (!url || !/^https?:\/\//i.test(url)) continue;
            const norm = normalizeUrl(url);
            if (seen.has(norm)) continue;
            seen.add(norm);
            list.push({
                url,
                filename: att?.filename || "attachment",
                contentType: att?.content_type || att?.contentType,
                size: typeof att?.size === "number" ? att.size : undefined
            });
        }
    }

    if (Array.isArray(message?.embeds)) {
        for (const embed of message.embeds) {
            const mediaUrl = embed?.image?.url || embed?.image?.proxyURL || embed?.thumbnail?.url || embed?.thumbnail?.proxyURL;
            if (typeof mediaUrl === "string" && /^https?:\/\//i.test(mediaUrl)) {
                const norm = normalizeUrl(mediaUrl);
                if (!seen.has(norm)) {
                    seen.add(norm);
                    list.push({ url: mediaUrl, filename: "embedded-image" });
                }
            }
        }
    }

    return list;
}

async function loadFlaggedRecords() {
    try {
        const saved = await DataStore.get<Record<string, FlaggedLinkRecord>>(STORE_KEY);
        flaggedByUrl.clear();
        flaggedByHost.clear();
        if (saved && typeof saved === "object") {
            for (const record of Object.values(saved)) {
                if (!record?.url) continue;
                flaggedByUrl.set(normalizeUrl(record.url), record);
                if (record.finalUrl) {
                    flaggedByUrl.set(normalizeUrl(record.finalUrl), record);
                }
                if (record.finalHostname && record.severity === "dangerous") {
                    flaggedByHost.set(normalizeHost(record.finalHostname), record);
                }
            }
        }
    } catch (e) {
        console.error("[Darko's Link & File Checker] Failed to load flagged links:", e);
    }

    try {
        const savedFiles = await DataStore.get<Record<string, FlaggedFileRecord>>(FILE_STORE_KEY);
        flaggedFilesByUrl.clear();
        if (savedFiles && typeof savedFiles === "object") {
            for (const rec of Object.values(savedFiles)) {
                if (!rec?.url) continue;
                flaggedFilesByUrl.set(normalizeUrl(rec.url), rec);
            }
        }
    } catch (e) {
        console.error("[Darko's Link & File Checker] Failed to load flagged files:", e);
    }
}

async function persistFlaggedLinks() {
    try {
        const obj: Record<string, FlaggedLinkRecord> = {};
        for (const [key, rec] of flaggedByUrl.entries()) {
            obj[key] = rec;
        }
        await DataStore.set(STORE_KEY, obj);
    } catch (e) {
        console.error("[Darko's Link & File Checker] Failed to save flagged links:", e);
    }
}

async function persistFlaggedFiles() {
    try {
        const obj: Record<string, FlaggedFileRecord> = {};
        for (const [key, rec] of flaggedFilesByUrl.entries()) {
            obj[key] = rec;
        }
        await DataStore.set(FILE_STORE_KEY, obj);
    } catch (e) {
        console.error("[Darko's Link & File Checker] Failed to save flagged files:", e);
    }
}

function getFlagRecordForHref(href: string): FlaggedLinkRecord | null {
    if (!href) return null;
    const norm = normalizeUrl(href);
    const direct = flaggedByUrl.get(norm);
    if (direct) return direct;

    try {
        const host = normalizeHost(new URL(href).hostname);
        if (host && flaggedByHost.has(host)) {
            return flaggedByHost.get(host)!;
        }
    } catch { }
    return null;
}

function getFlagRecordForFileUrl(url: string): FlaggedFileRecord | null {
    if (!url) return null;
    return flaggedFilesByUrl.get(normalizeUrl(url)) ?? null;
}

function applyStylesToDom(root: ParentNode = document) {
    const links = root.querySelectorAll<HTMLAnchorElement>('[id^="message-content-"] a[href]');
    for (const a of links) {
        const href = a.href || a.getAttribute("href") || "";
        const rec = getFlagRecordForHref(href);
        if (rec) {
            if (a.getAttribute("data-darko-bad-link") !== "true") {
                a.setAttribute("data-darko-bad-link", "true");
            }
            const label = rec.severity === "dangerous" ? "DANGEROUS" : "SUSPICIOUS";
            const tooltip = `[Darko's Link & File Checker - ${label}] ${rec.reasons.join(" | ")}${rec.finalUrl && rec.finalUrl !== rec.url ? ` (Destination: ${rec.finalUrl})` : ""}`;
            if (a.getAttribute("title") !== tooltip) {
                a.setAttribute("title", tooltip);
            }
        } else if (a.hasAttribute("data-darko-bad-link")) {
            a.removeAttribute("data-darko-bad-link");
            a.removeAttribute("title");
        }
    }

    // Highlight flagged image/file attachments
    const mediaEls = root.querySelectorAll<HTMLElement>('[id^="message-accessories-"] a[href], [id^="message-accessories-"] img[src]');
    for (const el of mediaEls) {
        const src = (el as HTMLAnchorElement).href || (el as HTMLImageElement).src || "";
        if (!src) continue;
        const basePath = src.split("?")[0];
        let matched: FlaggedFileRecord | null = getFlagRecordForFileUrl(src);
        if (!matched) {
            for (const [k, rec] of flaggedFilesByUrl.entries()) {
                if (k.split("?")[0] === basePath) {
                    matched = rec;
                    break;
                }
            }
        }

        const target = el.closest<HTMLElement>('[class*="attachment_"], [class*="imageWrapper_"]') ?? el;
        if (matched) {
            if (target.getAttribute("data-darko-bad-file") !== "true") {
                target.setAttribute("data-darko-bad-file", "true");
            }
            const label = matched.severity === "dangerous" ? "DANGEROUS" : "SUSPICIOUS";
            const tooltip = `[Darko's Link & File Checker - ${label}] ${matched.filename}: ${matched.reasons.join(" | ")}`;
            if (target.getAttribute("title") !== tooltip) {
                target.setAttribute("title", tooltip);
            }
        } else if (target.hasAttribute("data-darko-bad-file")) {
            target.removeAttribute("data-darko-bad-file");
            target.removeAttribute("title");
        }
    }
}

let scanTimer: ReturnType<typeof setTimeout> | null = null;

function scheduleScan() {
    if (document.hidden) return;
    if (flaggedByUrl.size === 0 && flaggedByHost.size === 0 && flaggedFilesByUrl.size === 0) return;
    if (scanTimer != null || rafId != null) return;
    scanTimer = setTimeout(() => {
        scanTimer = null;
        rafId = requestAnimationFrame(() => {
            rafId = null;
            applyStylesToDom(document);
        });
    }, 300);
}

async function flagLinkResult(result: LinkCheckResult) {
    const rec: FlaggedLinkRecord = {
        url: result.url,
        finalUrl: result.finalUrl,
        hostname: result.hostname,
        finalHostname: result.finalHostname,
        severity: result.severity === "dangerous" ? "dangerous" : "suspicious",
        reasons: result.reasons.length ? result.reasons : ["Flagged as unsafe"],
        vtReportUrl: result.vtReportUrl,
        flaggedAt: Date.now()
    };
    flaggedByUrl.set(normalizeUrl(result.url), rec);
    if (result.finalUrl) {
        flaggedByUrl.set(normalizeUrl(result.finalUrl), rec);
    }
    if (result.finalHostname && rec.severity === "dangerous") {
        flaggedByHost.set(normalizeHost(result.finalHostname), rec);
    }
    await persistFlaggedLinks();
    applyStylesToDom(document);
}

async function flagFileResult(result: FileCheckResult) {
    const rec: FlaggedFileRecord = {
        url: result.url,
        filename: result.filename,
        sha256: result.sha256,
        severity: result.severity === "dangerous" ? "dangerous" : "suspicious",
        reasons: result.reasons.length ? result.reasons : ["Flagged as unsafe"],
        vtReportUrl: result.vtReportUrl,
        flaggedAt: Date.now()
    };
    flaggedFilesByUrl.set(normalizeUrl(result.url), rec);
    await persistFlaggedFiles();
    applyStylesToDom(document);
}

async function unflagUrl(href: string) {
    const norm = normalizeUrl(href);
    const existing = flaggedByUrl.get(norm);
    flaggedByUrl.delete(norm);
    if (existing?.finalUrl) {
        flaggedByUrl.delete(normalizeUrl(existing.finalUrl));
    }
    if (existing?.finalHostname) {
        flaggedByHost.delete(normalizeHost(existing.finalHostname));
    }
    await persistFlaggedLinks();
    applyStylesToDom(document);
    safeToast("Removed link from flagged list.", Toasts.Type.INFO);
}

async function unflagFile(url: string) {
    flaggedFilesByUrl.delete(normalizeUrl(url));
    await persistFlaggedFiles();
    applyStylesToDom(document);
    safeToast("Removed file/image from flagged list.", Toasts.Type.INFO);
}

const settings = definePluginSettings({
    followRedirects: {
        type: OptionType.BOOLEAN,
        description: "Safely trace redirects (HEAD/GET headers only) to catch shortened IP loggers and hidden malware links.",
        default: true
    },
    virusTotalApiKey: {
        type: OptionType.STRING,
        description: "Optional VirusTotal API key for full multi-engine URL & SHA-256 file scanning (URLhaus, MalwareBazaar, magic-byte, and IP logger checks work without a key).",
        default: "",
        placeholder: "Optional VT API key..."
    },
    autoOpenVirusTotal: {
        type: OptionType.BOOLEAN,
        description: "Automatically open the VirusTotal report page in your browser after checking a link or file.",
        default: false
    },
    clearAllFlagged: {
        type: OptionType.COMPONENT,
        component: () => (
            <Button
                variant="dangerPrimary"
                onClick={async () => {
                    flaggedByUrl.clear();
                    flaggedByHost.clear();
                    flaggedFilesByUrl.clear();
                    await DataStore.del(STORE_KEY);
                    await DataStore.del(FILE_STORE_KEY);
                    applyStylesToDom(document);
                    safeToast("Cleared all permanently flagged links and files.", Toasts.Type.SUCCESS);
                }}
            >
                Clear All Flagged Links & Files
            </Button>
        )
    }
});

async function runCheckForUrls(urls: string[]) {
    if (urls.length === 0) return;

    safeToast(
        urls.length === 1
            ? "Checking link safety (+ VirusTotal)..."
            : `Checking ${urls.length} links (+ VirusTotal)...`,
        Toasts.Type.MESSAGE
    );

    let badCount = 0;
    const summaryReasons: string[] = [];
    let lastVtSummary: string | undefined;
    let lastVtUrl: string | undefined;

    for (const url of urls) {
        try {
            const res = await Native.checkLink(url, {
                virusTotalApiKey: settings.store.virusTotalApiKey,
                followRedirects: settings.store.followRedirects
            });

            if (res?.vtSummary) lastVtSummary = res.vtSummary;
            if (res?.vtReportUrl) lastVtUrl = res.vtReportUrl;

            if (res?.isBad) {
                badCount++;
                await flagLinkResult(res);
                if (res.reasons.length > 0) {
                    summaryReasons.push(res.reasons[0]);
                }
            }
        } catch (err) {
            console.error("[Darko's Link & File Checker] Check failed for", url, err);
            safeToast("Link check failed. Check console for details.", Toasts.Type.FAILURE);
            return;
        }
    }

    if (settings.store.autoOpenVirusTotal && lastVtUrl) {
        openExternalUrl(lastVtUrl);
    }

    const vtNote = lastVtSummary ? ` [VT: ${lastVtSummary}]` : "";
    if (badCount > 0) {
        const firstReason = summaryReasons[0] ? `: ${summaryReasons[0]}` : "";
        safeToast(
            `⚠ UNSAFE! Flagged ${badCount} link(s) permanently red${firstReason}${vtNote}`,
            Toasts.Type.FAILURE
        );
    } else {
        safeToast(
            urls.length === 1
                ? `Link looks safe (no IP logger or malware found).${vtNote}`
                : `All ${urls.length} links look safe.${vtNote}`,
            Toasts.Type.SUCCESS
        );
    }
}

async function runCheckForFiles(files: MessageAttachmentInfo[]) {
    if (files.length === 0) return;

    safeToast(
        files.length === 1
            ? `Scanning "${files[0].filename}" (+ VirusTotal)...`
            : `Scanning ${files.length} files/images (+ VirusTotal)...`,
        Toasts.Type.MESSAGE
    );

    let badCount = 0;
    const summaryReasons: string[] = [];
    let lastVtSummary: string | undefined;
    let lastVtUrl: string | undefined;

    for (const file of files) {
        try {
            const res = await Native.checkFile(file, {
                virusTotalApiKey: settings.store.virusTotalApiKey
            });

            if (res?.vtSummary) lastVtSummary = res.vtSummary;
            if (res?.vtReportUrl) lastVtUrl = res.vtReportUrl;

            if (res?.isBad) {
                badCount++;
                await flagFileResult(res);
                if (res.reasons.length > 0) {
                    summaryReasons.push(res.reasons[0]);
                }
            }
        } catch (err) {
            console.error("[Darko's Link & File Checker] File check failed for", file.filename, err);
            safeToast("File/image check failed. Check console for details.", Toasts.Type.FAILURE);
            return;
        }
    }

    if (settings.store.autoOpenVirusTotal && lastVtUrl) {
        openExternalUrl(lastVtUrl);
    }

    const vtNote = lastVtSummary ? ` [VT: ${lastVtSummary}]` : "";
    if (badCount > 0) {
        const firstReason = summaryReasons[0] ? `: ${summaryReasons[0]}` : "";
        safeToast(
            `⚠ UNSAFE! Flagged ${badCount} file(s)/image(s) red${firstReason}${vtNote}`,
            Toasts.Type.FAILURE
        );
    } else {
        safeToast(
            files.length === 1
                ? `"${files[0].filename}" looks safe.${vtNote}`
                : `All ${files.length} files/images look safe.${vtNote}`,
            Toasts.Type.SUCCESS
        );
    }
}

const ShieldCheckIcon = () => (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
        <path d="m9 12 2 2 4-4" />
    </svg>
);

const messageContextMenuPatch: NavContextMenuPatchCallback = (
    children,
    props: { message?: any; itemHref?: string; itemSrc?: string; }
) => {
    if (!Array.isArray(children) || !props?.message) return;

    const clickedHref = typeof props.itemHref === "string" && /^https?:\/\//i.test(props.itemHref)
        ? props.itemHref
        : null;
    const clickedSrc = typeof props.itemSrc === "string" && /^https?:\/\//i.test(props.itemSrc)
        ? props.itemSrc
        : null;

    const messageUrls = extractUrlsFromMessage(props.message);
    const attachments = extractAttachmentsFromMessage(props.message);

    // If user right-clicked an image directly that isn't in attachments, add it
    const allFiles: MessageAttachmentInfo[] = [...attachments];
    if (clickedSrc && !allFiles.some(a => normalizeUrl(a.url) === normalizeUrl(clickedSrc))) {
        allFiles.unshift({ url: clickedSrc, filename: "image" });
    }

    if (!clickedHref && messageUrls.length === 0 && allFiles.length === 0) return;

    const menuItems: any[] = [];

    if (clickedHref || messageUrls.length > 0) {
        const primaryUrl = clickedHref ?? messageUrls[0];
        const isAlreadyFlagged = Boolean(getFlagRecordForHref(primaryUrl));

        menuItems.push(
            <Menu.MenuItem
                key="darko-check-link"
                id="darko-link-checker-check"
                label={clickedHref ? "Check Link Safety (VirusTotal)" : messageUrls.length === 1 ? "Check Link Safety (VirusTotal)" : `Check All Links (${messageUrls.length})`}
                icon={ShieldCheckIcon}
                leadingAccessory={{ type: "icon", icon: ShieldCheckIcon }}
                action={() => {
                    void runCheckForUrls(clickedHref ? [clickedHref] : messageUrls);
                }}
            />
        );

        if (clickedHref && messageUrls.length > 1) {
            menuItems.push(
                <Menu.MenuItem
                    key="darko-check-all-links"
                    id="darko-link-checker-check-all"
                    label={`Check All Links in Message (${messageUrls.length})`}
                    action={() => {
                        void runCheckForUrls(messageUrls);
                    }}
                />
            );
        }

        if (isAlreadyFlagged) {
            menuItems.push(
                <Menu.MenuItem
                    key="darko-unflag-link"
                    id="darko-link-checker-unflag"
                    label="Remove Link Red Warning"
                    color="danger"
                    action={() => {
                        void unflagUrl(primaryUrl);
                    }}
                />
            );
        }
    }

    if (allFiles.length > 0) {
        const primaryFile = clickedSrc
            ? (allFiles.find(a => normalizeUrl(a.url) === normalizeUrl(clickedSrc)) ?? allFiles[0])
            : allFiles[0];
        const isFileFlagged = Boolean(getFlagRecordForFileUrl(primaryFile.url));

        menuItems.push(
            <Menu.MenuItem
                key="darko-check-file"
                id="darko-file-checker-check"
                label={allFiles.length === 1 ? "Check File/Image Safety (VirusTotal)" : `Check All Files/Images (${allFiles.length})`}
                icon={ShieldCheckIcon}
                leadingAccessory={{ type: "icon", icon: ShieldCheckIcon }}
                action={() => {
                    void runCheckForFiles(allFiles);
                }}
            />
        );

        if (isFileFlagged) {
            menuItems.push(
                <Menu.MenuItem
                    key="darko-unflag-file"
                    id="darko-file-checker-unflag"
                    label="Remove File/Image Red Warning"
                    color="danger"
                    action={() => {
                        void unflagFile(primaryFile.url);
                    }}
                />
            );
        }
    }

    const group = findGroupChildrenByChildId("copy-text", children) ?? findGroupChildrenByChildId("copy-link", children);
    if (group) {
        group.push(<Menu.MenuSeparator key="darko-link-checker-sep" />, ...menuItems);
    } else {
        children.push(<Menu.MenuSeparator key="darko-link-checker-sep" />, ...menuItems);
    }
};

export default definePlugin({
    name: "Darko's Link & File Checker",
    description: "Right-click any message link, image, or file attachment to check for IP loggers, phishing, malware, spoofed files, and hidden redirects (with VirusTotal support). Bad items turn permanently red.",
    authors: [{ name: "Darko", id: 0n }],
    enabledByDefault: true,
    settings,

    contextMenus: {
        message: messageContextMenuPatch
    },

    async start() {
        await loadFlaggedRecords();
        applyStylesToDom(document);

        observer = new MutationObserver(() => {
            scheduleScan();
        });
        observer.observe(document.body, {
            childList: true,
            subtree: true
        });
    },

    stop() {
        if (observer) {
            observer.disconnect();
            observer = null;
        }
        if (scanTimer != null) {
            clearTimeout(scanTimer);
            scanTimer = null;
        }
        if (rafId != null) {
            cancelAnimationFrame(rafId);
            rafId = null;
        }
        const flaggedLinks = document.querySelectorAll<HTMLAnchorElement>('a[data-darko-bad-link="true"]');
        for (const a of flaggedLinks) {
            a.removeAttribute("data-darko-bad-link");
            a.removeAttribute("title");
        }
        const flaggedFiles = document.querySelectorAll<HTMLElement>('[data-darko-bad-file="true"]');
        for (const el of flaggedFiles) {
            el.removeAttribute("data-darko-bad-file");
            el.removeAttribute("title");
        }
    }
});
