/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { promises as dns } from "dns";
import net from "net";
import { validateSender } from "../../main/ipcMain";

export type VoiceDnsStatus = "resolved" | "partial" | "error";

export interface DnsAddressRecord {
    address: string;
    ttl: number | null;
}

export interface VoiceDnsResult {
    hostname: string;
    status: VoiceDnsStatus;
    ipv4: string[];
    ipv6: string[];
    ipv4Records: DnsAddressRecord[];
    ipv6Records: DnsAddressRecord[];
    cnameChain: string[];
    ptrHostnames: string[];
    resolverCount: number;
    lookupMs: number;
    ipv4Ms: number | null;
    ipv6Ms: number | null;
    cnameMs: number | null;
    ptrMs: number | null;
    ipv4Error?: string;
    ipv6Error?: string;
    resolvedAt: number;
}

const DNS_TIMEOUT_MS = 5000;
const PTR_TIMEOUT_MS = 2200;
const DISCORD_MEDIA_HOST_RE = /^[a-z0-9-]+(?:\.[a-z0-9-]+)*\.discord\.media$/;

function sanitizeVoiceHostname(raw: string): string {
    if (typeof raw !== "string") return "";
    let cleaned = raw.trim().toLowerCase();
    cleaned = cleaned.replace(/^wss?:\/\//, "").replace(/^https?:\/\//, "");
    const slashIdx = cleaned.indexOf("/");
    if (slashIdx !== -1) cleaned = cleaned.slice(0, slashIdx);
    const colonIdx = cleaned.indexOf(":");
    if (colonIdx !== -1 && !cleaned.startsWith("[")) cleaned = cleaned.slice(0, colonIdx);
    cleaned = cleaned.replace(/\.+$/, "");
    return cleaned;
}

function round1(ms: number): number {
    return Math.round(ms * 10) / 10;
}

function withTimeout<T>(promise: Promise<T>, ms: number, label: string): Promise<T> {
    let timer: ReturnType<typeof setTimeout> | null = null;
    return Promise.race([
        promise.finally(() => {
            if (timer) clearTimeout(timer);
        }),
        new Promise<never>((_, reject) => {
            timer = setTimeout(() => reject(new Error(`${label} timed out after ${ms}ms`)), ms);
        }),
    ]);
}

function errorMessage(err: unknown): string {
    if (err instanceof Error) {
        const code = (err as NodeJS.ErrnoException).code;
        return code ? `${code}: ${err.message}` : err.message;
    }
    return String(err);
}

export async function resolveVoiceDns(
    event: Electron.IpcMainInvokeEvent,
    rawHostname: string
): Promise<VoiceDnsResult> {
    if (!validateSender(event)) {
        throw new Error("Unauthorized IPC invocation");
    }

    const hostname = sanitizeVoiceHostname(rawHostname);
    const resolvedAt = Date.now();
    let resolverCount = 0;
    try {
        resolverCount = dns.getServers?.().length ?? 0;
    } catch {}

    if (!hostname || hostname.length > 253 || !DISCORD_MEDIA_HOST_RE.test(hostname)) {
        return {
            hostname: hostname || String(rawHostname ?? "").slice(0, 80),
            status: "error",
            ipv4: [],
            ipv6: [],
            ipv4Records: [],
            ipv6Records: [],
            cnameChain: [],
            ptrHostnames: [],
            resolverCount,
            lookupMs: 0,
            ipv4Ms: null,
            ipv6Ms: null,
            cnameMs: null,
            ptrMs: null,
            ipv4Error: "Invalid or unsupported voice media hostname",
            ipv6Error: "Invalid or unsupported voice media hostname",
            resolvedAt,
        };
    }

    const overallStart = performance.now();

    const ipv4Task = (async () => {
        const t0 = performance.now();
        try {
            const recs = await withTimeout(dns.resolve4(hostname, { ttl: true }), DNS_TIMEOUT_MS, "IPv4 DNS lookup");
            const normalized: DnsAddressRecord[] = recs.map(r => ({
                address: r.address,
                ttl: Number.isFinite(r.ttl) ? r.ttl : null,
            }));
            return {
                records: normalized,
                addresses: normalized.map(r => r.address),
                ms: round1(performance.now() - t0),
                error: undefined as string | undefined,
            };
        } catch (err) {
            return {
                records: [] as DnsAddressRecord[],
                addresses: [] as string[],
                ms: round1(performance.now() - t0),
                error: errorMessage(err),
            };
        }
    })();

    const ipv6Task = (async () => {
        const t0 = performance.now();
        try {
            const recs = await withTimeout(dns.resolve6(hostname, { ttl: true }), DNS_TIMEOUT_MS, "IPv6 DNS lookup");
            const normalized: DnsAddressRecord[] = recs.map(r => ({
                address: r.address,
                ttl: Number.isFinite(r.ttl) ? r.ttl : null,
            }));
            return {
                records: normalized,
                addresses: normalized.map(r => r.address),
                ms: round1(performance.now() - t0),
                error: undefined as string | undefined,
            };
        } catch (err) {
            return {
                records: [] as DnsAddressRecord[],
                addresses: [] as string[],
                ms: round1(performance.now() - t0),
                error: errorMessage(err),
            };
        }
    })();

    const cnameTask = (async () => {
        const t0 = performance.now();
        try {
            const chain = await withTimeout(dns.resolveCname(hostname), PTR_TIMEOUT_MS, "CNAME lookup");
            return { chain, ms: round1(performance.now() - t0) };
        } catch {
            return { chain: [] as string[], ms: round1(performance.now() - t0) };
        }
    })();

    const [v4, v6, cname] = await Promise.all([ipv4Task, ipv6Task, cnameTask]);

    // Optional best-effort reverse DNS (PTR) on the primary IPv4 address (kept strictly ephemeral).
    let ptrHostnames: string[] = [];
    let ptrMs: number | null = null;
    if (v4.addresses.length > 0) {
        const t0 = performance.now();
        try {
            ptrHostnames = await withTimeout(dns.reverse(v4.addresses[0]), PTR_TIMEOUT_MS, "PTR reverse lookup");
        } catch {
            ptrHostnames = [];
        } finally {
            ptrMs = round1(performance.now() - t0);
        }
    }

    const lookupMs = round1(performance.now() - overallStart);

    let status: VoiceDnsStatus;
    if (v4.addresses.length > 0 && v6.addresses.length > 0) {
        status = "resolved";
    } else if (v4.addresses.length > 0 || v6.addresses.length > 0) {
        // Discord voice regions frequently publish IPv4 A records only
        status = v4.addresses.length > 0 ? "resolved" : "partial";
    } else {
        status = "error";
    }

    return {
        hostname,
        status,
        ipv4: v4.addresses,
        ipv6: v6.addresses,
        ipv4Records: v4.records,
        ipv6Records: v6.records,
        cnameChain: cname.chain,
        ptrHostnames,
        resolverCount,
        lookupMs,
        ipv4Ms: v4.ms,
        ipv6Ms: v6.ms,
        cnameMs: cname.ms,
        ptrMs,
        ipv4Error: v4.addresses.length === 0 ? v4.error : undefined,
        ipv6Error: v6.addresses.length === 0 ? v6.error : undefined,
        resolvedAt,
    };
}

export interface VoiceGeoResult {
    ip: string;
    status: "resolved" | "error";
    country: string | null;
    countryCode: string | null;
    region: string | null;
    city: string | null;
    continent: string | null;
    latitude: number | null;
    longitude: number | null;
    asn: string | null;
    org: string | null;
    isp: string | null;
    timezone: string | null;
    provider: string;
    lookupMs: number;
    resolvedAt: number;
    error?: string;
}

export interface VoiceTcpProbeResult {
    ip: string;
    port: number;
    ok: boolean;
    latencyMs: number | null;
    probedAt: number;
    error?: string;
}

const GEO_TIMEOUT_MS = 4000;
const TCP_PROBE_TIMEOUT_MS = 2500;

function isPublicIp(rawIp: string): boolean {
    const family = net.isIP(rawIp);
    if (family === 4) {
        const parts = rawIp.split(".").map(Number);
        if (parts.length !== 4 || parts.some(n => !Number.isFinite(n))) return false;
        const [a, b] = parts;
        if (a === 10 || a === 127 || a === 0) return false;
        if (a === 169 && b === 254) return false;
        if (a === 172 && b >= 16 && b <= 31) return false;
        if (a === 192 && b === 168) return false;
        if (a === 100 && b >= 64 && b <= 127) return false;
        if (a >= 224) return false;
        return true;
    }
    if (family === 6) {
        const lower = rawIp.toLowerCase();
        if (lower === "::1" || lower === "::" || lower.startsWith("fe80:") || lower.startsWith("fc") || lower.startsWith("fd")) {
            return false;
        }
        return true;
    }
    return false;
}

async function fetchJsonWithTimeout(url: string, ms: number): Promise<any> {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), ms);
    try {
        const res = await fetch(url, { signal: ctrl.signal, headers: { Accept: "application/json" } });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return await res.json();
    } finally {
        clearTimeout(timer);
    }
}

