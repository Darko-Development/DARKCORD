/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { DataStore } from "@api/index";
import { PluginNative } from "@utils/types";
import { findByPropsLazy } from "@webpack";
import { FluxDispatcher, SelectedChannelStore } from "@webpack/common";
import type { VoiceDnsResult, VoiceGeoResult, VoiceTcpProbeResult } from "./native";

const Native = VencordNative?.pluginHelpers?.VoiceSessions as PluginNative<typeof import("./native")> | undefined;

const RTCConnectionStore = findByPropsLazy("getMediaSessionId", "getRTCConnectionId");
const MediaEngineStore = findByPropsLazy("getMediaEngine");

const NET_HISTORY_STORE_KEY = "VoiceSessions_netHistory_v1";
const MAX_NET_HISTORY = 150;
const MAX_DIAG_EVENTS = 150;
const MAX_METRIC_SAMPLES = 180;
const MAX_STATE_TIMELINE = 40;
const STATS_POLL_INTERVAL_MS = 2000;

export type ConnectionStateKind =
    | "DISCONNECTED"
    | "AWAITING_ENDPOINT"
    | "AUTHENTICATING"
    | "CONNECTING"
    | "RTC_CONNECTING"
    | "ICE_CHECKING"
    | "RTC_CONNECTED"
    | "RTC_DISCONNECTED"
    | "NO_ROUTE"
    | (string & {});

export type QualityGrade = "S" | "A" | "B" | "C" | "D" | "F" | "—";

export interface MediaStatsSnapshot {
    rttMs: number | null;
    jitterMs: number | null;
    packetLossPct: number | null;
    packetsSent: number | null;
    packetsReceived: number | null;
    packetsLost: number | null;
    bytesSent: number | null;
    bytesReceived: number | null;
    bitrateKbps: number | null;
    codec: string | null;
    transportProtocol: string | null;
    source: string;
    collectedAt: number;
}

export interface DiagnosticEvent {
    id: string;
    ts: number;
    kind: "endpoint" | "state" | "dns" | "reconnect" | "failure" | "stats" | "disconnect";
    message: string;
    detail?: string;
}

export interface StateTimelineEntry {
    state: ConnectionStateKind;
    enteredAt: number;
    durationMs: number | null;
}

export interface DnsDiff {
    addedV4: string[];
    removedV4: string[];
    addedV6: string[];
    removedV6: string[];
    at: number;
}

export interface PercentileStats {
    min: number | null;
    avg: number | null;
    p50: number | null;
    p95: number | null;
    p99: number | null;
    max: number | null;
    stdDev: number | null;
}

export interface QualitySummary {
    mos: number | null;
    grade: QualityGrade;
    label: string;
    tone: "ok" | "warn" | "error" | "";
    stabilityScore: number;
}

export interface LiveNetworkState {
    guildId: string | null;
    channelId: string | null;
    hostname: string | null;
    regionHint: string | null;
    connectionState: ConnectionStateKind;
    connectedAt: number | null;
    sessionStartedAt: number | null;
    connectLatencyMs: number | null;
    lastStateAt: number | null;
    endpointChanges: number;
    reconnectCount: number;
    failureCount: number;
    lastFailure: string | null;
    dns: VoiceDnsResult | null;
    dnsRefreshing: boolean;
    dnsError: string | null;
    dnsRefreshCount: number;
    lastDnsDiff: DnsDiff | null;
    geo: VoiceGeoResult | null;
    geoRefreshing: boolean;
    geoError: string | null;
    tcpProbe: VoiceTcpProbeResult | null;
    tcpProbing: boolean;
    tcpProbeHistory: number[];
    latestStats: MediaStatsSnapshot | null;
    statsAvailable: boolean;
    statsSampleCount: number;
    rttSamples: number[];
    jitterSamples: number[];
    lossSamples: number[];
    bitrateSamples: number[];
    mosSamples: number[];
    stateTimeline: StateTimelineEntry[];
    events: DiagnosticEvent[];
}

/**
 * Sanitized summary stored in Network History.
 * Deliberately excludes dynamic voice endpoint hostnames, IPv4/IPv6 addresses,
 * PTR records, CNAME targets, and connection tokens/secrets.
 */
export interface NetworkHistorySummary {
    id: string;
    startedAt: number;
    endedAt: number;
    durationMs: number;
    regionHint: string | null;
    geoLabel?: string | null;
    connectLatencyMs: number | null;
    dnsStatus: "resolved" | "partial" | "error" | "none";
    dnsLookupMs: number | null;
    ipv4Count: number;
    ipv6Count: number;
    hadCname: boolean;
    endpointChanges: number;
    avgRttMs: number | null;
    minRttMs: number | null;
    p50RttMs: number | null;
    p95RttMs: number | null;
    p99RttMs: number | null;
    maxRttMs: number | null;
    rttStdDevMs: number | null;
    avgJitterMs: number | null;
    maxJitterMs: number | null;
    avgPacketLossPct: number | null;
    maxPacketLossPct: number | null;
    packetsSent: number | null;
    packetsReceived: number | null;
    packetsLost: number | null;
    bytesSent: number | null;
    bytesReceived: number | null;
    avgBitrateKbps: number | null;
    codec: string | null;
    mosAvg: number | null;
    qualityGrade: QualityGrade;
    stabilityScore: number;
    reconnectCount: number;
    failureCount: number;
    eventCount: number;
    finalState: string;
    hadMediaStats: boolean;
    rttSparkline: number[];
}

export interface RegionAggregate {
    regionHint: string;
    calls: number;
    avgRttMs: number | null;
    avgMos: number | null;
    reconnects: number;
    failures: number;
    totalDurationMs: number;
}

export interface HistoryAggregates {
    totalCalls: number;
    totalDurationMs: number;
    avgRttMs: number | null;
    avgMos: number | null;
    avgConnectLatencyMs: number | null;
    dnsSuccessRatePct: number | null;
    totalReconnects: number;
    totalFailures: number;
    byRegion: RegionAggregate[];
}

function createEmptyLiveState(): LiveNetworkState {
    return {
        guildId: null,
        channelId: null,
        hostname: null,
        regionHint: null,
        connectionState: "DISCONNECTED",
        connectedAt: null,
        sessionStartedAt: null,
        connectLatencyMs: null,
        lastStateAt: null,
        endpointChanges: 0,
        reconnectCount: 0,
        failureCount: 0,
        lastFailure: null,
        dns: null,
        dnsRefreshing: false,
        dnsError: null,
        dnsRefreshCount: 0,
        lastDnsDiff: null,
        geo: null,
        geoRefreshing: false,
        geoError: null,
        tcpProbe: null,
        tcpProbing: false,
        tcpProbeHistory: [],
        latestStats: null,
        statsAvailable: false,
        statsSampleCount: 0,
        rttSamples: [],
        jitterSamples: [],
        lossSamples: [],
        bitrateSamples: [],
        mosSamples: [],
        stateTimeline: [],
        events: [],
    };
}

