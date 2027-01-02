/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { addContextMenuPatch, removeContextMenuPatch } from "@api/ContextMenu";
import { Settings } from "@api/Settings";
import { ModalCloseButton, ModalContent, ModalFooter, ModalHeader, ModalRoot, openModal } from "@utils/modal";
import definePlugin, { PluginNative } from "@utils/types";
import { CloudUploadPlatform } from "@vencord/discord-types/enums";
import {
    CloudUploader,
    Constants,
    FluxDispatcher,
    GuildMemberStore,
    GuildRoleStore,
    GuildStore,
    Menu,
    PresenceStore,
    React,
    RestAPI,
    Select,
    showToast,
    SnowflakeUtils,
    Toasts,
    useEffect,
    useRef,
    UserStore,
    useState
} from "@webpack/common";

import { t } from "../autoTranslateDarkcord";

const sleep = (ms: number) => new Promise(r => setTimeout(r, ms));
const TWENTY_MB = 20 * 1024 * 1024;

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

/* ── State ── */
const state = {
    running: false,
    finished: false,
    done: 0,
    total: 0,
    log: [] as string[],
    aborted: false,
    delayMs: 1500,
    extraTokens: [] as string[], // Multi-token support
    listeners: new Set<() => void>(),
    notify() { this.listeners.forEach(fn => fn()); },
    subscribe(fn: () => void) { this.listeners.add(fn); },
    unsubscribe(fn: () => void) { this.listeners.delete(fn); },
    reset() {
        this.running = false;
        this.finished = false;
        this.done = 0;
        this.total = 0;
        this.log = [];
        this.aborted = false;
        this.notify();
    },
};

const getMembers = (guildId: string): any[] => {
    try { return Object.values(GuildMemberStore.getMembers(guildId) || {}); } catch { }
    return [];
};

const isUserOnline = (userId: string): boolean => {
    try {
        const st = PresenceStore?.getStatus?.(userId);
        return st === "online" || st === "idle" || st === "dnd";
    } catch {
        return false;
    }
};

const MAX_TEXTAREA_IDS_PREVIEW = 5000;
const PREFIX_ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789_.-";

/**
 * Fetches guild members at scale (including 100k–1M+ member servers):
 * 1) Seeds all cached members from GuildMemberStore
 * 2) Runs uncapped REST cursor pagination (no 20-page / 20k limit) with 429 retry backoff
 * 3) Streams Discord's GUILD_MEMBERS_REQUEST gateway op with dynamic idle timeout
 * 4) Falls back to adaptive 1->2 char prefix sweeps when Discord truncates large guilds
 */
