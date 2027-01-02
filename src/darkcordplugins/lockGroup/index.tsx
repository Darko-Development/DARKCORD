/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darko
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { findGroupChildrenByChildId, NavContextMenuPatchCallback } from "@api/ContextMenu";
import { showNotification } from "@api/Notifications";
import { definePluginSettings } from "@api/Settings";
import definePlugin, { OptionType } from "@utils/types";
import { Alerts, ChannelStore, Menu, RestAPI, UserStore } from "@webpack/common";
import { Channel } from "discord-types/general";

const lockedGroups = new Set<string>();

const settings = definePluginSettings({
    showNotifications: {
        type: OptionType.BOOLEAN,
        description: "Show notifications for group manager actions.",
        default: true
    },
    showLeaveAllGroups: {
        type: OptionType.BOOLEAN,
        description: "Show the 'Leave All Groups' button in the group DM right-click menu.",
        default: true
    },
    debugMode: {
        type: OptionType.BOOLEAN,
        description: "Enable debug mode (detailed logs).",
        default: false
    }
});

function interceptAddMember(originalMethod: any) {
    return function (this: any, ...args: any[]) {
        const [requestData] = args;
        if (requestData?.url?.match(/^\/channels\/\d+\/recipients\/\d+$/)) {
            const urlParts = requestData.url.split("/");
            const channelId = urlParts[2];
            const targetUserId = urlParts[4];

            if (lockedGroups.has(channelId)) {
                const channel = ChannelStore.getChannel(channelId);
                const currentUserId = UserStore.getCurrentUser()?.id;

                if (channel && channel.type === 3 && channel.ownerId === currentUserId) {
                    return originalMethod.apply(this, args);
                }

                if (channel && channel.type === 3) {
                    const channelName = channel.name || "Unnamed Group";

                    setTimeout(async () => {
                        try {
                            await RestAPI.del({ url: `/channels/${channelId}/recipients/${targetUserId}` });
                            if (settings.store.showNotifications) {
                                showNotification({
                                    title: "Darko's Group Manager - Auto-Kick",
                                    body: `Removed unauthorized member from locked group "${channelName}".`,
                                    icon: undefined
                                });
                            }
                        } catch {
                            // Ignore transient API errors
                        }
                    }, 100);

                    if (settings.store.showNotifications) {
                        showNotification({
                            title: "Darko's Group Manager - Unauthorized Add",
                            body: `Detected unauthorized add in "${channelName}" — auto-kicking...`,
                            icon: undefined
                        });
                    }
                }
            }
        }
        return originalMethod.apply(this, args);
    };
}

function toggleGroupLock(channelId: string) {
    const channel = ChannelStore.getChannel(channelId);
    const currentUserId = UserStore.getCurrentUser()?.id;

    if (!channel || channel.type !== 3 || !currentUserId) return;

    const channelName = channel.name || "Unnamed Group";

    if (channel.ownerId !== currentUserId) {
        if (settings.store.showNotifications) {
            showNotification({
                title: "Darko's Group Manager",
                body: "Only the group owner can lock or unlock this group.",
                icon: undefined
            });
        }
        return;
    }

    const isCurrentlyLocked = lockedGroups.has(channelId);

    if (isCurrentlyLocked) {
        lockedGroups.delete(channelId);
        if (settings.store.showNotifications) {
            showNotification({
                title: "Darko's Group Manager",
                body: `Unlocked "${channelName}" — members can now be added.`,
                icon: undefined
            });
        }
    } else {
        lockedGroups.add(channelId);
        if (settings.store.showNotifications) {
            showNotification({
                title: "Darko's Group Manager",
                body: `Locked "${channelName}" — new member adds will be blocked.`,
                icon: undefined
            });
        }
    }
}

function getAllGroupDMs(): Channel[] {
    const privateChannels = (ChannelStore as any).getSortedPrivateChannels?.() as Channel[] | undefined;
    if (Array.isArray(privateChannels)) {
        return privateChannels.filter(c => c && c.type === 3);
    }
    const allChannels = (ChannelStore as any).getMutablePrivateChannels?.() as Record<string, Channel> | undefined;
    if (allChannels && typeof allChannels === "object") {
        return Object.values(allChannels).filter(c => c && c.type === 3);
    }
    return [];
}

async function leaveAllGroupsConfirmed() {
    const groups = getAllGroupDMs();
    if (groups.length === 0) {
        if (settings.store.showNotifications) {
            showNotification({
                title: "Darko's Group Manager",
                body: "No group DMs found to leave.",
                icon: undefined
            });
        }
        return;
    }

    let left = 0;
    let failed = 0;

    for (const ch of groups) {
        try {
            await RestAPI.del({ url: `/channels/${ch.id}` });
            lockedGroups.delete(ch.id);
            left++;
        } catch {
            failed++;
        }
        await new Promise(resolve => setTimeout(resolve, 250));
    }

    if (settings.store.showNotifications) {
        showNotification({
            title: "Darko's Group Manager",
            body: failed > 0
                ? `Left ${left} group DM(s) (${failed} failed).`
                : `Successfully left ${left} group DM(s).`,
            icon: undefined
        });
    }
}

