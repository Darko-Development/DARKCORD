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
import type { LinkCheckResult } from "./native";

const Native = (
    VencordNative.pluginHelpers["Darko's Link Checker"] ??
    VencordNative.pluginHelpers.DarkosLinkChecker
) as PluginNative<typeof import("./native")>;

const STORE_KEY = "DarkosLinkChecker_badLinks_v1";

interface FlaggedLinkRecord {
    url: string;
    finalUrl: string;
    hostname: string;
    finalHostname: string;
    severity: "suspicious" | "dangerous";
    reasons: string[];
    flaggedAt: number;
}

const flaggedByUrl = new Map<string, FlaggedLinkRecord>();
const flaggedByHost = new Map<string, FlaggedLinkRecord>();
let observer: MutationObserver | null = null;
let rafId: number | null = null;

function safeToast(message: string, type: number) {
    try {
        showToast(message, type);
    } catch {
        // Guard against Discord build toast map regressions
        console.log("[Darko's Link Checker]", message);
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

async function loadFlaggedLinks() {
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
        console.error("[Darko's Link Checker] Failed to load flagged links:", e);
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
        console.error("[Darko's Link Checker] Failed to save flagged links:", e);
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

function applyStylesToLinks(root: ParentNode = document) {
    const links = root.querySelectorAll<HTMLAnchorElement>('[id^="message-content-"] a[href]');
    for (const a of links) {
        const href = a.href || a.getAttribute("href") || "";
        const rec = getFlagRecordForHref(href);
        if (rec) {
            if (a.getAttribute("data-darko-bad-link") !== "true") {
                a.setAttribute("data-darko-bad-link", "true");
            }
            const label = rec.severity === "dangerous" ? "DANGEROUS" : "SUSPICIOUS";
            const tooltip = `[Darko's Link Checker - ${label}] ${rec.reasons.join(" | ")}${rec.finalUrl && rec.finalUrl !== rec.url ? ` (Destination: ${rec.finalUrl})` : ""}`;
            if (a.getAttribute("title") !== tooltip) {
                a.setAttribute("title", tooltip);
            }
        } else if (a.hasAttribute("data-darko-bad-link")) {
            a.removeAttribute("data-darko-bad-link");
            a.removeAttribute("title");
        }
    }
}

function scheduleScan() {
    if (rafId != null) return;
    rafId = requestAnimationFrame(() => {
        rafId = null;
        applyStylesToLinks(document);
    });
}

async function flagResult(result: LinkCheckResult) {
    const rec: FlaggedLinkRecord = {
        url: result.url,
        finalUrl: result.finalUrl,
        hostname: result.hostname,
        finalHostname: result.finalHostname,
        severity: result.severity === "dangerous" ? "dangerous" : "suspicious",
        reasons: result.reasons.length ? result.reasons : ["Flagged as unsafe"],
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
    applyStylesToLinks(document);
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
    applyStylesToLinks(document);
    safeToast("Removed link from flagged list.", Toasts.Type.INFO);
}

const settings = definePluginSettings({
    followRedirects: {
        type: OptionType.BOOLEAN,
        description: "Safely trace redirects (HEAD/GET headers only) to catch shortened IP loggers and hidden malware links.",
        default: true
    },
    virusTotalApiKey: {
        type: OptionType.STRING,
        description: "Optional VirusTotal API key for extra multi-engine malware scanning (URLhaus + IP logger checks work without a key).",
        default: "",
        placeholder: "Optional VT API key..."
    },
    clearAllFlagged: {
        type: OptionType.COMPONENT,
        component: () => (
            <Button
                variant="dangerPrimary"
                onClick={async () => {
                    flaggedByUrl.clear();
                    flaggedByHost.clear();
                    await DataStore.del(STORE_KEY);
                    applyStylesToLinks(document);
                    safeToast("Cleared all permanently flagged links.", Toasts.Type.SUCCESS);
                }}
            >
                Clear All Flagged Links
            </Button>
        )
    }
});

async function runCheckForUrls(urls: string[]) {
    if (urls.length === 0) return;

    safeToast(
        urls.length === 1
            ? "Checking link safety..."
            : `Checking ${urls.length} links...`,
        Toasts.Type.MESSAGE
    );

    let badCount = 0;
    const summaryReasons: string[] = [];

    for (const url of urls) {
        try {
            const res = await Native.checkLink(url, {
                virusTotalApiKey: settings.store.virusTotalApiKey,
                followRedirects: settings.store.followRedirects
            });

            if (res?.isBad) {
                badCount++;
                await flagResult(res);
                if (res.reasons.length > 0) {
                    summaryReasons.push(res.reasons[0]);
                }
            }
        } catch (err) {
            console.error("[Darko's Link Checker] Check failed for", url, err);
            safeToast("Link check failed. Check console for details.", Toasts.Type.FAILURE);
            return;
        }
    }

    if (badCount > 0) {
        const firstReason = summaryReasons[0] ? `: ${summaryReasons[0]}` : "";
        safeToast(
            `⚠ UNSAFE! Flagged ${badCount} link(s) permanently red${firstReason}`,
            Toasts.Type.FAILURE
        );
    } else {
        safeToast(
            urls.length === 1
                ? "Link looks safe (no IP logger or malware found)."
                : `All ${urls.length} links look safe.`,
            Toasts.Type.SUCCESS
        );
    }
}

const LinkCheckerIcon = () => (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
        <path d="m9 12 2 2 4-4" />
    </svg>
);

const messageContextMenuPatch: NavContextMenuPatchCallback = (children, props: { message?: any; itemHref?: string; }) => {
    if (!Array.isArray(children) || !props?.message) return;

    const clickedHref = typeof props.itemHref === "string" && /^https?:\/\//i.test(props.itemHref)
        ? props.itemHref
        : null;
    const messageUrls = extractUrlsFromMessage(props.message);

    if (!clickedHref && messageUrls.length === 0) return;

    const primaryUrl = clickedHref ?? messageUrls[0];
    const isAlreadyFlagged = Boolean(getFlagRecordForHref(primaryUrl));

    const menuItems: any[] = [
        <Menu.MenuItem
            key="darko-check-link"
            id="darko-link-checker-check"
            label={clickedHref ? "Check Link Safety" : messageUrls.length === 1 ? "Check Link Safety" : `Check All Links (${messageUrls.length})`}
            icon={LinkCheckerIcon}
            leadingAccessory={{ type: "icon", icon: LinkCheckerIcon }}
            action={() => {
                void runCheckForUrls(clickedHref ? [clickedHref] : messageUrls);
            }}
        />
    ];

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
                label="Remove Red Warning Flag"
                color="danger"
                action={() => {
                    void unflagUrl(primaryUrl);
                }}
            />
        );
    }

    const group = findGroupChildrenByChildId("copy-text", children) ?? findGroupChildrenByChildId("copy-link", children);
    if (group) {
        group.push(<Menu.MenuSeparator key="darko-link-checker-sep" />, ...menuItems);
    } else {
        children.push(<Menu.MenuSeparator key="darko-link-checker-sep" />, ...menuItems);
    }
};

export default definePlugin({
    name: "Darko's Link Checker",
    description: "Right-click any message link to check for IP loggers, phishing, malware, and hidden redirects. Bad links turn permanently red.",
    authors: [{ name: "Darko", id: 0n }],
    enabledByDefault: true,
    settings,

    contextMenus: {
        message: messageContextMenuPatch
    },

    async start() {
        await loadFlaggedLinks();
        applyStylesToLinks(document);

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
        if (rafId != null) {
            cancelAnimationFrame(rafId);
            rafId = null;
        }
        const flagged = document.querySelectorAll<HTMLAnchorElement>('a[data-darko-bad-link="true"]');
        for (const a of flagged) {
            a.removeAttribute("data-darko-bad-link");
            a.removeAttribute("title");
        }
    }
});
