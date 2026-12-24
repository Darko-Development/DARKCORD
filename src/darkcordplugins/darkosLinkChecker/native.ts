/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { createHash } from "crypto";
import { IpcMainInvokeEvent } from "electron";

export interface LinkCheckResult {
    url: string;
    finalUrl: string;
    hostname: string;
    finalHostname: string;
    isBad: boolean;
    severity: "safe" | "suspicious" | "dangerous";
    reasons: string[];
    redirectChain: string[];
    sources: string[];
    vtReportUrl?: string;
    vtChecked: boolean;
    vtSummary?: string;
    checkedAt: number;
}

export interface FileCheckResult {
    url: string;
    filename: string;
    sha256?: string;
    isBad: boolean;
    severity: "safe" | "suspicious" | "dangerous";
    reasons: string[];
    sources: string[];
    vtReportUrl?: string;
    vtChecked: boolean;
    vtSummary?: string;
    checkedAt: number;
}

const MAX_SCAN_BYTES = 32 * 1024 * 1024; // 32 MB safety cap

const IP_LOGGER_DOMAINS = new Set([
    "grabify.link",
    "iplogger.org",
    "iplogger.com",
    "iplogger.ru",
    "iplogger.co",
    "iplogger.info",
    "iplogger.cn",
    "2no.co",
    "yip.su",
    "blasze.tk",
    "blasze.com",
    "ps3cfw.com",
    "bmwforum.co",
    "leancoding.co",
    "spottyfly.com",
    "stopify.co",
    "lovebird.guru",
    "trulove.guru",
    "dateing.club",
    "shrekis.life",
    "headshot.monster",
    "gaming-at-my.best",
    "programming.monster",
    "yourmy.monster",
    "imageshare.best",
    "screenshot.best",
    "gamingfun.me",
    "catsnthing.com",
    "catsnthings.fun",
    "curiouscat.club",
    "joinmy.site",
    "fortnitechat.site",
    "fortnight.space",
    "freegiftcards.co",
    "xda-developers.us",
    "quickmessage.us",
    "fortniterewards.com",
    "canarytokens.com",
    "canarytokens.org",
    "ezstat.ru",
    "ipgrabber.ru",
    "iplist.ru",
    "02ip.ru",
    "iplis.ru",
    "grabify.icu",
    "otherhalf.life",
    "datasrc.info",
    "särahah.eu",
    "särahah.pl",
    "mymassive.yachts",
    "stonks.fun",
    "photovault.pics",
    "foot.wiki",
    "gamergirl.pro",
    "picshost.info",
    "pichost.pics",
    "imghost.pics",
    "imagehub.fun",
    "picz.in",
    "grabify.me",
    "tracker.gg-free.com",
    "www.grabify.link",
    "www.iplogger.org",
    "maper.info",
    "wl.gl",
    "ed.tc",
    "bc.vc",
    "urlz.fr",
    "logger.icu",
    "ip.grab.icu",
    "ip-tracker.org"
]);

const SHORTENER_DOMAINS = new Set([
    "bit.ly",
    "tinyurl.com",
    "t.co",
    "is.gd",
    "v.gd",
    "rb.gy",
    "shorturl.at",
    "cutt.ly",
    "ow.ly",
    "rebrand.ly",
    "tiny.cc",
    "goo.gl",
    "buff.ly",
    "bl.ink",
    "lnkd.in",
    "s.id",
    "shorte.st",
    "adf.ly",
    "cli.re",
    "clck.ru",
    "t.ly",
    "dub.sh"
]);

const DANGEROUS_EXTENSIONS = [
    ".exe", ".scr", ".bat", ".cmd", ".msi", ".ps1", ".vbs", ".vbe",
    ".hta", ".jar", ".dll", ".apk", ".dmg", ".iso", ".lnk", ".pif",
    ".reg", ".wsf", ".wsh", ".cpl", ".com"
];

const MEDIA_OR_DOC_EXTENSIONS = [
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg",
    ".mp4", ".mov", ".webm", ".mp3", ".wav", ".ogg",
    ".pdf", ".txt", ".doc", ".docx", ".xls", ".xlsx", ".zip", ".rar", ".7z"
];

