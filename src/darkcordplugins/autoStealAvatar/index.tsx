/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { findGroupChildrenByChildId, NavContextMenuPatchCallback } from "@api/ContextMenu";
import { DataStore } from "@api/index";
import { definePluginSettings } from "@api/Settings";
import { EquicordDevs } from "@utils/constants";
import definePlugin, { OptionType, PluginNative } from "@utils/types";
import { FluxDispatcher, GuildMemberStore, GuildStore, Menu, React, showToast, Toasts, UserStore } from "@webpack/common";

const Native = VencordNative.pluginHelpers.AutoStealAvatar as PluginNative<typeof import("./native")>;

const STORE_KEY = "AutoStealAvatar_tracked_v1";
const POLL_INTERVAL_MS = 180_000;

interface TrackedUserRecord {
    username: string;
    lastGlobalHash: string | null;
    guildHashes: Record<string, string>;
    enabledAt: number;
}

const settings = definePluginSettings({
    customFolder: {
        type: OptionType.STRING,
        description: "Optional custom cache folder path (leave blank to use DarkcordAvatarCache in app data).",
        default: "",
    },
    saveOnEnable: {
        type: OptionType.BOOLEAN,
        description: "Immediately save the user's current avatar when you enable Auto Steal Avatar for them.",
        default: true,
    },
    trackServerAvatars: {
        type: OptionType.BOOLEAN,
        description: "Also save server-specific avatar changes into the user's cache folder.",
        default: true,
    },
    notifyOnSave: {
        type: OptionType.BOOLEAN,
        description: "Show a toast notification when a new avatar is saved.",
        default: true,
    },
});

let trackedUsers: Record<string, TrackedUserRecord> = {};
let pollTimer: ReturnType<typeof setInterval> | null = null;
let saveInFlight = new Set<string>();

function getUsername(userId: string, fallback?: string): string {
    const u = UserStore?.getUser?.(userId);
    return u?.username || (u as any)?.globalName || fallback || trackedUsers[userId]?.username || `user_${userId.slice(-4)}`;
}

function buildGlobalAvatarUrl(userId: string, avatarHash: string): string {
    const ext = avatarHash.startsWith("a_") ? "gif" : "png";
    return `https://cdn.discordapp.com/avatars/${userId}/${avatarHash}.${ext}?size=4096`;
}

function buildGuildAvatarUrl(guildId: string, userId: string, avatarHash: string): string {
    const ext = avatarHash.startsWith("a_") ? "gif" : "png";
    return `https://cdn.discordapp.com/guilds/${guildId}/users/${userId}/avatars/${avatarHash}.${ext}?size=4096`;
}

async function persistTracked() {
    try {
        await DataStore.set(STORE_KEY, trackedUsers);
    } catch { }
}

async function loadTracked() {
    try {
        const saved = await DataStore.get<Record<string, TrackedUserRecord>>(STORE_KEY);
        if (saved && typeof saved === "object") {
            trackedUsers = saved;
        }
    } catch { }
}

function notify(message: string, type = Toasts.Type.SUCCESS) {
    try {
        showToast(message, type);
    } catch { }
}

async function captureAvatar(
    userId: string,
    username: string,
    avatarHash: string,
    avatarUrl: string,
    scope: string,
    forceNotify = false
): Promise<boolean> {
    if (!avatarHash) return false;
    const dedupeKey = `${userId}:${scope}:${avatarHash}`;
    if (saveInFlight.has(dedupeKey)) return false;
    saveInFlight.add(dedupeKey);

    try {
        if (!Native?.saveAvatar) {
            if (forceNotify) notify("Auto Steal Avatar native helper unavailable (rebuild required).", Toasts.Type.FAILURE);
            return false;
        }

        const res = await Native.saveAvatar({
            userId,
            username,
            avatarHash,
            avatarUrl,
            scope,
            baseDir: settings.store.customFolder || null,
        });

        if (res?.ok) {
            if (res.skipped) {
                if (forceNotify) notify(`Avatar for ${username} is already cached.`, Toasts.Type.MESSAGE);
            } else if (forceNotify || settings.store.notifyOnSave) {
                const label = scope === "global" ? "avatar" : "server avatar";
                notify(`Saved ${username}'s new ${label} to cache.`);
            }
            return true;
        }

        if (forceNotify) {
            notify(`Failed to save avatar for ${username}: ${res?.error || "Unknown error"}`, Toasts.Type.FAILURE);
        }
        return false;
    } catch (e: any) {
        if (forceNotify) {
            notify(`Failed to save avatar for ${username}: ${String(e?.message ?? e)}`, Toasts.Type.FAILURE);
        }
        return false;
    } finally {
        saveInFlight.delete(dedupeKey);
    }
}