async function fetchAllGuildMembers(
    guildId: string,
    onProgress?: (count: number) => void,
    shouldAbort?: () => boolean,
    onlineOnly = false,
    botsOnly = false
): Promise<string[]> {
    const ids = new Set<string>();
    const onlineIds = new Set<string>();
    let lastReport = 0;

    const addIfEligible = (uidRaw: any, statusHint?: string, isBotHint?: boolean) => {
        if (!uidRaw) return;
        const uid = String(uidRaw);
        const isBot = isBotHint === true || Boolean(UserStore?.getUser?.(uid)?.bot);
        if (botsOnly ? !isBot : isBot) return;
        ids.add(uid);
        if (onlineOnly && !botsOnly) {
            const isOnline = statusHint
                ? (statusHint === "online" || statusHint === "idle" || statusHint === "dnd")
                : isUserOnline(uid);
            if (isOnline) onlineIds.add(uid);
        }
    };

    const currentCount = () => (onlineOnly ? onlineIds.size : ids.size);

    const report = (force = false) => {
        if (!onProgress) return;
        const now = Date.now();
        if (force || now - lastReport >= 200) {
            lastReport = now;
            onProgress(currentCount());
        }
    };

    const MAX_MEMBERS = 3_000_000;
    const collectFromStore = () => {
        try {
            const directIds = GuildMemberStore.getMemberIds?.(guildId);
            if (Array.isArray(directIds)) {
                for (const uid of directIds) {
                    if (ids.size >= MAX_MEMBERS) return;
                    if (uid) addIfEligible(uid);
                }
            }
        } catch { }
        for (const m of getMembers(guildId)) {
            if (ids.size >= MAX_MEMBERS) return;
            if (m?.userId) addIfEligible(m.userId);
        }
    };

    collectFromStore();
    report(true);

    const expectedTotal = Math.min(MAX_MEMBERS, GuildStore.getGuild(guildId)?.memberCount ?? 0);
    const expectedOnline = Math.min(MAX_MEMBERS, Number(GuildStore.getGuild(guildId)?.onlineCount ?? 0));
    if (!onlineOnly && expectedTotal > 0 && ids.size >= expectedTotal) {
        return Array.from(ids);
    }
    if (shouldAbort?.()) {
        return Array.from(onlineOnly ? onlineIds : ids);
    }

    // Pass 1: Fast uncapped REST cursor pagination up to 3,000,000 members (3,000 pages of 1,000)
    if (!onlineOnly) {
        try {
            let after = "0";
            const maxPages = expectedTotal > 0
                ? Math.min(3000, Math.ceil(expectedTotal / 1000) + 5)
                : 3000;
            for (let page = 0; page < maxPages; page++) {
                if (shouldAbort?.() || ids.size >= MAX_MEMBERS) break;
                let res: any;
                for (let attempt = 0; attempt < 4; attempt++) {
                    try {
                        res = await RestAPI.get({
                            url: Constants.Endpoints.GUILD_MEMBERS(guildId),
                            query: { limit: 1000, after },
                        });
                        break;
                    } catch (e: any) {
                        if (e?.status === 429 && attempt < 3 && !shouldAbort?.()) {
                            const retrySec = Number(e?.body?.retry_after ?? 2);
                            await sleep(Math.max(400, Math.ceil((Number.isFinite(retrySec) ? retrySec : 2) * 1000) + 200));
                            continue;
                        }
                        throw e;
                    }
                }
                const batch = Array.isArray(res?.body) ? res.body : [];
                if (!batch.length) break;
                for (const m of batch) {
                    if (ids.size >= MAX_MEMBERS) break;
                    const uid = m?.user?.id ?? m?.userId;
                    if (uid) addIfEligible(uid, undefined, Boolean(m?.user?.bot));
                }
                report(false);
                // Yield to event loop so the UI never freezes on huge servers
                if (page % 3 === 0) await sleep(0);
                if (batch.length < 1000) break;
                const nextAfter = String(batch[batch.length - 1]?.user?.id ?? "");
                if (!nextAfter || nextAfter === after) break;
                after = nextAfter;
                if (expectedTotal > 0 && ids.size >= expectedTotal) break;
            }
        } catch {
            // Expected 403 on standard user accounts — fall through to pipelined gateway streaming.
        }
    }

    report(true);
    if ((!onlineOnly && expectedTotal > 0 && ids.size >= expectedTotal) || ids.size >= MAX_MEMBERS || shouldAbort?.()) {
        return Array.from(onlineOnly ? onlineIds : ids);
    }

    // Single persistent listener set for the entire gateway fetch (prevents subscribe/unsubscribe thrashing)
    const statusMap = new Map<string, string>();
    const activeProbes = new Map<string, {
        prefix: string;
        hits: number;
        newUnique: number;
        lastEventAt: number;
        expanded: boolean;
        done: boolean;
        retried: boolean;
    }>();
    let lastGlobalEventAt = Date.now();
    let lastBulkDone = false;

    const targetReached = () => {
        if (ids.size >= MAX_MEMBERS) return true;
        if (!onlineOnly && expectedTotal > 0 && ids.size >= expectedTotal) return true;
        if (onlineOnly && expectedOnline > 0 && onlineIds.size >= expectedOnline) return true;
        return false;
    };

    const ingestChunk = (chunk: any): { hits: number; addedUnique: number } => {
        const before = currentCount();
        statusMap.clear();
        if (onlineOnly && Array.isArray(chunk?.presences)) {
            for (const p of chunk.presences) {
                const puid = p?.user?.id ?? p?.userId;
                if (puid && typeof p?.status === "string") {
                    statusMap.set(String(puid), p.status);
                }
            }
        }
        let hits = 0;
        if (Array.isArray(chunk?.members)) {
            hits += chunk.members.length;
            for (const m of chunk.members) {
                if (ids.size >= MAX_MEMBERS) break;
                const uid = m?.user?.id ?? m?.userId;
                if (uid) addIfEligible(uid, statusMap.get(String(uid)), Boolean(m?.user?.bot));
            }
        }
        if (Array.isArray(chunk?.memberIds)) {
            hits += chunk.memberIds.length;
            for (const uid of chunk.memberIds) {
                if (ids.size >= MAX_MEMBERS) break;
                if (uid) addIfEligible(uid, statusMap.get(String(uid)));
            }
        }
        return { hits, addedUnique: currentCount() - before };
    };

    const queue: string[] = PREFIX_ALPHABET.split("");
    const visited = new Set<string>(queue);
    const MAX_DEPTH = 3;

    const maybeExpand = (probe: { prefix: string; hits: number; newUnique: number; expanded: boolean }) => {
        if (probe.expanded || !probe.prefix || probe.prefix.length >= MAX_DEPTH) return;
        // Expand whenever a prefix hits Discord's 100-member cap so truncated members aren't missed
        if (probe.hits >= 100) {
            probe.expanded = true;
            for (const ch of PREFIX_ALPHABET) {
                const sub = probe.prefix + ch;
                if (!visited.has(sub)) {
                    visited.add(sub);
                    queue.push(sub);
                }
            }
        }
    };

    const onChunk = (event: any) => {
        const evGuildId = event?.guildId ?? event?.guild_id ?? event?.guildID;
        if (evGuildId !== guildId) return;
        const now = Date.now();
        lastGlobalEventAt = now;
        const { hits, addedUnique } = ingestChunk(event);
        const nonce = event?.nonce ? String(event.nonce) : null;
        const probe = nonce ? activeProbes.get(nonce) : (activeProbes.size === 1 ? Array.from(activeProbes.values())[0] : undefined);
        if (probe) {
            probe.hits += hits;
            probe.newUnique += addedUnique;
            probe.lastEventAt = now;
            if (typeof event?.chunkIndex === "number" && typeof event?.chunkCount === "number" && event.chunkIndex + 1 >= event.chunkCount) {
                probe.done = true;
                maybeExpand(probe);
            } else {
                maybeExpand(probe);
            }
        } else if (typeof event?.chunkIndex === "number" && typeof event?.chunkCount === "number" && event.chunkIndex + 1 >= event.chunkCount) {
            lastBulkDone = true;
        }
        report(false);
    };

    const onChunkBatch = (event: any) => {
        const chunks = Array.isArray(event?.chunks) ? event.chunks : [];
        let matched = false;
        const now = Date.now();
        for (const c of chunks) {
            const evGuildId = c?.guildId ?? c?.guild_id ?? c?.guildID;
            if (evGuildId !== guildId) continue;
            matched = true;
            lastGlobalEventAt = now;
            const { hits, addedUnique } = ingestChunk(c);
            const nonce = c?.nonce ? String(c.nonce) : null;
            const probe = nonce ? activeProbes.get(nonce) : undefined;
            if (probe) {
                probe.hits += hits;
                probe.newUnique += addedUnique;
                probe.lastEventAt = now;
                maybeExpand(probe);
            }
        }
        if (matched) report(false);
    };

    const onMemberListUpdate = (event: any) => {
        const evGuildId = event?.guildId ?? event?.guild_id;
        if (evGuildId !== guildId) return;
        const ops = Array.isArray(event?.ops) ? event.ops : [];
        let added = 0;
        for (const op of ops) {
            const items = Array.isArray(op?.items) ? op.items : (op?.item ? [op.item] : []);
            for (const entry of items) {
                if (ids.size >= MAX_MEMBERS) break;
                const m = entry?.member;
                if (!m) continue;
                const uid = m?.user?.id ?? m?.userId;
                const status = entry?.presence?.status;
                if (uid) {
                    addIfEligible(uid, status, Boolean(m?.user?.bot));
                    added++;
                }
            }
        }
        if (added > 0) {
            lastGlobalEventAt = Date.now();
            report(false);
        }
    };

    try {
        FluxDispatcher.subscribe("GUILD_MEMBERS_CHUNK", onChunk);
        FluxDispatcher.subscribe("GUILD_MEMBERS_CHUNK_BATCH", onChunkBatch);
        FluxDispatcher.subscribe("GUILD_MEMBER_LIST_UPDATE", onMemberListUpdate);

        // Pass 2: Bulk gateway request (3.5s idle window so we don't cut off mid-stream)
        lastGlobalEventAt = Date.now();
        lastBulkDone = false;
        const bulkNonce = SnowflakeUtils.fromTimestamp(Date.now());
        FluxDispatcher.dispatch({
            type: "GUILD_MEMBERS_REQUEST",
            guildId,
            guildIds: [guildId],
            query: "",
            limit: 0,
            presences: onlineOnly,
            includePresences: onlineOnly,
            nonce: bulkNonce,
        });

        const bulkStart = Date.now();
        while (!shouldAbort?.() && !targetReached() && !lastBulkDone) {
            const now = Date.now();
            if (now - lastGlobalEventAt >= 3500) break;
            if (now - bulkStart >= 60_000) break;
            await sleep(100);
        }
        report(true);

        // Pass 3: Rate-limit-safe prefix sweep (CONCURRENCY = 1 + 1x retry on dropped 0-hit probes)
        const CONCURRENCY = 1;
        const MAX_PREFIX_REQUESTS = 25000;
        const PROBE_SETTLE_MS = 2200;
        const PROBE_MAX_MS = 5000;
        let requestsSent = 0;

        while ((queue.length > 0 || activeProbes.size > 0) && !shouldAbort?.() && !targetReached()) {
            const now = Date.now();
            // Prune settled probes; retry once after cooldown if Discord silently dropped an op-8 request (0 hits)
            for (const [n, p] of activeProbes) {
                const elapsed = now - p.lastEventAt;
                if (p.done || elapsed >= PROBE_SETTLE_MS || elapsed >= PROBE_MAX_MS) {
                    if (p.hits === 0 && !p.retried && !p.done && !shouldAbort?.()) {
                        p.retried = true;
                        queue.push(p.prefix);
                        activeProbes.delete(n);
                        await sleep(1200);
                        continue;
                    }
                    maybeExpand(p);
                    activeProbes.delete(n);
                }
            }
            // Dispatch gently so Discord doesn't drop op-8 requests due to per-socket rate limiting
            while (activeProbes.size < CONCURRENCY && queue.length > 0 && requestsSent < MAX_PREFIX_REQUESTS && !shouldAbort?.() && !targetReached()) {
                const prefix = queue.shift()!;
                requestsSent++;
                const nonce = SnowflakeUtils.fromTimestamp(Date.now() + requestsSent);
                activeProbes.set(nonce, {
                    prefix,
                    hits: 0,
                    newUnique: 0,
                    lastEventAt: Date.now(),
                    expanded: false,
                    done: false,
                    retried: false,
                });
                FluxDispatcher.dispatch({
                    type: "GUILD_MEMBERS_REQUEST",
                    guildId,
                    guildIds: [guildId],
                    query: prefix,
                    limit: 100,
                    presences: onlineOnly,
                    includePresences: onlineOnly,
                    nonce,
                });
                await sleep(550);
            }
            if (activeProbes.size === 0 && (queue.length === 0 || requestsSent >= MAX_PREFIX_REQUESTS)) break;
            await sleep(120);
        }

        // Drain wait: keep listening briefly until Discord stops sending late chunks
        const drainStart = Date.now();
        while (!shouldAbort?.() && !targetReached()) {
            const now = Date.now();
            if (now - lastGlobalEventAt >= 2500) break;
            if (now - drainStart >= 10_000) break;
            await sleep(120);
        }
    } catch {
        // Gracefully return everything collected so far
    } finally {
        try { FluxDispatcher.unsubscribe("GUILD_MEMBERS_CHUNK", onChunk); } catch { }
        try { FluxDispatcher.unsubscribe("GUILD_MEMBERS_CHUNK_BATCH", onChunkBatch); } catch { }
        try { FluxDispatcher.unsubscribe("GUILD_MEMBER_LIST_UPDATE", onMemberListUpdate); } catch { }
    }

    collectFromStore();
    report(true);
    return Array.from(onlineOnly ? onlineIds : ids);
}