export async function lookupVoiceGeo(
    event: Electron.IpcMainInvokeEvent,
    rawIp: string
): Promise<VoiceGeoResult> {
    if (!validateSender(event)) {
        throw new Error("Unauthorized IPC invocation");
    }

    const ip = typeof rawIp === "string" ? rawIp.trim() : "";
    const resolvedAt = Date.now();
    if (!isPublicIp(ip)) {
        return {
            ip: ip.slice(0, 64),
            status: "error",
            country: null,
            countryCode: null,
            region: null,
            city: null,
            continent: null,
            latitude: null,
            longitude: null,
            asn: null,
            org: null,
            isp: null,
            timezone: null,
            provider: "none",
            lookupMs: 0,
            resolvedAt,
            error: "Invalid or non-public IP address",
        };
    }

    const t0 = performance.now();
    // Primary: ipwho.is (HTTPS, no API key, IPv4 & IPv6)
    try {
        const data = await fetchJsonWithTimeout(`https://ipwho.is/${encodeURIComponent(ip)}`, GEO_TIMEOUT_MS);
        if (data && data.success !== false) {
            const asnNum = data.connection?.asn;
            return {
                ip,
                status: "resolved",
                country: typeof data.country === "string" ? data.country : null,
                countryCode: typeof data.country_code === "string" ? data.country_code : null,
                region: typeof data.region === "string" ? data.region : null,
                city: typeof data.city === "string" ? data.city : null,
                continent: typeof data.continent === "string" ? data.continent : null,
                latitude: typeof data.latitude === "number" ? data.latitude : null,
                longitude: typeof data.longitude === "number" ? data.longitude : null,
                asn: asnNum ? `AS${asnNum}` : null,
                org: typeof data.connection?.org === "string" ? data.connection.org : null,
                isp: typeof data.connection?.isp === "string" ? data.connection.isp : null,
                timezone: typeof data.timezone?.id === "string" ? data.timezone.id : null,
                provider: "ipwho.is",
                lookupMs: round1(performance.now() - t0),
                resolvedAt,
            };
        }
    } catch {}

    // Fallback: geojs.io
    try {
        const data = await fetchJsonWithTimeout(`https://get.geojs.io/v1/ip/geo/${encodeURIComponent(ip)}.json`, GEO_TIMEOUT_MS);
        if (data && typeof data === "object") {
            const lat = Number(data.latitude);
            const lon = Number(data.longitude);
            return {
                ip,
                status: "resolved",
                country: typeof data.country === "string" ? data.country : null,
                countryCode: typeof data.country_code === "string" ? data.country_code : null,
                region: typeof data.region === "string" ? data.region : null,
                city: typeof data.city === "string" ? data.city : null,
                continent: typeof data.continent_code === "string" ? data.continent_code : null,
                latitude: Number.isFinite(lat) ? lat : null,
                longitude: Number.isFinite(lon) ? lon : null,
                asn: data.asn ? `AS${data.asn}` : null,
                org: typeof data.organization_name === "string" ? data.organization_name : null,
                isp: typeof data.organization === "string" ? data.organization : null,
                timezone: typeof data.timezone === "string" ? data.timezone : null,
                provider: "geojs.io",
                lookupMs: round1(performance.now() - t0),
                resolvedAt,
            };
        }
    } catch (err) {
        return {
            ip,
            status: "error",
            country: null,
            countryCode: null,
            region: null,
            city: null,
            continent: null,
            latitude: null,
            longitude: null,
            asn: null,
            org: null,
            isp: null,
            timezone: null,
            provider: "geojs.io",
            lookupMs: round1(performance.now() - t0),
            resolvedAt,
            error: errorMessage(err),
        };
    }

    return {
        ip,
        status: "error",
        country: null,
        countryCode: null,
        region: null,
        city: null,
        continent: null,
        latitude: null,
        longitude: null,
        asn: null,
        org: null,
        isp: null,
        timezone: null,
        provider: "none",
        lookupMs: round1(performance.now() - t0),
        resolvedAt,
        error: "No geo lookup provider returned data",
    };
}

