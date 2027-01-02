/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { addContextMenuPatch, NavContextMenuPatchCallback, removeContextMenuPatch } from "@api/ContextMenu";
import * as DataStore from "@api/DataStore";
import { FormSwitch } from "@components/FormSwitch";
import { ModalCloseButton, ModalContent, ModalHeader, ModalRoot, ModalSize, openModal } from "@utils/modal";
import definePlugin from "@utils/types";
import { findStoreLazy } from "@webpack";
import { Button, Forms, GuildStore, IconUtils, Menu, React, RestAPI, Select, Toasts, useEffect, useRef, UserStore, useState } from "@webpack/common";

const F = Forms as any;
const PermissionStore = findStoreLazy("PermissionStore");
const ADMIN_BIT = 0x8n;
const BACKUPS_KEY = "resetTheServer_backups_v1";

type SpeedPreset = "instant" | "lightning" | "fast" | "normal" | "slow" | "veryslow" | "ultraslow" | "custom";
type MemberAction = "none" | "kick" | "ban";
type ModalStep = "config" | "confirm1" | "confirm2" | "confirmRestore";

const SPEED_DELAYS: Record<Exclude<SpeedPreset, "custom">, number> = {
    instant: 0,
    lightning: 50,
    fast: 100,
    normal: 500,
    slow: 1000,
    veryslow: 2000,
    ultraslow: 3000,
};

const SPEED_OPTIONS = [
    { label: "Instant (0s delay) — High rate limit risk", value: "instant" },
    { label: "Lightning (0.05s delay) — Very fast", value: "lightning" },
    { label: "Fast (0.1s delay) — Fast deletion", value: "fast" },
    { label: "Normal (0.5s delay) — Balanced", value: "normal" },
    { label: "Slow (1.0s delay) — Safe", value: "slow" },
    { label: "Very Slow (2.0s delay) — Very safe", value: "veryslow" },
    { label: "Ultra Slow (3.0s delay) — Maximum safety", value: "ultraslow" },
    { label: "Custom delay (>= 0.3s)", value: "custom" },
];

const MEMBER_ACTION_OPTIONS = [
    { label: "None — Keep all members", value: "none" },
    { label: "Kick all members (caches IDs & invites on restore)", value: "kick" },
    { label: "Ban all members (caches IDs, unbans & invites on restore)", value: "ban" },
];

interface BackupRole {
    originalId: string;
    name: string;
    permissions: string;
    color: number;
    position: number;
    hoist: boolean;
    mentionable: boolean;
}

interface BackupPermissionOverwrite {
    channelName: string;
    targetId: string;
    targetName: string;
    targetType: "role" | "member";
    allow: string;
    deny: string;
}

interface BackupChannel {
    originalId: string;
    name: string;
    type: number;
    position: number;
    categoryName: string | null;
    topic: string | null;
    slowmodeDelay: number;
    nsfw: boolean;
    bitrate: number | null;
    userLimit: number | null;
}

interface CachedMember {
    id: string;
    username: string;
    globalName: string | null;
    bot: boolean;
    action: "ban" | "kick";
    timestamp: number;
    roleNames: string[];
}

interface ServerBackup {
    guildId: string;
    serverName: string;
    serverIconB64: string | null;
    timestamp: number;
    source: "auto" | "manual";
    roles: BackupRole[];
    channels: BackupChannel[];
    permissions: BackupPermissionOverwrite[];
    cachedMembers: CachedMember[];
}

interface ResetOptions {
    speed: SpeedPreset;
    customDelaySec: string;
    memberAction: MemberAction;
    autoBackup: boolean;
    autoLeave: boolean;
    newServerName: string;
    serverIconUrl: string;
    createChannels: boolean;
    channelName: string;
    numChannels: string;
    customMessage: string;
    createRoles: boolean;
    roleName: string;
    numRoles: string;
}

interface LogEntry {
    text: string;
    type: "ok" | "err" | "warn" | "info";
}

interface RuntimeState {
    running: boolean;
    mode: "reset" | "restore" | null;
    cancelled: boolean;
    progress: number;
    logs: LogEntry[];
    lastInvite: string | null;
}

const _runtime: Record<string, RuntimeState> = {};
const _listeners = new Set<() => void>();

function getRuntime(guildId: string): RuntimeState {
    if (!_runtime[guildId]) {
        _runtime[guildId] = {
            running: false,
            mode: null,
            cancelled: false,
            progress: 0,
            logs: [],
            lastInvite: null,
        };
    }
    return _runtime[guildId];
}

function notify() {
    _listeners.forEach(fn => {
        try {
            fn();
        } catch {
            // ignore listener error
        }
    });
}

function pushLog(guildId: string, text: string, type: LogEntry["type"] = "info") {
    const rt = getRuntime(guildId);
    rt.logs = [...rt.logs.slice(-300), { text, type }];
    notify();
}

function setProgress(guildId: string, value: number) {
    getRuntime(guildId).progress = Math.max(0, Math.min(100, value));
    notify();
}

function sleep(ms: number) {
    return new Promise<void>(resolve => setTimeout(resolve, ms));
}

function hasAdmin(guildId: string): boolean {
    try {
        const guild = GuildStore.getGuild(guildId);
        if (!guild) return false;
        const me = UserStore.getCurrentUser();
        if (!me) return false;
        if (guild.ownerId === me.id) return true;
        const perms = PermissionStore.getGuildPermissions({ id: guildId });
        if (typeof perms === "bigint") return (perms & ADMIN_BIT) === ADMIN_BIT;
        return false;
    } catch {
        return false;
    }
}

async function apiCall(
    guildId: string,
    method: "get" | "post" | "patch" | "put" | "del",
    url: string,
    body?: any,
    retries = 4
): Promise<any> {
    const rt = getRuntime(guildId);
    const opts: any = { url };
    if (body !== undefined) opts.body = body;

    for (let attempt = 0; attempt <= retries; attempt++) {
        if (rt.cancelled) throw new Error("Cancelled by user");
        try {
            const res = await (RestAPI as any)[method](opts);
            if (res?.ok) return res.body;
            if (res?.status === 429 && attempt < retries && !rt.cancelled) {
                const retryAfter = Number(res.body?.retry_after ?? res.headers?.["retry-after"] ?? 2);
                const waitMs = Math.max(500, Math.ceil((Number.isFinite(retryAfter) ? retryAfter : 2) * 1000) + 250);
                pushLog(guildId, `Rate limited (429) — waiting ${(waitMs / 1000).toFixed(2)}s...`, "warn");
                await sleep(waitMs);
                continue;
            }
            const err: any = new Error(res?.body?.message || res?.text || `HTTP ${res?.status ?? "error"}`);
            err.status = res?.status;
            err.body = res?.body;
            throw err;
        } catch (e: any) {
            if (e?.status === 429 && attempt < retries && !rt.cancelled) {
                const retryAfter = Number(e?.body?.retry_after ?? 2);
                const waitMs = Math.max(500, Math.ceil((Number.isFinite(retryAfter) ? retryAfter : 2) * 1000) + 250);
                pushLog(guildId, `Rate limited (429) — waiting ${(waitMs / 1000).toFixed(2)}s...`, "warn");
                await sleep(waitMs);
                continue;
            }
            throw e;
        }
    }
}

function getEffectiveDelayMs(opts: ResetOptions): number {
    if (opts.speed === "custom") {
        const parsed = parseFloat(opts.customDelaySec);
        const clamped = Number.isFinite(parsed) ? Math.max(0.3, parsed) : 0.5;
        return Math.round(clamped * 1000);
    }
    return SPEED_DELAYS[opts.speed] ?? 500;
}

function clampCount(raw: string, fallback = 50): number {
    const n = parseInt(String(raw).trim(), 10);
    if (!Number.isFinite(n)) return fallback;
    return Math.max(1, Math.min(100, n));
}

function hsvToRgbInt(hDeg: number, s: number, v: number): number {
    const h = ((hDeg % 360) + 360) % 360;
    const c = v * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = v - c;
    let r = 0, g = 0, b = 0;
    if (h < 60) [r, g, b] = [c, x, 0];
    else if (h < 120) [r, g, b] = [x, c, 0];
    else if (h < 180) [r, g, b] = [0, c, x];
    else if (h < 240) [r, g, b] = [0, x, c];
    else if (h < 300) [r, g, b] = [x, 0, c];
    else [r, g, b] = [c, 0, x];
    return (Math.round((r + m) * 255) << 16) | (Math.round((g + m) * 255) << 8) | Math.round((b + m) * 255);
}

async function fetchImageAsDataUri(url: string): Promise<string | null> {
    const resp = await fetch(url);
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    const blob = await resp.blob();
    if (blob.size > 8 * 1024 * 1024) throw new Error("Image exceeds 8MB Discord limit");
    return await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onloadend = () => resolve(String(reader.result));
        reader.onerror = () => reject(new Error("Failed to read image"));
        reader.readAsDataURL(blob);
    });
}