async function uploadFilesToGofile(files: File[]): Promise<string[]> {
    const bigFileNative = VencordNative?.pluginHelpers?.BigFileUpload as PluginNative<typeof import("../bigFileUpload/native")> | undefined;
    if (!bigFileNative?.uploadFileToGofileNative) {
        throw new Error("BigFileUpload plugin native helper is not available. Enable BigFileUpload and restart Discord.");
    }

    const gofileToken: string | undefined = (Settings.plugins?.BigFileUpload as any)?.gofileToken || undefined;
    const links: string[] = [];

    for (const file of files) {
        state.log.push(`⬆️ Uploading ${file.name} (${formatBytes(file.size)}) to GoFile...`);
        state.notify();

        const bytes = new Uint8Array(await file.arrayBuffer());
        const res = await bigFileNative.uploadFileToGofileNative(
            bytes,
            file.name,
            file.type || "application/octet-stream",
            gofileToken
        );

        const downloadPage = res?.data?.downloadPage;
        if (res?.status === "ok" && typeof downloadPage === "string" && downloadPage.startsWith("http")) {
            links.push(`${file.name}: ${downloadPage}`);
            state.log.push(`✅ Uploaded ${file.name} to GoFile`);
            state.notify();
        } else {
            throw new Error(`GoFile upload failed for ${file.name}: ${res?.status ?? "unknown error"}`);
        }
    }

    return links;
}

async function uploadFilesToChannelWithCloudUploader(channelId: string, files: File[]): Promise<any[]> {
    const uploaded: any[] = [];
    for (let i = 0; i < files.length; i++) {
        const file = files[i];
        const attachment = await new Promise<any>((resolve, reject) => {
            const uploader = new CloudUploader({
                file,
                isThumbnail: false,
                platform: CloudUploadPlatform.WEB,
            }, channelId);

            uploader.on("complete", () => {
                resolve({
                    id: String(i),
                    filename: uploader.filename,
                    uploaded_filename: uploader.uploadedFilename,
                });
            });

            uploader.on("error", (err: any) => {
                reject(err instanceof Error ? err : new Error(`Failed to upload ${file.name}`));
            });

            uploader.upload();
        });
        uploaded.push(attachment);
    }
    return uploaded;
}

