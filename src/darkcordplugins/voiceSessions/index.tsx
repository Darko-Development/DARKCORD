/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { HeaderBarButton } from "@api/HeaderBar";
import { DataStore } from "@api/index";
import { EquicordDevs } from "@utils/constants";
import { openUserProfile } from "@utils/discord";
import { ModalRoot, ModalSize, openModal } from "@utils/modal";
import definePlugin, { IconComponent } from "@utils/types";
import { findByPropsLazy } from "@webpack";
import {
    ChannelStore,
    FluxDispatcher,
    GuildChannelStore,
    GuildMemberStore,
    GuildStore,
    IconUtils,
    React,
    SelectedChannelStore,
    UserStore,
    VoiceStateStore,
    useEffect,
    useMemo,
    useState,
} from "@webpack/common";

const ChannelActions = findByPropsLazy("selectVoiceChannel", "disconnect");

interface ParticipantSegment {
    start: number;
    end: number | null;
}

interface VoiceSessionRecord {
    id: string;
    guildId: string;
    channelId: string;
    channelName: string;
    start: number;
    end: number | null;
    participants: Record<string, ParticipantSegment[]>;
}

const HISTORY_STORE_KEY = "VoiceSessions_history_v1";
const ACTIVE_STORE_KEY = "VoiceSessions_active_v1";
const STARTS_STORE_KEY = "VoiceSessions_starts_v1";
const MAX_HISTORY_SESSIONS = 250;
const REJOIN_GRACE_MS = 15 * 60 * 1000; // preserve timer across restarts / brief disconnects (15 min)
const STARTUP_PRUNE_DELAY_MS = 20 * 1000; // don't wipe saved sessions while Discord is still hydrating voice states

type StartCache = Record<string, Record<string, { start: number; lastSeen: number }>>;

let activeSessions = new Map<string, VoiceSessionRecord>(); // key: channelId
let historySessions: VoiceSessionRecord[] = [];
let participantStarts: StartCache = {}; // channelId -> userId -> { start, lastSeen }
let startupReadyAt = 0;
const listeners = new Set<() => void>();
let persistTimer: ReturnType<typeof setTimeout> | null = null;

function rememberUserStart(channelId: string, userId: string, start: number, now: number) {
    if (!participantStarts[channelId]) participantStarts[channelId] = {};
    participantStarts[channelId][userId] = { start, lastSeen: now };
}

function getRememberedStart(channelId: string, userId: string, now: number): number | null {
    const rec = participantStarts[channelId]?.[userId];
    if (!rec) return null;
    if (now - rec.lastSeen <= REJOIN_GRACE_MS) {
        return rec.start;
    }
    delete participantStarts[channelId][userId];
    return null;
}

function pruneStartCache(now: number) {
    for (const [chId, users] of Object.entries(participantStarts)) {
        for (const [uid, rec] of Object.entries(users)) {
            if (now - rec.lastSeen > REJOIN_GRACE_MS) {
                delete users[uid];
            }
        }
        if (Object.keys(users).length === 0) {
            delete participantStarts[chId];
        }
    }
}

function flushPersist() {
    const now = Date.now();
    pruneStartCache(now);
    DataStore.set(ACTIVE_STORE_KEY, Array.from(activeSessions.values())).catch(() => {});
    DataStore.set(STARTS_STORE_KEY, participantStarts).catch(() => {});
}

function notifyListeners() {
    for (const fn of listeners) {
        try { fn(); } catch {}
    }
}

function schedulePersist() {
    if (persistTimer) return;
    persistTimer = setTimeout(() => {
        persistTimer = null;
        flushPersist();
    }, 1000);
}

function joinVoiceChannel(channelId: string) {
    try {
        ChannelActions?.selectVoiceChannel?.(channelId);
    } catch {}
}