async function loadAllBackups(): Promise<Record<string, ServerBackup>> {
    try {
        const stored = await DataStore.get(BACKUPS_KEY);
        return stored && typeof stored === "object" ? stored : {};
    } catch {
        return {};
    }
}

async function getBackup(guildId: string): Promise<ServerBackup | null> {
    const all = await loadAllBackups();
    return all[guildId] ?? null;
}

async function saveBackup(backup: ServerBackup): Promise<void> {
    const all = await loadAllBackups();
    all[backup.guildId] = backup;
    await DataStore.set(BACKUPS_KEY, all);
}

async function fetchAllGuildMembers(guildId: string): Promise<any[]> {
    const members: any[] = [];
    let after = "0";
    while (true) {
        if (getRuntime(guildId).cancelled) break;
        const batch = await apiCall(guildId, "get", `/guilds/${guildId}/members?limit=1000&after=${after}`);
        if (!Array.isArray(batch) || batch.length === 0) break;
        members.push(...batch);
        if (batch.length < 1000) break;
        after = batch[batch.length - 1]?.user?.id ?? "0";
        if (!after || after === "0") break;
        await sleep(300);
    }
    return members;
}

async function createBackupForGuild(guildId: string, source: "auto" | "manual", preserveCachedMembers: CachedMember[] = []): Promise<ServerBackup> {
    pushLog(guildId, `Saving ${source} backup for server...`, "info");
    const guildData = await apiCall(guildId, "get", `/guilds/${guildId}`);
    const rolesRaw: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/roles`);
    const channelsRaw: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/channels`);

    const roleNameById = new Map<string, string>();
    for (const r of rolesRaw) roleNameById.set(r.id, r.name);

    const roles: BackupRole[] = rolesRaw
        .filter(r => r.id !== guildId && !r.managed)
        .sort((a, b) => a.position - b.position)
        .map(r => ({
            originalId: String(r.id),
            name: String(r.name),
            permissions: String(r.permissions ?? "0"),
            color: Number(r.color ?? 0),
            position: Number(r.position ?? 0),
            hoist: Boolean(r.hoist),
            mentionable: Boolean(r.mentionable),
        }));

    const catNameById = new Map<string, string>();
    for (const ch of channelsRaw) {
        if (ch.type === 4) catNameById.set(ch.id, ch.name);
    }

    const categories = channelsRaw
        .filter(ch => ch.type === 4)
        .sort((a, b) => a.position - b.position);
    const nonCategories = channelsRaw
        .filter(ch => ch.type !== 4)
        .sort((a, b) => a.position - b.position);

    const channels: BackupChannel[] = [];
    const permissions: BackupPermissionOverwrite[] = [];

    for (const ch of [...categories, ...nonCategories]) {
        channels.push({
            originalId: String(ch.id),
            name: String(ch.name),
            type: Number(ch.type ?? 0),
            position: Number(ch.position ?? 0),
            categoryName: ch.parent_id ? (catNameById.get(ch.parent_id) ?? null) : null,
            topic: ch.topic ?? null,
            slowmodeDelay: Number(ch.rate_limit_per_user ?? 0),
            nsfw: Boolean(ch.nsfw),
            bitrate: ch.type === 2 || ch.type === 13 ? Number(ch.bitrate ?? 64000) : null,
            userLimit: ch.type === 2 || ch.type === 13 ? Number(ch.user_limit ?? 0) : null,
        });

        if (Array.isArray(ch.permission_overwrites)) {
            for (const ow of ch.permission_overwrites) {
                const isRole = ow.type === 0;
                permissions.push({
                    channelName: String(ch.name),
                    targetId: String(ow.id),
                    targetName: isRole ? (roleNameById.get(ow.id) ?? (ow.id === guildId ? "@everyone" : String(ow.id))) : String(ow.id),
                    targetType: isRole ? "role" : "member",
                    allow: String(ow.allow ?? "0"),
                    deny: String(ow.deny ?? "0"),
                });
            }
        }
    }

    let serverIconB64: string | null = null;
    if (guildData?.icon) {
        try {
            const ext = String(guildData.icon).startsWith("a_") ? "gif" : "png";
            const iconUrl = `https://cdn.discordapp.com/icons/${guildId}/${guildData.icon}.${ext}?size=512`;
            serverIconB64 = await fetchImageAsDataUri(iconUrl);
        } catch (e: any) {
            pushLog(guildId, `Could not cache server icon: ${e?.message ?? e}`, "warn");
        }
    }

    const backup: ServerBackup = {
        guildId,
        serverName: String(guildData?.name ?? GuildStore.getGuild(guildId)?.name ?? "Server"),
        serverIconB64,
        timestamp: Date.now(),
        source,
        roles,
        channels,
        permissions,
        cachedMembers: preserveCachedMembers,
    };

    await saveBackup(backup);
    pushLog(
        guildId,
        `Backup saved: ${roles.length} roles, ${channels.length} channels/categories, ${permissions.length} permission overwrites${serverIconB64 ? ", + icon" : ""}.`,
        "ok"
    );
    return backup;
}

function getMemberTopPosition(member: any, rolePosById: Map<string, number>): number {
    const ids: string[] = Array.isArray(member?.roles) ? member.roles : [];
    let maxPos = 0;
    for (const id of ids) {
        const pos = rolePosById.get(id) ?? 0;
        if (pos > maxPos) maxPos = pos;
    }
    return maxPos;
}