async function sendDMWithToken(token: string, recipientId: string, message: string, files: File[]): Promise<boolean> {
    const headers: Record<string, string> = { "Authorization": token };

    // 1. Create DM channel
    const chanRes = await fetch("https://discord.com/api/v9/users/@me/channels", {
        method: "POST",
        headers: { ...headers, "Content-Type": "application/json" },
        body: JSON.stringify({ recipient_id: recipientId })
    });
    if (!chanRes.ok) return false;
    const chanData = await chanRes.json();
    if (!chanData?.id) return false;

    // 2. Send Message (with optional normal file attachments)
    if (files.length > 0) {
        const formData = new FormData();
        formData.append("payload_json", JSON.stringify({ content: message, tts: false }));
        files.forEach((file, idx) => {
            formData.append(`files[${idx}]`, file, file.name);
        });
        const msgRes = await fetch(`https://discord.com/api/v9/channels/${chanData.id}/messages`, {
            method: "POST",
            headers,
            body: formData
        });
        return msgRes.ok;
    }

    const msgRes = await fetch(`https://discord.com/api/v9/channels/${chanData.id}/messages`, {
        method: "POST",
        headers: { ...headers, "Content-Type": "application/json" },
        body: JSON.stringify({ content: message, tts: false })
    });
    return msgRes.ok;
}

async function startMessaging(
    guildId: string,
    roleId: string | "all" | "online",
    message: string,
    excludedIds: Set<string>,
    attachedFiles: File[],
    useGofile: boolean
) {
    if (state.running) return;

    let members = getMembers(guildId);
    if (!members.length) {
        showToast(t("No members found in cache, try loading the member list first (scroll through it)."), Toasts.Type.FAILURE);
        return;
    }

    if (roleId === "online") {
        members = members.filter(m => m?.userId && isUserOnline(String(m.userId)));
    } else if (roleId !== "all") {
        members = members.filter(m => m.roles?.includes(roleId));
    }

    // Filter bots, self, and excluded members
    const meId = UserStore.getCurrentUser()?.id;
    members = members.filter(m => {
        if (excludedIds.has(m.userId)) return false;
        const u = UserStore.getUser(m.userId);
        return u && !u.bot && u.id !== meId;
    });

    if (!members.length) {
        showToast(t("No eligible members left after filters/exclusions."), Toasts.Type.FAILURE);
        return;
    }

    state.reset();
    state.total = members.length;
    state.running = true;
    state.notify();

    // Build final message text and direct-upload file list
    let finalMessage = message.trim();
    let directFiles: File[] = [];

    if (attachedFiles.length > 0) {
        if (useGofile) {
            try {
                const links = await uploadFilesToGofile(attachedFiles);
                const linksBlock = links.join("\n");
                finalMessage = finalMessage ? `${finalMessage}\n\n${linksBlock}` : linksBlock;
            } catch (err: any) {
                state.log.push(`❌ ${err?.message ?? "GoFile upload failed."}`);
                state.running = false;
                state.finished = true;
                state.notify();
                return;
            }
        } else {
            directFiles = attachedFiles;
        }
    }

    // Prepare token pool (null represents active client token, extraTokens are secondary accounts)
    const tokenPool = [null, ...state.extraTokens.filter(t => t.trim().length > 10)];
    let tokenIndex = 0;

    for (const m of members) {
        if (state.aborted) {
            state.log.push(`⛔ ${t("Stopped.")}`);
            state.notify();
            break;
        }

        const user = UserStore.getUser(m.userId);
        const name = user ? (user.globalName || user.username) : m.userId;
        const currentToken = tokenPool[tokenIndex % tokenPool.length];
        const accountTag = currentToken ? `[Bot #${(tokenIndex % tokenPool.length) + 1}]` : "[Main Account]";

        try {
            let ok = false;
            if (!currentToken) {
                // Main Account using RestAPI
                const dmRes = await RestAPI.post({ url: "/users/@me/channels", body: { recipient_id: m.userId } });
                if (dmRes?.body?.id) {
                    const dmChannelId = dmRes.body.id;
                    const body: any = {
                        content: finalMessage,
                        tts: false,
                        nonce: SnowflakeUtils.fromTimestamp(Date.now()),
                    };

                    if (directFiles.length > 0) {
                        body.attachments = await uploadFilesToChannelWithCloudUploader(dmChannelId, directFiles);
                    }

                    await RestAPI.post({ url: Constants.Endpoints.MESSAGES(dmChannelId), body });
                    ok = true;
                }
            } else {
                // Secondary Token
                ok = await sendDMWithToken(currentToken, m.userId, finalMessage, directFiles);
            }

            if (ok) {
                state.done++;
                state.log.push(`✅ ${accountTag} ${name}`);
            } else {
                state.log.push(`❌ ${accountTag} ${name} — ${t("DMs closed or error")}`);
            }
        } catch (e: any) {
            state.log.push(`❌ ${accountTag} ${name} — ${e?.message ?? t("error (rate limit?)")}`);
        }

        tokenIndex++;
        state.notify();
        if (!state.aborted) await sleep(state.delayMs);
    }

    state.running = false;
    state.finished = true;
    state.notify();
}

function useObservableState() {
    const [, forceUpdate] = useState(0);
    useEffect(() => {
        const listener = () => forceUpdate(n => n + 1);
        state.subscribe(listener);
        return () => state.unsubscribe(listener);
    }, []);
    return state;
}

function MessagerIcon(props: any) {
    return (
        <svg aria-hidden="true" role="img" xmlns="http://www.w3.org/2000/svg" width={20} height={20} viewBox="0 0 24 24" fill="currentColor" {...props}>
            <path d="M20 2H4a2 2 0 0 0-2 2v18l4-4h14a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2Zm-2 10H6v-2h12v2Zm0-4H6V6h12v2Z" />
        </svg>
    );
}