function VoiceSpeakerIcon(props: React.SVGProps<SVGSVGElement>) {
    return (
        <svg aria-hidden="true" role="img" xmlns="http://www.w3.org/2000/svg" width={20} height={20} fill="none" viewBox="0 0 24 24" {...props}>
            <path
                fill="currentColor"
                d="M12 3a1 1 0 0 0-1-1h-.06a1 1 0 0 0-.74.32L5.92 7H3a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h2.92l4.28 4.68a1 1 0 0 0 .74.32H11a1 1 0 0 0 1-1V3ZM15.1 20.75c-.58.14-1.1-.33-1.1-.92v-.03c0-.5.37-.92.85-1.05a7 7 0 0 0 0-13.5A1.11 1.11 0 0 1 14 4.2v-.03c0-.6.52-1.06 1.1-.92a9 9 0 0 1 0 17.5Z"
            />
            <path
                fill="currentColor"
                d="M15.16 16.51c-.57.28-1.16-.2-1.16-.83v-.14c0-.43.28-.8.63-1.02a3 3 0 0 0 0-5.04c-.35-.23-.63-.6-.63-1.02v-.14c0-.63.59-1.1 1.16-.83a5 5 0 0 1 0 9.02Z"
            />
        </svg>
    );
}

const VoiceSpeakerIconComponent: IconComponent = props => <VoiceSpeakerIcon {...props} />;

function MicIcon() {
    return (
        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
            <path d="M12 2a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Zm7 9a1 1 0 1 0-2 0 5 5 0 0 1-10 0 1 1 0 1 0-2 0 7 7 0 0 0 6 6.92V20H8a1 1 0 1 0 0 2h8a1 1 0 1 0 0-2h-3v-2.08A7 7 0 0 0 19 11Z" />
        </svg>
    );
}

function getChannelVoiceUsers(channelId: string): string[] {
    try {
        const states = VoiceStateStore?.getVoiceStatesForChannel?.(channelId) as Record<string, any> | null | undefined;
        if (!states) return [];
        return Object.keys(states);
    } catch {
        return [];
    }
}

function getChannelName(channelId: string): string {
    const ch = ChannelStore?.getChannel?.(channelId);
    return ch?.name || "voice-channel";
}

function syncGuildChannelState(guildId: string, channelId: string, now: number) {
    const users = getChannelVoiceUsers(channelId);
    const active = activeSessions.get(channelId);

    if (users.length > 0) {
        if (!active) {
            const participants: Record<string, ParticipantSegment[]> = {};
            let earliestStart = now;
            for (const uid of users) {
                const restored = getRememberedStart(channelId, uid, now) ?? now;
                if (restored < earliestStart) earliestStart = restored;
                participants[uid] = [{ start: restored, end: null }];
                rememberUserStart(channelId, uid, restored, now);
            }
            activeSessions.set(channelId, {
                id: `${channelId}-${earliestStart}`,
                guildId,
                channelId,
                channelName: getChannelName(channelId),
                start: earliestStart,
                end: null,
                participants,
            });
            schedulePersist();
        } else {
            active.channelName = getChannelName(channelId);
            const presentSet = new Set(users);
            let changed = false;
            for (const uid of Object.keys(active.participants)) {
                if (!presentSet.has(uid)) {
                    // Preserve their start timestamp in participantStarts for the grace window
                    const last = active.participants[uid]?.[active.participants[uid].length - 1];
                    if (last?.start) rememberUserStart(channelId, uid, last.start, now);
                    delete active.participants[uid];
                    changed = true;
                }
            }
            for (const uid of users) {
                const segs = active.participants[uid];
                const last = segs?.[segs.length - 1];
                if (!last || last.end !== null) {
                    const restored = getRememberedStart(channelId, uid, now) ?? now;
                    active.participants[uid] = [{ start: restored, end: null }];
                    if (restored < active.start) active.start = restored;
                    rememberUserStart(channelId, uid, restored, now);
                    changed = true;
                } else {
                    rememberUserStart(channelId, uid, last.start, now);
                }
            }
            if (changed) schedulePersist();
        }
    } else if (active && now >= startupReadyAt) {
        // Record lastSeen for active participants before clearing the empty channel
        for (const [uid, segs] of Object.entries(active.participants)) {
            const last = segs?.[segs.length - 1];
            if (last?.start) rememberUserStart(channelId, uid, last.start, now);
        }
        activeSessions.delete(channelId);
        schedulePersist();
    }
}

