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
import {
    clearNetworkHistory,
    computeHistoryAggregates,
    computePercentiles,
    computeQualitySummary,
    copyNetworkInfo,
    copyNetworkJson,
    exportNetworkHistoryJson,
    getLiveNetworkState,
    getNetworkHistory,
    getTroubleshootingTips,
    LiveNetworkState,
    refreshVoiceDns,
    refreshVoiceGeo,
    runTcpProbe,
    startNetworkMonitor,
    stopNetworkMonitor,
    subscribeNetwork,
    syncOwnVoiceConnection,
} from "./network";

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
    }, 8000);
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
    syncOwnVoiceConnection();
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

type ModalTab = "sessions" | "network" | "diagnostics" | "history";

function dnsDotClass(net: LiveNetworkState): "ok" | "warn" | "error" | "" {
    if (!net.hostname) return "";
    if (net.dnsRefreshing) return "warn";
    if (net.dns?.status === "resolved") return "ok";
    if (net.dns?.status === "partial") return "warn";
    if (net.dns?.status === "error" || net.dnsError) return "error";
    return "warn";
}

function formatShortHost(host: string): string {
    return host.length > 28 ? `${host.slice(0, 26)}…` : host;
}

function formatBytes(bytes: number | null): string {
    if (bytes === null) return "—";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function Sparkline({
    samples,
    stroke,
    gradId,
    mini = false,
}: {
    samples: number[];
    stroke: string;
    gradId: string;
    mini?: boolean;
}) {
    const width = mini ? 110 : 220;
    const height = mini ? 24 : 44;
    if (!samples || samples.length < 2) {
        return (
            <svg
                className={mini ? "vs-spark-mini" : "vs-spark-svg"}
                viewBox={`0 0 ${width} ${height}`}
                preserveAspectRatio="none"
            >
                <line
                    x1="0"
                    y1={height / 2}
                    x2={width}
                    y2={height / 2}
                    stroke="#2d2f36"
                    strokeWidth="1.5"
                    strokeDasharray="3 3"
                />
            </svg>
        );
    }

    const min = Math.min(...samples);
    const max = Math.max(...samples);
    const range = Math.max(1, max - min);
    const pad = 3;
    const usableH = height - pad * 2;
    const stepX = width / (samples.length - 1);

    const pts = samples.map((v, i) => {
        const x = i * stepX;
        const y = pad + usableH - ((v - min) / range) * usableH;
        return `${x.toFixed(1)},${y.toFixed(1)}`;
    });

    const linePath = `M ${pts.join(" L ")}`;
    const areaPath = `${linePath} L ${width},${height} L 0,${height} Z`;
    const lastPt = pts[pts.length - 1].split(",");

    return (
        <svg
            className={mini ? "vs-spark-mini" : "vs-spark-svg"}
            viewBox={`0 0 ${width} ${height}`}
            preserveAspectRatio="none"
        >
            <defs>
                <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stopColor={stroke} stopOpacity="0.32" />
                    <stop offset="100%" stopColor={stroke} stopOpacity="0.02" />
                </linearGradient>
            </defs>
            <path d={areaPath} fill={`url(#${gradId})`} />
            <path d={linePath} fill="none" stroke={stroke} strokeWidth={mini ? "1.5" : "2"} strokeLinejoin="round" strokeLinecap="round" />
            {!mini && (
                <circle cx={lastPt[0]} cy={lastPt[1]} r="2.6" fill={stroke} />
            )}
        </svg>
    );
}

function NetworkDrawer({
    net,
    onCopy,
    copied,
    onCopyJson,
    copiedJson,
}: {
    net: LiveNetworkState;
    onCopy: () => void;
    copied: boolean;
    onCopyJson: () => void;
    copiedJson: boolean;
}) {
    const dns = net.dns;
    const stats = net.latestStats;
    const dot = dnsDotClass(net);
    const quality = computeQualitySummary(net);
    const rttPct = computePercentiles(net.rttSamples);

    return (
        <div className="vs-net-drawer" onClick={e => e.stopPropagation()}>
            <div className="vs-net-drawer-head">
                <div className="vs-net-drawer-title">
                    <span className={`vs-status-dot ${dot}`} />
                    <span>Network Diagnostics</span>
                    <span className={`vs-grade-badge sm ${quality.tone}`}>{quality.grade}</span>
                    {quality.mos !== null && <span className="vs-history-meta">MOS {quality.mos}</span>}
                </div>
                <div className="vs-net-actions">
                    <button
                        className="vs-btn-xs"
                        disabled={!net.hostname || net.dnsRefreshing}
                        onClick={() => void refreshVoiceDns(true)}
                    >
                        {net.dnsRefreshing ? "Refreshing…" : "Refresh DNS"}
                    </button>
                    <button className="vs-btn-xs" onClick={onCopy}>
                        {copied ? "Copied!" : "Copy Info"}
                    </button>
                    <button className="vs-btn-xs" onClick={onCopyJson}>
                        {copiedJson ? "Copied!" : "Copy JSON"}
                    </button>
                </div>
            </div>

            <div className="vs-net-grid">
                <div className="vs-net-card">
                    <div className="vs-net-label">Voice Endpoint</div>
                    <div className="vs-net-value mono" title={net.hostname ?? undefined}>{net.hostname ?? "—"}</div>
                    <div className="vs-net-sub">
                        {net.connectionState}{net.regionHint ? ` · ${net.regionHint}` : ""}{net.connectLatencyMs !== null ? ` · ${net.connectLatencyMs}ms` : ""}
                    </div>
                </div>
                <div className="vs-net-card">
                    <div className="vs-net-label">DNS Lookup</div>
                    <div className="vs-net-value">
                        {net.dnsRefreshing ? "Resolving…" : dns ? `${dns.status} · ${dns.lookupMs} ms` : (net.dnsError ? "error" : "pending")}
                    </div>
                    <div className="vs-net-sub" title={net.dnsError ?? undefined}>
                        {dns ? `A:${dns.ipv4.length} AAAA:${dns.ipv6.length}${dns.cnameChain.length ? ` CNAME:${dns.cnameChain.length}` : ""}` : (net.dnsError ?? "Waiting for resolver")}
                    </div>
                </div>
                <div className="vs-net-card">
                    <div className="vs-net-label">RTT / p95</div>
                    <div className="vs-net-value">
                        {stats?.rttMs !== null && stats?.rttMs !== undefined ? `${stats.rttMs} ms` : "—"}
                        {rttPct.p95 !== null ? ` / ${rttPct.p95}` : ""}
                    </div>
                    <div className="vs-net-sub">Jitter: {stats?.jitterMs !== null && stats?.jitterMs !== undefined ? `${stats.jitterMs} ms` : "—"}</div>
                </div>
                <div className="vs-net-card">
                    <div className="vs-net-label">Loss / Stability</div>
                    <div className="vs-net-value">
                        {stats?.packetLossPct !== null && stats?.packetLossPct !== undefined ? `${stats.packetLossPct}%` : "—"} · {quality.stabilityScore}%
                    </div>
                    <div className="vs-net-sub">R:{net.reconnectCount} · F:{net.failureCount} · Shifts:{net.endpointChanges}</div>
                </div>
            </div>

            {dns && (dns.ipv4Records?.length > 0 || dns.ipv6Records?.length > 0 || dns.cnameChain?.length > 0 || dns.ptrHostnames?.length > 0 || dns.ipv4Error || dns.ipv6Error) && (
                <div className="vs-net-grid">
                    <div className="vs-net-card">
                        <div className="vs-net-label">IPv4 (A) {dns.ipv4Ms !== null ? `· ${dns.ipv4Ms} ms` : ""}</div>
                        {dns.ipv4Records?.length > 0 ? (
                            <div className="vs-addr-list">
                                {dns.ipv4Records.map(r => (
                                    <span key={r.address} className="vs-addr-chip">
                                        {r.address}
                                        {r.ttl !== null && <span className="vs-addr-ttl">TTL {r.ttl}s</span>}
                                    </span>
                                ))}
                            </div>
                        ) : (
                            <div className="vs-net-sub">{dns.ipv4Error ?? "No IPv4 records"}</div>
                        )}
                    </div>
                    <div className="vs-net-card">
                        <div className="vs-net-label">IPv6 (AAAA) {dns.ipv6Ms !== null ? `· ${dns.ipv6Ms} ms` : ""}</div>
                        {dns.ipv6Records?.length > 0 ? (
                            <div className="vs-addr-list">
                                {dns.ipv6Records.map(r => (
                                    <span key={r.address} className="vs-addr-chip">
                                        {r.address}
                                        {r.ttl !== null && <span className="vs-addr-ttl">TTL {r.ttl}s</span>}
                                    </span>
                                ))}
                            </div>
                        ) : (
                            <div className="vs-net-sub">{dns.ipv6Error ?? "No IPv6 records"}</div>
                        )}
                    </div>
                </div>
            )}
            {dns && (dns.cnameChain?.length > 0 || dns.ptrHostnames?.length > 0) && (
                <div className="vs-net-sub" style={{ fontFamily: "var(--font-code, Consolas, monospace)" }}>
                    {dns.cnameChain?.length > 0 ? `CNAME: ${dns.cnameChain.join(" → ")}` : ""}
                    {dns.cnameChain?.length > 0 && dns.ptrHostnames?.length > 0 ? "  ·  " : ""}
                    {dns.ptrHostnames?.length > 0 ? `PTR: ${dns.ptrHostnames.join(", ")}` : ""}
                </div>
            )}
        </div>
    );
}

function VoiceSessionsModal({ onClose }: { onClose: () => void }) {
    const [tick, setTick] = useState(0);
    const [netTick, setNetTick] = useState(0);
    const [activeTab, setActiveTab] = useState<ModalTab>("sessions");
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
    const [expandedNetCards, setExpandedNetCards] = useState<Record<string, boolean>>({});
    const [copiedNet, setCopiedNet] = useState(false);
    const [copiedJson, setCopiedJson] = useState(false);
    const [exportedHist, setExportedHist] = useState(false);
    const [eventFilter, setEventFilter] = useState<"all" | "dns" | "state" | "endpoint" | "reconnect" | "failure">("all");
    const [historyQuery, setHistoryQuery] = useState("");
    const [issuesOnly, setIssuesOnly] = useState(false);

    const handleCopyNet = async () => {
        const ok = await copyNetworkInfo();
        if (ok) {
            setCopiedNet(true);
            setTimeout(() => setCopiedNet(false), 1600);
        }
    };

    const handleCopyJson = async () => {
        const ok = await copyNetworkJson();
        if (ok) {
            setCopiedJson(true);
            setTimeout(() => setCopiedJson(false), 1600);
        }
    };

    const handleExportHistory = async () => {
        const ok = await exportNetworkHistoryJson();
        if (ok) {
            setExportedHist(true);
            setTimeout(() => setExportedHist(false), 1600);
        }
    };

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
        syncOwnVoiceConnection();
        const sub = () => setTick(t => t + 1);
        listeners.add(sub);
        const unsubNet = subscribeNetwork(() => setNetTick(t => t + 1));
        const timer = setInterval(sub, 5000);
        return () => {
            listeners.delete(sub);
            unsubNet();
            clearInterval(timer);
        };
    }, []);

    const net = getLiveNetworkState();
    const netHistory = getNetworkHistory();
    const ownVoiceChannelId = SelectedChannelStore?.getVoiceChannelId?.() ?? null;
    const quality = computeQualitySummary(net);
    const rttPct = computePercentiles(net.rttSamples);
    const jitterPct = computePercentiles(net.jitterSamples);
    const lossPct = computePercentiles(net.lossSamples);
    const agg = computeHistoryAggregates(netHistory);
    const filteredEvents = eventFilter === "all"
        ? net.events
        : net.events.filter(ev => ev.kind === eventFilter);
    const hq = historyQuery.trim().toLowerCase();
    const filteredHistory = netHistory.filter(h => {
        if (issuesOnly && h.reconnectCount === 0 && h.failureCount === 0 && h.dnsStatus !== "error" && (h.maxPacketLossPct ?? 0) < 1) {
            return false;
        }
        if (hq) {
            const hay = `${h.regionHint ?? ""} ${h.qualityGrade} ${h.finalState} ${h.dnsStatus}`.toLowerCase();
            if (!hay.includes(hq)) return false;
        }
        return true;
    });
    void netTick;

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
                        {net.hostname && (
                            <button
                                className="vs-btn-subtle"
                                disabled={net.dnsRefreshing}
                                onClick={() => void refreshVoiceDns(true)}
                                title="Manually refresh IPv4/IPv6 DNS lookup for your current voice server"
                            >
                                {net.dnsRefreshing ? "Refreshing…" : "Refresh DNS"}
                            </button>
                        )}
                        <button className="vs-btn-subtle" onClick={handleCopyNet} title="Copy sanitized network diagnostics snapshot">
                            {copiedNet ? "Copied!" : "Copy Info"}
                        </button>
                        <button className="vs-btn-subtle" onClick={onClose}>Close</button>
                    </div>
                </div>

                <div className="vs-tabs">
                    <button
                        className={`vs-tab ${activeTab === "sessions" ? "active" : ""}`}
                        onClick={() => setActiveTab("sessions")}
                    >
                        Voice Sessions
                    </button>
                    <button
                        className={`vs-tab ${activeTab === "network" ? "active" : ""}`}
                        onClick={() => setActiveTab("network")}
                    >
                        <span className={`vs-status-dot ${dnsDotClass(net)}`} />
                        Network Monitor
                    </button>
                    <button
                        className={`vs-tab ${activeTab === "diagnostics" ? "active" : ""}`}
                        onClick={() => setActiveTab("diagnostics")}
                    >
                        Diagnostics
                        {(net.reconnectCount + net.failureCount) > 0 && (
                            <span className="vs-tab-badge">{net.reconnectCount + net.failureCount}</span>
                        )}
                    </button>
                    <button
                        className={`vs-tab ${activeTab === "history" ? "active" : ""}`}
                        onClick={() => setActiveTab("history")}
                    >
                        Network History
                        {netHistory.length > 0 && <span className="vs-tab-badge">{netHistory.length}</span>}
                    </button>
                </div>

                <div className="vs-sessions-scroll">
                    {activeTab === "sessions" && (
                        !selectedChannelId || selectedSessions.length === 0 ? (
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
                            const isOwnLiveCall = isLive && ownVoiceChannelId === sess.channelId;
                            const showHostPill = isOwnLiveCall && Boolean(net.hostname);
                            const isNetExpanded = !!expandedNetCards[sess.id];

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
                                        <div className="vs-session-head-right">
                                            {showHostPill && net.hostname && (
                                                <button
                                                    className="vs-host-pill"
                                                    onClick={e => {
                                                        e.stopPropagation();
                                                        setExpandedNetCards(prev => ({ ...prev, [sess.id]: !isNetExpanded }));
                                                    }}
                                                    title={`${net.hostname}${net.dns ? ` · DNS ${net.dns.status} (${net.dns.lookupMs} ms)` : ""}${quality.mos !== null ? ` · MOS ${quality.mos}` : ""} · Click to ${isNetExpanded ? "hide" : "expand"} network diagnostics`}
                                                >
                                                    <span className={`vs-status-dot ${dnsDotClass(net)}`} />
                                                    <span className="vs-host-pill-text">{formatShortHost(net.hostname)}</span>
                                                    {net.geo?.status === "resolved" && net.geo.countryCode && (
                                                        <span className="vs-host-pill-rtt">{net.geo.countryCode}</span>
                                                    )}
                                                    {net.latestStats?.rttMs !== null && net.latestStats?.rttMs !== undefined && (
                                                        <span className="vs-host-pill-rtt">{net.latestStats.rttMs} ms</span>
                                                    )}
                                                    {quality.grade !== "—" && (
                                                        <span className={`vs-grade-badge sm ${quality.tone}`}>{quality.grade}</span>
                                                    )}
                                                </button>
                                            )}
                                            <button
                                                className="vs-collapse-btn"
                                                onClick={() => setCollapsedSessions(prev => ({ ...prev, [sess.id]: !isCollapsed }))}
                                                title={isCollapsed ? "Expand" : "Collapse"}
                                            >
                                                {isCollapsed ? "▾" : "▴"}
                                            </button>
                                        </div>
                                    </div>

                                    {isOwnLiveCall && isNetExpanded && (
                                        <NetworkDrawer
                                            net={net}
                                            onCopy={handleCopyNet}
                                            copied={copiedNet}
                                            onCopyJson={handleCopyJson}
                                            copiedJson={copiedJson}
                                        />
                                    )}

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
                        })
                    )}

                    {activeTab === "network" && (
                        <>
                            <div className="vs-hero-card">
                                <div className="vs-hero-top">
                                    <div className="vs-hero-left">
                                        <div className={`vs-hero-grade ${quality.tone}`}>{quality.grade}</div>
                                        <div>
                                            <div className="vs-hero-title">
                                                <span>{quality.label}</span>
                                                <span className="vs-live-tag">{net.connectionState}</span>
                                                {quality.mos !== null && <span className="vs-history-meta">MOS {quality.mos}</span>}
                                            </div>
                                            <div className="vs-hero-sub">
                                                {net.hostname ?? "No active voice endpoint"}
                                                {net.regionHint ? ` · ${net.regionHint}` : ""}
                                                {net.connectLatencyMs !== null ? ` · handshake ${net.connectLatencyMs}ms` : ""}
                                            </div>
                                        </div>
                                    </div>
                                    <div className="vs-net-actions">
                                        <button
                                            className="vs-btn-xs"
                                            disabled={!net.hostname || net.dnsRefreshing}
                                            onClick={() => void refreshVoiceDns(true)}
                                        >
                                            {net.dnsRefreshing ? "Refreshing…" : "Refresh DNS"}
                                        </button>
                                        <button className="vs-btn-xs" onClick={handleCopyNet}>
                                            {copiedNet ? "Copied!" : "Copy Report"}
                                        </button>
                                        <button className="vs-btn-xs" onClick={handleCopyJson}>
                                            {copiedJson ? "Copied!" : "Copy JSON"}
                                        </button>
                                    </div>
                                </div>
                                <div className="vs-stability-wrap">
                                    <span>Stability</span>
                                    <div className="vs-stability-bar">
                                        <div
                                            className={`vs-stability-fill ${quality.tone}`}
                                            style={{ width: `${quality.stabilityScore}%` }}
                                        />
                                    </div>
                                    <strong>{quality.stabilityScore}%</strong>
                                </div>
                            </div>

                            <div className="vs-spark-grid">
                                <div className="vs-spark-card">
                                    <div className="vs-spark-head">
                                        <span className="vs-net-label">RTT / Latency</span>
                                        <span className="vs-spark-val">
                                            {net.latestStats?.rttMs !== null && net.latestStats?.rttMs !== undefined ? `${net.latestStats.rttMs} ms` : "—"}
                                        </span>
                                    </div>
                                    <Sparkline samples={net.rttSamples} stroke="#a78bfa" gradId="vsGradRtt" />
                                    <div className="vs-p-strip">
                                        <span>min {rttPct.min ?? "—"}</span>
                                        <span>p50 {rttPct.p50 ?? "—"}</span>
                                        <span>p95 {rttPct.p95 ?? "—"}</span>
                                        <span>p99 {rttPct.p99 ?? "—"}</span>
                                        <span>σ {rttPct.stdDev ?? "—"}</span>
                                    </div>
                                </div>

                                <div className="vs-spark-card">
                                    <div className="vs-spark-head">
                                        <span className="vs-net-label">Jitter</span>
                                        <span className="vs-spark-val">
                                            {net.latestStats?.jitterMs !== null && net.latestStats?.jitterMs !== undefined ? `${net.latestStats.jitterMs} ms` : "—"}
                                        </span>
                                    </div>
                                    <Sparkline samples={net.jitterSamples} stroke="#38bdf8" gradId="vsGradJitter" />
                                    <div className="vs-p-strip">
                                        <span>min {jitterPct.min ?? "—"}</span>
                                        <span>avg {jitterPct.avg ?? "—"}</span>
                                        <span>p95 {jitterPct.p95 ?? "—"}</span>
                                        <span>max {jitterPct.max ?? "—"}</span>
                                    </div>
                                </div>

                                <div className="vs-spark-card">
                                    <div className="vs-spark-head">
                                        <span className="vs-net-label">Packet Loss</span>
                                        <span className="vs-spark-val">
                                            {net.latestStats?.packetLossPct !== null && net.latestStats?.packetLossPct !== undefined ? `${net.latestStats.packetLossPct}%` : "—"}
                                        </span>
                                    </div>
                                    <Sparkline samples={net.lossSamples} stroke="#f59e0b" gradId="vsGradLoss" />
                                    <div className="vs-p-strip">
                                        <span>avg {lossPct.avg ?? "—"}%</span>
                                        <span>max {lossPct.max ?? "—"}%</span>
                                        <span>{net.statsSampleCount} samples</span>
                                    </div>
                                </div>
                            </div>

                            <div className="vs-section-card">
                                <div className="vs-section-head">
                                    <div className="vs-section-title">
                                        <span className={`vs-status-dot ${net.geo?.status === "resolved" ? "ok" : (net.geoRefreshing ? "warn" : (net.geoError ? "error" : ""))}`} />
                                        <span>Server Geolocation &amp; TCP :443 Probe</span>
                                    </div>
                                    <div className="vs-net-actions">
                                        <button
                                            className="vs-btn-xs"
                                            disabled={!net.dns?.ipv4?.length && !net.dns?.ipv6?.length || net.geoRefreshing}
                                            onClick={() => void refreshVoiceGeo(true)}
                                        >
                                            {net.geoRefreshing ? "Looking up…" : "Refresh Geo"}
                                        </button>
                                        <button
                                            className="vs-btn-xs"
                                            disabled={!net.dns?.ipv4?.length && !net.dns?.ipv6?.length || net.tcpProbing}
                                            onClick={() => void runTcpProbe(true)}
                                        >
                                            {net.tcpProbing ? "Probing…" : "Probe TCP"}
                                        </button>
                                    </div>
                                </div>
                                <div className="vs-net-grid">
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Location</div>
                                        <div className="vs-net-value">
                                            {net.geo?.status === "resolved"
                                                ? [net.geo.city, net.geo.countryCode].filter(Boolean).join(", ") || net.geo.country || "—"
                                                : (net.geoRefreshing ? "Resolving…" : "—")}
                                        </div>
                                        <div className="vs-net-sub">
                                            {net.geo?.status === "resolved"
                                                ? [net.geo.region, net.geo.continent].filter(Boolean).join(" · ") || net.geo.provider
                                                : (net.geoError ?? "Waiting for DNS IP")}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">ISP / ASN</div>
                                        <div className="vs-net-value mono" title={net.geo?.org ?? net.geo?.isp ?? undefined}>
                                            {net.geo?.asn ?? "—"}
                                        </div>
                                        <div className="vs-net-sub" title={net.geo?.isp ?? net.geo?.org ?? undefined}>
                                            {net.geo?.isp ?? net.geo?.org ?? "—"}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Coords / Timezone</div>
                                        <div className="vs-net-value mono">
                                            {net.geo?.latitude !== null && net.geo?.latitude !== undefined && net.geo?.longitude !== null && net.geo?.longitude !== undefined
                                                ? `${net.geo.latitude.toFixed(2)}, ${net.geo.longitude.toFixed(2)}`
                                                : "—"}
                                        </div>
                                        <div className="vs-net-sub">
                                            {net.geo?.timezone ?? (net.geo ? `via ${net.geo.provider}` : "—")}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">TCP :443 Handshake</div>
                                        <div className="vs-net-value">
                                            {net.tcpProbe?.ok && net.tcpProbe.latencyMs !== null
                                                ? `${net.tcpProbe.latencyMs} ms`
                                                : (net.tcpProbing ? "Probing…" : "—")}
                                        </div>
                                        <div className="vs-net-sub" title={net.tcpProbe?.error ?? undefined}>
                                            {net.tcpProbe?.ok && net.tcpProbe.latencyMs !== null && net.latestStats?.rttMs !== null && net.latestStats?.rttMs !== undefined
                                                ? `UDP-TCP Δ ${(net.latestStats.rttMs - net.tcpProbe.latencyMs).toFixed(1)} ms`
                                                : (net.tcpProbe?.error ?? `${net.tcpProbeHistory.length} probe(s)`)}
                                        </div>
                                    </div>
                                </div>
                            </div>

                            <div className="vs-section-card">
                                <div className="vs-section-head">
                                    <div className="vs-section-title">
                                        <span className={`vs-status-dot ${dnsDotClass(net)}`} />
                                        <span>DNS Intelligence (IPv4, IPv6, TTL, CNAME &amp; PTR)</span>
                                    </div>
                                    <span className="vs-history-meta">
                                        {net.dns ? `${net.dns.lookupMs} ms · ${net.dns.resolverCount} resolver(s) · #${net.dnsRefreshCount}` : (net.dnsError ?? "Idle")}
                                    </span>
                                </div>

                                {net.lastDnsDiff && (
                                    <div className="vs-diff-row">
                                        DNS diff @ {formatClock(net.lastDnsDiff.at)}:
                                        {` +v4(${net.lastDnsDiff.addedV4.length}) -v4(${net.lastDnsDiff.removedV4.length}) +v6(${net.lastDnsDiff.addedV6.length}) -v6(${net.lastDnsDiff.removedV6.length})`}
                                    </div>
                                )}

                                <div className="vs-net-grid">
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">IPv4 (A) {net.dns?.ipv4Ms !== null && net.dns?.ipv4Ms !== undefined ? `· ${net.dns.ipv4Ms} ms` : ""}</div>
                                        {net.dns?.ipv4Records?.length ? (
                                            <div className="vs-addr-list">
                                                {net.dns.ipv4Records.map(r => (
                                                    <span key={r.address} className="vs-addr-chip">
                                                        {r.address}
                                                        {r.ttl !== null && <span className="vs-addr-ttl">TTL {r.ttl}s</span>}
                                                    </span>
                                                ))}
                                            </div>
                                        ) : (
                                            <div className="vs-net-sub">{net.dns?.ipv4Error ?? (net.hostname ? "No IPv4 records yet" : "Temporary data clears on disconnect")}</div>
                                        )}
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">IPv6 (AAAA) {net.dns?.ipv6Ms !== null && net.dns?.ipv6Ms !== undefined ? `· ${net.dns.ipv6Ms} ms` : ""}</div>
                                        {net.dns?.ipv6Records?.length ? (
                                            <div className="vs-addr-list">
                                                {net.dns.ipv6Records.map(r => (
                                                    <span key={r.address} className="vs-addr-chip">
                                                        {r.address}
                                                        {r.ttl !== null && <span className="vs-addr-ttl">TTL {r.ttl}s</span>}
                                                    </span>
                                                ))}
                                            </div>
                                        ) : (
                                            <div className="vs-net-sub">{net.dns?.ipv6Error ?? (net.hostname ? "No IPv6 records yet" : "Temporary data clears on disconnect")}</div>
                                        )}
                                    </div>
                                </div>

                                <div className="vs-net-grid">
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">CNAME Chain {net.dns?.cnameMs !== null && net.dns?.cnameMs !== undefined ? `· ${net.dns.cnameMs} ms` : ""}</div>
                                        <div className="vs-net-sub" title={net.dns?.cnameChain?.join(" → ") || undefined}>
                                            {net.dns?.cnameChain?.length ? net.dns.cnameChain.join(" → ") : "Direct record (no CNAME)"}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Reverse DNS (PTR) {net.dns?.ptrMs !== null && net.dns?.ptrMs !== undefined ? `· ${net.dns.ptrMs} ms` : ""}</div>
                                        <div className="vs-net-sub" title={net.dns?.ptrHostnames?.join(", ") || undefined}>
                                            {net.dns?.ptrHostnames?.length ? net.dns.ptrHostnames.join(", ") : "None published"}
                                        </div>
                                    </div>
                                </div>
                            </div>

                            {net.stateTimeline.length > 0 && (
                                <div className="vs-section-card">
                                    <div className="vs-section-title">Connection State Timeline</div>
                                    <div className="vs-timeline-strip">
                                        {net.stateTimeline.map((st, idx) => {
                                            const isCurrent = idx === net.stateTimeline.length - 1;
                                            return (
                                                <span key={`${st.state}-${st.enteredAt}-${idx}`} className={`vs-state-chip ${isCurrent ? "current" : ""}`}>
                                                    <span>{st.state}</span>
                                                    <span className="vs-state-dur">
                                                        {st.durationMs !== null ? `${st.durationMs}ms` : "now"}
                                                    </span>
                                                </span>
                                            );
                                        })}
                                    </div>
                                </div>
                            )}

                            <div className="vs-privacy-note">
                                Only your own active Discord voice connection is monitored. Temporary endpoints, IPv4/IPv6/TTL/CNAME/PTR records, and live samples clear automatically when you disconnect, and connection tokens are never stored.
                            </div>
                        </>
                    )}

                    {activeTab === "diagnostics" && (
                        <>
                            <div className="vs-section-card">
                                <div className="vs-section-head">
                                    <div className="vs-section-title">Packet, Codec &amp; Transport Matrix</div>
                                    <div className="vs-net-actions">
                                        <button className="vs-btn-xs" onClick={handleCopyNet}>
                                            {copiedNet ? "Copied!" : "Copy Report"}
                                        </button>
                                        <button className="vs-btn-xs" onClick={handleCopyJson}>
                                            {copiedJson ? "Copied!" : "Copy JSON"}
                                        </button>
                                    </div>
                                </div>
                                <div className="vs-net-grid">
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">RTT (Avg / p95 / p99)</div>
                                        <div className="vs-net-value">{rttPct.avg ?? "—"} / {rttPct.p95 ?? "—"} / {rttPct.p99 ?? "—"}</div>
                                        <div className="vs-net-sub">ms · σ {rttPct.stdDev ?? "—"} ms</div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Jitter / Max Loss</div>
                                        <div className="vs-net-value">
                                            {jitterPct.avg !== null ? `${jitterPct.avg} ms` : "—"} / {lossPct.max !== null ? `${lossPct.max}%` : "—"}
                                        </div>
                                        <div className="vs-net-sub">Lost packets: {net.latestStats?.packetsLost ?? "—"}</div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Packets (Sent / Recv)</div>
                                        <div className="vs-net-value">
                                            {net.latestStats?.packetsSent ?? "—"} / {net.latestStats?.packetsReceived ?? "—"}
                                        </div>
                                        <div className="vs-net-sub">
                                            {formatBytes(net.latestStats?.bytesSent ?? null)} / {formatBytes(net.latestStats?.bytesReceived ?? null)}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Bitrate / Codec</div>
                                        <div className="vs-net-value">
                                            {net.latestStats?.bitrateKbps !== null && net.latestStats?.bitrateKbps !== undefined ? `${net.latestStats.bitrateKbps} kbps` : "—"}
                                        </div>
                                        <div className="vs-net-sub">
                                            {net.latestStats?.codec ?? "Codec —"}{net.latestStats?.transportProtocol ? ` · ${net.latestStats.transportProtocol}` : ""}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Reconnects / Failures</div>
                                        <div className="vs-net-value">{net.reconnectCount} / {net.failureCount}</div>
                                        <div className="vs-net-sub" title={net.lastFailure ?? undefined}>
                                            {net.lastFailure ?? "No failures"}
                                        </div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Endpoint Changes</div>
                                        <div className="vs-net-value">{net.endpointChanges}</div>
                                        <div className="vs-net-sub">Source: {net.latestStats?.source ?? "—"}</div>
                                    </div>
                                </div>
                            </div>

                            <div className="vs-section-card">
                                <div className="vs-section-title">Troubleshooting</div>
                                <div className="vs-tip-list">
                                    {getTroubleshootingTips(net).map((tip, i) => (
                                        <div key={i} className={`vs-tip-row ${tip.severity}`}>
                                            <div>
                                                <div className="vs-tip-title">{tip.title}</div>
                                                <div className="vs-tip-detail">{tip.detail}</div>
                                            </div>
                                        </div>
                                    ))}
                                </div>
                            </div>

                            <div className="vs-section-card">
                                <div className="vs-section-head">
                                    <div className="vs-section-title">Diagnostic Event Log ({filteredEvents.length})</div>
                                    <div className="vs-filter-chips">
                                        {(["all", "dns", "state", "endpoint", "reconnect", "failure"] as const).map(kind => (
                                            <button
                                                key={kind}
                                                className={`vs-filter-chip ${eventFilter === kind ? "active" : ""}`}
                                                onClick={() => setEventFilter(kind)}
                                            >
                                                {kind}
                                            </button>
                                        ))}
                                    </div>
                                </div>
                                {filteredEvents.length === 0 ? (
                                    <div className="vs-net-sub">No matching events recorded for the current call.</div>
                                ) : (
                                    <div className="vs-event-log">
                                        {filteredEvents.map(ev => (
                                            <div key={ev.id} className="vs-event-row">
                                                <span className="vs-event-time">{formatClock(ev.ts)}</span>
                                                <span className="vs-event-kind">{ev.kind}</span>
                                                <span className="vs-event-msg">{ev.message}</span>
                                                {ev.detail && <span className="vs-event-detail" title={ev.detail}>{ev.detail}</span>}
                                            </div>
                                        ))}
                                    </div>
                                )}
                            </div>
                        </>
                    )}

                    {activeTab === "history" && (
                        <>
                            {agg.totalCalls > 0 && (
                                <div className="vs-net-grid">
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Calls / Voice Time</div>
                                        <div className="vs-net-value">{agg.totalCalls}</div>
                                        <div className="vs-net-sub">{formatDurationShort(agg.totalDurationMs)} total</div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Avg RTT / MOS</div>
                                        <div className="vs-net-value">{agg.avgRttMs !== null ? `${agg.avgRttMs} ms` : "—"}</div>
                                        <div className="vs-net-sub">MOS: {agg.avgMos ?? "—"}</div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">DNS Success / Setup</div>
                                        <div className="vs-net-value">{agg.dnsSuccessRatePct !== null ? `${agg.dnsSuccessRatePct}%` : "—"}</div>
                                        <div className="vs-net-sub">Avg handshake: {agg.avgConnectLatencyMs !== null ? `${agg.avgConnectLatencyMs} ms` : "—"}</div>
                                    </div>
                                    <div className="vs-net-card">
                                        <div className="vs-net-label">Reconnects / Failures</div>
                                        <div className="vs-net-value">{agg.totalReconnects} / {agg.totalFailures}</div>
                                        <div className="vs-net-sub">Across all saved calls</div>
                                    </div>
                                </div>
                            )}

                            {agg.byRegion.length > 0 && (
                                <div className="vs-section-card">
                                    <div className="vs-section-title">Region Comparison (Coarse Hint Only)</div>
                                    <table className="vs-region-table">
                                        <thead>
                                            <tr>
                                                <th>Region</th>
                                                <th>Calls</th>
                                                <th>Avg RTT</th>
                                                <th>Avg MOS</th>
                                                <th>Reconnects</th>
                                                <th>Failures</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {agg.byRegion.slice(0, 6).map(r => (
                                                <tr key={r.regionHint}>
                                                    <td style={{ fontFamily: "var(--font-code, Consolas, monospace)", color: "#c4b5fd" }}>{r.regionHint}</td>
                                                    <td>{r.calls}</td>
                                                    <td>{r.avgRttMs !== null ? `${r.avgRttMs} ms` : "—"}</td>
                                                    <td>{r.avgMos ?? "—"}</td>
                                                    <td>{r.reconnects}</td>
                                                    <td>{r.failures}</td>
                                                </tr>
                                            ))}
                                        </tbody>
                                    </table>
                                </div>
                            )}

                            <div className="vs-hist-toolbar">
                                <input
                                    className="vs-hist-input"
                                    placeholder="Filter by region hint, grade (S/A/B...), or state..."
                                    value={historyQuery}
                                    onChange={e => setHistoryQuery(e.target.value)}
                                />
                                <button
                                    className={`vs-filter-chip ${issuesOnly ? "active" : ""}`}
                                    onClick={() => setIssuesOnly(v => !v)}
                                >
                                    Issues Only
                                </button>
                                {netHistory.length > 0 && (
                                    <>
                                        <button className="vs-btn-xs" onClick={handleExportHistory}>
                                            {exportedHist ? "Exported!" : "Export JSON"}
                                        </button>
                                        <button className="vs-btn-xs" onClick={() => void clearNetworkHistory()}>
                                            Clear History
                                        </button>
                                    </>
                                )}
                            </div>

                            <div className="vs-privacy-note">
                                Summaries omit dynamic voice endpoint hostnames, IPv4/IPv6 addresses, PTR/CNAME records, and connection secrets.
                            </div>

                            {filteredHistory.length === 0 ? (
                                <div className="vs-empty">
                                    <div className="vs-empty-title">{netHistory.length === 0 ? "No network summaries yet" : "No matching summaries"}</div>
                                    <div style={{ fontSize: 12.5 }}>
                                        {netHistory.length === 0
                                            ? "When you disconnect from a voice call, a sanitized diagnostic summary with percentiles and a mini RTT sparkline will appear here."
                                            : "Try clearing the filter or disabling Issues Only."}
                                    </div>
                                </div>
                            ) : filteredHistory.map(h => {
                                const hTone = h.qualityGrade === "S" || h.qualityGrade === "A" || h.qualityGrade === "B"
                                    ? "ok"
                                    : h.qualityGrade === "F" ? "error" : (h.qualityGrade === "—" ? "" : "warn");
                                return (
                                    <div key={h.id} className="vs-history-card">
                                        <div className="vs-history-head">
                                            <div className="vs-section-title">
                                                <span className={`vs-grade-badge sm ${hTone}`}>{h.qualityGrade}</span>
                                                <span>{formatClock(h.startedAt)} → {formatClock(h.endedAt)} · {formatDurationShort(h.durationMs)}</span>
                                                {h.regionHint && <span className="vs-live-tag">{h.regionHint}</span>}
                                                {h.geoLabel && <span className="vs-filter-chip">{h.geoLabel}</span>}
                                                {h.mosAvg !== null && <span className="vs-history-meta">MOS {h.mosAvg}</span>}
                                            </div>
                                            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                                                {h.rttSparkline?.length >= 2 && (
                                                    <Sparkline samples={h.rttSparkline} stroke="#a78bfa" gradId={`vsHist-${h.id}`} mini />
                                                )}
                                                <div className="vs-history-meta">{formatDate(h.startedAt)} · {h.finalState}</div>
                                            </div>
                                        </div>
                                        <div className="vs-net-grid">
                                            <div className="vs-net-card">
                                                <div className="vs-net-label">DNS / Handshake</div>
                                                <div className="vs-net-value">{h.dnsStatus} · {h.dnsLookupMs !== null ? `${h.dnsLookupMs} ms` : "—"}</div>
                                                <div className="vs-net-sub">A:{h.ipv4Count} AAAA:{h.ipv6Count}{h.hadCname ? " · CNAME" : ""}{h.connectLatencyMs !== null ? ` · ${h.connectLatencyMs}ms` : ""}</div>
                                            </div>
                                            <div className="vs-net-card">
                                                <div className="vs-net-label">RTT (Min / p50 / p95 / Max)</div>
                                                <div className="vs-net-value">
                                                    {h.minRttMs ?? "—"} / {h.p50RttMs ?? "—"} / {h.p95RttMs ?? "—"} / {h.maxRttMs ?? "—"}
                                                </div>
                                                <div className="vs-net-sub">avg {h.avgRttMs ?? "—"} ms · σ {h.rttStdDevMs ?? "—"} ms</div>
                                            </div>
                                            <div className="vs-net-card">
                                                <div className="vs-net-label">Jitter / Max Loss</div>
                                                <div className="vs-net-value">
                                                    {h.avgJitterMs !== null ? `${h.avgJitterMs} ms` : "—"} / {h.maxPacketLossPct !== null ? `${h.maxPacketLossPct}%` : "—"}
                                                </div>
                                                <div className="vs-net-sub">{h.codec ? `${h.codec} · ` : ""}{h.hadMediaStats ? "Media captured" : "No media stats"}</div>
                                            </div>
                                            <div className="vs-net-card">
                                                <div className="vs-net-label">Stability / Events</div>
                                                <div className="vs-net-value">{h.stabilityScore}% · {h.reconnectCount}R / {h.failureCount}F</div>
                                                <div className="vs-net-sub">{h.eventCount} events · {h.endpointChanges} host shifts</div>
                                            </div>
                                        </div>
                                    </div>
                                );
                            })}
                        </>
                    )}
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
        void startNetworkMonitor();
        FluxDispatcher.subscribe("VOICE_STATE_UPDATES", handleVoiceStateUpdates);
        FluxDispatcher.subscribe("CONNECTION_OPEN", scanAllGuilds);
    },

    stop() {
        FluxDispatcher.unsubscribe("VOICE_STATE_UPDATES", handleVoiceStateUpdates);
        FluxDispatcher.unsubscribe("CONNECTION_OPEN", scanAllGuilds);
        stopNetworkMonitor();
        if (persistTimer) {
            clearTimeout(persistTimer);
            persistTimer = null;
        }
        flushPersist();
    },
});