export async function probeVoiceTcp(
    event: Electron.IpcMainInvokeEvent,
    rawIp: string,
    port = 443
): Promise<VoiceTcpProbeResult> {
    if (!validateSender(event)) {
        throw new Error("Unauthorized IPC invocation");
    }

    const ip = typeof rawIp === "string" ? rawIp.trim() : "";
    const safePort = Number.isInteger(port) && port > 0 && port <= 65535 ? port : 443;
    const probedAt = Date.now();
    if (!isPublicIp(ip)) {
        return { ip: ip.slice(0, 64), port: safePort, ok: false, latencyMs: null, probedAt, error: "Invalid or non-public IP address" };
    }

    const t0 = performance.now();
    return new Promise<VoiceTcpProbeResult>(resolve => {
        const socket = new net.Socket();
        let settled = false;
        const done = (ok: boolean, error?: string) => {
            if (settled) return;
            settled = true;
            const latencyMs = ok ? round1(performance.now() - t0) : null;
            try { socket.destroy(); } catch {}
            resolve({ ip, port: safePort, ok, latencyMs, probedAt, error });
        };

        socket.setTimeout(TCP_PROBE_TIMEOUT_MS);
        socket.once("connect", () => done(true));
        socket.once("timeout", () => done(false, `TCP probe timed out after ${TCP_PROBE_TIMEOUT_MS}ms`));
        socket.once("error", err => done(false, errorMessage(err)));
        try {
            socket.connect(safePort, ip);
        } catch (err) {
            done(false, errorMessage(err));
        }
    });
}