function scanAllGuilds() {
    const now = Date.now();
    try {
        const guilds = GuildStore?.getGuilds?.() ?? {};
        for (const guildId of Object.keys(guilds)) {
            const channels = GuildChannelStore?.getChannels?.(guildId);
            const vocal = channels?.VOCAL;
            if (Array.isArray(vocal)) {
                for (const entry of vocal) {
                    const ch = entry?.channel ?? entry;
                    if (ch?.id) syncGuildChannelState(guildId, ch.id, now);
                }
            }
        }
        for (const [chId, sess] of Array.from(activeSessions.entries())) {
            syncGuildChannelState(sess.guildId, chId, now);
        }
    } catch {}
    notifyListeners();
}

function handleVoiceStateUpdates(payload: { voiceStates?: Array<{ guildId?: string; channelId?: string | null; userId?: string }>; }) {
    const now = Date.now();
    const touchedChannels = new Map<string, string>();

    for (const vs of payload?.voiceStates ?? []) {
        if (vs.channelId && vs.guildId) {
            touchedChannels.set(vs.channelId, vs.guildId);
        }
        if (vs.userId) {
            for (const [chId, sess] of activeSessions.entries()) {
                const segs = sess.participants[vs.userId];
                const last = segs?.[segs.length - 1];
                if (last && last.end === null && chId !== vs.channelId) {
                    touchedChannels.set(chId, sess.guildId);
                }
            }
        }
    }

    for (const [chId, gId] of touchedChannels.entries()) {
        syncGuildChannelState(gId, chId, now);
    }
    if (touchedChannels.size > 0) notifyListeners();
}