async function checkUserGlobalAvatar(userId: string, avatarHash: string | null | undefined, usernameHint?: string, force = false) {
    const rec = trackedUsers[userId];
    if (!rec && !force) return;
    if (!avatarHash) return;

    const username = getUsername(userId, usernameHint);
    if (rec) rec.username = username;

    if (!force && rec && rec.lastGlobalHash === avatarHash) return;

    const ok = await captureAvatar(
        userId,
        username,
        avatarHash,
        buildGlobalAvatarUrl(userId, avatarHash),
        "global",
        force
    );

    if (ok && rec) {
        rec.lastGlobalHash = avatarHash;
        void persistTracked();
    }
}

async function checkUserGuildAvatar(
    guildId: string,
    userId: string,
    guildAvatarHash: string | null | undefined,
    usernameHint?: string,
    force = false
) {
    if (!settings.store.trackServerAvatars && !force) return;
    const rec = trackedUsers[userId];
    if (!rec && !force) return;
    if (!guildAvatarHash) return;

    const username = getUsername(userId, usernameHint);
    if (rec) {
        rec.username = username;
        if (!rec.guildHashes) rec.guildHashes = {};
    }

    if (!force && rec && rec.guildHashes[guildId] === guildAvatarHash) return;

    const scope = `guild_${guildId}`;
    const ok = await captureAvatar(
        userId,
        username,
        guildAvatarHash,
        buildGuildAvatarUrl(guildId, userId, guildAvatarHash),
        scope,
        force
    );

    if (ok && rec) {
        rec.guildHashes[guildId] = guildAvatarHash;
        void persistTracked();
    }
}

function scanAllTrackedUsers() {
    if (document.hidden) return;
    const entries = Object.entries(trackedUsers);
    if (entries.length === 0) return;
    for (const [userId, rec] of entries) {
        try {
            const user = UserStore?.getUser?.(userId);
            if (user?.avatar && user.avatar !== rec.lastGlobalHash) {
                void checkUserGlobalAvatar(userId, user.avatar, user.username);
            }
            if (settings.store.trackServerAvatars) {
                const guilds = GuildStore?.getGuilds?.() ?? {};
                for (const guildId of Object.keys(guilds)) {
                    const member = GuildMemberStore?.getMember?.(guildId, userId);
                    if (member?.avatar && member.avatar !== rec.guildHashes?.[guildId]) {
                        void checkUserGuildAvatar(guildId, userId, member.avatar, user?.username);
                    }
                }
            }
        } catch { }
    }
}

function handleUserUpdate(payload: { user?: { id?: string; avatar?: string | null; username?: string } }) {
    const user = payload?.user;
    if (!user?.id || !trackedUsers[user.id]) return;
    if (user.avatar) {
        void checkUserGlobalAvatar(user.id, user.avatar, user.username);
    }
}

function handleGuildMemberUpdate(payload: { guildId?: string; user?: { id?: string; avatar?: string | null; username?: string }; avatar?: string | null }) {
    const userId = payload?.user?.id;
    if (!userId || !trackedUsers[userId]) return;

    if (payload.user?.avatar) {
        void checkUserGlobalAvatar(userId, payload.user.avatar, payload.user.username);
    }
    if (payload.guildId && payload.avatar) {
        void checkUserGuildAvatar(payload.guildId, userId, payload.avatar, payload.user?.username);
    }
}

function handlePresenceUpdate(payload: { user?: { id?: string; avatar?: string | null; username?: string } }) {
    const user = payload?.user;
    if (!user?.id || !trackedUsers[user.id]) return;
    if (user.avatar) {
        void checkUserGlobalAvatar(user.id, user.avatar, user.username);
    }
}

async function enableForUser(userId: string, username: string, guildId?: string) {
    const user = UserStore?.getUser?.(userId);
    const resolvedName = username || user?.username || `user_${userId.slice(-4)}`;

    trackedUsers[userId] = {
        username: resolvedName,
        lastGlobalHash: trackedUsers[userId]?.lastGlobalHash ?? null,
        guildHashes: trackedUsers[userId]?.guildHashes ?? {},
        enabledAt: trackedUsers[userId]?.enabledAt ?? Date.now(),
    };
    await persistTracked();

    if (settings.store.saveOnEnable) {
        if (user?.avatar) {
            await checkUserGlobalAvatar(userId, user.avatar, resolvedName, true);
        }
        if (settings.store.trackServerAvatars && guildId) {
            const member = GuildMemberStore?.getMember?.(guildId, userId);
            if (member?.avatar) {
                await checkUserGuildAvatar(guildId, userId, member.avatar, resolvedName, true);
            }
        }
    }

    notify(`Auto Steal Avatar enabled for ${resolvedName}.`);
}