function ServerUserMessagerModal({ rootProps, guildId }: { rootProps: any; guildId: string; }) {
    const s = useObservableState();
    const [msg, setMsg] = useState("");
    const [roleId, setRoleId] = useState("all");
    const [excludedIds, setExcludedIds] = useState<Set<string>>(new Set());
    const [excludeOpen, setExcludeOpen] = useState(false);
    const [excludeSearch, setExcludeSearch] = useState("");
    const [memberIdsList, setMemberIdsList] = useState<string>("");
    const [memberIdsPreview, setMemberIdsPreview] = useState<string>("");
    const [memberIdsCount, setMemberIdsCount] = useState<number>(0);
    const [fetchingMembers, setFetchingMembers] = useState<boolean>(false);
    const [refreshTick, setRefreshTick] = useState<number>(0);
    const fetchAbortRef = useRef<boolean>(false);
    const [attachedFiles, setAttachedFiles] = useState<File[]>([]);
    const [useGofile, setUseGofile] = useState<boolean>(false);
    const [editingDelay, setEditingDelay] = useState(false);
    const [delayInput, setDelayInput] = useState(String(s.delayMs / 1000));
    const [tokenInput, setTokenInput] = useState(s.extraTokens.join("\n"));
    const [showTokenSection, setShowTokenSection] = useState(false);
    const logRef = useRef<HTMLDivElement>(null);
    const fileInputRef = useRef<HTMLInputElement>(null);

    const guild = GuildStore.getGuild(guildId);
    const serverTotal: number = guild?.memberCount ?? 0;
    const serverOnlineTotal: number = Number(guild?.onlineCount ?? 0);
    const roles = guild ? GuildRoleStore.getSortedRoles(guildId) : [];
    const members = getMembers(guildId);

    // Refresh counts live as Discord delivers member chunks & presence updates (throttled for 1M+ servers)
    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | null = null;
        const bump = () => {
            if (timer) return;
            timer = setTimeout(() => {
                timer = null;
                setRefreshTick(t => t + 1);
            }, 300);
        };
        const onChunk = (ev: any) => {
            if (ev?.guildId === guildId) bump();
        };
        try { FluxDispatcher.subscribe("GUILD_MEMBERS_CHUNK", onChunk); } catch { }
        try { PresenceStore?.addChangeListener?.(bump); } catch { }
        const cached = getMembers(guildId).length;
        if (serverTotal > 0 && cached < serverTotal) {
            try {
                FluxDispatcher.dispatch({
                    type: "GUILD_MEMBERS_REQUEST",
                    guildIds: [guildId],
                    query: "",
                    limit: 0,
                    presences: true,
                });
            } catch { }
        }
        return () => {
            if (timer) clearTimeout(timer);
            try { FluxDispatcher.unsubscribe("GUILD_MEMBERS_CHUNK", onChunk); } catch { }
            try { PresenceStore?.removeChangeListener?.(bump); } catch { }
        };
    }, [guildId, serverTotal]);

    // Calculate counts for eligible & online members (refreshTick keeps counts fresh)
    void refreshTick;
    const meId = UserStore.getCurrentUser()?.id;
    const eligibleMembers = members.filter(m => {
        if (!m?.userId || m.userId === meId) return false;
        const u = UserStore.getUser(m.userId);
        return u ? !u.bot : true;
    });

    const onlineMembers = eligibleMembers.filter(m => isUserOnline(m.userId));
    const onlineCount = roleId === "online" ? Math.max(onlineMembers.length, memberIdsCount) : onlineMembers.length;

    const countByRole: Record<string, number> = {};
    eligibleMembers.forEach(m => {
        m.roles?.forEach((rId: string) => {
            countByRole[rId] = (countByRole[rId] || 0) + 1;
        });
    });
    const allCount = eligibleMembers.length;
    const detectedTotal = roleId === "online" ? Math.max(allCount, members.length) : Math.max(allCount, members.length, memberIdsCount);

    const targetMembersCount = (
        roleId === "all"
            ? eligibleMembers
            : roleId === "online"
                ? onlineMembers
                : eligibleMembers.filter(m => m.roles?.includes(roleId))
    ).filter(m => !excludedIds.has(m.userId)).length;

    const hasLargeFile = attachedFiles.some(f => f.size > TWENTY_MB);

    useEffect(() => {
        if (logRef.current) logRef.current.scrollTop = logRef.current.scrollHeight;
    }, [s.log.length]);

    const handleTokensChange = (val: string) => {
        setTokenInput(val);
        const tokens = val.split("\n").map(t => t.trim()).filter(t => t.length > 10);
        state.extraTokens = tokens;
    };

    const toggleExclude = (id: string) => {
        setExcludedIds(prev => {
            const next = new Set(prev);
            if (next.has(id)) next.delete(id);
            else next.add(id);
            return next;
        });
    };

    const handleStopFetchMembers = () => {
        fetchAbortRef.current = true;
    };

    const handleGetMembers = async () => {
        if (fetchingMembers) return;
        fetchAbortRef.current = false;
        setFetchingMembers(true);
        const onlineOnly = roleId === "online";
        try {
            const uniqueIds = await fetchAllGuildMembers(
                guildId,
                count => { setMemberIdsCount(count); },
                () => fetchAbortRef.current,
                onlineOnly
            );
            setRefreshTick(t => t + 1);
            if (!uniqueIds.length) {
                showToast(
                    onlineOnly
                        ? t("No online members found in cache, try loading the member list first (scroll through it).")
                        : t("No members found in cache, try loading the member list first (scroll through it)."),
                    Toasts.Type.FAILURE
                );
                setMemberIdsList("");
                setMemberIdsPreview("");
                setMemberIdsCount(0);
                return;
            }
            const fullText = uniqueIds.join(", ");
            setMemberIdsList(fullText);
            setMemberIdsPreview(
                uniqueIds.length > MAX_TEXTAREA_IDS_PREVIEW
                    ? uniqueIds.slice(0, MAX_TEXTAREA_IDS_PREVIEW).join(", ")
                    : fullText
            );
            setMemberIdsCount(uniqueIds.length);
            showToast(
                `${fetchAbortRef.current ? "Stopped — grabbed" : "Grabbed"} ${uniqueIds.length.toLocaleString()} ${onlineOnly ? "online " : ""}member IDs.`,
                Toasts.Type.SUCCESS
            );
        } finally {
            setFetchingMembers(false);
        }
    };

    const handleGetBots = async () => {
        if (fetchingMembers) return;
        fetchAbortRef.current = false;
        setFetchingMembers(true);
        try {
            const uniqueIds = await fetchAllGuildMembers(
                guildId,
                count => { setMemberIdsCount(count); },
                () => fetchAbortRef.current,
                false,
                true
            );
            setRefreshTick(t => t + 1);
            if (!uniqueIds.length) {
                showToast(t("No bot IDs found in cache."), Toasts.Type.FAILURE);
                setMemberIdsList("");
                setMemberIdsPreview("");
                setMemberIdsCount(0);
                return;
            }
            const fullText = uniqueIds.join(", ");
            setMemberIdsList(fullText);
            setMemberIdsPreview(
                uniqueIds.length > MAX_TEXTAREA_IDS_PREVIEW
                    ? uniqueIds.slice(0, MAX_TEXTAREA_IDS_PREVIEW).join(", ")
                    : fullText
            );
            setMemberIdsCount(uniqueIds.length);
            showToast(
                `${fetchAbortRef.current ? "Stopped — grabbed" : "Grabbed"} ${uniqueIds.length.toLocaleString()} bot IDs.`,
                Toasts.Type.SUCCESS
            );
        } finally {
            setFetchingMembers(false);
        }
    };

    const handleCopyMemberIds = async () => {
        if (!memberIdsList) return;
        try {
            await navigator.clipboard.writeText(memberIdsList);
            showToast(`Copied ${memberIdsCount} member IDs!`, Toasts.Type.SUCCESS);
        } catch {
            showToast("Failed to copy to clipboard.", Toasts.Type.FAILURE);
        }
    };

    const handleDownloadMemberIds = () => {
        if (!memberIdsList) return;
        try {
            const safeName = (guild?.name || guildId).replace(/[^a-z0-9_-]+/gi, "_").replace(/^_+|_+$/g, "") || guildId;
            const blob = new Blob([memberIdsList], { type: "text/plain;charset=utf-8" });
            const url = URL.createObjectURL(blob);
            const a = document.createElement("a");
            a.href = url;
            a.download = `${safeName}-member-ids.txt`;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(url), 1000);
            showToast(`Downloaded ${memberIdsCount} member IDs!`, Toasts.Type.SUCCESS);
        } catch {
            showToast("Failed to download member IDs.", Toasts.Type.FAILURE);
        }
    };

    const handleFilesSelected = (e: React.ChangeEvent<HTMLInputElement>) => {
        const selected = Array.from(e.target.files || []);
        if (!selected.length) return;
        setAttachedFiles(prev => [...prev, ...selected]);
        e.target.value = "";
    };

    const removeFile = (index: number) => {
        setAttachedFiles(prev => prev.filter((_, i) => i !== index));
    };

    const pct = s.total > 0 ? Math.round((s.done / s.total) * 100) : 0;
    const idle = !s.running && !s.finished;
    const tokenCount = state.extraTokens.length;
    const canSend = msg.trim().length > 0 || attachedFiles.length > 0;

    return (
        <ModalRoot {...rootProps} className="sum-modal">
            <ModalHeader className="sum-header">
                <MessagerIcon style={{ marginRight: 8, color: "#5865f2" }} />
                <span style={{ flex: 1, fontWeight: 700, fontSize: 16, color: "#fff" }}>
                    {t("Server User Messager")} - {guild?.name ?? t("Server")}
                </span>
                {s.running && <span className="sum-badge">{t("Running...")}</span>}
                <ModalCloseButton onClick={rootProps.onClose} />
            </ModalHeader>

            <ModalContent className="sum-content">
                {idle && (
                    <>
                        <div className="sum-row">
                            <div className="sum-col">
                                <p className="sum-label">{t("Target:")}</p>
                                <Select
                                    options={[
                                        {
                                            label: `${t("All members")} [${detectedTotal.toLocaleString()}${serverTotal > detectedTotal ? ` / ${serverTotal.toLocaleString()}` : ""}]`,
                                            value: "all"
                                        },
                                        {
                                            label: `${t("All online members")} [${onlineCount.toLocaleString()}${serverOnlineTotal > onlineCount ? ` / ${serverOnlineTotal.toLocaleString()}` : ""}]`,
                                            value: "online"
                                        },
                                        ...roles.map((r: any) => ({ label: `@${r.name} [${(countByRole[r.id] || 0).toLocaleString()}]`, value: r.id }))
                                    ]}
                                    select={setRoleId}
                                    serialize={(v: string) => v}
                                    isSelected={(v: string) => v === roleId}
                                />
                            </div>

                            <div className="sum-col sum-excl-wrap">
                                <p className="sum-label">{t("Exclude Members:")}</p>
                                <button
                                    type="button"
                                    className="sum-excl-trigger"
                                    onClick={() => setExcludeOpen(o => !o)}
                                >
                                    <span style={{ color: excludedIds.size > 0 ? "var(--status-danger)" : "inherit" }}>
                                        {excludedIds.size > 0 ? `${excludedIds.size} excluded` : t("Exclude members...")}
                                    </span>
                                    <span>{excludeOpen ? "▴" : "▾"}</span>
                                </button>
                                {excludeOpen && (
                                    <div className="sum-excl-panel">
                                        <div className="sum-excl-search-row">
                                            <input
                                                type="text"
                                                className="sum-excl-search"
                                                placeholder={t("Type member name or ID...")}
                                                value={excludeSearch}
                                                onChange={e => setExcludeSearch(e.currentTarget.value)}
                                                autoFocus
                                            />
                                            {excludedIds.size > 0 && (
                                                <button
                                                    type="button"
                                                    className="sum-excl-clear"
                                                    onClick={() => setExcludedIds(new Set())}
                                                >
                                                    Clear
                                                </button>
                                            )}
                                        </div>
                                        <div className="sum-excl-list">
                                            {(() => {
                                                const q = excludeSearch.trim().toLowerCase();
                                                const filtered = eligibleMembers.filter(m => {
                                                    if (!q) return true;
                                                    const u = UserStore?.getUser?.(m.userId);
                                                    const display = (u?.globalName || "").toLowerCase();
                                                    const uname = (u?.username || "").toLowerCase();
                                                    const idStr = String(m.userId || "").toLowerCase();
                                                    return display.includes(q) || uname.includes(q) || idStr.includes(q);
                                                });
                                                if (!filtered.length) {
                                                    return <div className="sum-excl-empty">{t("No members match your search.")}</div>;
                                                }
                                                return filtered.map(m => {
                                                    const u = UserStore?.getUser?.(m.userId);
                                                    const name = u?.globalName || u?.username || m.userId;
                                                    const avatar = u?.getAvatarURL?.() || "https://cdn.discordapp.com/embed/avatars/0.png";
                                                    const isExcluded = excludedIds.has(m.userId);
                                                    return (
                                                        <div
                                                            key={m.userId}
                                                            className={`sum-excl-item${isExcluded ? " sum-excl-item-active" : ""}`}
                                                            onClick={() => toggleExclude(m.userId)}
                                                        >
                                                            <img src={avatar} className="sum-excl-avatar" />
                                                            <span className="sum-excl-name">{name}</span>
                                                            <span>{isExcluded ? "✓" : ""}</span>
                                                        </div>
                                                    );
                                                });
                                            })()}
                                        </div>
                                    </div>
                                )}
                            </div>
                        </div>

                        <div className="sum-section">
                            <div className="sum-section-header">
                                <span className="sum-label" style={{ marginBottom: 0 }}>
                                    {t("Server Member IDs")} {memberIdsCount > 0 ? `(${memberIdsCount})` : ""}
                                </span>
                                <div style={{ display: "flex", gap: 6 }}>
                                    {memberIdsList && (
                                        <>
                                            <button
                                                className="sum-token-toggle"
                                                onClick={handleCopyMemberIds}
                                            >
                                                Copy
                                            </button>
                                            <button
                                                className="sum-token-toggle"
                                                onClick={handleDownloadMemberIds}
                                            >
                                                Download .txt
                                            </button>
                                        </>
                                    )}
                                    {fetchingMembers && (
                                        <button
                                            className="sum-token-toggle"
                                            style={{ background: "#da373c", color: "#fff" }}
                                            onClick={handleStopFetchMembers}
                                        >
                                            Stop
                                        </button>
                                    )}
                                    <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                                        <button
                                            className="sum-token-toggle"
                                            onClick={handleGetMembers}
                                            disabled={fetchingMembers}
                                        >
                                            {fetchingMembers
                                                ? `Fetching (${memberIdsCount.toLocaleString()}${serverTotal > 0 ? ` / ${serverTotal.toLocaleString()}` : ""})...`
                                                : "Get Members"}
                                        </button>
                                        <button
                                            className="sum-token-toggle"
                                            onClick={handleGetBots}
                                            disabled={fetchingMembers}
                                        >
                                            {fetchingMembers ? "Fetching..." : "Get Bots"}
                                        </button>
                                    </div>
                                </div>
                            </div>
                            {memberIdsList && (
                                <>
                                    <textarea
                                        className="sum-textarea sum-ids-area"
                                        readOnly
                                        value={memberIdsPreview}
                                        onFocus={e => e.currentTarget.select()}
                                        rows={3}
                                    />
                                    {memberIdsCount > MAX_TEXTAREA_IDS_PREVIEW && (
                                        <div style={{ fontSize: 11, opacity: 0.75, marginTop: 4 }}>
                                            Showing first {MAX_TEXTAREA_IDS_PREVIEW.toLocaleString()} of {memberIdsCount.toLocaleString()} IDs in preview. Copy and Download .txt include all {memberIdsCount.toLocaleString()} comma-separated IDs.
                                        </div>
                                    )}
                                </>
                            )}
                            <div style={{ fontSize: 11, opacity: 0.65, marginTop: 4 }}>
                                {t("Note: Bot IDs are automatically excluded (never pulled). Count look wrong? Hit Get Members again to resync (supports up to 3,000,000 members).")}
                            </div>
                        </div>

                        <div className="sum-section">
                            <div className="sum-section-header">
                                <span className="sum-label" style={{ marginBottom: 0 }}>
                                    {t("Attachments")} {attachedFiles.length > 0 ? `(${attachedFiles.length})` : ""}
                                </span>
                                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                                    <label className="sum-checkbox-label">
                                        <input
                                            type="checkbox"
                                            checked={useGofile}
                                            onChange={e => setUseGofile(e.currentTarget.checked)}
                                        />
                                        <span>Use BigFileUpload (GoFile)</span>
                                    </label>
                                    <button
                                        className="sum-token-toggle"
                                        onClick={() => fileInputRef.current?.click()}
                                    >
                                        Browse Files
                                    </button>
                                    <input
                                        ref={fileInputRef}
                                        type="file"
                                        multiple
                                        style={{ display: "none" }}
                                        onChange={handleFilesSelected}
                                    />
                                </div>
                            </div>

                            {hasLargeFile && !useGofile && (
                                <div className="sum-gofile-rec">
                                    ⚠️ One or more attached files are over 20 MB. Using <strong>BigFileUpload (GoFile)</strong> is recommended.
                                </div>
                            )}

                            {attachedFiles.length > 0 && (
                                <div className="sum-file-list">
                                    {attachedFiles.map((file, idx) => {
                                        const isLarge = file.size > TWENTY_MB;
                                        return (
                                            <div key={`${file.name}-${idx}`} className="sum-file-item">
                                                <span className="sum-file-name" title={file.name}>{file.name}</span>
                                                <span className="sum-file-size">{formatBytes(file.size)}</span>
                                                {isLarge && (
                                                    <span className="sum-file-rec-badge" title="File is over 20 MB">
                                                        GoFile Recommended
                                                    </span>
                                                )}
                                                <button
                                                    className="sum-file-remove"
                                                    onClick={() => removeFile(idx)}
                                                    title="Remove file"
                                                >
                                                    ✕
                                                </button>
                                            </div>
                                        );
                                    })}
                                </div>
                            )}
                        </div>

                        <div style={{ marginBottom: 4 }}>
                            <div className="sum-section-header">
                                <span className="sum-label" style={{ marginBottom: 0 }}>{t("Multi-Account Rotation (Tokens):")}</span>
                                <button
                                    className="sum-token-toggle"
                                    onClick={() => setShowTokenSection(!showTokenSection)}
                                >
                                    {showTokenSection ? t("Hide Tokens") : `🔑 ${t("Add Secondary Tokens")} (${tokenCount})`}
                                </button>
                            </div>
                            {showTokenSection && (
                                <textarea
                                    className="sum-textarea sum-tokens-area"
                                    placeholder={t("Paste Discord tokens here... (1 per line)\nMessages will be automatically rotated across accounts.")}
                                    value={tokenInput}
                                    onChange={e => handleTokensChange(e.currentTarget.value)}
                                    rows={3}
                                />
                            )}
                        </div>

                        <div>
                            <p className="sum-label">{t("Message:")}</p>
                            <textarea
                                className="sum-textarea"
                                placeholder={t("Type your message here...")}
                                value={msg}
                                onChange={e => setMsg(e.currentTarget.value)}
                                rows={4}
                            />
                        </div>

                        <p className="sum-warn">
                            ⚠️ Sending to <strong>{targetMembersCount}</strong> member(s). Intensive messaging can get your account rate-limited or banned. Delay:{" "}
                            {editingDelay ? (
                                <input
                                    className="sum-delay-input"
                                    type="number"
                                    step="0.1"
                                    min="0.5"
                                    max="60"
                                    value={delayInput}
                                    onChange={e => setDelayInput(e.currentTarget.value)}
                                    onBlur={() => {
                                        const val = Math.max(0.5, Math.min(60, parseFloat(delayInput) || 1.5));
                                        state.delayMs = Math.round(val * 1000);
                                        setDelayInput(String(val));
                                        setEditingDelay(false);
                                        state.notify();
                                    }}
                                    onKeyDown={e => {
                                        if (e.key === "Enter") (e.currentTarget as HTMLInputElement).blur();
                                        if (e.key === "Escape") { setDelayInput(String(state.delayMs / 1000)); setEditingDelay(false); }
                                    }}
                                    autoFocus
                                />
                            ) : (
                                <span
                                    className="sum-delay-value"
                                    onClick={() => { setDelayInput(String(s.delayMs / 1000)); setEditingDelay(true); }}
                                    title={t("Click to modify delay")}
                                >
                                    {s.delayMs / 1000}s
                                </span>
                            )}
                            {tokenCount > 0 && (
                                <span className="sum-token-active-badge">
                                    {" "}⚡ {t("Rotating across {count} accounts").replace("{count}", String(tokenCount + 1))}
                                </span>
                            )}
                        </p>
                    </>
                )}
                {(s.running || s.finished) && (
                    <>
                        <div className="sum-stats">
                            <span className="sum-stats-count">{t("{done} / {total} reached").replace("{done}", String(s.done)).replace("{total}", String(s.total))}</span>
                            <span className="sum-stats-pct">{pct}%</span>
                        </div>
                        <div className="sum-bar-bg">
                            <div className="sum-bar-fill" style={{ width: `${pct}%` }} />
                        </div>
                        {s.finished && (
                            <p className="sum-done">✅ {t("Finished with {done} DMs sent.").replace("{done}", String(s.done))}</p>
                        )}
                        <div className="sum-log" ref={logRef}>
                            {s.log.map((line, i) => <div key={i} className="sum-log-line">{line}</div>)}
                        </div>
                    </>
                )}
            </ModalContent>

            <ModalFooter className="sum-footer">
                {idle && (
                    <>
                        <button className="sum-btn sum-btn-secondary" onClick={rootProps.onClose}>{t("Cancel")}</button>
                        <button
                            className="sum-btn sum-btn-primary"
                            onClick={() => startMessaging(guildId, roleId, msg, excludedIds, attachedFiles, useGofile)}
                            disabled={!canSend}
                        >
                            {t("Send Messages")}
                        </button>
                    </>
                )}
                {s.running && (
                    <>
                        <button className="sum-btn sum-btn-secondary" onClick={rootProps.onClose}>{t("Background")}</button>
                        <button className="sum-btn sum-btn-danger" onClick={() => { state.aborted = true; }}>⛔ {t("Stop")}</button>
                    </>
                )}
                {s.finished && (
                    <>
                        <button className="sum-btn sum-btn-secondary" onClick={() => state.reset()}>{t("New Message")}</button>
                        <button className="sum-btn sum-btn-primary" onClick={rootProps.onClose}>{t("Close")}</button>
                    </>
                )}
            </ModalFooter>
        </ModalRoot>
    );
}