const PHISHING_PATTERNS: Array<{ pattern: RegExp; reason: string }> = [
    { pattern: /d[il1]sc[o0]r[dcl]\b/i, reason: "Discord phishing lookalike domain" },
    { pattern: /dlscord|discorcl|disc0rd|dicsord|disordapp|discord-?nitro|free-?nitro|nitro-?gift|nitro-?drop/i, reason: "Suspected Discord phishing / free Nitro scam" },
    { pattern: /steamcommu[nr]l?ty|stearncommunity|steancommunity|steampowered-(?!com)|steam-?gift|free-?steam/i, reason: "Suspected Steam phishing domain" },
    { pattern: /rob[i1l]ox|r0blox|free-?robux|robux-?gen/i, reason: "Suspected Roblox phishing / scam domain" },
    { pattern: /canarytokens|grabify|iplogger|ipgrabber|2no\.co/i, reason: "Known IP logger / tracking token" },
    { pattern: /(claim|verify|secure|login|airdrop|giveaway).*(discord|steam|nitro|crypto|wallet|metamask|coinbase|binance)/i, reason: "Phishing / credential-theft keyword pattern" }
];

const SUSPICIOUS_TLDS = new Set([
    ".tk", ".ml", ".ga", ".cf", ".gq", ".top", ".xyz", ".click", ".zip", ".mov", ".loan", ".work", ".rest", ".monster", ".icu", ".buzz"
]);

function normalizeHost(hostname: string): string {
    return hostname.toLowerCase().replace(/^www\./, "").replace(/\.$/, "");
}

function isIpv4(host: string): boolean {
    return /^\d{1,3}(\.\d{1,3}){3}$/.test(host);
}

function isPrivateIp(host: string): boolean {
    if (host === "localhost" || host === "127.0.0.1" || host === "::1") return true;
    if (/^10\./.test(host)) return true;
    if (/^192\.168\./.test(host)) return true;
    if (/^172\.(1[6-9]|2\d|3[0-1])\./.test(host)) return true;
    return false;
}