async function deleteAllDeletableRoles(guildId: string, delayMs: number, maxPasses = 5): Promise<{ deleted: number; skippedHigher: number; failed: number }> {
    const rt = getRuntime(guildId);
    const me = UserStore.getCurrentUser();
    const guild = GuildStore.getGuild(guildId);
    const isOwner = guild?.ownerId === me?.id;
    const blockedIds = new Set<string>();
    const skippedHigherIds = new Set<string>();
    let deleted = 0;

    for (let pass = 1; pass <= maxPasses; pass++) {
        if (rt.cancelled) break;
        const freshRoles: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/roles`);
        let myTopPos = Infinity;
        if (!isOwner && me) {
            try {
                const meMember = await apiCall(guildId, "get", `/guilds/${guildId}/members/${me.id}`);
                const rolePosMap = new Map<string, number>();
                for (const r of freshRoles) rolePosMap.set(r.id, r.position);
                myTopPos = getMemberTopPosition(meMember, rolePosMap);
            } catch {
                myTopPos = 0;
            }
        }

        const candidates = freshRoles
            .filter(r => {
                if (r.id === guildId || r.managed || blockedIds.has(r.id)) return false;
                if (!isOwner && r.position >= myTopPos) {
                    skippedHigherIds.add(r.id);
                    return false;
                }
                return true;
            })
            .sort((a, b) => b.position - a.position);

        if (candidates.length === 0) break;

        let passProgress = 0;
        pushLog(guildId, `Role delete pass ${pass}/${maxPasses}: ${candidates.length} role(s)...`, "info");
        for (const r of candidates) {
            if (rt.cancelled) break;
            try {
                await apiCall(guildId, "del", `/guilds/${guildId}/roles/${r.id}`);
                deleted++;
                passProgress++;
                if (delayMs > 0) await sleep(delayMs);
            } catch (e: any) {
                if (e?.status === 404) {
                    passProgress++;
                } else if (e?.status === 403) {
                    blockedIds.add(r.id);
                    pushLog(guildId, `Cannot delete role @${r.name} (403 Forbidden / hierarchy)`, "warn");
                } else {
                    pushLog(guildId, `Failed deleting role @${r.name}: ${e?.message ?? e}`, "warn");
                }
            }
        }
        if (passProgress === 0) break;
        await sleep(400);
    }

    const failed = blockedIds.size;
    return { deleted, skippedHigher: skippedHigherIds.size, failed };
}

async function runFreshstart(guildId: string, opts: ResetOptions, onBackupUpdated: (b: ServerBackup) => void) {
    const rt = getRuntime(guildId);
    rt.running = true;
    rt.mode = "reset";
    rt.cancelled = false;
    rt.progress = 0;
    rt.logs = [];
    rt.lastInvite = null;
    notify();

    const delayMs = getEffectiveDelayMs(opts);
    const numChannels = clampCount(opts.numChannels, 50);
    const numRoles = clampCount(opts.numRoles, 50);
    const channelName = opts.channelName.trim() || "channel";
    const roleName = opts.roleName.trim() || "role";
    let effectiveServerName = opts.newServerName.trim();
    if (!effectiveServerName && opts.createChannels && opts.createRoles && channelName) {
        effectiveServerName = channelName;
    }

    const totalSteps =
        (opts.autoBackup ? 1 : 0) +
        (opts.memberAction !== "none" ? 1 : 0) +
        3 + // delete channels, delete roles, delete categories
        (effectiveServerName ? 1 : 0) +
        (opts.serverIconUrl.trim() ? 1 : 0) +
        (opts.createChannels ? 1 : 0) +
        (opts.createChannels && opts.customMessage.trim() ? 1 : 0) +
        (opts.createRoles ? 1 : 0) +
        (opts.autoLeave ? 1 : 0);

    let doneSteps = 0;
    const stepDone = () => {
        doneSteps++;
        setProgress(guildId, Math.round((doneSteps / Math.max(1, totalSteps)) * 100));
    };

    try {
        let activeBackup: ServerBackup | null = await getBackup(guildId);

        // 1. AUTO-BACKUP
        if (opts.autoBackup) {
            activeBackup = await createBackupForGuild(guildId, "auto", []);
            onBackupUpdated(activeBackup);
            stepDone();
        }

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 2. KICK / BAN MEMBERS (bots first, then humans, lowest role first) + LIVE MEMBER CACHING
        if (opts.memberAction !== "none") {
            const action = opts.memberAction;
            pushLog(guildId, `Fetching members to ${action} (bots first, then humans)...`, "info");
            const guild = GuildStore.getGuild(guildId);
            const me = UserStore.getCurrentUser();
            const isOwner = guild?.ownerId === me?.id;
            const rolesRaw: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/roles`);
            const rolePosMap = new Map<string, number>();
            const roleNameMap = new Map<string, string>();
            for (const r of rolesRaw) {
                rolePosMap.set(r.id, r.position);
                roleNameMap.set(r.id, r.name);
            }

            let myTopPos = Infinity;
            if (!isOwner && me) {
                try {
                    const meMember = await apiCall(guildId, "get", `/guilds/${guildId}/members/${me.id}`);
                    myTopPos = getMemberTopPosition(meMember, rolePosMap);
                } catch {
                    myTopPos = 0;
                }
            }

            const allMembers = await fetchAllGuildMembers(guildId);
            const eligible = allMembers.filter(m => {
                const uid = m?.user?.id;
                if (!uid || uid === me?.id || uid === guild?.ownerId) return false;
                return true;
            });

            const bots = eligible
                .filter(m => Boolean(m?.user?.bot))
                .sort((a, b) => getMemberTopPosition(a, rolePosMap) - getMemberTopPosition(b, rolePosMap));
            const humans = eligible
                .filter(m => !m?.user?.bot)
                .sort((a, b) => getMemberTopPosition(a, rolePosMap) - getMemberTopPosition(b, rolePosMap));

            const ordered = [...bots, ...humans];
            const cachedMembers: CachedMember[] = activeBackup?.cachedMembers ? [...activeBackup.cachedMembers] : [];
            const cachedIds = new Set(cachedMembers.map(cm => cm.id));

            let removedBots = 0, removedHumans = 0, skippedHier = 0, failedMembers = 0;
            for (const m of ordered) {
                if (rt.cancelled) break;
                const uid = String(m.user.id);
                const topPos = getMemberTopPosition(m, rolePosMap);
                if (!isOwner && topPos >= myTopPos) {
                    skippedHier++;
                    continue;
                }
                const entry: CachedMember = {
                    id: uid,
                    username: String(m.user.username ?? uid),
                    globalName: m.user.global_name ?? null,
                    bot: Boolean(m.user.bot),
                    action,
                    timestamp: Date.now(),
                    roleNames: (Array.isArray(m.roles) ? m.roles : []).map((rid: string) => roleNameMap.get(rid) ?? rid),
                };

                try {
                    if (action === "ban") {
                        await apiCall(guildId, "put", `/guilds/${guildId}/bans/${uid}`, { delete_message_seconds: 0 });
                    } else {
                        await apiCall(guildId, "del", `/guilds/${guildId}/members/${uid}`);
                    }
                    if (!cachedIds.has(uid)) {
                        cachedIds.add(uid);
                        cachedMembers.push(entry);
                    }
                    if (entry.bot) removedBots++;
                    else removedHumans++;

                    // Persist member cache periodically & immediately on first/last
                    if (activeBackup && (cachedMembers.length % 10 === 0 || cachedMembers.length === 1)) {
                        activeBackup = { ...activeBackup, cachedMembers: [...cachedMembers] };
                        await saveBackup(activeBackup);
                        onBackupUpdated(activeBackup);
                    }
                    if (delayMs > 0) await sleep(delayMs);
                } catch (e: any) {
                    failedMembers++;
                    pushLog(guildId, `Could not ${action} ${entry.username} (${uid}): ${e?.message ?? e}`, "warn");
                }
            }

            // Final save of all cached removed member IDs
            if (activeBackup) {
                activeBackup = { ...activeBackup, cachedMembers: [...cachedMembers] };
                await saveBackup(activeBackup);
                onBackupUpdated(activeBackup);
            } else if (cachedMembers.length > 0) {
                const minimal: ServerBackup = {
                    guildId,
                    serverName: guild?.name ?? "Server",
                    serverIconB64: null,
                    timestamp: Date.now(),
                    source: "auto",
                    roles: [],
                    channels: [],
                    permissions: [],
                    cachedMembers: [...cachedMembers],
                };
                await saveBackup(minimal);
                activeBackup = minimal;
                onBackupUpdated(minimal);
            }

            pushLog(
                guildId,
                `Member ${action} complete: ${removedBots} bot(s), ${removedHumans} human(s) removed (${cachedMembers.length} cached IDs, ${skippedHier} skipped hierarchy, ${failedMembers} failed).`,
                "ok"
            );
            stepDone();
        }

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 3. DELETE NON-CATEGORY CHANNELS FIRST
        pushLog(guildId, "Deleting all non-category channels...", "info");
        const channelsBeforeDelete: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/channels`);
        const nonCatChannels = channelsBeforeDelete.filter(ch => ch.type !== 4);
        let delCh = 0;
        for (const ch of nonCatChannels) {
            if (rt.cancelled) break;
            try {
                await apiCall(guildId, "del", `/channels/${ch.id}`);
                delCh++;
                if (delayMs > 0) await sleep(delayMs);
            } catch (e: any) {
                pushLog(guildId, `Could not delete channel #${ch.name}: ${e?.message ?? e}`, "warn");
            }
        }
        pushLog(guildId, `Deleted ${delCh}/${nonCatChannels.length} channel(s).`, "ok");
        stepDone();

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 4. DELETE ALL DELETABLE ROLES (multi-pass)
        const roleResult = await deleteAllDeletableRoles(guildId, delayMs);
        pushLog(
            guildId,
            `Deleted ${roleResult.deleted} role(s)` +
            (roleResult.skippedHigher ? ` (${roleResult.skippedHigher} above your role)` : "") +
            (roleResult.failed ? ` (${roleResult.failed} blocked/403)` : ""),
            "ok"
        );
        stepDone();

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 5. DELETE ALL CATEGORIES
        pushLog(guildId, "Deleting all categories...", "info");
        const catChannels = channelsBeforeDelete.filter(ch => ch.type === 4);
        let delCats = 0;
        for (const cat of catChannels) {
            if (rt.cancelled) break;
            try {
                await apiCall(guildId, "del", `/channels/${cat.id}`);
                delCats++;
                if (delayMs > 0) await sleep(delayMs);
            } catch (e: any) {
                pushLog(guildId, `Could not delete category "${cat.name}": ${e?.message ?? e}`, "warn");
            }
        }
        pushLog(guildId, `Deleted ${delCats}/${catChannels.length} category/categories.`, "ok");
        stepDone();

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 6. RENAME SERVER
        if (effectiveServerName) {
            try {
                await apiCall(guildId, "patch", `/guilds/${guildId}`, { name: effectiveServerName });
                pushLog(guildId, `Renamed server to "${effectiveServerName}".`, "ok");
            } catch (e: any) {
                pushLog(guildId, `Could not rename server: ${e?.message ?? e}`, "warn");
            }
            stepDone();
        }

        // 7. CHANGE SERVER ICON
        if (opts.serverIconUrl.trim()) {
            try {
                const iconUri = await fetchImageAsDataUri(opts.serverIconUrl.trim());
                if (iconUri) {
                    await apiCall(guildId, "patch", `/guilds/${guildId}`, { icon: iconUri });
                    pushLog(guildId, "Server icon updated.", "ok");
                }
            } catch (e: any) {
                pushLog(guildId, `Could not update server icon: ${e?.message ?? e}`, "warn");
            }
            stepDone();
        }

        // 8. CREATE CATEGORY + CHANNEL PAIRS (matches freshstart)
        const createdChannelIds: string[] = [];
        if (opts.createChannels) {
            pushLog(guildId, `Creating ${numChannels} category + channel pair(s) named "${channelName}"...`, "info");
            let createdCats = 0, createdCh = 0;
            for (let i = 0; i < numChannels; i++) {
                if (rt.cancelled) break;
                try {
                    const cat = await apiCall(guildId, "post", `/guilds/${guildId}/channels`, {
                        name: `${channelName}-category-${i + 1}`,
                        type: 4,
                    });
                    createdCats++;
                    if (delayMs > 0) await sleep(Math.round(delayMs * 0.5));
                    const nc = await apiCall(guildId, "post", `/guilds/${guildId}/channels`, {
                        name: channelName,
                        type: 0,
                        parent_id: cat?.id ?? null,
                    });
                    if (nc?.id) createdChannelIds.push(nc.id);
                    createdCh++;
                    if (delayMs > 0) await sleep(delayMs);
                } catch (e: any) {
                    pushLog(guildId, `Channel creation stopped at ${i + 1}: ${e?.message ?? e}`, "warn");
                    if (e?.status === 403) break;
                }
            }
            pushLog(guildId, `Created ${createdCats} categories and ${createdCh} channels.`, "ok");
            stepDone();

            if (opts.customMessage.trim() && createdChannelIds.length > 0 && !rt.cancelled) {
                const msgContent = `@everyone ${opts.customMessage.trim()}`;
                pushLog(guildId, `Sending custom message to ${createdChannelIds.length} channel(s)...`, "info");
                let sent = 0;
                for (const cid of createdChannelIds) {
                    if (rt.cancelled) break;
                    try {
                        await apiCall(guildId, "post", `/channels/${cid}/messages`, { content: msgContent });
                        sent++;
                        if (delayMs > 0) await sleep(Math.round(delayMs * 0.5));
                    } catch (e: any) {
                        pushLog(guildId, `Could not send message in ${cid}: ${e?.message ?? e}`, "warn");
                    }
                }
                pushLog(guildId, `Sent custom message to ${sent}/${createdChannelIds.length} channel(s).`, "ok");
                stepDone();
            }
        }

        // 9. CREATE RAINBOW ROLES (exact HSV spectrum match to freshstart)
        if (opts.createRoles) {
            pushLog(guildId, `Creating ${numRoles} rainbow-colored role(s) named "${roleName}"...`, "info");
            let createdRoles = 0;
            for (let i = 0; i < numRoles; i++) {
                if (rt.cancelled) break;
                const hue = (i * 360) / numRoles;
                const colorInt = hsvToRgbInt(hue, 0.8, 0.9);
                try {
                    await apiCall(guildId, "post", `/guilds/${guildId}/roles`, {
                        name: roleName,
                        color: colorInt,
                    });
                    createdRoles++;
                    if (delayMs > 0) await sleep(delayMs);
                } catch (e: any) {
                    pushLog(guildId, `Role creation error (${i + 1}/${numRoles}): ${e?.message ?? e}`, "warn");
                    if (e?.status === 403) break;
                }
            }
            pushLog(guildId, `Created ${createdRoles}/${numRoles} rainbow role(s).`, "ok");
            stepDone();
        }

        // 10. AUTO-LEAVE
        if (opts.autoLeave && !rt.cancelled) {
            pushLog(guildId, "Leaving server in 3 seconds...", "warn");
            await sleep(3000);
            if (!rt.cancelled) {
                await apiCall(guildId, "del", `/users/@me/guilds/${guildId}`);
                pushLog(guildId, "Left the server.", "ok");
            }
            stepDone();
        }

        setProgress(guildId, 100);
        pushLog(guildId, "Reset / Freshstart COMPLETE! You can click Restore Server anytime to bring everything back.", "ok");
        Toasts.show({
            message: "Reset the Server completed!",
            id: Toasts.genId(),
            type: Toasts.Type.SUCCESS,
        });
    } catch (e: any) {
        if (rt.cancelled) {
            pushLog(guildId, "Operation stopped by user. Any completed backup & cached member IDs were kept.", "warn");
        } else {
            pushLog(guildId, `Error during reset: ${e?.message ?? e}`, "err");
            Toasts.show({
                message: `Reset failed: ${e?.message ?? e}`,
                id: Toasts.genId(),
                type: Toasts.Type.FAILURE,
            });
        }
    } finally {
        rt.running = false;
        rt.mode = null;
        notify();
    }
}