export default definePlugin({
    name: "ServerUserMessager",
    enabledByDefault: true,
    description: "Sends a message to server members or a specific role via right click, with member exclusion, ID export, file attachments, and optional GoFile upload.",
    authors: [{ name: ".zp", id: 1020801845490356245n }],

    start() {
        addContextMenuPatch("guild-context", this.patchGuildContext);
    },

    stop() {
        removeContextMenuPatch("guild-context", this.patchGuildContext);
    },

    patchGuildContext(children: any[], { guild }: { guild?: any; }) {
        if (!children || !Array.isArray(children)) return;
        try {
            if (!guild) return;

            const messagerItem = (
                <Menu.MenuItem
                    id="server-user-messager-btn"
                    key="server-user-messager-btn"
                    label={t("Server User Messager")}
                    action={() => openModal(props => <ServerUserMessagerModal rootProps={props} guildId={guild.id} />)}
                />
            );

            // Find "Fake Friend Request" (from FakeFriends plugin)
            const ffIndex = children.findIndex(c => c?.props?.id === "ff-g-flood");

            if (ffIndex !== -1) {
                children.splice(ffIndex + 1, 0, messagerItem);
            } else {
                children.push(messagerItem);
            }
        } catch (e) {
            console.error("[ServerUserMessager] Context menu patch error:", e);
        }
    }
});