function formatClock(ts: number): string {
    return new Date(ts).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

function formatDate(ts: number): string {
    return new Date(ts).toLocaleDateString([], { month: "short", day: "numeric", year: "numeric" });
}

function formatDurationShort(ms: number): string {
    const totalSec = Math.max(1, Math.floor(ms / 1000));
    if (totalSec < 60) return `${totalSec}s`;
    const mins = Math.floor(totalSec / 60);
    if (mins < 60) return `${mins}m`;
    const hrs = Math.floor(mins / 60);
    const remMins = mins % 60;
    return remMins > 0 ? `${hrs}h ${remMins}m` : `${hrs}h`;
}

function formatDurationHeader(ms: number): string {
    const totalMin = Math.max(1, Math.round(ms / 60000));
    if (totalMin < 60) return `${totalMin} min`;
    const hrs = Math.floor(totalMin / 60);
    const rem = totalMin % 60;
    return rem > 0 ? `${hrs}h ${rem}m` : `${hrs}h`;
}

function getParticipantDisplay(guildId: string, userId: string): { name: string; avatar: string } {
    const user = UserStore?.getUser?.(userId);
    const nick = GuildMemberStore?.getNick?.(guildId, userId);
    const name = nick || (user as any)?.globalName || user?.username || `User ${userId.slice(-4)}`;
    let avatar = "";
    try {
        avatar = user?.avatar
            ? IconUtils.getUserAvatarURL(user, false, 64)
            : IconUtils.getDefaultAvatarURL(userId);
    } catch {
        avatar = "";
    }
    return { name, avatar };
}

function VoiceSessionsModal({ onClose }: { onClose: () => void }) {
    const [tick, setTick] = useState(0);
    const [search, setSearch] = useState("");
    const [activeOnly, setActiveOnly] = useState(true);
    const [expandedGuilds, setExpandedGuilds] = useState<Record<string, boolean>>({});
    const [selectedChannelId, setSelectedChannelId] = useState<string | null>(() => {
        const currentVc = SelectedChannelStore?.getVoiceChannelId?.();
        if (currentVc) return currentVc;
        const firstActive = activeSessions.values().next().value;
        return firstActive?.channelId ?? historySessions[0]?.channelId ?? null;
    });
    const [collapsedSessions, setCollapsedSessions] = useState<Record<string, boolean>>({});
    const [expandedChannels, setExpandedChannels] = useState<Record<string, boolean>>({});

    const openProfileForUser = (uid: string, guildId: string) => {
        try { onClose?.(); } catch {}
        setTimeout(() => {
            try {
                void Promise.resolve(openUserProfile(uid)).catch(() => {
                    try {
                        const profileActions = (window as any).Vencord?.Webpack?.findByProps?.("openUserProfileModal");
                        profileActions?.openUserProfileModal?.({ userId: uid, guildId });
                    } catch {}
                });
            } catch {}
        }, 40);
    };

    const getCompactChannelUsers = (channelId: string, guildId: string) => {
        const liveUsers = getChannelVoiceUsers(channelId);
        const liveSession = activeSessions.get(channelId);
        if (liveUsers.length > 0) {
            return liveUsers.map(uid => {
                const { name, avatar } = getParticipantDisplay(guildId, uid);
                const segs = liveSession?.participants?.[uid];
                const last = segs?.[segs.length - 1];
                const startTs = last?.start ?? liveSession?.start ?? now;
                const durationMs = Math.max(0, now - startTs);
                return { uid, name, avatar, durationMs, hasStart: Boolean(last?.start ?? liveSession?.start) };
            });
        }
        return [];
    };

    useEffect(() => {
        scanAllGuilds();
        const sub = () => setTick(t => t + 1);
        listeners.add(sub);
        const timer = setInterval(sub, 5000);
        return () => {
            listeners.delete(sub);
            clearInterval(timer);
        };
    }, []);

    const now = Date.now();

    const serverTree = useMemo(() => {
        const guildMap = new Map<string, {
            guildId: string;
            name: string;
            iconUrl: string | null;
            liveUsers: number;
            totalSessions: number;
            channels: Map<string, {
                channelId: string;
                name: string;
                liveCount: number;
                sessionCount: number;
            }>;
        }>();

        const ensureGuild = (guildId: string) => {
            let g = guildMap.get(guildId);
            if (!g) {
                const guildObj = GuildStore?.getGuild?.(guildId);
                let iconUrl: string | null = null;
                try {
                    if (guildObj?.icon) iconUrl = IconUtils.getGuildIconURL({ id: guildId, icon: guildObj.icon, size: 64 }) ?? null;
                } catch {}
                g = {
                    guildId,
                    name: guildObj?.name || "Unknown Server",
                    iconUrl,
                    liveUsers: 0,
                    totalSessions: 0,
                    channels: new Map(),
                };
                guildMap.set(guildId, g);
            }
            return g;
        };

        const ensureChannel = (guildId: string, channelId: string, fallbackName?: string) => {
            const g = ensureGuild(guildId);
            let ch = g.channels.get(channelId);
            if (!ch) {
                ch = {
                    channelId,
                    name: ChannelStore?.getChannel?.(channelId)?.name || fallbackName || "voice",
                    liveCount: 0,
                    sessionCount: 0,
                };
                g.channels.set(channelId, ch);
            }
            return ch;
        };

        // Always compute live counts straight from VoiceStateStore
        const guilds = GuildStore?.getGuilds?.() ?? {};
        for (const guildId of Object.keys(guilds)) {
            const channels = GuildChannelStore?.getChannels?.(guildId);
            const vocal = channels?.VOCAL;
            if (!Array.isArray(vocal)) continue;
            for (const entry of vocal) {
                const chObj = entry?.channel ?? entry;
                if (!chObj?.id) continue;
                if (chObj.type !== undefined && chObj.type !== 2 && chObj.type !== 13) continue;
                const liveCount = getChannelVoiceUsers(chObj.id).length;
                if (liveCount > 0 || !activeOnly) {
                    const ch = ensureChannel(guildId, chObj.id, chObj.name);
                    ch.liveCount = liveCount;
                }
            }
        }

        const countedSessionIds = new Set<string>();
        for (const sess of activeSessions.values()) {
            const liveCount = getChannelVoiceUsers(sess.channelId).length;
            if (activeOnly && liveCount <= 0) continue;
            const ch = ensureChannel(sess.guildId, sess.channelId, sess.channelName);
            ch.liveCount = liveCount;
            if (!countedSessionIds.has(sess.id)) {
                countedSessionIds.add(sess.id);
                ch.sessionCount += 1;
            }
        }



        const q = search.trim().toLowerCase();
        return Array.from(guildMap.values())
            .map(g => {
                const channels = Array.from(g.channels.values())
                    .filter(c => {
                        if (activeOnly && c.liveCount <= 0) return false;
                        if (q && !g.name.toLowerCase().includes(q) && !c.name.toLowerCase().includes(q)) return false;
                        return true;
                    })
                    .sort((a, b) => b.liveCount - a.liveCount || b.sessionCount - a.sessionCount || a.name.localeCompare(b.name));
                const liveUsers = channels.reduce((sum, c) => sum + c.liveCount, 0);
                const totalSessions = channels.reduce((sum, c) => sum + c.sessionCount, 0);
                return { ...g, liveUsers, totalSessions, channels };
            })
            .filter(g => g.channels.length > 0)
            .sort((a, b) => b.liveUsers - a.liveUsers || b.totalSessions - a.totalSessions || a.name.localeCompare(b.name));
    }, [search, activeOnly, tick]);

    const selectedSessions = useMemo(() => {
        if (!selectedChannelId) return [];
        const live = activeSessions.get(selectedChannelId);
        return live ? [live] : [];
    }, [selectedChannelId, tick]);

    const selectedChannel = selectedChannelId ? ChannelStore?.getChannel?.(selectedChannelId) : null;
    const selectedGuild = selectedChannel?.guild_id ? GuildStore?.getGuild?.(selectedChannel.guild_id) : null;
    const selectedLiveCount = selectedChannelId ? getChannelVoiceUsers(selectedChannelId).length : 0;

    return (
        <div className="vs-modal">
            <div className="vs-sidebar">
                <div className="vs-search-wrap">
                    <div className="vs-search-box">
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#8b5cf6" strokeWidth="2">
                            <circle cx="11" cy="11" r="8" />
                            <path d="m21 21-4.3-4.3" />
                        </svg>
                        <input
                            className="vs-search-input"
                            placeholder="Filter servers..."
                            value={search}
                            onChange={e => setSearch(e.target.value)}
                        />
                    </div>
                    <div className="vs-filter-row">
                        <button
                            className={`vs-filter-pill ${!activeOnly ? "active" : ""}`}
                            onClick={() => setActiveOnly(false)}
                        >
                            All Tracked
                        </button>
                        <button
                            className={`vs-filter-pill ${activeOnly ? "active" : ""}`}
                            onClick={() => setActiveOnly(true)}
                        >
                            Active Only
                        </button>
                    </div>
                </div>

                <div className="vs-server-list">
                    {serverTree.length === 0 ? (
                        <div className="vs-empty" style={{ padding: 20 }}>
                            <div style={{ fontSize: 12 }}>
                                {activeOnly ? "No active voice calls right now." : "No voice calls tracked yet."}
                            </div>
                        </div>
                    ) : serverTree.map(guild => {
                        const hasSearch = search.trim().length > 0;
                        const isExpanded = hasSearch || (expandedGuilds[guild.guildId] ?? guild.channels.some(c => c.channelId === selectedChannelId));
                        const guildBadge = guild.liveUsers > 0 ? guild.liveUsers : guild.totalSessions > 0 ? guild.totalSessions : null;
                        return (
                            <div key={guild.guildId} className="vs-server-group">
                                <div
                                    className="vs-server-row"
                                    onClick={() => setExpandedGuilds(prev => ({ ...prev, [guild.guildId]: !isExpanded }))}
                                >
                                    {guild.iconUrl ? (
                                        <img src={guild.iconUrl} alt="" className="vs-guild-icon" />
                                    ) : (
                                        <div className="vs-guild-icon">{guild.name.slice(0, 2).toUpperCase()}</div>
                                    )}
                                    <span className="vs-server-name">{guild.name}</span>
                                    {guildBadge !== null && (
                                        <span className={`vs-count ${guild.liveUsers > 0 ? "live" : ""}`}>
                                            {guildBadge}
                                        </span>
                                    )}
                                    <span style={{ fontSize: 10, color: "#80848e", width: 10, textAlign: "center" }}>
                                        {isExpanded ? "▾" : "▸"}
                                    </span>
                                </div>

                                {isExpanded && (
                                    <div className="vs-channel-list">
                                        {guild.channels.map(ch => {
                                            const isChannelExpanded = Boolean(expandedChannels[ch.channelId]);
                                            const compactUsers = isChannelExpanded && ch.liveCount > 0
                                                ? getCompactChannelUsers(ch.channelId, guild.guildId)
                                                : [];
                                            return (
                                                <div key={ch.channelId} className="vs-channel-group">
                                                    <div
                                                        className={`vs-channel-row ${selectedChannelId === ch.channelId ? "selected" : ""}`}
                                                        onClick={() => {
                                                            setSelectedChannelId(ch.channelId);
                                                            setExpandedChannels(prev => ({ ...prev, [ch.channelId]: !prev[ch.channelId] }));
                                                        }}
                                                        onDoubleClick={() => joinVoiceChannel(ch.channelId)}
                                                        title="Click to view & expand users · Double-click to join call"
                                                    >
                                                        <VoiceSpeakerIcon width={14} height={14} style={{ flexShrink: 0, color: ch.liveCount > 0 ? "#a78bfa" : "#6d717c" }} />
                                                        <span className="vs-channel-name">{ch.name}</span>
                                                        {(ch.liveCount > 0 || ch.sessionCount > 0) && (
                                                            <span className={`vs-count ${ch.liveCount > 0 ? "live" : ""}`}>
                                                                {ch.liveCount > 0 ? ch.liveCount : ch.sessionCount}
                                                            </span>
                                                        )}
                                                    </div>
                                                    {isChannelExpanded && compactUsers.length > 0 && (
                                                        <div className="vs-channel-users">
                                                            {compactUsers.map(u => (
                                                                <div
                                                                    key={u.uid}
                                                                    className="vs-channel-user-row"
                                                                    onClick={e => {
                                                                        e.stopPropagation();
                                                                        openProfileForUser(u.uid, guild.guildId);
                                                                    }}
                                                                    title={`View ${u.name}'s profile`}
                                                                >
                                                                    {u.avatar ? (
                                                                        <img src={u.avatar} alt="" className="vs-channel-user-avatar" />
                                                                    ) : (
                                                                        <div className="vs-channel-user-avatar" />
                                                                    )}
                                                                    <span className="vs-channel-user-name">{u.name}</span>
                                                                    {u.hasStart && (
                                                                        <span className="vs-channel-user-time">{formatDurationShort(u.durationMs)}</span>
                                                                    )}
                                                                </div>
                                                            ))}
                                                        </div>
                                                    )}
                                                </div>
                                            );
                                        })}
                                    </div>
                                )}
                            </div>
                        );
                    })}
                </div>
            </div>

            <div className="vs-main">
                <div className="vs-main-header">
                    <div className="vs-main-title-wrap">
                        <VoiceSpeakerIcon width={18} height={18} style={{ color: "#a78bfa", flexShrink: 0 }} />
                        <div>
                            <div className="vs-main-title">
                                {selectedChannel ? `Voice sessions in # ${selectedChannel.name}` : "Voice Sessions"}
                            </div>
                            {selectedGuild && (
                                <div className="vs-main-sub">
                                    {selectedGuild.name}{selectedLiveCount > 0 ? ` · ${selectedLiveCount} in call` : ""}
                                </div>
                            )}
                        </div>
                    </div>
                    <div className="vs-header-actions">

                        <button className="vs-btn-subtle" onClick={onClose}>Close</button>
                    </div>
                </div>

                <div className="vs-sessions-scroll">
                    {!selectedChannelId || selectedSessions.length === 0 ? (
                        <div className="vs-empty">
                            <div className="vs-empty-title">No recorded sessions for this channel</div>
                            <div style={{ fontSize: 12.5 }}>
                                Select a voice channel on the left. Tracking starts when Discord connects and persists across restarts.
                            </div>
                        </div>
                    ) : selectedSessions.map(sess => {
                        const isLive = sess.end === null;
                        const sessEnd = sess.end ?? now;
                        const totalSpan = Math.max(1000, sessEnd - sess.start);
                        const midTime = sess.start + totalSpan / 2;
                        const liveUserSet = isLive ? new Set(getChannelVoiceUsers(sess.channelId)) : null;
                        const participantEntries = Object.entries(sess.participants)
                            .filter(([uid, segs]) => {
                                if (!isLive) return true;
                                if (liveUserSet && !liveUserSet.has(uid)) return false;
                                const last = segs?.[segs.length - 1];
                                return Boolean(last && last.end === null);
                            })
                            .map(([uid, segs]) => {
                                const visibleSegs = isLive ? segs.slice(-1) : segs;
                                const totalUserMs = visibleSegs.reduce((acc, s) => acc + Math.max(0, (s.end ?? sessEnd) - s.start), 0);
                                return { uid, visibleSegs, totalUserMs };
                            })
                            .sort((a, b) => b.totalUserMs - a.totalUserMs);
                        const maxUserMs = Math.max(1000, ...participantEntries.map(p => p.totalUserMs), totalSpan);
                        const isCollapsed = !!collapsedSessions[sess.id];

                        return (
                            <div key={sess.id} className={`vs-session-card ${isLive ? "live" : ""}`}>
                                <div className="vs-session-head">
                                    <div
                                        className="vs-session-head-left"
                                        onClick={() => joinVoiceChannel(sess.channelId)}
                                        title="Click to join this voice channel"
                                    >
                                        <div className="vs-mic-box"><MicIcon /></div>
                                        <div>
                                            <div className="vs-session-time">
                                                <span>{formatClock(sess.start)} → {isLive ? "Live" : formatClock(sessEnd)} · {formatDurationHeader(totalSpan)}</span>
                                                {isLive && <span className="vs-live-tag">LIVE</span>}
                                            </div>
                                            <div className="vs-session-meta">
                                                {formatDate(sess.start)} · {participantEntries.length} participant(s) · Click to join
                                            </div>
                                        </div>
                                    </div>
                                    <button
                                        className="vs-collapse-btn"
                                        onClick={() => setCollapsedSessions(prev => ({ ...prev, [sess.id]: !isCollapsed }))}
                                        title={isCollapsed ? "Expand" : "Collapse"}
                                    >
                                        {isCollapsed ? "▾" : "▴"}
                                    </button>
                                </div>

                                {!isCollapsed && (
                                    <div className="vs-session-body">
                                        <div className="vs-axis">
                                            <span>0s</span>
                                            <span>{formatDurationShort(maxUserMs / 2)}</span>
                                            <span>{formatDurationShort(maxUserMs)}</span>
                                        </div>

                                        <div className="vs-session-members">
                                            {participantEntries.map(({ uid, totalUserMs }) => {
                                                const { name, avatar } = getParticipantDisplay(sess.guildId, uid);
                                                const widthPct = Math.min(100, Math.max(2, (totalUserMs / maxUserMs) * 100));

                                                return (
                                                    <div key={uid} className="vs-participant-row">
                                                        <div
                                                            className="vs-user-info"
                                                            style={{ cursor: "pointer" }}
                                                            onClick={e => {
                                                                e.stopPropagation();
                                                                openProfileForUser(uid, sess.guildId);
                                                            }}
                                                            title={`View ${name}'s profile`}
                                                        >
                                                            {avatar ? (
                                                                <img src={avatar} alt="" className="vs-user-avatar" />
                                                            ) : (
                                                                <div className="vs-user-avatar" />
                                                            )}
                                                            <span className="vs-user-name">{name}</span>
                                                        </div>
                                                        <div className="vs-track">
                                                            <div
                                                                className="vs-bar"
                                                                style={{ left: "0%", width: `${widthPct}%` }}
                                                                title={`${name}: ${formatDurationShort(totalUserMs)}`}
                                                            />
                                                        </div>
                                                        <div className="vs-duration">{formatDurationShort(totalUserMs)}</div>
                                                    </div>
                                                );
                                            })}
                                        </div>
                                    </div>
                                )}
                            </div>
                        );
                    })}
                </div>
            </div>
        </div>
    );
}

function VoiceSessionsHeaderButton() {
    return (
        <HeaderBarButton
            tooltip="Voice Sessions"
            position="bottom"
            icon={VoiceSpeakerIconComponent}
            onClick={() => openModal(props => (
                <ModalRoot {...props} size={ModalSize.DYNAMIC}>
                    <VoiceSessionsModal onClose={props.onClose} />
                </ModalRoot>
            ))}
        />
    );
}

export default definePlugin({
    name: "VoiceSessions",
    enabledByDefault: true,
    description: "Tracks active and past voice channel sessions, participants, and call durations across servers in a clean purple timeline.",
    authors: [EquicordDevs.nobody],

    headerBarButton: {
        icon: VoiceSpeakerIconComponent,
        render: () => <VoiceSessionsHeaderButton />,
    },

    async start() {
        startupReadyAt = Date.now() + STARTUP_PRUNE_DELAY_MS;
        try {
            const [savedActive, savedStarts] = await Promise.all([
                DataStore.get<VoiceSessionRecord[]>(ACTIVE_STORE_KEY),
                DataStore.get<StartCache>(STARTS_STORE_KEY),
            ]);
            historySessions = [];
            const now = Date.now();
            if (savedStarts && typeof savedStarts === "object") {
                participantStarts = savedStarts;
                pruneStartCache(now);
            }
            if (Array.isArray(savedActive)) {
                for (const s of savedActive) {
                    if (!s?.channelId) continue;
                    activeSessions.set(s.channelId, s);
                    for (const [uid, segs] of Object.entries(s.participants || {})) {
                        const last = segs?.[segs.length - 1];
                        if (last?.start) rememberUserStart(s.channelId, uid, last.start, now);
                    }
                }
            }
        } catch {}

        scanAllGuilds();
        FluxDispatcher.subscribe("VOICE_STATE_UPDATES", handleVoiceStateUpdates);
        FluxDispatcher.subscribe("CONNECTION_OPEN", scanAllGuilds);
    },

    stop() {
        FluxDispatcher.unsubscribe("VOICE_STATE_UPDATES", handleVoiceStateUpdates);
        FluxDispatcher.unsubscribe("CONNECTION_OPEN", scanAllGuilds);
        if (persistTimer) {
            clearTimeout(persistTimer);
            persistTimer = null;
        }
        flushPersist();
    },
});