async function disableForUser(userId: string, username: string) {
    delete trackedUsers[userId];
    await persistTracked();
    notify(`Auto Steal Avatar disabled for ${username}.`, Toasts.Type.MESSAGE);
}

async function openCacheFolder(userId: string, username: string) {
    try {
        if (!Native?.openUserFolder) {
            notify("Auto Steal Avatar native helper unavailable (rebuild required).", Toasts.Type.FAILURE);
            return;
        }
        const res = await Native.openUserFolder({
            userId,
            username,
            baseDir: settings.store.customFolder || null,
        });
        if (!res?.ok) {
            notify(`Could not open folder: ${res?.error || "Unknown error"}`, Toasts.Type.FAILURE);
        }
    } catch (e: any) {
        notify(`Could not open folder: ${String(e?.message ?? e)}`, Toasts.Type.FAILURE);
    }
}

const UserContextMenuPatch: NavContextMenuPatchCallback = (children, props) => {
    const user = props?.user;
    if (!user?.id) return;

    const userId: string = user.id;
    const username: string = user.username || (user as any)?.globalName || `user_${userId.slice(-4)}`;
    const guildId: string | undefined = props?.guildId;
    const isEnabled = Boolean(trackedUsers[userId]);

    const menuItem = (
        <Menu.MenuItem
            id="auto-steal-avatar-root"
            label="Auto Steal Avatar"
        >
            <Menu.MenuCheckboxItem
                id="auto-steal-avatar-toggle"
                label="Enabled for this user"
                checked={isEnabled}
                action={() => {
                    if (isEnabled) void disableForUser(userId, username);
                    else void enableForUser(userId, username, guildId);
                }}
            />
            <Menu.MenuItem
                id="auto-steal-avatar-save-now"
                label="Save Current Avatar Now"
                action={() => {
                    const liveUser = UserStore?.getUser?.(userId) ?? user;
                    if (liveUser?.avatar) {
                        void checkUserGlobalAvatar(userId, liveUser.avatar, username, true);
                    } else {
                        notify(`${username} is using a default avatar.`, Toasts.Type.MESSAGE);
                    }
                    if (settings.store.trackServerAvatars && guildId) {
                        const member = GuildMemberStore?.getMember?.(guildId, userId);
                        if (member?.avatar) {
                            void checkUserGuildAvatar(guildId, userId, member.avatar, username, true);
                        }
                    }
                }}
            />
            <Menu.MenuItem
                id="auto-steal-avatar-open-folder"
                label="Open Cache Folder"
                action={() => void openCacheFolder(userId, username)}
            />
        </Menu.MenuItem>
    );

    const group =
        findGroupChildrenByChildId("user-profile", children) ??
        findGroupChildrenByChildId("devmode-copy-id", children);

    if (group) {
        group.push(menuItem);
    } else {
        children.push(<Menu.MenuGroup>{menuItem}</Menu.MenuGroup>);
    }
};

export default definePlugin({
    name: "AutoStealAvatar",
    enabledByDefault: true,
    description: "Right-click any user to enable Auto Steal Avatar — automatically saves every new PFP they switch to into their own cache folder.",
    authors: [EquicordDevs.nobody],
    settings,

    contextMenus: {
        "user-context": UserContextMenuPatch,
    },

    async start() {
        await loadTracked();
        scanAllTrackedUsers();

        FluxDispatcher.subscribe("USER_UPDATE", handleUserUpdate);
        FluxDispatcher.subscribe("GUILD_MEMBER_UPDATE", handleGuildMemberUpdate);
        FluxDispatcher.subscribe("PRESENCE_UPDATE", handlePresenceUpdate);
        FluxDispatcher.subscribe("CONNECTION_OPEN", scanAllTrackedUsers);

        if (pollTimer) clearInterval(pollTimer);
        pollTimer = setInterval(scanAllTrackedUsers, POLL_INTERVAL_MS);
    },

    stop() {
        FluxDispatcher.unsubscribe("USER_UPDATE", handleUserUpdate);
        FluxDispatcher.unsubscribe("GUILD_MEMBER_UPDATE", handleGuildMemberUpdate);
        FluxDispatcher.unsubscribe("PRESENCE_UPDATE", handlePresenceUpdate);
        FluxDispatcher.unsubscribe("CONNECTION_OPEN", scanAllTrackedUsers);

        if (pollTimer) {
            clearInterval(pollTimer);
            pollTimer = null;
        }
    },
});