function toVtUrlId(url: string): string {
    return Buffer.from(url)
        .toString("base64")
        .replace(/=+$/g, "")
        .replace(/\+/g, "-")
        .replace(/\//g, "_");
}

function sleep(ms: number): Promise<void> {
    return new Promise(resolve => setTimeout(resolve, ms));
}

function checkUrlLocally(rawUrl: string): { reasons: string[]; severity: "safe" | "suspicious" | "dangerous"; hostname: string } {
    const reasons: string[] = [];
    let severity: "safe" | "suspicious" | "dangerous" = "safe";

    const escalate = (level: "suspicious" | "dangerous") => {
        if (level === "dangerous") severity = "dangerous";
        else if (severity === "safe") severity = "suspicious";
    };

    let parsed: URL;
    try {
        parsed = new URL(rawUrl);
    } catch {
        return { reasons: ["Invalid or malformed URL"], severity: "suspicious", hostname: "" };
    }

    const scheme = parsed.protocol.toLowerCase();
    if (scheme === "javascript:" || scheme === "data:" || scheme === "vbscript:" || scheme === "file:") {
        reasons.push(`Dangerous URL scheme (${scheme})`);
        escalate("dangerous");
        return { reasons, severity, hostname: "" };
    }

    const host = normalizeHost(parsed.hostname);
    const fullLower = rawUrl.toLowerCase();

    for (const bad of IP_LOGGER_DOMAINS) {
        const cleanBad = normalizeHost(bad);
        if (host === cleanBad || host.endsWith("." + cleanBad)) {
            reasons.push(`Known IP logger / tracker (${cleanBad})`);
            escalate("dangerous");
            break;
        }
    }

    if (isIpv4(host) && !isPrivateIp(host)) {
        reasons.push(`Direct raw IP address URL (${host})`);
        escalate("suspicious");
    }

    if (host.includes("xn--")) {
        reasons.push("Punycode/IDN lookalike domain (possible homograph attack)");
        escalate("suspicious");
    }

    if (parsed.username || parsed.password) {
        reasons.push("URL contains embedded credentials/@ spoofing");
        escalate("suspicious");
    }

    const isLegitDiscord = host === "discord.com" || host.endsWith(".discord.com") || host === "discordapp.com" || host.endsWith(".discordapp.com") || host === "discord.gg" || host === "discord.media" || host === "discordapp.net";
    const isLegitSteam = host === "steamcommunity.com" || host === "store.steampowered.com" || host === "steampowered.com" || host.endsWith(".steampowered.com");
    const isLegitRoblox = host === "roblox.com" || host.endsWith(".roblox.com");

    if (!isLegitDiscord && !isLegitSteam && !isLegitRoblox) {
        for (const { pattern, reason } of PHISHING_PATTERNS) {
            if (pattern.test(host) || pattern.test(fullLower)) {
                reasons.push(reason);
                escalate("dangerous");
            }
        }
    }

    const pathnameLower = parsed.pathname.toLowerCase();
    for (const ext of DANGEROUS_EXTENSIONS) {
        if (pathnameLower.endsWith(ext)) {
            reasons.push(`Direct link to potentially dangerous file (${ext})`);
            escalate("dangerous");
            break;
        }
    }

    const dotIdx = host.lastIndexOf(".");
    if (dotIdx !== -1) {
        const tld = host.slice(dotIdx);
        if (SUSPICIOUS_TLDS.has(tld) && /(login|verify|gift|nitro|claim|steam|discord|secure|update|free|wallet)/i.test(fullLower)) {
            reasons.push(`High-risk TLD (${tld}) combined with phishing keywords`);
            escalate("dangerous");
        }
    }

    return { reasons, severity, hostname: host };
}

function checkFilenameLocally(filename: string): { reasons: string[]; severity: "safe" | "suspicious" | "dangerous" } {
    const reasons: string[] = [];
    let severity: "safe" | "suspicious" | "dangerous" = "safe";
    const escalate = (level: "suspicious" | "dangerous") => {
        if (level === "dangerous") severity = "dangerous";
        else if (severity === "safe") severity = "suspicious";
    };

    const name = filename || "";
    const lower = name.toLowerCase();

    // Right-to-left override / bidi spoofing (hides real extension e.g. photo\u202Egpj.exe)
    if (/[\u202A-\u202E\u2066-\u2069]/.test(name)) {
        reasons.push("Unicode bidi/RTLO spoofing detected in filename");
        escalate("dangerous");
    }

    for (const ext of DANGEROUS_EXTENSIONS) {
        if (lower.endsWith(ext)) {
            // Check for double-extension trick (e.g. image.png.exe)
            const withoutFinal = lower.slice(0, -ext.length);
            const hasFakeMediaExt = MEDIA_OR_DOC_EXTENSIONS.some(m => withoutFinal.endsWith(m));
            if (hasFakeMediaExt) {
                reasons.push(`Double-extension spoofing (${name})`);
            } else {
                reasons.push(`Potentially dangerous executable/script (${ext})`);
            }
            escalate("dangerous");
            break;
        }
    }

    return { reasons, severity };
}

function checkMagicBytesMismatch(buf: Buffer, filename: string, contentType?: string): { isBad: boolean; reason?: string } {
    if (buf.length < 4) return { isBad: false };
    const lower = (filename || "").toLowerCase();
    const ct = (contentType || "").toLowerCase();

    const claimsImageOrDoc =
        ct.startsWith("image/") ||
        ct === "application/pdf" ||
        /\.(png|jpe?g|gif|webp|bmp|pdf|txt|mp4|mov|webm|mp3|wav)$/.test(lower);

    if (!claimsImageOrDoc) return { isBad: false };

    const isPE = buf[0] === 0x4D && buf[1] === 0x5A; // MZ (Windows EXE/DLL)
    const isELF = buf[0] === 0x7F && buf[1] === 0x45 && buf[2] === 0x4C && buf[3] === 0x46; // ELF (Linux binary)
    const isMachO = (
        (buf[0] === 0xCF && buf[1] === 0xFA && buf[2] === 0xED && buf[3] === 0xFE) ||
        (buf[0] === 0xFE && buf[1] === 0xED && buf[2] === 0xFA && buf[3] === 0xCF) ||
        (buf[0] === 0xCE && buf[1] === 0xFA && buf[2] === 0xED && buf[3] === 0xFE)
    );
    const isShebang = buf[0] === 0x23 && buf[1] === 0x21; // #! script

    if (isPE) return { isBad: true, reason: "Disguised Windows executable (MZ header inside media/doc file)" };
    if (isELF) return { isBad: true, reason: "Disguised Linux executable (ELF header inside media/doc file)" };
    if (isMachO) return { isBad: true, reason: "Disguised macOS executable (Mach-O header inside media/doc file)" };
    if (isShebang) return { isBad: true, reason: "Disguised shell script (#! header inside media/doc file)" };

    return { isBad: false };
}

async function fetchWithTimeout(url: string, init: RequestInit, timeoutMs = 6000): Promise<Response> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
        return await fetch(url, { ...init, signal: controller.signal });
    } finally {
        clearTimeout(timer);
    }
}