function promptLeaveAllGroups() {
    const groups = getAllGroupDMs();
    if (groups.length === 0) {
        if (settings.store.showNotifications) {
            showNotification({
                title: "Darko's Group Manager",
                body: "No group DMs found to leave.",
                icon: undefined
            });
        }
        return;
    }

    Alerts.show({
        title: "Leave All Groups?",
        body: `This will remove you from all ${groups.length} group DM(s). You won't be able to rejoin unless re-invited.`,
        confirmText: `Leave ${groups.length} Group(s)`,
        cancelText: "Cancel",
        confirmColor: "red",
        onConfirm: () => {
            void leaveAllGroupsConfirmed();
        }
    });
}

const GroupContextMenuPatch: NavContextMenuPatchCallback = (children, { channel }: { channel: Channel; }) => {
    if (!channel || channel.type !== 3) return;

    const currentUserId = UserStore.getCurrentUser()?.id;
    const isOwner = channel.ownerId === currentUserId;
    const isLocked = lockedGroups.has(channel.id);
    const group = findGroupChildrenByChildId("leave-channel", children);

    if (!group) return;

    const menuItems: any[] = [];

    if (isOwner) {
        menuItems.push(<Menu.MenuSeparator key="darko-group-mgr-sep" />);

        if (!isLocked) {
            menuItems.push(
                <Menu.MenuItem
                    key="lock-group"
                    id="vc-lock-group"
                    label="Lock Group"
                    color="danger"
                    action={() => toggleGroupLock(channel.id)}
                    icon={() => (
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
                            <path d="M18 8h-1V6c0-2.76-2.24-5-5-5S7 3.24 7 6h2c0-1.66 1.34-3 3-3s3 1.34 3 3v2H6c-1.1 0-2 .9-2 2v10c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V10c0-1.1-.9-2-2-2z" />
                        </svg>
                    )}
                />
            );
        } else {
            menuItems.push(
                <Menu.MenuItem
                    key="unlock-group"
                    id="vc-unlock-group"
                    label="Unlock Group"
                    color="brand"
                    action={() => toggleGroupLock(channel.id)}
                    icon={() => (
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
                            <path d="M18 8h-1V6c0-2.76-2.24-5-5-5S7 3.24 7 6v2H6c-1.1 0-2 .9-2 2v10c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V10c0-1.1-.9-2-2-2zM9 6c0-1.66 1.34-3 3-3s3 1.34 3 3v2H9V6z" />
                        </svg>
                    )}
                />
            );
        }
    }

    if (settings.store.showLeaveAllGroups) {
        if (menuItems.length === 0) {
            menuItems.push(<Menu.MenuSeparator key="darko-group-mgr-leave-sep" />);
        }
        menuItems.push(
            <Menu.MenuItem
                key="leave-all-groups"
                id="darko-leave-all-groups"
                label="Leave All Groups"
                color="danger"
                action={promptLeaveAllGroups}
                icon={() => (
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                        <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
                        <polyline points="16 17 21 12 16 7" />
                        <line x1="21" y1="12" x2="9" y2="12" />
                    </svg>
                )}
            />
        );
    }

    if (menuItems.length > 0) {
        group.push(...menuItems);
    }
};

let originalPutMethod: any = null;

export default definePlugin({
    name: "Darko's Group Manager",
    enabledByDefault: true,
    description: "Lock or unlock group DMs (blocks unauthorized member adds) and leave all group DMs from the right-click menu.",
    authors: [{ name: "Darko", id: 1562110903434879088n }],
    dependencies: ["ContextMenuAPI"],
    settings,

    contextMenus: { "gdm-context": GroupContextMenuPatch },

    flux: {
        MESSAGE_CREATE(event: { message: any; }) {
            const { message } = event;
            const currentUserId = UserStore.getCurrentUser()?.id;

            if (message && message.type === 1) {
                const channelId = message.channel_id;
                if (lockedGroups.has(channelId)) {
                    const channel = ChannelStore.getChannel(channelId);
                    if (channel && channel.type === 3 && channel.ownerId === currentUserId) {
                        const channelName = channel.name || "Unnamed Group";
                        const addedUserId = message.mentions?.[0]?.id;
                        const addedByUserId = message.author?.id;

                        if (addedByUserId === currentUserId) return;

                        if (addedUserId && addedByUserId !== currentUserId) {
                            setTimeout(async () => {
                                try {
                                    await RestAPI.del({ url: `/channels/${channelId}/recipients/${addedUserId}` });
                                } catch {
                                    // Ignore transient API errors
                                }
                            }, 150);

                            if (settings.store.showNotifications) {
                                showNotification({
                                    title: "Darko's Group Manager - Unauthorized Add",
                                    body: `A member was added to locked group "${channelName}" and automatically removed.`,
                                    icon: undefined
                                });
                            }
                        }
                    }
                }
            }
        }
    },

    start() {
        if (RestAPI && RestAPI.put) {
            originalPutMethod = RestAPI.put;
            RestAPI.put = interceptAddMember(originalPutMethod);
        }
    },

    stop() {
        if (originalPutMethod && RestAPI) {
            RestAPI.put = originalPutMethod;
            originalPutMethod = null;
        }
        lockedGroups.clear();
    }
});
