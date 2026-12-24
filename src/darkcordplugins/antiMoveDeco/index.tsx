/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { UserAreaButton } from "@api/UserArea";
import definePlugin from "@utils/types";
import { findByPropsLazy } from "@webpack";
import { FluxDispatcher, React, UserStore } from "@webpack/common";
import { t } from "../autoTranslateDarkcord";

// Modules Webpack
const ChannelActions = findByPropsLazy("selectVoiceChannel", "disconnect");
const SelectedChannelStore = findByPropsLazy("getVoiceChannelId", "getChannelId");

let enabled = false;
let targetChannelId: string | null = null;

function onVoiceStateUpdate({ voiceStates }: { voiceStates: any[]; }) {
    if (!enabled || !targetChannelId) return;

    const currentUser = UserStore.getCurrentUser();
    if (!currentUser) return;
    const myId = currentUser.id;

    // Check if my status has changed in this update
    const myState = voiceStates.find(s => s.userId === myId);

    // If we have an update concerning me
    if (myState) {
        // If the new channelId is different from the one being protected (or null if deco)
        if (myState.channelId !== targetChannelId) {
            setTimeout(() => {
                if (enabled && targetChannelId) {
                    try {
                        ChannelActions?.selectVoiceChannel?.(targetChannelId);
                    } catch { }
                }
            }, 500);
        }
    }
}

export function isAntiMoveDecoEnabled(): boolean {
    return enabled;
}

export function setAntiMoveDecoEnabled(next: boolean): boolean {
    if (next) {
        const vsStore = (Vencord as any)?.Webpack?.Common?.VoiceStateStore
            ?? (Vencord as any)?.Webpack?.findStore?.("VoiceStateStore");
        const channelId = SelectedChannelStore?.getVoiceChannelId?.()
            ?? vsStore?.getCurrentClientVoiceChannelId?.();
        if (!channelId) return false;
        targetChannelId = channelId;
        enabled = true;
    } else {
        enabled = false;
        targetChannelId = null;
    }
    try {
        window.dispatchEvent(new CustomEvent("darkcord:antimove-changed", { detail: enabled }));
    } catch { }
    return enabled;
}

export function toggleAntiMoveDeco(): boolean {
    return setAntiMoveDecoEnabled(!enabled);
}

function AntiMoveDecoIcon({ enabled }: { enabled: boolean; }) {
    const color = enabled ? "#78c18c" : "currentColor"; // Neon green if activated
    return (
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
            <rect x="5" y="11" width="14" height="10" rx="2" stroke={color} strokeWidth="2.2" />
            {enabled ? (
                <path d="M8 11V7a4 4 0 0 1 8 0v4" stroke={color} strokeWidth="2.2" strokeLinecap="round" />
            ) : (
                <path d="M8 11V7a4 4 0 0 1 7.46-2" stroke={color} strokeWidth="2.2" strokeLinecap="round" />
            )}
            <circle cx="12" cy="16" r="1.4" fill={color} />
        </svg>
    );
}

function AntiMoveDecoButton() {
    const [, forceUpdate] = React.useReducer(x => x + 1, 0);

    React.useEffect(() => {
        const onChange = () => forceUpdate();
        window.addEventListener("darkcord:antimove-changed", onChange);
        return () => window.removeEventListener("darkcord:antimove-changed", onChange);
    }, []);

    const toggle = () => {
        toggleAntiMoveDeco();
        forceUpdate();
    };

    return (
        <UserAreaButton
            onClick={toggle}
            tooltipText={enabled ? t("Disable AntiMove&Deco") : t("Enable AntiMove&Deco")}
            icon={<AntiMoveDecoIcon enabled={enabled} />}
        />
    );
}

export default definePlugin({
    name: "AntiMoveDeco",
    enabledByDefault: true,
    description: "Adds a button to prevent being moved or disconnected from a voice channel.",
    authors: [{ name: ".zp", id: 1020801845490356245n }],
    dependencies: ["UserAreaAPI"],

    userAreaButton: {
        icon: () => <AntiMoveDecoIcon enabled={enabled} />,
        render: AntiMoveDecoButton,
        priority: 999
    },

    start() {
        FluxDispatcher.subscribe("VOICE_STATE_UPDATES", onVoiceStateUpdate);
    },
    stop() {
        FluxDispatcher.unsubscribe("VOICE_STATE_UPDATES", onVoiceStateUpdate);
        enabled = false;
        targetChannelId = null;
    }
});