let liveState: LiveNetworkState = createEmptyLiveState();
let networkHistory: NetworkHistorySummary[] = [];
let statsTimer: ReturnType<typeof setInterval> | null = null;
let eventSeq = 0;
let dnsRequestSeq = 0;
const netListeners = new Set<() => void>();
let lastKnownChannelId: string | null = null;
let hadConnectedOnce = false;

function notify() {
    for (const fn of netListeners) {
        try { fn(); } catch {}
    }
}

export function subscribeNetwork(listener: () => void): () => void {
    netListeners.add(listener);
    return () => {
        netListeners.delete(listener);
    };
}

export function getLiveNetworkState(): LiveNetworkState {
    return liveState;
}

export function getNetworkHistory(): NetworkHistorySummary[] {
    return networkHistory;
}

function round1(n: number): number {
    return Math.round(n * 10) / 10;
}

function round2(n: number): number {
    return Math.round(n * 100) / 100;
}

function percentile(sorted: number[], p: number): number | null {
    if (!sorted.length) return null;
    const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1));
    return round1(sorted[idx]);
}

export function computePercentiles(samples: number[]): PercentileStats {
    if (!samples.length) {
        return { min: null, avg: null, p50: null, p95: null, p99: null, max: null, stdDev: null };
    }
    const sorted = [...samples].sort((a, b) => a - b);
    const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
    const variance = samples.reduce((acc, v) => acc + (v - mean) ** 2, 0) / samples.length;
    return {
        min: round1(sorted[0]),
        avg: round1(mean),
        p50: percentile(sorted, 50),
        p95: percentile(sorted, 95),
        p99: percentile(sorted, 99),
        max: round1(sorted[sorted.length - 1]),
        stdDev: round1(Math.sqrt(variance)),
    };
}

/**
 * Standard simplified ITU-T G.107 E-model MOS estimate (1.0 – 4.5)
 * from RTT (one-way effective delay), jitter, and packet loss percentage.
 */
export function estimateMos(rttMs: number | null, jitterMs: number | null, packetLossPct: number | null): number | null {
    if (rttMs === null) return null;
    const effectiveLatency = rttMs / 2 + (jitterMs ?? 0) * 2 + 10;
    let r = effectiveLatency < 160
        ? 93.2 - effectiveLatency / 40
        : 93.2 - (effectiveLatency - 120) / 10;
    r -= (packetLossPct ?? 0) * 2.5;
    r = Math.max(0, Math.min(100, r));
    if (r <= 0) return 1.0;
    if (r >= 100) return 4.5;
    const mos = 1 + 0.035 * r + 0.000007 * r * (r - 60) * (100 - r);
    return round2(Math.max(1.0, Math.min(4.5, mos)));
}

export function computeQualitySummary(state: LiveNetworkState = liveState): QualitySummary {
    const rttStats = computePercentiles(state.rttSamples);
    const lossStats = computePercentiles(state.lossSamples);
    const jitterStats = computePercentiles(state.jitterSamples);
    const mos = estimateMos(
        state.latestStats?.rttMs ?? rttStats.avg,
        state.latestStats?.jitterMs ?? jitterStats.avg,
        state.latestStats?.packetLossPct ?? lossStats.avg
    );

    // Stability score starts at 100 and penalizes reconnects, failures, DNS errors, jitter spikes, and packet loss.
    let stability = 100;
    stability -= state.reconnectCount * 15;
    stability -= state.failureCount * 20;
    if (state.dns?.status === "error" || state.dnsError) stability -= 25;
    else if (state.dns?.status === "partial") stability -= 6;
    if (lossStats.max !== null) stability -= Math.min(35, lossStats.max * 4);
    if (rttStats.stdDev !== null && rttStats.stdDev > 15) stability -= Math.min(20, (rttStats.stdDev - 15) * 0.6);
    stability = Math.max(0, Math.min(100, Math.round(stability)));

    if (mos === null) {
        if (state.connectionState === "DISCONNECTED") {
            return { mos: null, grade: "—", label: "Idle", tone: "", stabilityScore: 100 };
        }
        if (state.failureCount > 0 || state.dns?.status === "error" || state.dnsError) {
            return { mos: null, grade: "D", label: "Degraded", tone: "error", stabilityScore: stability };
        }
        return { mos: null, grade: "—", label: "Collecting", tone: "warn", stabilityScore: stability };
    }

    if (mos >= 4.2 && stability >= 90) return { mos, grade: "S", label: "Pristine", tone: "ok", stabilityScore: stability };
    if (mos >= 4.0) return { mos, grade: "A", label: "Excellent", tone: "ok", stabilityScore: stability };
    if (mos >= 3.6) return { mos, grade: "B", label: "Good", tone: "ok", stabilityScore: stability };
    if (mos >= 3.1) return { mos, grade: "C", label: "Fair", tone: "warn", stabilityScore: stability };
    if (mos >= 2.6) return { mos, grade: "D", label: "Degraded", tone: "warn", stabilityScore: stability };
    return { mos, grade: "F", label: "Poor", tone: "error", stabilityScore: stability };
}

function downsample(samples: number[], maxPoints = 24): number[] {
    if (samples.length <= maxPoints) return samples.map(round1);
    const step = (samples.length - 1) / (maxPoints - 1);
    const out: number[] = [];
    for (let i = 0; i < maxPoints; i++) {
        out.push(round1(samples[Math.round(i * step)]));
    }
    return out;
}

function pushBounded(arr: number[], value: number) {
    arr.push(value);
    if (arr.length > MAX_METRIC_SAMPLES) {
        arr.splice(0, arr.length - MAX_METRIC_SAMPLES);
    }
}

function pushEvent(kind: DiagnosticEvent["kind"], message: string, detail?: string) {
    eventSeq += 1;
    const entry: DiagnosticEvent = {
        id: `${Date.now()}-${eventSeq}`,
        ts: Date.now(),
        kind,
        message,
        detail,
    };
    liveState.events = [entry, ...liveState.events].slice(0, MAX_DIAG_EVENTS);
}

function recordStateTransition(nextState: ConnectionStateKind, now: number) {
    const timeline = liveState.stateTimeline;
    if (timeline.length > 0) {
        const last = timeline[timeline.length - 1];
        if (last.state === nextState) return;
        if (last.durationMs === null) {
            last.durationMs = Math.max(0, now - last.enteredAt);
        }
    }
    liveState.stateTimeline = [...timeline, { state: nextState, enteredAt: now, durationMs: null }].slice(-MAX_STATE_TIMELINE);
}

