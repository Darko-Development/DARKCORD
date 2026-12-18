/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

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
    checkedAt: number;
}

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
    "lovebird.guru",
    "trulove.guru",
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
    "imageshare.best",
    "screenshot.best",
    "gaming-at-my.best",
    "grabify.me",
    "tracker.gg-free.com",
    "bmwforum.co",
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

    // Direct IP logger check (exact or subdomain)
    for (const bad of IP_LOGGER_DOMAINS) {
        const cleanBad = normalizeHost(bad);
        if (host === cleanBad || host.endsWith("." + cleanBad)) {
            reasons.push(`Known IP logger / tracker (${cleanBad})`);
            escalate("dangerous");
            break;
        }
    }

    // Raw public IP address
    if (isIpv4(host) && !isPrivateIp(host)) {
        reasons.push(`Direct raw IP address URL (${host})`);
        escalate("suspicious");
    }

    // Punycode / IDN homograph
    if (host.includes("xn--")) {
        reasons.push("Punycode/IDN lookalike domain (possible homograph attack)");
        escalate("suspicious");
    }

    // Userinfo '@' trick
    if (parsed.username || parsed.password) {
        reasons.push("URL contains embedded credentials/@ spoofing");
        escalate("suspicious");
    }

    // Phishing keyword patterns (ignore legitimate domains)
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

    // Dangerous executable download extension
    const pathnameLower = parsed.pathname.toLowerCase();
    for (const ext of DANGEROUS_EXTENSIONS) {
        if (pathnameLower.endsWith(ext)) {
            reasons.push(`Direct link to potentially dangerous file (${ext})`);
            escalate("dangerous");
            break;
        }
    }

    // Suspicious TLD combined with auth/gift/account words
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

        // Some servers reject HEAD; fall back to GET with immediate cancel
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
    // Check full URL first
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

    // Check host if URL wasn't explicitly listed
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

async function checkVirusTotal(url: string, apiKey: string): Promise<{ isBad: boolean; reason?: string }> {
    const key = apiKey.trim();
    if (!key) return { isBad: false };
    try {
        const urlId = Buffer.from(url).toString("base64").replace(/=+$/g, "").replace(/\+/g, "-").replace(/\//g, "_");
        const res = await fetchWithTimeout(`https://www.virustotal.com/api/v3/urls/${urlId}`, {
            method: "GET",
            headers: { "x-apikey": key }
        }, 7000);
        if (!res.ok) return { isBad: false };
        const data: any = await res.json();
        const stats = data?.data?.attributes?.last_analysis_stats;
        if (!stats) return { isBad: false };
        const malicious = Number(stats.malicious || 0);
        const suspicious = Number(stats.suspicious || 0);
        if (malicious >= 1) {
            return { isBad: true, reason: `VirusTotal flagged (${malicious} malicious, ${suspicious} suspicious)` };
        }
        if (suspicious >= 2) {
            return { isBad: true, reason: `VirusTotal suspicious (${suspicious} engines)` };
        }
    } catch { }
    return { isBad: false };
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

    // 2. Safely follow redirects (catches shortened IP loggers & hidden redirects)
    const shouldFollow = options?.followRedirects !== false;
    let redirectChain = [cleanUrl];
    if (shouldFollow && /^https?:\/\//i.test(cleanUrl)) {
        redirectChain = await followRedirectsSafely(cleanUrl, 8);
        if (redirectChain.length > 1) {
            sources.push("redirect-trace");
            const startHost = localInitial.hostname;
            const finalHost = normalizeHost(new URL(redirectChain[redirectChain.length - 1]).hostname);
            if (SHORTENER_DOMAINS.has(startHost) && finalHost && finalHost !== startHost) {
                for (let i = 1; i < redirectChain.length; i++) {
                    const hopCheck = checkUrlLocally(redirectChain[i]);
                    if (hopCheck.reasons.length > 0) {
                        merge(hopCheck.reasons.map(r => `Redirects to: ${r}`), hopCheck.severity);
                    }
                }
            } else {
                for (let i = 1; i < redirectChain.length; i++) {
                    const hopCheck = checkUrlLocally(redirectChain[i]);
                    if (hopCheck.reasons.length > 0) {
                        merge(hopCheck.reasons.map(r => `Redirect hop: ${r}`), hopCheck.severity);
                    }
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
        // Also check original URL if different
        if (finalUrl !== cleanUrl) {
            const uhOrig = await checkUrlhaus(cleanUrl, localInitial.hostname);
            if (uhOrig.isBad && uhOrig.reason) {
                merge([uhOrig.reason], "dangerous");
            }
        }
    }

    // 4. Optional VirusTotal check
    const vtKey = options?.virusTotalApiKey?.trim();
    if (vtKey && /^https?:\/\//i.test(finalUrl)) {
        const vt = await checkVirusTotal(finalUrl, vtKey);
        sources.push("virustotal");
        if (vt.isBad && vt.reason) {
            merge([vt.reason], "dangerous");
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
        checkedAt: Date.now()
    };
}