async function followRedirectsSafely(startUrl: string, maxHops = 8): Promise<string[]> {
    const chain: string[] = [startUrl];
    let current = startUrl;

    for (let i = 0; i < maxHops; i++) {
        let parsed: URL;
        try {
            parsed = new URL(current);
        } catch {
            break;
        }
        if (parsed.protocol !== "http:" && parsed.protocol !== "https:") break;

        let res: Response | null = null;
        try {
            res = await fetchWithTimeout(current, {
                method: "HEAD",
                redirect: "manual",
                headers: {
                    "User-Agent": "Mozilla/5.0 (compatible; DarkcordLinkChecker/1.0)"
                }
            }, 5000);
        } catch {
            res = null;
        }

        if (!res || res.status === 405 || res.status === 403 || res.status === 400) {
            try {
                res = await fetchWithTimeout(current, {
                    method: "GET",
                    redirect: "manual",
                    headers: {
                        "User-Agent": "Mozilla/5.0 (compatible; DarkcordLinkChecker/1.0)"
                    }
                }, 5000);
                try { res.body?.cancel(); } catch { }
            } catch {
                break;
            }
        }

        const location = res.headers.get("location");
        if (!location || res.status < 300 || res.status >= 400) {
            break;
        }

        try {
            const nextUrl = new URL(location, current).toString();
            if (chain.includes(nextUrl)) break;
            chain.push(nextUrl);
            current = nextUrl;
        } catch {
            break;
        }
    }

    return chain;
}

async function checkUrlhaus(url: string, hostname: string): Promise<{ isBad: boolean; reason?: string }> {
    try {
        const body = new URLSearchParams({ url });
        const res = await fetchWithTimeout("https://urlhaus-api.abuse.ch/v1/url/", {
            method: "POST",
            headers: { "Content-Type": "application/x-www-form-urlencoded" },
            body: body.toString()
        }, 6000);
        if (res.ok) {
            const data: any = await res.json();
            if (data?.query_status === "ok" && data?.url_status) {
                const threat = data.threat || "malware";
                return { isBad: true, reason: `URLhaus database hit (${threat}, status: ${data.url_status})` };
            }
        }
    } catch { }

    if (hostname && !isPrivateIp(hostname)) {
        try {
            const body = new URLSearchParams({ host: hostname });
            const res = await fetchWithTimeout("https://urlhaus-api.abuse.ch/v1/host/", {
                method: "POST",
                headers: { "Content-Type": "application/x-www-form-urlencoded" },
                body: body.toString()
            }, 6000);
            if (res.ok) {
                const data: any = await res.json();
                if (data?.query_status === "ok" && Array.isArray(data.urls) && data.urls.length > 0) {
                    const online = data.urls.filter((u: any) => u?.url_status === "online").length;
                    if (online > 0 || data.urls.length >= 2) {
                        return { isBad: true, reason: `URLhaus flagged host (${data.urls.length} malware URL(s) recorded)` };
                    }
                }
            }
        } catch { }
    }

    return { isBad: false };
}

async function checkMalwareBazaar(sha256: string): Promise<{ isBad: boolean; reason?: string }> {
    try {
        const body = new URLSearchParams({ query: "get_info", hash: sha256 });
        const res = await fetchWithTimeout("https://mb-api.abuse.ch/api/v1/", {
            method: "POST",
            headers: { "Content-Type": "application/x-www-form-urlencoded" },
            body: body.toString()
        }, 7000);
        if (res.ok) {
            const data: any = await res.json();
            if (data?.query_status === "ok" && Array.isArray(data.data) && data.data.length > 0) {
                const sig = data.data[0]?.signature || data.data[0]?.file_type_mime || "known malware";
                return { isBad: true, reason: `MalwareBazaar hash match (${sig})` };
            }
        }
    } catch { }
    return { isBad: false };
}