function extractHostname(endpoint: string | null | undefined): string | null {
    if (!endpoint || typeof endpoint !== "string") return null;
    let host = endpoint.trim().toLowerCase();
    if (!host) return null;
    host = host.replace(/^wss?:\/\//, "").replace(/^https?:\/\//, "");
    const slashIdx = host.indexOf("/");
    if (slashIdx !== -1) host = host.slice(0, slashIdx);
    const colonIdx = host.indexOf(":");
    if (colonIdx !== -1 && !host.startsWith("[")) host = host.slice(0, colonIdx);
    host = host.replace(/\.+$/, "");
    return host || null;
}

function extractRegionHint(hostname: string | null): string | null {
    if (!hostname) return null;
    const firstLabel = hostname.split(".")[0] ?? "";
    if (!firstLabel) return null;
    const popMatch = firstLabel.match(/^c-([a-z]{3})\d*/);
    if (popMatch?.[1]) return popMatch[1];
    const regionMatch = firstLabel.match(/^([a-z]+(?:-[a-z]+)?)\d*$/);
    if (regionMatch?.[1]) return regionMatch[1];
    return firstLabel.slice(0, 12);
}

function computeDnsDiff(prev: VoiceDnsResult | null, next: VoiceDnsResult): DnsDiff | null {
    if (!prev || prev.hostname !== next.hostname) return null;
    const p4 = new Set(prev.ipv4);
    const n4 = new Set(next.ipv4);
    const p6 = new Set(prev.ipv6);
    const n6 = new Set(next.ipv6);
    const addedV4 = next.ipv4.filter(ip => !p4.has(ip));
    const removedV4 = prev.ipv4.filter(ip => !n4.has(ip));
    const addedV6 = next.ipv6.filter(ip => !p6.has(ip));
    const removedV6 = prev.ipv6.filter(ip => !n6.has(ip));
    if (!addedV4.length && !removedV4.length && !addedV6.length && !removedV6.length) return null;
    return { addedV4, removedV4, addedV6, removedV6, at: Date.now() };
}

function saveNetworkHistory() {
    DataStore.set(NET_HISTORY_STORE_KEY, networkHistory).catch(() => {});
}

export async function clearNetworkHistory() {
    networkHistory = [];
    saveNetworkHistory();
    notify();
}

export function computeHistoryAggregates(items: NetworkHistorySummary[] = networkHistory): HistoryAggregates {
    if (!items.length) {
        return {
            totalCalls: 0,
            totalDurationMs: 0,
            avgRttMs: null,
            avgMos: null,
            avgConnectLatencyMs: null,
            dnsSuccessRatePct: null,
            totalReconnects: 0,
            totalFailures: 0,
            byRegion: [],
        };
    }

    const totalDurationMs = items.reduce((s, h) => s + h.durationMs, 0);
    const rtts = items.map(h => h.avgRttMs).filter((v): v is number => v !== null);
    const moss = items.map(h => h.mosAvg).filter((v): v is number => v !== null);
    const latencies = items.map(h => h.connectLatencyMs).filter((v): v is number => v !== null);
    const dnsWithAttempt = items.filter(h => h.dnsStatus !== "none");
    const dnsOk = dnsWithAttempt.filter(h => h.dnsStatus === "resolved" || h.dnsStatus === "partial").length;

    const regionMap = new Map<string, {
        calls: number;
        rtts: number[];
        moss: number[];
        reconnects: number;
        failures: number;
        durationMs: number;
    }>();

    for (const h of items) {
        const key = h.regionHint || "unknown";
        let r = regionMap.get(key);
        if (!r) {
            r = { calls: 0, rtts: [], moss: [], reconnects: 0, failures: 0, durationMs: 0 };
            regionMap.set(key, r);
        }
        r.calls += 1;
        if (h.avgRttMs !== null) r.rtts.push(h.avgRttMs);
        if (h.mosAvg !== null) r.moss.push(h.mosAvg);
        r.reconnects += h.reconnectCount;
        r.failures += h.failureCount;
        r.durationMs += h.durationMs;
    }

    const byRegion: RegionAggregate[] = Array.from(regionMap.entries())
        .map(([regionHint, r]) => ({
            regionHint,
            calls: r.calls,
            avgRttMs: r.rtts.length ? round1(r.rtts.reduce((a, b) => a + b, 0) / r.rtts.length) : null,
            avgMos: r.moss.length ? round2(r.moss.reduce((a, b) => a + b, 0) / r.moss.length) : null,
            reconnects: r.reconnects,
            failures: r.failures,
            totalDurationMs: r.durationMs,
        }))
        .sort((a, b) => b.calls - a.calls || (a.avgRttMs ?? 9999) - (b.avgRttMs ?? 9999));

    return {
        totalCalls: items.length,
        totalDurationMs,
        avgRttMs: rtts.length ? round1(rtts.reduce((a, b) => a + b, 0) / rtts.length) : null,
        avgMos: moss.length ? round2(moss.reduce((a, b) => a + b, 0) / moss.length) : null,
        avgConnectLatencyMs: latencies.length ? round1(latencies.reduce((a, b) => a + b, 0) / latencies.length) : null,
        dnsSuccessRatePct: dnsWithAttempt.length ? round1((dnsOk / dnsWithAttempt.length) * 100) : null,
        totalReconnects: items.reduce((s, h) => s + h.reconnectCount, 0),
        totalFailures: items.reduce((s, h) => s + h.failureCount, 0),
        byRegion,
    };
}

function finalizeAndClear(reason: string) {
    const now = Date.now();
    const hadSessionData = Boolean(
        liveState.sessionStartedAt ||
        liveState.connectedAt ||
        liveState.hostname ||
        liveState.reconnectCount > 0 ||
        liveState.failureCount > 0
    );

    if (hadSessionData) {
        const startedAt = liveState.sessionStartedAt ?? liveState.connectedAt ?? now;
        const rttStats = computePercentiles(liveState.rttSamples);
        const jitterStats = computePercentiles(liveState.jitterSamples);
        const lossStats = computePercentiles(liveState.lossSamples);
        const bitrateStats = computePercentiles(liveState.bitrateSamples);
        const quality = computeQualitySummary(liveState);
        const mosAvg = liveState.mosSamples.length
            ? round2(liveState.mosSamples.reduce((a, b) => a + b, 0) / liveState.mosSamples.length)
            : quality.mos;

        const summary: NetworkHistorySummary = {
            id: `nh-${startedAt}-${Math.floor(Math.random() * 1e6)}`,
            startedAt,
            endedAt: now,
            durationMs: Math.max(0, now - startedAt),
            regionHint: liveState.regionHint,
            geoLabel: liveState.geo?.status === "resolved"
                ? [liveState.geo.countryCode, liveState.geo.city].filter(Boolean).join(" · ") || null
                : null,
            connectLatencyMs: liveState.connectLatencyMs,
            dnsStatus: liveState.dns?.status ?? (liveState.dnsError ? "error" : "none"),
            dnsLookupMs: liveState.dns?.lookupMs ?? null,
            ipv4Count: liveState.dns?.ipv4?.length ?? 0,
            ipv6Count: liveState.dns?.ipv6?.length ?? 0,
            hadCname: Boolean(liveState.dns?.cnameChain?.length),
            endpointChanges: liveState.endpointChanges,
            avgRttMs: rttStats.avg,
            minRttMs: rttStats.min,
            p50RttMs: rttStats.p50,
            p95RttMs: rttStats.p95,
            p99RttMs: rttStats.p99,
            maxRttMs: rttStats.max,
            rttStdDevMs: rttStats.stdDev,
            avgJitterMs: jitterStats.avg,
            maxJitterMs: jitterStats.max,
            avgPacketLossPct: lossStats.avg,
            maxPacketLossPct: lossStats.max,
            packetsSent: liveState.latestStats?.packetsSent ?? null,
            packetsReceived: liveState.latestStats?.packetsReceived ?? null,
            packetsLost: liveState.latestStats?.packetsLost ?? null,
            bytesSent: liveState.latestStats?.bytesSent ?? null,
            bytesReceived: liveState.latestStats?.bytesReceived ?? null,
            avgBitrateKbps: bitrateStats.avg,
            codec: liveState.latestStats?.codec ?? null,
            mosAvg,
            qualityGrade: quality.grade,
            stabilityScore: quality.stabilityScore,
            reconnectCount: liveState.reconnectCount,
            failureCount: liveState.failureCount,
            eventCount: liveState.events.length,
            finalState: reason,
            hadMediaStats: liveState.statsSampleCount > 0,
            rttSparkline: downsample(liveState.rttSamples, 24),
        };
        networkHistory = [summary, ...networkHistory].slice(0, MAX_NET_HISTORY);
        saveNetworkHistory();
    }

    stopStatsPolling();
    hadConnectedOnce = false;
    dnsRequestSeq += 1;
    liveState = createEmptyLiveState();
    notify();
}

export async function refreshVoiceDns(manual = false) {
    const host = liveState.hostname;
    if (!host) return;

    const reqId = ++dnsRequestSeq;
    const previousDns = liveState.dns;
    liveState.dnsRefreshing = true;
    liveState.dnsError = null;
    if (manual) {
        pushEvent("dns", `Manual DNS refresh started for ${host}`);
    }
    notify();

    if (!Native?.resolveVoiceDns) {
        if (reqId !== dnsRequestSeq) return;
        liveState.dnsRefreshing = false;
        liveState.dnsError = "Native DNS helper unavailable in this environment";
        pushEvent("dns", "DNS lookup unavailable", liveState.dnsError);
        notify();
        return;
    }

    try {
        const result = await Native.resolveVoiceDns(host);
        if (reqId !== dnsRequestSeq || liveState.hostname !== host) return;

        const diff = computeDnsDiff(previousDns, result);
        if (diff) {
            liveState.lastDnsDiff = diff;
            pushEvent(
                "dns",
                "DNS records changed",
                `+v4:${diff.addedV4.length} -v4:${diff.removedV4.length} +v6:${diff.addedV6.length} -v6:${diff.removedV6.length}`
            );
        }

        liveState.dns = result;
        liveState.dnsRefreshing = false;
        liveState.dnsRefreshCount += 1;
        liveState.dnsError = result.status === "error" ? (result.ipv4Error ?? result.ipv6Error ?? "Resolution failed") : null;
        pushEvent(
            "dns",
            `DNS ${result.status} in ${result.lookupMs} ms (${result.ipv4.length} A, ${result.ipv6.length} AAAA${result.cnameChain.length ? `, ${result.cnameChain.length} CNAME` : ""})`,
            result.hostname
        );
        notify();

        const primaryIp = result.ipv4[0] ?? result.ipv6[0] ?? null;
        if (primaryIp) {
            if (liveState.geo?.ip !== primaryIp || manual) {
                void refreshVoiceGeo(manual, primaryIp);
            }
            if (liveState.tcpProbe?.ip !== primaryIp || manual) {
                void runTcpProbe(manual, primaryIp);
            }
        }
    } catch (err) {
        if (reqId !== dnsRequestSeq) return;
        const msg = err instanceof Error ? err.message : String(err);
        liveState.dnsRefreshing = false;
        liveState.dnsError = msg;
        pushEvent("failure", "DNS resolution failed", msg);
        notify();
    }
}

export async function refreshVoiceGeo(manual = false, ipOverride?: string) {
    const targetIp = ipOverride ?? liveState.dns?.ipv4?.[0] ?? liveState.dns?.ipv6?.[0] ?? null;
    if (!targetIp) return;
    if (!Native?.lookupVoiceGeo) {
        liveState.geoError = "Native geo lookup helper unavailable";
        notify();
        return;
    }
    const reqHost = liveState.hostname;
    liveState.geoRefreshing = true;
    liveState.geoError = null;
    notify();
    try {
        const res = await Native.lookupVoiceGeo(targetIp);
        if (liveState.hostname !== reqHost) return;
        liveState.geo = res;
        liveState.geoRefreshing = false;
        liveState.geoError = res.status === "error" ? (res.error ?? "Geo lookup failed") : null;
        if (res.status === "resolved") {
            const loc = [res.city, res.region, res.countryCode].filter(Boolean).join(", ");
            pushEvent("dns", `Geo resolved: ${loc || res.country || "unknown"} (${res.lookupMs} ms)`, res.asn ?? res.provider);
        } else if (manual) {
            pushEvent("failure", "Geo lookup failed", res.error);
        }
        notify();
    } catch (err) {
        if (liveState.hostname !== reqHost) return;
        liveState.geoRefreshing = false;
        liveState.geoError = err instanceof Error ? err.message : String(err);
        notify();
    }
}

export async function runTcpProbe(manual = false, ipOverride?: string) {
    const targetIp = ipOverride ?? liveState.dns?.ipv4?.[0] ?? liveState.dns?.ipv6?.[0] ?? null;
    if (!targetIp) return;
    if (!Native?.probeVoiceTcp) return;
    const reqHost = liveState.hostname;
    liveState.tcpProbing = true;
    notify();
    try {
        const res = await Native.probeVoiceTcp(targetIp, 443);
        if (liveState.hostname !== reqHost) return;
        liveState.tcpProbe = res;
        liveState.tcpProbing = false;
        if (res.ok && res.latencyMs !== null) {
            liveState.tcpProbeHistory = [...liveState.tcpProbeHistory, res.latencyMs].slice(-12);
            if (manual) pushEvent("stats", `TCP :443 probe ${res.latencyMs} ms`, res.ip);
        } else if (manual && res.error) {
            pushEvent("failure", "TCP :443 probe failed", res.error);
        }
        notify();
    } catch {
        if (liveState.hostname !== reqHost) return;
        liveState.tcpProbing = false;
        notify();
    }
}

function asFiniteNumber(value: unknown): number | null {
    return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function asNonEmptyString(value: unknown): string | null {
    return typeof value === "string" && value.trim() ? value.trim() : null;
}

function parseMediaStatsObject(raw: any, source: string): MediaStatsSnapshot | null {
    if (!raw || typeof raw !== "object") return null;

    const transport = raw.transport ?? raw.rtp?.transport ?? null;
    const outbound = Array.isArray(raw.rtp?.outbound) ? raw.rtp.outbound[0] : (raw.outbound ?? null);
    const inboundList = Array.isArray(raw.rtp?.inbound)
        ? raw.rtp.inbound
        : (raw.rtp?.inbound && typeof raw.rtp.inbound === "object" ? Object.values(raw.rtp.inbound).flat() : []);
    const inbound = Array.isArray(inboundList) ? inboundList[0] : null;

    const rttMs =
        asFiniteNumber(transport?.ping) ??
        asFiniteNumber(raw.ping) ??
        asFiniteNumber(raw.rtt) ??
        (asFiniteNumber(outbound?.roundTripTime) !== null ? outbound.roundTripTime * 1000 : null);

    const jitterRaw =
        asFiniteNumber(inbound?.jitter) ??
        asFiniteNumber(outbound?.jitter) ??
        asFiniteNumber(raw.jitter);
    const jitterMs = jitterRaw !== null ? (jitterRaw > 0 && jitterRaw < 1 ? round1(jitterRaw * 1000) : round1(jitterRaw)) : null;

    const packetsSent = asFiniteNumber(outbound?.packetsSent) ?? asFiniteNumber(transport?.packetsSent) ?? asFiniteNumber(raw.packetsSent);
    const packetsReceived = asFiniteNumber(inbound?.packetsReceived) ?? asFiniteNumber(transport?.packetsReceived) ?? asFiniteNumber(raw.packetsReceived);
    const packetsLost = asFiniteNumber(inbound?.packetsLost) ?? asFiniteNumber(outbound?.packetsLost) ?? asFiniteNumber(raw.packetsLost);
    const bytesSent = asFiniteNumber(outbound?.bytesSent) ?? asFiniteNumber(transport?.bytesSent) ?? asFiniteNumber(raw.bytesSent);
    const bytesReceived = asFiniteNumber(inbound?.bytesReceived) ?? asFiniteNumber(transport?.bytesReceived) ?? asFiniteNumber(raw.bytesReceived);
    const bitrateBps = asFiniteNumber(outbound?.audioBitrate) ?? asFiniteNumber(outbound?.bitrate) ?? asFiniteNumber(transport?.availableOutgoingBitrate);
    const codec = asNonEmptyString(outbound?.codec?.name) ?? asNonEmptyString(inbound?.codec?.name) ?? asNonEmptyString(raw.codec);
    const transportProtocol = asNonEmptyString(transport?.protocol) ?? asNonEmptyString(transport?.encryptionMode) ?? asNonEmptyString(raw.protocol);

    let packetLossPct: number | null = asFiniteNumber(inbound?.packetLoss) ?? asFiniteNumber(outbound?.packetLoss) ?? asFiniteNumber(raw.packetLoss);
    if (packetLossPct === null && packetsLost !== null && packetsReceived !== null && packetsLost + packetsReceived > 0) {
        packetLossPct = round1((packetsLost / (packetsLost + packetsReceived)) * 100);
    } else if (packetLossPct !== null && packetLossPct >= 0 && packetLossPct <= 1 && (packetsLost ?? 0) > 0) {
        packetLossPct = round1(packetLossPct * 100);
    } else if (packetLossPct !== null) {
        packetLossPct = round1(packetLossPct);
    }

    const hasAny =
        rttMs !== null ||
        jitterMs !== null ||
        packetLossPct !== null ||
        packetsSent !== null ||
        packetsReceived !== null ||
        packetsLost !== null ||
        bytesSent !== null ||
        bytesReceived !== null;

    if (!hasAny) return null;

    return {
        rttMs: rttMs !== null ? round1(rttMs) : null,
        jitterMs,
        packetLossPct,
        packetsSent,
        packetsReceived,
        packetsLost,
        bytesSent,
        bytesReceived,
        bitrateKbps: bitrateBps !== null ? Math.round(bitrateBps / 1000) : null,
        codec,
        transportProtocol,
        source,
        collectedAt: Date.now(),
    };
}

function recordMediaSnapshot(snap: MediaStatsSnapshot) {
    liveState.latestStats = snap;
    liveState.statsAvailable = true;
    liveState.statsSampleCount += 1;
    if (snap.rttMs !== null) pushBounded(liveState.rttSamples, snap.rttMs);
    if (snap.jitterMs !== null) pushBounded(liveState.jitterSamples, snap.jitterMs);
    if (snap.packetLossPct !== null) pushBounded(liveState.lossSamples, snap.packetLossPct);
    if (snap.bitrateKbps !== null) pushBounded(liveState.bitrateSamples, snap.bitrateKbps);
    const mos = estimateMos(snap.rttMs, snap.jitterMs, snap.packetLossPct);
    if (mos !== null) pushBounded(liveState.mosSamples, mos);
    notify();
}

async function pollMediaStats() {
    if (liveState.connectionState === "DISCONNECTED") return;

    try {
        const currentChannelId = SelectedChannelStore?.getVoiceChannelId?.() ?? null;
        if (!currentChannelId) {
            finalizeAndClear("DISCONNECTED");
            return;
        }
        lastKnownChannelId = currentChannelId;

        const rtcConn = RTCConnectionStore?.getRTCConnection?.();
        if (rtcConn && typeof rtcConn.getStats === "function") {
            const raw = await Promise.resolve(rtcConn.getStats());
            const parsed = parseMediaStatsObject(raw, "RTCConnection.getStats");
            if (parsed) {
                recordMediaSnapshot(parsed);
                return;
            }
        }

        const mediaEngine = MediaEngineStore?.getMediaEngine?.();
        const connections = mediaEngine?.connections;
        if (connections && typeof connections.values === "function") {
            for (const conn of connections.values()) {
                if (conn && typeof conn.getStats === "function") {
                    const raw = await Promise.resolve(conn.getStats());
                    const parsed = parseMediaStatsObject(raw, "MediaEngine.getStats");
                    if (parsed) {
                        recordMediaSnapshot(parsed);
                        return;
                    }
                }
            }
        }

        const ping =
            asFiniteNumber(RTCConnectionStore?.getLastPing?.()) ??
            asFiniteNumber(RTCConnectionStore?.getPing?.()) ??
            asFiniteNumber(rtcConn?.getLastPing?.());
        if (ping !== null) {
            recordMediaSnapshot({
                rttMs: round1(ping),
                jitterMs: null,
                packetLossPct: null,
                packetsSent: null,
                packetsReceived: null,
                packetsLost: null,
                bytesSent: null,
                bytesReceived: null,
                bitrateKbps: null,
                codec: null,
                transportProtocol: null,
                source: "RTCConnectionStore.ping",
                collectedAt: Date.now(),
            });
        }
    } catch {}
}

function startStatsPolling() {
    if (statsTimer) return;
    void pollMediaStats();
    statsTimer = setInterval(() => {
        void pollMediaStats();
    }, STATS_POLL_INTERVAL_MS);
}

function stopStatsPolling() {
    if (statsTimer) {
        clearInterval(statsTimer);
        statsTimer = null;
    }
}

function handleVoiceServerUpdate(payload: {
    guildId?: string | null;
    channelId?: string | null;
    endpoint?: string | null;
    token?: string | null;
}) {
    // Deliberately ignore payload.token — never store, display, or log connection secrets.
    const hostname = extractHostname(payload?.endpoint);
    if (!hostname) return;

    const currentVcId = SelectedChannelStore?.getVoiceChannelId?.() ?? null;
    const channelId = payload?.channelId ?? currentVcId ?? liveState.channelId;
    const guildId = payload?.guildId ?? liveState.guildId;
    const now = Date.now();
    const hadPrevHost = Boolean(liveState.hostname);
    const changedHost = liveState.hostname !== hostname;

    if (!liveState.sessionStartedAt) {
        liveState.sessionStartedAt = now;
    }
    if (hadPrevHost && changedHost) {
        liveState.endpointChanges += 1;
    }
    liveState.guildId = guildId ?? null;
    liveState.channelId = channelId ?? null;
    liveState.hostname = hostname;
    liveState.regionHint = extractRegionHint(hostname);
    liveState.dns = changedHost ? null : liveState.dns;
    liveState.lastDnsDiff = changedHost ? null : liveState.lastDnsDiff;
    liveState.dnsError = null;
    if (channelId) lastKnownChannelId = channelId;

    pushEvent(
        "endpoint",
        changedHost ? `Voice endpoint assigned: ${hostname}` : `Voice endpoint updated: ${hostname}`,
        liveState.regionHint ? `Region hint: ${liveState.regionHint}` : undefined
    );

    if (changedHost || !liveState.dns) {
        void refreshVoiceDns(false);
    } else {
        notify();
    }
}

function handleRtcConnectionState(payload: {
    state?: string;
    context?: string;
    guildId?: string | null;
    channelId?: string | null;
    hostname?: string | null;
    error?: string | null;
    message?: string | null;
}) {
    if (payload?.context && payload.context !== "default") return;

    const nextState = (payload?.state ?? "DISCONNECTED") as ConnectionStateKind;
    const prevState = liveState.connectionState;
    const now = Date.now();

    if (nextState === "DISCONNECTED") {
        if (prevState !== "DISCONNECTED" || liveState.hostname) {
            finalizeAndClear("DISCONNECTED");
        }
        return;
    }

    if (!liveState.sessionStartedAt) {
        liveState.sessionStartedAt = now;
    }
    if (payload?.guildId) liveState.guildId = payload.guildId;
    if (payload?.channelId) {
        liveState.channelId = payload.channelId;
        lastKnownChannelId = payload.channelId;
    }

    const payloadHost = extractHostname(payload?.hostname);
    if (payloadHost && payloadHost !== liveState.hostname) {
        if (liveState.hostname) liveState.endpointChanges += 1;
        liveState.hostname = payloadHost;
        liveState.regionHint = extractRegionHint(payloadHost);
        liveState.dns = null;
        liveState.lastDnsDiff = null;
        liveState.dnsError = null;
        void refreshVoiceDns(false);
    }

    liveState.connectionState = nextState;
    liveState.lastStateAt = now;
    recordStateTransition(nextState, now);

    if (nextState === "RTC_CONNECTED") {
        if (hadConnectedOnce && prevState !== "RTC_CONNECTED") {
            liveState.reconnectCount += 1;
            pushEvent("reconnect", `Reconnected (#${liveState.reconnectCount})`, `${prevState} -> ${nextState}`);
        } else if (!liveState.connectedAt) {
            liveState.connectedAt = now;
            if (liveState.sessionStartedAt) {
                liveState.connectLatencyMs = Math.max(0, now - liveState.sessionStartedAt);
            }
            pushEvent(
                "state",
                "Voice RTC connected",
                liveState.connectLatencyMs !== null ? `Handshake ${liveState.connectLatencyMs} ms` : undefined
            );
        }
        hadConnectedOnce = true;
        startStatsPolling();
    } else if (nextState === "NO_ROUTE" || nextState === "RTC_DISCONNECTED") {
        liveState.failureCount += 1;
        const detail = payload?.error ?? payload?.message ?? `State transitioned from ${prevState} to ${nextState}`;
        liveState.lastFailure = `${nextState}: ${detail}`;
        pushEvent("failure", `Connection issue: ${nextState}`, detail);
    } else {
        if (hadConnectedOnce && (nextState === "CONNECTING" || nextState === "RTC_CONNECTING" || nextState === "ICE_CHECKING" || nextState === "AWAITING_ENDPOINT")) {
            pushEvent("reconnect", `Recovering voice connection (${nextState})`, `from ${prevState}`);
        } else if (prevState !== nextState) {
            pushEvent("state", `State: ${nextState}`, `from ${prevState}`);
        }
    }

    notify();
}

export function syncOwnVoiceConnection() {
    const currentChannelId = SelectedChannelStore?.getVoiceChannelId?.() ?? null;
    if (!currentChannelId && (lastKnownChannelId || liveState.hostname || liveState.connectionState !== "DISCONNECTED")) {
        lastKnownChannelId = null;
        finalizeAndClear("DISCONNECTED");
        return;
    }
    if (currentChannelId && lastKnownChannelId && currentChannelId !== lastKnownChannelId) {
        finalizeAndClear("CHANNEL_SWITCH");
        lastKnownChannelId = currentChannelId;
        liveState.channelId = currentChannelId;
        liveState.sessionStartedAt = Date.now();
        notify();
        return;
    }
    if (currentChannelId && !lastKnownChannelId) {
        lastKnownChannelId = currentChannelId;
        if (!liveState.channelId) {
            liveState.channelId = currentChannelId;
            notify();
        }
    }
}

async function writeClipboard(text: string): Promise<boolean> {
    try {
        if (navigator?.clipboard?.writeText) {
            await navigator.clipboard.writeText(text);
            return true;
        }
    } catch {}
    try {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        const ok = document.execCommand("copy");
        document.body.removeChild(ta);
        return ok;
    } catch {
        return false;
    }
}

export function formatNetworkInfo(state: LiveNetworkState = liveState): string {
    const rttStats = computePercentiles(state.rttSamples);
    const jitterStats = computePercentiles(state.jitterSamples);
    const lossStats = computePercentiles(state.lossSamples);
    const quality = computeQualitySummary(state);

    const lines: string[] = [
        "Voice Sessions — Detailed Network Diagnostics",
        `Connection State: ${state.connectionState}`,
        `Quality Grade: ${quality.grade} (${quality.label}) · Stability: ${quality.stabilityScore}%${quality.mos !== null ? ` · Est. MOS: ${quality.mos}` : ""}`,
        `Voice Hostname: ${state.hostname ?? "—"}`,
        `Region Hint: ${state.regionHint ?? "—"}`,
        `Connect Latency: ${state.connectLatencyMs !== null ? `${state.connectLatencyMs} ms` : "—"}`,
        `Endpoint Changes: ${state.endpointChanges}`,
    ];

    if (state.geo?.status === "resolved") {
        const loc = [state.geo.city, state.geo.region, state.geo.country].filter(Boolean).join(", ");
        lines.push(`Geo Location: ${loc || state.geo.countryCode || "—"}${state.geo.asn ? ` (${state.geo.asn})` : ""} · ${state.geo.isp ?? state.geo.org ?? "—"}`);
        if (state.geo.latitude !== null && state.geo.longitude !== null) {
            lines.push(`Geo Coords: ${state.geo.latitude.toFixed(4)}, ${state.geo.longitude.toFixed(4)}${state.geo.timezone ? ` · ${state.geo.timezone}` : ""}`);
        }
    }
    if (state.tcpProbe) {
        lines.push(`TCP :443 Probe: ${state.tcpProbe.ok && state.tcpProbe.latencyMs !== null ? `${state.tcpProbe.latencyMs} ms` : (state.tcpProbe.error ?? "failed")}`);
    }

    if (state.dns) {
        lines.push(`DNS Status: ${state.dns.status} (${state.dns.lookupMs} ms total · ${state.dns.resolverCount} system resolver(s))`);
        const v4Text = state.dns.ipv4Records.length
            ? state.dns.ipv4Records.map(r => r.ttl !== null ? `${r.address} (TTL ${r.ttl}s)` : r.address).join(", ")
            : (state.dns.ipv4Error ?? "none");
        const v6Text = state.dns.ipv6Records.length
            ? state.dns.ipv6Records.map(r => r.ttl !== null ? `${r.address} (TTL ${r.ttl}s)` : r.address).join(", ")
            : (state.dns.ipv6Error ?? "none");
        lines.push(`IPv4 (A): ${v4Text}`);
        lines.push(`IPv6 (AAAA): ${v6Text}`);
        if (state.dns.cnameChain.length) lines.push(`CNAME Chain: ${state.dns.cnameChain.join(" -> ")}`);
        if (state.dns.ptrHostnames.length) lines.push(`PTR (Reverse): ${state.dns.ptrHostnames.join(", ")}`);
    } else if (state.dnsError) {
        lines.push(`DNS Status: error (${state.dnsError})`);
    } else {
        lines.push("DNS Status: pending");
    }

    if (state.latestStats) {
        const s = state.latestStats;
        lines.push(`RTT (Live / Min / Avg / p50 / p95 / p99 / Max / StdDev): ${s.rttMs ?? "—"} / ${rttStats.min ?? "—"} / ${rttStats.avg ?? "—"} / ${rttStats.p50 ?? "—"} / ${rttStats.p95 ?? "—"} / ${rttStats.p99 ?? "—"} / ${rttStats.max ?? "—"} / ${rttStats.stdDev ?? "—"} ms`);
        lines.push(`Jitter (Live / Avg / p95 / Max): ${s.jitterMs ?? "—"} / ${jitterStats.avg ?? "—"} / ${jitterStats.p95 ?? "—"} / ${jitterStats.max ?? "—"} ms`);
        lines.push(`Packet Loss (Live / Avg / Max): ${s.packetLossPct ?? "—"}% / ${lossStats.avg ?? "—"}% / ${lossStats.max ?? "—"}%`);
        lines.push(`Packets (Sent / Recv / Lost): ${s.packetsSent ?? "—"} / ${s.packetsReceived ?? "—"} / ${s.packetsLost ?? "—"}`);
        if (s.bitrateKbps !== null) lines.push(`Bitrate: ${s.bitrateKbps} kbps`);
        if (s.codec) lines.push(`Codec: ${s.codec}`);
        if (s.transportProtocol) lines.push(`Transport: ${s.transportProtocol}`);
        lines.push(`Stats Source: ${s.source} (${state.statsSampleCount} samples)`);
    } else {
        lines.push("Media-Engine Stats: not exposed");
    }

    lines.push(`Reconnects: ${state.reconnectCount} · Failures: ${state.failureCount}`);
    if (state.lastFailure) lines.push(`Last Failure: ${state.lastFailure}`);
    if (state.stateTimeline.length) {
        lines.push(`State Timeline: ${state.stateTimeline.map(t => `${t.state}${t.durationMs !== null ? ` (${t.durationMs}ms)` : " (now)"}`).join(" -> ")}`);
    }
    lines.push("Note: Connection tokens and session secrets are never captured or included.");
    return lines.join("\n");
}

export async function copyNetworkInfo(): Promise<boolean> {
    return writeClipboard(formatNetworkInfo(liveState));
}

export async function copyNetworkJson(): Promise<boolean> {
    const payload = {
        exportedAt: new Date().toISOString(),
        connectionState: liveState.connectionState,
        hostname: liveState.hostname,
        regionHint: liveState.regionHint,
        connectLatencyMs: liveState.connectLatencyMs,
        endpointChanges: liveState.endpointChanges,
        quality: computeQualitySummary(liveState),
        geo: liveState.geo,
        tcpProbe: liveState.tcpProbe,
        tcpProbeHistory: liveState.tcpProbeHistory,
        dns: liveState.dns,
        lastDnsDiff: liveState.lastDnsDiff,
        percentiles: {
            rttMs: computePercentiles(liveState.rttSamples),
            jitterMs: computePercentiles(liveState.jitterSamples),
            packetLossPct: computePercentiles(liveState.lossSamples),
            bitrateKbps: computePercentiles(liveState.bitrateSamples),
        },
        latestStats: liveState.latestStats,
        statsSampleCount: liveState.statsSampleCount,
        reconnectCount: liveState.reconnectCount,
        failureCount: liveState.failureCount,
        lastFailure: liveState.lastFailure,
        stateTimeline: liveState.stateTimeline,
        events: liveState.events,
        privacy: "Connection tokens and session secrets are never captured or exported.",
    };
    return writeClipboard(JSON.stringify(payload, null, 2));
}

export async function exportNetworkHistoryJson(): Promise<boolean> {
    const payload = {
        exportedAt: new Date().toISOString(),
        aggregates: computeHistoryAggregates(networkHistory),
        summaries: networkHistory,
        privacy: "Summaries exclude dynamic voice endpoint hostnames, IPv4/IPv6 addresses, PTR/CNAME records, and connection secrets.",
    };
    return writeClipboard(JSON.stringify(payload, null, 2));
}

export function getTroubleshootingTips(state: LiveNetworkState): Array<{ severity: "ok" | "warn" | "error"; title: string; detail: string }> {
    const tips: Array<{ severity: "ok" | "warn" | "error"; title: string; detail: string }> = [];

    if (state.connectionState === "DISCONNECTED") {
        tips.push({
            severity: "ok",
            title: "Not connected to a voice call",
            detail: "Join a voice channel to capture endpoint assignment, DNS TTL/CNAME/PTR records, state timing, sparklines, and live media-engine metrics.",
        });
        return tips;
    }

    if (state.dns?.status === "error" || state.dnsError) {
        tips.push({
            severity: "error",
            title: "DNS lookup failed",
            detail: `Could not resolve ${state.hostname ?? "voice endpoint"}. Try manual DNS refresh, switching DNS resolvers, or checking firewall/VPN rules.`,
        });
    } else if (state.dns && state.dns.lookupMs > 250) {
        tips.push({
            severity: "warn",
            title: `Slow DNS lookup (${state.dns.lookupMs} ms)`,
            detail: "DNS resolution took longer than usual. High resolver latency can delay initial call setup or reconnects.",
        });
    } else if (state.dns?.status === "resolved") {
        tips.push({
            severity: "ok",
            title: `DNS resolved cleanly (${state.dns.lookupMs} ms)`,
            detail: `${state.dns.ipv4.length} IPv4 and ${state.dns.ipv6.length} IPv6 record(s)${state.dns.cnameChain.length ? ` via ${state.dns.cnameChain.length} CNAME hop(s)` : ""} returned for ${state.dns.hostname}.`,
        });
    }

    if (state.endpointChanges > 0) {
        tips.push({
            severity: "warn",
            title: `${state.endpointChanges} voice server reassignment(s)`,
            detail: "Discord reassigned your voice endpoint during this call, which can cause a brief audio cutout while reconnecting.",
        });
    }

    if (state.connectionState === "NO_ROUTE") {
        tips.push({
            severity: "error",
            title: "No route to voice server",
            detail: "UDP traffic to the assigned voice server is blocked or unreachable. Check VPN, NAT, or firewall UDP ports.",
        });
    }

    if (state.reconnectCount > 0) {
        tips.push({
            severity: "warn",
            title: `${state.reconnectCount} reconnection(s) this call`,
            detail: "Repeated reconnects usually point to brief packet drops, Wi-Fi roaming, or unstable VPN tunnels.",
        });
    }

    const rttStats = computePercentiles(state.rttSamples);
    const stats = state.latestStats;
    if (stats) {
        if (stats.rttMs !== null && stats.rttMs > 150) {
            tips.push({
                severity: "warn",
                title: `Elevated RTT (${stats.rttMs} ms)`,
                detail: `Consider switching the channel's voice region closer to you if ${state.regionHint ?? "the current region"} is distant.`,
            });
        }
        if (rttStats.stdDev !== null && rttStats.stdDev > 25) {
            tips.push({
                severity: "warn",
                title: `Spiky latency (σ ${rttStats.stdDev} ms · p95 ${rttStats.p95 ?? "—"} ms)`,
                detail: "Large swings between median and p95 RTT often indicate bufferbloat or wireless interference.",
            });
        }
        if (stats.jitterMs !== null && stats.jitterMs > 30) {
            tips.push({
                severity: "warn",
                title: `High jitter (${stats.jitterMs} ms)`,
                detail: "Uneven packet arrival can cause choppy audio. Wired Ethernet or disabling background uploads usually helps.",
            });
        }
        if (stats.packetLossPct !== null && stats.packetLossPct >= 2) {
            tips.push({
                severity: "error",
                title: `Packet loss detected (${stats.packetLossPct}%)`,
                detail: "Sustained loss above 2% degrades voice clarity. Check local network congestion or Wi-Fi signal strength.",
            });
        }
    } else if (state.connectionState === "RTC_CONNECTED") {
        tips.push({
            severity: "ok",
            title: "Extended media-engine metrics unavailable",
            detail: "This Discord build did not expose RTT/jitter/packet loss via RTCConnection/MediaEngine getStats(). DNS, state timing, and events remain active.",
        });
    }

    if (tips.length === 0) {
        tips.push({
            severity: "ok",
            title: "Voice connection looks healthy",
            detail: "No DNS errors, reconnect spikes, or abnormal latency detected.",
        });
    }

    return tips;
}

export async function startNetworkMonitor() {
    try {
        const saved = await DataStore.get<NetworkHistorySummary[]>(NET_HISTORY_STORE_KEY);
        if (Array.isArray(saved)) {
            networkHistory = saved.slice(0, MAX_NET_HISTORY);
        }
    } catch {}

    lastKnownChannelId = SelectedChannelStore?.getVoiceChannelId?.() ?? null;
    if (lastKnownChannelId) {
        liveState.channelId = lastKnownChannelId;
        const rtcState = RTCConnectionStore?.getState?.();
        if (typeof rtcState === "string" && rtcState !== "DISCONNECTED") {
            liveState.connectionState = rtcState;
            liveState.sessionStartedAt = Date.now();
            recordStateTransition(rtcState, Date.now());
            if (rtcState === "RTC_CONNECTED") {
                liveState.connectedAt = Date.now();
                hadConnectedOnce = true;
                startStatsPolling();
            }
        }
        const existingHost = extractHostname(RTCConnectionStore?.getHostname?.());
        if (existingHost) {
            liveState.hostname = existingHost;
            liveState.regionHint = extractRegionHint(existingHost);
            void refreshVoiceDns(false);
        }
    }

    FluxDispatcher.subscribe("VOICE_SERVER_UPDATE", handleVoiceServerUpdate);
    FluxDispatcher.subscribe("RTC_CONNECTION_STATE", handleRtcConnectionState);
    notify();
}

export function stopNetworkMonitor() {
    FluxDispatcher.unsubscribe("VOICE_SERVER_UPDATE", handleVoiceServerUpdate);
    FluxDispatcher.unsubscribe("RTC_CONNECTION_STATE", handleRtcConnectionState);
    stopStatsPolling();
    liveState = createEmptyLiveState();
    lastKnownChannelId = null;
    hadConnectedOnce = false;
}