async function runRestore(guildId: string, backup: ServerBackup) {
    const rt = getRuntime(guildId);
    rt.running = true;
    rt.mode = "restore";
    rt.cancelled = false;
    rt.progress = 0;
    rt.logs = [];
    rt.lastInvite = null;
    notify();

    const bannedMembers = (backup.cachedMembers ?? []).filter(m => m.action === "ban");
    const inviteTargets = (backup.cachedMembers ?? []).filter(m => !m.bot);

    try {
        pushLog(guildId, `Starting restore for "${backup.serverName}"...`, "info");

        // 1. Delete current channels
        pushLog(guildId, "Clearing current channels...", "info");
        const curChannels: any[] = await apiCall(guildId, "get", `/guilds/${guildId}/channels`);
        for (const ch of curChannels) {
            if (rt.cancelled) break;
            try {
                await apiCall(guildId, "del", `/channels/${ch.id}`);
                await sleep(250);
            } catch {
                // ignore
            }
        }
        setProgress(guildId, 15);

        // 2. Delete current deletable roles
        pushLog(guildId, "Clearing current deletable roles...", "info");
        await deleteAllDeletableRoles(guildId, 250, 3);
        setProgress(guildId, 30);

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 3. Restore server name & icon
        const patchBody: any = {};
        if (backup.serverName) patchBody.name = backup.serverName;
        if (backup.serverIconB64) patchBody.icon = backup.serverIconB64;
        if (Object.keys(patchBody).length > 0) {
            try {
                await apiCall(guildId, "patch", `/guilds/${guildId}`, patchBody);
                pushLog(guildId, `Restored server name${backup.serverIconB64 ? " & icon" : ""}.`, "ok");
            } catch (e: any) {
                pushLog(guildId, `Could not restore server name/icon: ${e?.message ?? e}`, "warn");
            }
        }
        setProgress(guildId, 40);

        // 4. Recreate roles
        const roleIdByOrigId = new Map<string, string>();
        const roleIdByName = new Map<string, string>();
        roleIdByOrigId.set(guildId, guildId);
        roleIdByName.set("@everyone", guildId);

        pushLog(guildId, `Recreating ${backup.roles.length} role(s)...`, "info");
        for (const r of backup.roles) {
            if (rt.cancelled) break;
            try {
                const nr = await apiCall(guildId, "post", `/guilds/${guildId}/roles`, {
                    name: r.name,
                    permissions: r.permissions,
                    color: r.color,
                    hoist: r.hoist,
                    mentionable: r.mentionable,
                });
                if (nr?.id) {
                    roleIdByOrigId.set(r.originalId, nr.id);
                    roleIdByName.set(r.name, nr.id);
                }
                await sleep(250);
            } catch (e: any) {
                pushLog(guildId, `Could not recreate role @${r.name}: ${e?.message ?? e}`, "warn");
            }
        }
        setProgress(guildId, 58);

        if (rt.cancelled) throw new Error("Cancelled by user");

        // 5. Recreate categories & channels
        const catIdByName = new Map<string, string>();
        const cats = backup.channels.filter(c => c.type === 4).sort((a, b) => a.position - b.position);
        const nonCats = backup.channels.filter(c => c.type !== 4).sort((a, b) => a.position - b.position);

        pushLog(guildId, `Recreating ${cats.length} category/categories and ${nonCats.length} channel(s)...`, "info");
        for (const cat of cats) {
            if (rt.cancelled) break;
            try {
                const nc = await apiCall(guildId, "post", `/guilds/${guildId}/channels`, {
                    name: cat.name,
                    type: 4,
                    position: cat.position,
                });
                if (nc?.id) catIdByName.set(cat.name, nc.id);
                await sleep(250);
            } catch (e: any) {
                pushLog(guildId, `Could not recreate category "${cat.name}": ${e?.message ?? e}`, "warn");
            }
        }

        const buildOverwritesFor = (chName: string) => {
            const list = backup.permissions.filter(p => p.channelName === chName);
            const result: any[] = [];
            for (const ow of list) {
                if (ow.targetType === "role") {
                    const mapped = roleIdByOrigId.get(ow.targetId) ?? roleIdByName.get(ow.targetName);
                    if (!mapped) continue;
                    result.push({ id: mapped, type: 0, allow: ow.allow, deny: ow.deny });
                } else {
                    result.push({ id: ow.targetId, type: 1, allow: ow.allow, deny: ow.deny });
                }
            }
            return result;
        };

        let firstTextChannelId: string | null = null;
        for (const ch of nonCats) {
            if (rt.cancelled) break;
            const parentId = ch.categoryName ? (catIdByName.get(ch.categoryName) ?? null) : null;
            const overwrites = buildOverwritesFor(ch.name);
            const payload: any = {
                name: ch.name,
                type: [0, 2, 5, 13, 15].includes(ch.type) ? ch.type : 0,
                parent_id: parentId,
                position: ch.position,
            };
            if (payload.type === 0 || payload.type === 5 || payload.type === 15) {
                if (ch.topic) payload.topic = ch.topic;
                if (ch.slowmodeDelay > 0) payload.rate_limit_per_user = ch.slowmodeDelay;
                payload.nsfw = ch.nsfw;
            } else if (payload.type === 2 || payload.type === 13) {
                if (ch.bitrate) payload.bitrate = ch.bitrate;
                if (ch.userLimit !== null) payload.user_limit = ch.userLimit;
            }
            if (overwrites.length > 0) payload.permission_overwrites = overwrites;

            try {
                const nc = await apiCall(guildId, "post", `/guilds/${guildId}/channels`, payload);
                if (nc?.id && !firstTextChannelId && (payload.type === 0 || payload.type === 5)) {
                    firstTextChannelId = nc.id;
                }
                await sleep(250);
            } catch (e: any) {
                pushLog(guildId, `Could not recreate #${ch.name}: ${e?.message ?? e}`, "warn");
            }
        }
        setProgress(guildId, 75);

        // 6. UNBAN ALL CACHED BANNED MEMBERS
        if (bannedMembers.length > 0 && !rt.cancelled) {
            pushLog(guildId, `Unbanning ${bannedMembers.length} cached banned member(s)...`, "info");
            let unbanned = 0;
            for (const m of bannedMembers) {
                if (rt.cancelled) break;
                try {
                    await apiCall(guildId, "del", `/guilds/${guildId}/bans/${m.id}`);
                    unbanned++;
                    await sleep(300);
                } catch (e: any) {
                    if (e?.status === 404) {
                        unbanned++;
                    } else {
                        pushLog(guildId, `Could not unban ${m.username} (${m.id}): ${e?.message ?? e}`, "warn");
                    }
                }
            }
            pushLog(guildId, `Unbanned ${unbanned}/${bannedMembers.length} cached member(s).`, "ok");
        }
        setProgress(guildId, 86);

        // 7. CREATE NEW INVITE & SEND TO CACHED BANNED/KICKED MEMBERS
        if (!firstTextChannelId && !rt.cancelled) {
            try {
                const fallback = await apiCall(guildId, "post", `/guilds/${guildId}/channels`, { name: "general", type: 0 });
                firstTextChannelId = fallback?.id ?? null;
            } catch {
                // ignore
            }
        }

        if (firstTextChannelId && !rt.cancelled) {
            let inviteUrl: string | null = null;
            try {
                const inv = await apiCall(guildId, "post", `/channels/${firstTextChannelId}/invites`, {
                    max_age: 0,
                    max_uses: 0,
                    temporary: false,
                    unique: true,
                });
                if (inv?.code) {
                    inviteUrl = `https://discord.gg/${inv.code}`;
                    rt.lastInvite = inviteUrl;
                    notify();
                    pushLog(guildId, `Created restore invite: ${inviteUrl}`, "ok");
                }
            } catch (e: any) {
                pushLog(guildId, `Could not create invite: ${e?.message ?? e}`, "warn");
            }

            if (inviteUrl && inviteTargets.length > 0 && !rt.cancelled) {
                pushLog(guildId, `Sending restore invite DM to ${inviteTargets.length} cached member(s)...`, "info");
                let sent = 0, failed = 0;
                for (const m of inviteTargets) {
                    if (rt.cancelled) break;
                    try {
                        const dm = await apiCall(guildId, "post", "/users/@me/channels", { recipient_id: m.id });
                        if (dm?.id) {
                            await apiCall(guildId, "post", `/channels/${dm.id}/messages`, {
                                content: `**${backup.serverName}** has been restored! You've been unbanned (if previously banned) and here is your new invite back:\n${inviteUrl}`,
                            });
                            sent++;
                        } else {
                            failed++;
                        }
                        await sleep(900);
                    } catch (e: any) {
                        failed++;
                        pushLog(guildId, `DM failed for ${m.username} (${m.id}): ${e?.message ?? e}`, "warn");
                    }
                }
                pushLog(guildId, `Invite DMs sent: ${sent} succeeded, ${failed} failed (closed DMs / non-friends).`, sent > 0 ? "ok" : "warn");
            }
        }

        setProgress(guildId, 100);
        pushLog(guildId, `Restore complete for "${backup.serverName}"!`, "ok");
        Toasts.show({
            message: `Restored "${backup.serverName}"!`,
            id: Toasts.genId(),
            type: Toasts.Type.SUCCESS,
        });
    } catch (e: any) {
        if (rt.cancelled) {
            pushLog(guildId, "Restore stopped by user.", "warn");
        } else {
            pushLog(guildId, `Restore error: ${e?.message ?? e}`, "err");
            Toasts.show({
                message: `Restore failed: ${e?.message ?? e}`,
                id: Toasts.genId(),
                type: Toasts.Type.FAILURE,
            });
        }
    } finally {
        rt.running = false;
        rt.mode = null;
        notify();
    }
}