function summarizeVtStats(stats: any): { isBad: boolean; severity: "safe" | "suspicious" | "dangerous"; reason?: string; summary: string } {
    const malicious = Number(stats?.malicious || 0);
    const suspicious = Number(stats?.suspicious || 0);
    const harmless = Number(stats?.harmless || 0);
    const undetected = Number(stats?.undetected || 0);
    const total = malicious + suspicious + harmless + undetected;
    const summary = total > 0 ? `${malicious}/${total} malicious` : `${malicious} malicious, ${suspicious} suspicious`;

    if (malicious >= 1) {
        return {
            isBad: true,
            severity: "dangerous",
            reason: `VirusTotal flagged (${malicious} malicious, ${suspicious} suspicious)`,
            summary
        };
    }
    if (suspicious >= 2) {
        return {
            isBad: true,
            severity: "suspicious",
            reason: `VirusTotal suspicious (${suspicious} engines)`,
            summary
        };
    }
    return { isBad: false, severity: "safe", summary };
}

async function checkVirusTotalUrl(
    url: string,
    apiKey: string
): Promise<{ checked: boolean; isBad: boolean; severity: "safe" | "suspicious" | "dangerous"; reason?: string; summary?: string; reportUrl: string }> {
    const urlId = toVtUrlId(url);
    const reportUrl = `https://www.virustotal.com/gui/url/${urlId}`;
    const key = apiKey.trim();
    if (!key) return { checked: false, isBad: false, severity: "safe", reportUrl };

    try {
        let res = await fetchWithTimeout(`https://www.virustotal.com/api/v3/urls/${urlId}`, {
            method: "GET",
            headers: { "x-apikey": key }
        }, 7000);

        if (res.ok) {
            const data: any = await res.json();
            const stats = data?.data?.attributes?.last_analysis_stats;
            if (stats) {
                const parsed = summarizeVtStats(stats);
                return { checked: true, ...parsed, reportUrl };
            }
        }

        // Not scanned yet (404): submit URL to VirusTotal and briefly poll analysis result
        if (res.status === 404) {
            const submitRes = await fetchWithTimeout("https://www.virustotal.com/api/v3/urls", {
                method: "POST",
                headers: {
                    "x-apikey": key,
                    "Content-Type": "application/x-www-form-urlencoded"
                },
                body: new URLSearchParams({ url }).toString()
            }, 7000);

            if (submitRes.ok) {
                const submitData: any = await submitRes.json();
                const analysisId = submitData?.data?.id;
                if (analysisId) {
                    for (let attempt = 0; attempt < 4; attempt++) {
                        await sleep(2000);
                        const pollRes = await fetchWithTimeout(`https://www.virustotal.com/api/v3/analyses/${analysisId}`, {
                            method: "GET",
                            headers: { "x-apikey": key }
                        }, 6000);
                        if (!pollRes.ok) break;
                        const pollData: any = await pollRes.json();
                        const status = pollData?.data?.attributes?.status;
                        const stats = pollData?.data?.attributes?.stats;
                        if (status === "completed" && stats) {
                            const parsed = summarizeVtStats(stats);
                            return { checked: true, ...parsed, reportUrl };
                        }
                    }
                    return {
                        checked: true,
                        isBad: false,
                        severity: "safe",
                        summary: "submitted (analysis pending)",
                        reportUrl
                    };
                }
            }
        }
    } catch { }

    return { checked: false, isBad: false, severity: "safe", reportUrl };
}

async function checkVirusTotalFileHash(
    sha256: string,
    apiKey: string
): Promise<{ checked: boolean; isBad: boolean; severity: "safe" | "suspicious" | "dangerous"; reason?: string; summary?: string; reportUrl: string }> {
    const reportUrl = `https://www.virustotal.com/gui/file/${sha256}`;
    const key = apiKey.trim();
    if (!key) return { checked: false, isBad: false, severity: "safe", reportUrl };

    try {
        const res = await fetchWithTimeout(`https://www.virustotal.com/api/v3/files/${sha256}`, {
            method: "GET",
            headers: { "x-apikey": key }
        }, 7000);
        if (res.ok) {
            const data: any = await res.json();
            const stats = data?.data?.attributes?.last_analysis_stats;
            if (stats) {
                const parsed = summarizeVtStats(stats);
                return { checked: true, ...parsed, reportUrl };
            }
        }
        if (res.status === 404) {
            return {
                checked: true,
                isBad: false,
                severity: "safe",
                summary: "not in VT database yet",
                reportUrl
            };
        }
    } catch { }

    return { checked: false, isBad: false, severity: "safe", reportUrl };
}