function downloadJson(filename: string, data: any) {
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
}

function ResetTheServerModal({ rootProps, guildId }: { rootProps: any; guildId: string }) {
    const guild = GuildStore.getGuild(guildId);
    const iconUrl = guild ? IconUtils.getGuildIconURL({ id: guild.id, icon: guild.icon, size: 64 }) : null;

    const [step, setStep] = useState<ModalStep>("config");
    const [finalAck, setFinalAck] = useState(false);
    const [backup, setBackup] = useState<ServerBackup | null>(null);
    const [, forceRender] = useState(0);
    const logRef = useRef<HTMLDivElement>(null);
    const fileInputRef = useRef<HTMLInputElement>(null);

    const [opts, setOpts] = useState<ResetOptions>({
        speed: "normal",
        customDelaySec: "0.5",
        memberAction: "none",
        autoBackup: true,
        autoLeave: false,
        newServerName: "",
        serverIconUrl: "",
        createChannels: false,
        channelName: "channel",
        numChannels: "50",
        customMessage: "",
        createRoles: false,
        roleName: "role",
        numRoles: "50",
    });

    const rt = getRuntime(guildId);

    useEffect(() => {
        const cb = () => forceRender(n => n + 1);
        _listeners.add(cb);
        getBackup(guildId).then(b => setBackup(b));
        return () => { _listeners.delete(cb); };
    }, [guildId]);

    useEffect(() => {
        if (logRef.current) {
            logRef.current.scrollTop = logRef.current.scrollHeight;
        }
    }, [rt.logs.length]);

    const update = <K extends keyof ResetOptions>(key: K, value: ResetOptions[K]) => {
        setOpts(prev => ({ ...prev, [key]: value }));
    };

    const effectiveServerName = opts.newServerName.trim() || (opts.createChannels && opts.createRoles ? (opts.channelName.trim() || "channel") : "");
    const effectiveDelaySec = (getEffectiveDelayMs(opts) / 1000).toFixed(2);
    const cachedBannedCount = backup?.cachedMembers?.filter(m => m.action === "ban").length ?? 0;
    const cachedKickedCount = backup?.cachedMembers?.filter(m => m.action === "kick").length ?? 0;

    const handleManualBackup = async () => {
        try {
            const b = await createBackupForGuild(guildId, "manual", backup?.cachedMembers ?? []);
            setBackup(b);
            Toasts.show({ message: "Backup saved!", id: Toasts.genId(), type: Toasts.Type.SUCCESS });
        } catch (e: any) {
            pushLog(guildId, `Manual backup failed: ${e?.message ?? e}`, "err");
        }
    };

    const handleImportBackup = (file: File) => {
        const reader = new FileReader();
        reader.onload = async () => {
            try {
                const parsed = JSON.parse(String(reader.result));
                if (!parsed || !Array.isArray(parsed.roles) || !Array.isArray(parsed.channels)) {
                    throw new Error("Invalid backup JSON structure");
                }
                const imported: ServerBackup = {
                    guildId,
                    serverName: String(parsed.serverName ?? parsed.server_name ?? guild?.name ?? "Server"),
                    serverIconB64: parsed.serverIconB64 ?? parsed.server_icon_b64 ?? null,
                    timestamp: Number(parsed.timestamp ?? Date.now()),
                    source: "manual",
                    roles: parsed.roles.map((r: any) => ({
                        originalId: String(r.originalId ?? r.id ?? ""),
                        name: String(r.name),
                        permissions: String(r.permissions ?? "0"),
                        color: Number(r.color ?? 0),
                        position: Number(r.position ?? 0),
                        hoist: Boolean(r.hoist),
                        mentionable: Boolean(r.mentionable),
                    })),
                    channels: parsed.channels.map((c: any) => ({
                        originalId: String(c.originalId ?? c.id ?? ""),
                        name: String(c.name),
                        type: c.type !== undefined ? Number(c.type) : (c.channel_type === "category" ? 4 : c.channel_type === "voice" ? 2 : 0),
                        position: Number(c.position ?? 0),
                        categoryName: c.categoryName ?? c.category_name ?? null,
                        topic: c.topic ?? null,
                        slowmodeDelay: Number(c.slowmodeDelay ?? c.slowmode_delay ?? 0),
                        nsfw: Boolean(c.nsfw),
                        bitrate: c.bitrate ?? null,
                        userLimit: c.userLimit ?? c.user_limit ?? null,
                    })),
                    permissions: Array.isArray(parsed.permissions) ? parsed.permissions.map((p: any) => ({
                        channelName: String(p.channelName ?? p.channel_name ?? ""),
                        targetId: String(p.targetId ?? p.target_id ?? ""),
                        targetName: String(p.targetName ?? p.target_name ?? ""),
                        targetType: (p.targetType ?? p.target_type) === "member" ? "member" : "role",
                        allow: String(p.allow ?? p.allow_permissions ?? "0"),
                        deny: String(p.deny ?? p.deny_permissions ?? "0"),
                    })) : [],
                    cachedMembers: Array.isArray(parsed.cachedMembers) ? parsed.cachedMembers : [],
                };
                await saveBackup(imported);
                setBackup(imported);
                pushLog(guildId, `Imported backup "${imported.serverName}" (${imported.roles.length} roles, ${imported.channels.length} channels, ${imported.cachedMembers.length} cached members).`, "ok");
                Toasts.show({ message: "Backup imported!", id: Toasts.genId(), type: Toasts.Type.SUCCESS });
            } catch (e: any) {
                Toasts.show({ message: `Import failed: ${e?.message ?? e}`, id: Toasts.genId(), type: Toasts.Type.FAILURE });
            }
        };
        reader.readAsText(file);
    };

    const speedPills: Array<{ id: SpeedPreset; label: string; sub: string }> = [
        { id: "instant", label: "Instant", sub: "0.0s" },
        { id: "lightning", label: "Lightning", sub: "0.05s" },
        { id: "fast", label: "Fast", sub: "0.1s" },
        { id: "normal", label: "Normal", sub: "0.5s" },
        { id: "slow", label: "Slow", sub: "1.0s" },
        { id: "veryslow", label: "Very Slow", sub: "2.0s" },
        { id: "ultraslow", label: "Ultra", sub: "3.0s" },
        { id: "custom", label: "Custom", sub: `${effectiveDelaySec}s` },
    ];

    const impactItems: Array<{ tag: "WIPE" | "CACHE" | "CREATE" | "KEEP" | "INFO"; cls: string; text: string }> = [
        opts.autoBackup
            ? {
                tag: "CACHE",
                cls: "cache",
                text: "Auto-backup runs FIRST — snapshots server name, icon, all roles, categories, channels, and permission overwrites.",
            }
            : {
                tag: "WIPE",
                cls: "wipe",
                text: "Auto-backup is OFF — existing server layout will NOT be saved before wiping.",
            },
        {
            tag: "WIPE",
            cls: "wipe",
            text: "Deletes ALL non-category channels, ALL deletable roles (skipping @everyone, managed, and roles above you), and ALL categories.",
        },
        opts.memberAction === "ban"
            ? {
                tag: "WIPE",
                cls: "wipe",
                text: "BANS all eligible members (bots first, then humans — skipping you & owner) and caches every ID & username for unban + invite DM on Restore.",
            }
            : opts.memberAction === "kick"
                ? {
                    tag: "WIPE",
                    cls: "wipe",
                    text: "KICKS all eligible members (bots first, then humans — skipping you & owner) and caches every ID & username for invite DM on Restore.",
                }
                : {
                    tag: "KEEP",
                    cls: "keep",
                    text: "Keeps all members in the server (no kicks or bans).",
                },
        effectiveServerName
            ? { tag: "CREATE", cls: "create", text: `Renames the server to "${effectiveServerName}".` }
            : { tag: "KEEP", cls: "keep", text: "Keeps the current server name." },
        opts.serverIconUrl.trim()
            ? { tag: "CREATE", cls: "create", text: "Updates the server icon from your image URL (max 8MB)." }
            : { tag: "KEEP", cls: "keep", text: "Keeps the current server icon." },
        opts.createChannels
            ? {
                tag: "CREATE",
                cls: "create",
                text: `Creates ${clampCount(opts.numChannels, 50)} category + text channel pairs named "${opts.channelName.trim() || "channel"}"` +
                    (opts.customMessage.trim() ? ` and sends "@everyone ${opts.customMessage.trim().slice(0, 60)}" to each.` : "."),
            }
            : { tag: "INFO", cls: "info", text: "Skips post-wipe channel creation." },
        opts.createRoles
            ? {
                tag: "CREATE",
                cls: "create",
                text: `Creates ${clampCount(opts.numRoles, 50)} rainbow-colored roles named "${opts.roleName.trim() || "role"}".`,
            }
            : { tag: "INFO", cls: "info", text: "Skips post-wipe rainbow role creation." },
        opts.autoLeave
            ? { tag: "WIPE", cls: "wipe", text: "Leaves the server automatically 3 seconds after reset finishes." }
            : { tag: "KEEP", cls: "keep", text: "Stays in the server after reset finishes." },
        { tag: "INFO", cls: "info", text: `Speed: ${opts.speed.toUpperCase()} (${effectiveDelaySec}s delay between actions).` },
    ];

    const renderSwitch = (
        checked: boolean,
        onToggle: (v: boolean) => void,
        title: string,
        desc: string,
        tone: "green" | "danger" | "brand" = "brand"
    ) => (
        <div
            className="rts-toggle-row"
            role="switch"
            aria-checked={checked}
            onClick={() => onToggle(!checked)}
        >
            <div className="rts-toggle-text">
                <div className="rts-toggle-title">{title}</div>
                <div className="rts-toggle-desc">{desc}</div>
            </div>
            <div className={`rts-switch ${checked ? `on ${tone === "green" ? "" : tone}` : ""}`} />
        </div>
    );

    const statusBadgeText = rt.running
        ? (rt.mode === "restore" ? "RESTORING" : "RESETTING")
        : backup
            ? "BACKUP READY"
            : "ADMIN / OWNER";

    const statusBadgeClass = rt.running
        ? (rt.mode === "restore" ? "rts-badge indigo" : "rts-badge")
        : backup
            ? "rts-badge ok"
            : "rts-badge indigo";

    const guildInitials = (guild?.name ?? "S").slice(0, 2).toUpperCase();

    return (
        <ModalRoot {...rootProps} size={ModalSize.LARGE} className="rts-modal-shell">
            {/* Sleek Custom Header */}
            <div className="rts-header">
                <div className="rts-header-left">
                    <div className="rts-server-icon-wrap">
                        {iconUrl ? (
                            <img className="rts-server-icon" src={iconUrl} alt="" />
                        ) : (
                            <div className="rts-server-icon">{guildInitials}</div>
                        )}
                        <div className={`rts-status-dot ${rt.running ? (rt.mode === "restore" ? "restore" : "busy") : ""}`} />
                    </div>
                    <div className="rts-title-block">
                        <div className="rts-title-row">
                            <h2 className="rts-title">Reset the Server</h2>
                            <span className={statusBadgeClass}>{statusBadgeText}</span>
                        </div>
                        <div className="rts-subtitle">
                            {guild?.name ?? "Unknown Server"} • ID {guildId}
                        </div>
                    </div>
                </div>
                <ModalCloseButton onClick={rootProps.onClose} />
            </div>

            <ModalContent style={{ padding: 0, background: "#0d0f14" }}>
                <div className="rts-modal-body">
                    {/* Compact Backup Status Strip */}
                    <div className={`rts-backup-strip ${backup ? "" : "empty"}`}>
                        <div className="rts-backup-left">
                            <div className="rts-backup-heading">
                                <span>{backup ? "Saved Backup Ready" : "No Backup Cached Yet"}</span>
                                {backup && (
                                    <span className="rts-backup-time">
                                        {new Date(backup.timestamp).toLocaleString()} • {backup.source.toUpperCase()}
                                    </span>
                                )}
                            </div>
                            {backup ? (
                                <div className="rts-pills-row">
                                    <span className="rts-stat-pill green">{backup.roles.length} Roles</span>
                                    <span className="rts-stat-pill green">{backup.channels.length} Channels</span>
                                    <span className="rts-stat-pill indigo">{backup.permissions.length} Perms</span>
                                    {backup.serverIconB64 && <span className="rts-stat-pill indigo">Icon Saved</span>}
                                    <span className={`rts-stat-pill ${cachedBannedCount > 0 ? "red" : ""}`}>{cachedBannedCount} Banned Cached</span>
                                    <span className={`rts-stat-pill ${cachedKickedCount > 0 ? "amber" : ""}`}>{cachedKickedCount} Kicked Cached</span>
                                </div>
                            ) : (
                                <div className="rts-hint">
                                    Auto-backup is ON by default — hitting Reset snapshots this server and caches any banned/kicked member IDs for one-click Restore.
                                </div>
                            )}
                        </div>
                        <div className="rts-backup-actions">
                            <button
                                type="button"
                                className="rts-mini-btn accent"
                                disabled={rt.running}
                                onClick={handleManualBackup}
                            >
                                Snapshot
                            </button>
                            {backup && (
                                <button
                                    type="button"
                                    className="rts-mini-btn"
                                    onClick={() => downloadJson(`freshstart_backup_${guildId}.json`, backup)}
                                >
                                    Export
                                </button>
                            )}
                            <button
                                type="button"
                                className="rts-mini-btn"
                                disabled={rt.running}
                                onClick={() => fileInputRef.current?.click()}
                            >
                                Import
                            </button>
                            <input
                                ref={fileInputRef}
                                type="file"
                                accept=".json,application/json"
                                style={{ display: "none" }}
                                onChange={e => {
                                    const f = e.target.files?.[0];
                                    if (f) handleImportBackup(f);
                                    e.target.value = "";
                                }}
                            />
                        </div>
                    </div>

                    {/* CONFIG VIEW */}
                    {step === "config" && (
                        <>
                            {/* Speed & Members Card */}
                            <div className="rts-card">
                                <div className="rts-card-head">
                                    <div className="rts-section-title">Speed & Member Action</div>
                                    <span className="rts-stat-pill indigo">{effectiveDelaySec}s delay</span>
                                </div>

                                <div className="rts-speed-grid">
                                    {speedPills.map(p => (
                                        <button
                                            key={p.id}
                                            type="button"
                                            className={`rts-speed-pill ${opts.speed === p.id ? "active" : ""}`}
                                            onClick={() => update("speed", p.id)}
                                        >
                                            {p.label}
                                            <span>{p.sub}</span>
                                        </button>
                                    ))}
                                </div>

                                {opts.speed === "custom" && (
                                    <div className="rts-field">
                                        <span className="rts-label">Custom Delay (seconds, min 0.3s)</span>
                                        <input
                                            className="rts-input"
                                            type="number"
                                            min="0.3"
                                            step="0.1"
                                            value={opts.customDelaySec}
                                            onChange={e => update("customDelaySec", e.target.value)}
                                        />
                                    </div>
                                )}

                                <div className="rts-seg-group">
                                    <button
                                        type="button"
                                        className={`rts-seg-btn ${opts.memberAction === "none" ? "active" : ""}`}
                                        onClick={() => update("memberAction", "none")}
                                    >
                                        Keep All
                                        <span>No kicks or bans</span>
                                    </button>
                                    <button
                                        type="button"
                                        className={`rts-seg-btn ${opts.memberAction === "kick" ? "active-amber" : ""}`}
                                        onClick={() => update("memberAction", "kick")}
                                    >
                                        Kick All
                                        <span>Cache IDs + invite</span>
                                    </button>
                                    <button
                                        type="button"
                                        className={`rts-seg-btn ${opts.memberAction === "ban" ? "active-red" : ""}`}
                                        onClick={() => update("memberAction", "ban")}
                                    >
                                        Ban All
                                        <span>Cache, unban + invite</span>
                                    </button>
                                </div>

                                <div className="rts-grid-2">
                                    {renderSwitch(
                                        opts.autoBackup,
                                        v => update("autoBackup", v),
                                        "Auto-Backup First",
                                        "Snapshot layout & cache members",
                                        "green"
                                    )}
                                    {renderSwitch(
                                        opts.autoLeave,
                                        v => update("autoLeave", v),
                                        "Auto-Leave After",
                                        "Exit server 3s after wipe",
                                        "danger"
                                    )}
                                </div>
                            </div>

                            {/* Branding & Post-Wipe Builder */}
                            <div className="rts-card">
                                <div className="rts-card-head">
                                    <div className="rts-section-title">Branding & Post-Wipe Builder</div>
                                    <span className="rts-hint">Optional</span>
                                </div>

                                <div className="rts-grid-2">
                                    <div className="rts-field">
                                        <span className="rts-label">New Server Name</span>
                                        <input
                                            className="rts-input"
                                            placeholder="Keep current name"
                                            maxLength={100}
                                            value={opts.newServerName}
                                            onChange={e => update("newServerName", e.target.value)}
                                        />
                                    </div>
                                    <div className="rts-field">
                                        <span className="rts-label">Server Icon URL</span>
                                        <input
                                            className="rts-input"
                                            placeholder="https://... (max 8MB)"
                                            value={opts.serverIconUrl}
                                            onChange={e => update("serverIconUrl", e.target.value)}
                                        />
                                    </div>
                                </div>

                                {renderSwitch(
                                    opts.createChannels,
                                    v => update("createChannels", v),
                                    "Create Categories + Channels",
                                    "Spawns {name}-category-{n} + {name} text channel pairs (1–100)",
                                    "brand"
                                )}
                                {opts.createChannels && (
                                    <div className="rts-subpanel">
                                        <div className="rts-grid-2">
                                            <div className="rts-field">
                                                <span className="rts-label">Channel Name</span>
                                                <input
                                                    className="rts-input"
                                                    maxLength={100}
                                                    value={opts.channelName}
                                                    onChange={e => update("channelName", e.target.value)}
                                                />
                                            </div>
                                            <div className="rts-field">
                                                <span className="rts-label">Count (1–100)</span>
                                                <input
                                                    className="rts-input"
                                                    type="number"
                                                    min="1"
                                                    max="100"
                                                    value={opts.numChannels}
                                                    onChange={e => update("numChannels", e.target.value)}
                                                />
                                            </div>
                                        </div>
                                        <div className="rts-field">
                                            <span className="rts-label">Broadcast Message (auto-prefixed with @everyone)</span>
                                            <textarea
                                                className="rts-textarea"
                                                maxLength={1990}
                                                placeholder="Optional message sent to every created channel"
                                                value={opts.customMessage}
                                                onChange={e => update("customMessage", e.target.value)}
                                            />
                                        </div>
                                    </div>
                                )}

                                {renderSwitch(
                                    opts.createRoles,
                                    v => update("createRoles", v),
                                    "Create Rainbow Roles",
                                    "Spawns 1–100 roles distributed across the HSV color spectrum",
                                    "brand"
                                )}
                                {opts.createRoles && (
                                    <div className="rts-subpanel">
                                        <div className="rts-rainbow-bar" />
                                        <div className="rts-grid-2">
                                            <div className="rts-field">
                                                <span className="rts-label">Role Name</span>
                                                <input
                                                    className="rts-input"
                                                    maxLength={100}
                                                    value={opts.roleName}
                                                    onChange={e => update("roleName", e.target.value)}
                                                />
                                            </div>
                                            <div className="rts-field">
                                                <span className="rts-label">Count (1–100)</span>
                                                <input
                                                    className="rts-input"
                                                    type="number"
                                                    min="1"
                                                    max="100"
                                                    value={opts.numRoles}
                                                    onChange={e => update("numRoles", e.target.value)}
                                                />
                                            </div>
                                        </div>
                                    </div>
                                )}

                                {opts.createChannels && opts.createRoles && !opts.newServerName.trim() && (
                                    <div className="rts-hint">
                                        Auto-rename active (matches /freshstart): server will rename to <b>"{opts.channelName.trim() || "channel"}"</b>.
                                    </div>
                                )}
                            </div>

                            {/* Primary Side-by-Side CTAs */}
                            <div className={`rts-action-bar ${rt.running ? "with-stop" : ""}`}>
                                <button
                                    type="button"
                                    className="rts-cta reset"
                                    disabled={rt.running}
                                    onClick={() => {
                                        setFinalAck(false);
                                        setStep("confirm1");
                                    }}
                                >
                                    Reset the Server
                                    <span>Double confirmation + auto-backup</span>
                                </button>
                                <button
                                    type="button"
                                    className="rts-cta restore"
                                    disabled={rt.running || !backup}
                                    onClick={() => setStep("confirmRestore")}
                                >
                                    Restore Server
                                    <span>{backup ? "Rebuild, unban & DM invite" : "No backup saved yet"}</span>
                                </button>
                                {rt.running && (
                                    <button
                                        type="button"
                                        className="rts-cta stop"
                                        onClick={() => {
                                            rt.cancelled = true;
                                            notify();
                                        }}
                                    >
                                        Stop
                                        <span>Abort</span>
                                    </button>
                                )}
                            </div>
                        </>
                    )}

                    {/* DOUBLE CONFIRMATION — STEP 1 */}
                    {step === "confirm1" && (
                        <div className="rts-confirm-panel">
                            <div className="rts-step-track">
                                <span className="rts-step-chip active">1. Review Impact</span>
                                <span className="rts-step-chip">2. Final Lock</span>
                            </div>
                            <div className="rts-confirm-title">
                                Review everything that will happen to "{guild?.name}"
                            </div>
                            <div className="rts-impact-list">
                                {impactItems.map((item, i) => (
                                    <div key={i} className="rts-impact-row">
                                        <span className={`rts-impact-tag ${item.cls}`}>{item.tag}</span>
                                        <span>{item.text}</span>
                                    </div>
                                ))}
                            </div>
                            <div className={`rts-guarantee-box ${opts.autoBackup ? "" : "warn"}`}>
                                {opts.autoBackup ? (
                                    <>
                                        <b>Restore Guarantee (Auto-Backup is ON):</b> Before wiping anything, this plugin saves your server name, icon, all roles, categories, channels, and permissions — and caches the ID & username of every member it bans or kicks. Hit <b>Restore Server</b> next to Reset at <b>any point later</b> to rebuild everything, unban all cached banned members, and DM them a fresh invite!
                                    </>
                                ) : (
                                    <>
                                        <b>Warning — Auto-Backup is OFF:</b> Restore will only work if you already saved or imported a backup earlier. Go back and turn Auto-Backup ON if you want to restore later.
                                    </>
                                )}
                            </div>
                            <div className="rts-action-bar">
                                <button type="button" className="rts-cta neutral" onClick={() => setStep("config")}>
                                    Go Back
                                    <span>Edit settings safely</span>
                                </button>
                                <button type="button" className="rts-cta reset" onClick={() => setStep("confirm2")}>
                                    Continue to Final Confirmation
                                    <span>Step 2 of 2</span>
                                </button>
                            </div>
                        </div>
                    )}

                    {/* DOUBLE CONFIRMATION — STEP 2 (FINAL) */}
                    {step === "confirm2" && (
                        <div className="rts-confirm-panel final">
                            <div className="rts-step-track">
                                <span className="rts-step-chip done">1. Impact Reviewed</span>
                                <span className="rts-step-chip active">2. Final Lock</span>
                            </div>
                            <div className="rts-confirm-title">
                                Final Confirmation — Wipe "{guild?.name}" now?
                            </div>
                            <div className="rts-impact-list">
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag wipe">START</span>
                                    <span>
                                        Immediately wipes channels, roles, and categories
                                        {opts.memberAction !== "none" ? ` and ${opts.memberAction === "ban" ? "BANS" : "KICKS"} all eligible members` : ""}.
                                    </span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag info">NOTE</span>
                                    <span>Message history inside deleted channels is permanently erased by Discord and cannot be restored by any backup.</span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag cache">INVITE</span>
                                    <span>When you restore later, Discord may block DMs to users with closed DMs — the new invite URL will also appear here to copy.</span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag keep">SAFE</span>
                                    <span>You can hit <b>Restore Server</b> anytime to bring back the saved server, unban cached banned members, and send out the new invite.</span>
                                </div>
                            </div>
                            <label className={`rts-ack-card ${finalAck ? "checked" : ""}`}>
                                <input
                                    type="checkbox"
                                    checked={finalAck}
                                    onChange={e => setFinalAck(e.target.checked)}
                                />
                                <span>
                                    I understand exactly what Reset the Server will do to <b>{guild?.name}</b>, that message history cannot be recovered, and that I can click <b>Restore Server</b> anytime to restore the backup{opts.memberAction !== "none" ? ", unban cached members, and send them a new invite" : ""}.
                                </span>
                            </label>
                            <div className="rts-action-bar">
                                <button type="button" className="rts-cta neutral" onClick={() => setStep("config")}>
                                    Cancel
                                    <span>Keep server safe</span>
                                </button>
                                <button
                                    type="button"
                                    className="rts-cta reset"
                                    disabled={!finalAck}
                                    onClick={() => {
                                        setStep("config");
                                        runFreshstart(guildId, opts, b => setBackup(b));
                                    }}
                                >
                                    YES, RESET SERVER NOW
                                    <span>Execute freshstart</span>
                                </button>
                            </div>
                        </div>
                    )}

                    {/* RESTORE CONFIRMATION */}
                    {step === "confirmRestore" && backup && (
                        <div className="rts-confirm-panel restore">
                            <div className="rts-confirm-title">
                                Restore "{backup.serverName}" from backup?
                            </div>
                            <div className="rts-impact-list">
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag wipe">CLEAN</span>
                                    <span>Deletes current channels & deletable roles on <b>{guild?.name}</b>.</span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag keep">BUILD</span>
                                    <span>Restores server name{backup.serverIconB64 ? " & icon" : ""}, <b>{backup.roles.length}</b> roles, <b>{backup.channels.length}</b> categories/channels, and <b>{backup.permissions.length}</b> permission overwrites.</span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag cache">UNBAN</span>
                                    <span>Unbans all <b>{cachedBannedCount}</b> cached banned member(s).</span>
                                </div>
                                <div className="rts-impact-row">
                                    <span className="rts-impact-tag create">INVITE</span>
                                    <span>Creates a permanent invite and attempts to DM it to <b>{backup.cachedMembers.filter(m => !m.bot).length}</b> cached banned/kicked member(s).</span>
                                </div>
                            </div>
                            <div className="rts-action-bar">
                                <button type="button" className="rts-cta neutral" onClick={() => setStep("config")}>
                                    Cancel
                                    <span>Back to dashboard</span>
                                </button>
                                <button
                                    type="button"
                                    className="rts-cta restore"
                                    onClick={() => {
                                        setStep("config");
                                        runRestore(guildId, backup);
                                    }}
                                >
                                    Start Restore Now
                                    <span>Rebuild & notify members</span>
                                </button>
                            </div>
                        </div>
                    )}

                    {/* Restore Invite Banner */}
                    {rt.lastInvite && (
                        <div className="rts-invite-banner">
                            <div>
                                New Restore Invite: <span className="rts-invite-code">{rt.lastInvite}</span>
                            </div>
                            <button
                                type="button"
                                className="rts-mini-btn accent"
                                onClick={() => {
                                    navigator.clipboard?.writeText(rt.lastInvite!).catch(() => {});
                                    Toasts.show({ message: "Invite link copied!", id: Toasts.genId(), type: Toasts.Type.SUCCESS });
                                }}
                            >
                                Copy Invite
                            </button>
                        </div>
                    )}

                    {/* Terminal-Style Progress & Activity Log */}
                    {(rt.running || rt.progress > 0 || rt.logs.length > 0) && (
                        <div className="rts-console">
                            <div className="rts-console-head">
                                <span>{rt.running ? (rt.mode === "restore" ? "Restoring Server" : "Resetting Server") : "Activity Log"}</span>
                                <span>{rt.progress}%</span>
                            </div>
                            <div className="rts-progress-bar">
                                <div
                                    className={`rts-progress-fill ${rt.mode === "reset" ? "danger" : rt.mode === "restore" ? "success" : ""}`}
                                    style={{ width: `${rt.progress}%` }}
                                />
                            </div>
                            {rt.logs.length > 0 && (
                                <div className="rts-log-area" ref={logRef}>
                                    {rt.logs.map((entry, idx) => (
                                        <div key={idx} className={`rts-log-${entry.type}`}>
                                            {entry.text}
                                        </div>
                                    ))}
                                </div>
                            )}
                        </div>
                    )}
                </div>
            </ModalContent>
        </ModalRoot>
    );
}

const patchGuildContext: NavContextMenuPatchCallback = (children, props) => {
    try {
        const guild = props?.guild;
        if (!guild?.id || !hasAdmin(guild.id)) return;

        children.push(
            <Menu.MenuSeparator />,
            <Menu.MenuItem
                id="reset-the-server-open"
                label="Reset the Server"
                color="danger"
                action={() => openModal(modalProps => <ResetTheServerModal rootProps={modalProps} guildId={guild.id} />)}
            />
        );
    } catch (e) {
        console.error("[ResetTheServer] Context menu patch error:", e);
    }
};

export default definePlugin({
    name: "ResetTheServer",
    enabledByDefault: true,
    description: "Right-click any server where you are Admin/Owner to open a Freshstart/Reset GUI with auto-backup, double confirmation, live member ID caching, one-click Restore, unban all, and invite DMs.",
    authors: [{ name: "DARKO", id: 0n }],
    start() {
        addContextMenuPatch("guild-context", patchGuildContext);
    },
    stop() {
        removeContextMenuPatch("guild-context", patchGuildContext);
    },
});