async function downloadFileBuffer(url: string, maxBytes = MAX_SCAN_BYTES): Promise<Buffer | null> {
    try {
        const res = await fetchWithTimeout(url, {
            method: "GET",
            headers: { "User-Agent": "Mozilla/5.0 (compatible; DarkcordLinkFileChecker/1.0)" }
        }, 12000);
        if (!res.ok) return null;

        const contentLen = Number(res.headers.get("content-length") || 0);
        if (contentLen > maxBytes) {
            try { res.body?.cancel(); } catch { }
            return null;
        }

        const reader = res.body?.getReader();
        if (!reader) {
            const ab = await res.arrayBuffer();
            if (ab.byteLength > maxBytes) return null;
            return Buffer.from(ab);
        }

        const chunks: Uint8Array[] = [];
        let total = 0;
        while (true) {
            const { done, value } = await reader.read();
            if (done) break;
            if (!value) continue;
            total += value.byteLength;
            if (total > maxBytes) {
                try { await reader.cancel(); } catch { }
                return null;
            }
            chunks.push(value);
        }
        return Buffer.concat(chunks.map(c => Buffer.from(c)));
    } catch {
        return null;
    }
}

export async function checkLink(
    _: IpcMainInvokeEvent,
    rawUrl: string,
    options?: { virusTotalApiKey?: string; followRedirects?: boolean }
): Promise<LinkCheckResult> {
    const cleanUrl = (rawUrl || "").trim();
    const reasons: string[] = [];
    const sources: string[] = ["local-rules"];
    let severity: "safe" | "suspicious" | "dangerous" = "safe";

    const merge = (newReasons: string[], newSeverity: "safe" | "suspicious" | "dangerous") => {
        for (const r of newReasons) {
            if (!reasons.includes(r)) reasons.push(r);
        }
        if (newSeverity === "dangerous") severity = "dangerous";
        else if (newSeverity === "suspicious" && severity === "safe") severity = "suspicious";
    };

    // 1. Check original URL locally
    const localInitial = checkUrlLocally(cleanUrl);
    merge(localInitial.reasons, localInitial.severity);

    // 2. Safely follow redirects
    const shouldFollow = options?.followRedirects !== false;
    let redirectChain = [cleanUrl];
    if (shouldFollow && /^https?:\/\//i.test(cleanUrl)) {
        redirectChain = await followRedirectsSafely(cleanUrl, 8);
        if (redirectChain.length > 1) {
            sources.push("redirect-trace");
            const startHost = localInitial.hostname;
            let finalHost = "";
            try { finalHost = normalizeHost(new URL(redirectChain[redirectChain.length - 1]).hostname); } catch { }
            const prefix = SHORTENER_DOMAINS.has(startHost) && finalHost && finalHost !== startHost
                ? "Redirects to: "
                : "Redirect hop: ";
            for (let i = 1; i < redirectChain.length; i++) {
                const hopCheck = checkUrlLocally(redirectChain[i]);
                if (hopCheck.reasons.length > 0) {
                    merge(hopCheck.reasons.map(r => `${prefix}${r}`), hopCheck.severity);
                }
            }
        }
    }

    const finalUrl = redirectChain[redirectChain.length - 1] || cleanUrl;
    let finalHostname = localInitial.hostname;
    try {
        finalHostname = normalizeHost(new URL(finalUrl).hostname);
    } catch { }

    // 3. Check URLhaus (free, no API key required)
    if (/^https?:\/\//i.test(finalUrl)) {
        const uh = await checkUrlhaus(finalUrl, finalHostname);
        sources.push("urlhaus");
        if (uh.isBad && uh.reason) {
            merge([uh.reason], "dangerous");
        }
        if (finalUrl !== cleanUrl) {
            const uhOrig = await checkUrlhaus(cleanUrl, localInitial.hostname);
            if (uhOrig.isBad && uhOrig.reason) {
                merge([uhOrig.reason], "dangerous");
            }
        }
    }

    // 4. VirusTotal URL check (API lookup + auto-submit on 404 when key is set; direct report URL always returned)
    let vtReportUrl: string | undefined;
    let vtChecked = false;
    let vtSummary: string | undefined;
    if (/^https?:\/\//i.test(finalUrl)) {
        const vt = await checkVirusTotalUrl(finalUrl, options?.virusTotalApiKey || "");
        vtReportUrl = vt.reportUrl;
        vtChecked = vt.checked;
        vtSummary = vt.summary;
        if (vt.checked) sources.push("virustotal");
        if (vt.isBad && vt.reason) {
            merge([vt.reason], vt.severity);
        }
    }

    return {
        url: cleanUrl,
        finalUrl,
        hostname: localInitial.hostname,
        finalHostname,
        isBad: severity !== "safe",
        severity,
        reasons,
        redirectChain,
        sources,
        vtReportUrl,
        vtChecked,
        vtSummary,
        checkedAt: Date.now()
    };
}

export async function checkFile(
    _: IpcMainInvokeEvent,
    payload: { url: string; filename?: string; contentType?: string; size?: number },
    options?: { virusTotalApiKey?: string }
): Promise<FileCheckResult> {
    const cleanUrl = (payload?.url || "").trim();
    let filename = (payload?.filename || "").trim();
    if (!filename) {
        try {
            const parts = new URL(cleanUrl).pathname.split("/").filter(Boolean);
            filename = decodeURIComponent(parts[parts.length - 1] || "file");
        } catch {
            filename = "file";
        }
    }

    const reasons: string[] = [];
    const sources: string[] = ["local-file-rules"];
    let severity: "safe" | "suspicious" | "dangerous" = "safe";
    let sha256: string | undefined;
    let vtReportUrl: string | undefined;
    let vtChecked = false;
    let vtSummary: string | undefined;

    const merge = (newReasons: string[], newSeverity: "safe" | "suspicious" | "dangerous") => {
        for (const r of newReasons) {
            if (!reasons.includes(r)) reasons.push(r);
        }
        if (newSeverity === "dangerous") severity = "dangerous";
        else if (newSeverity === "suspicious" && severity === "safe") severity = "suspicious";
    };

    // 1. Filename / double-extension / RTLO spoofing check
    const nameCheck = checkFilenameLocally(filename);
    merge(nameCheck.reasons, nameCheck.severity);

    // 2. Check the attachment URL itself against URLhaus / local rules
    const urlLocal = checkUrlLocally(cleanUrl);
    if (urlLocal.reasons.length > 0) {
        merge(urlLocal.reasons, urlLocal.severity);
    }

    // 3. Download file safely (capped at 32 MB), compute SHA-256, check magic bytes
    if (/^https?:\/\//i.test(cleanUrl) && (!payload?.size || payload.size <= MAX_SCAN_BYTES)) {
        const buf = await downloadFileBuffer(cleanUrl, MAX_SCAN_BYTES);
        if (buf && buf.length > 0) {
            sha256 = createHash("sha256").update(buf).digest("hex");
            sources.push("sha256");

            const magicCheck = checkMagicBytesMismatch(buf, filename, payload?.contentType);
            if (magicCheck.isBad && magicCheck.reason) {
                merge([magicCheck.reason], "dangerous");
            }

            // 4. Free hash reputation check (MalwareBazaar — no API key needed)
            const mb = await checkMalwareBazaar(sha256);
            sources.push("malwarebazaar");
            if (mb.isBad && mb.reason) {
                merge([mb.reason], "dangerous");
            }

            // 5. VirusTotal SHA-256 hash lookup (never uploads private files)
            const vt = await checkVirusTotalFileHash(sha256, options?.virusTotalApiKey || "");
            vtReportUrl = vt.reportUrl;
            vtChecked = vt.checked;
            vtSummary = vt.summary;
            if (vt.checked) sources.push("virustotal");
            if (vt.isBad && vt.reason) {
                merge([vt.reason], vt.severity);
            }
        }
    }

    return {
        url: cleanUrl,
        filename,
        sha256,
        isBad: severity !== "safe",
        severity,
        reasons,
        sources,
        vtReportUrl,
        vtChecked,
        vtSummary,
        checkedAt: Date.now()
    };
}
