import { resolveMusicStream as _fdmResolveMusicStream, startMusicPlayback as _fdmStartMusicPlayback, stopMusicPlayback as _fdmStopMusicPlayback, getMusicPlaybackStatus as _fdmGetMusicPlaybackStatus, controlMusicWindow as _fdmControlMusicWindow } from "../FakeDeafenMute/native";
/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

// ─── Environment detection ────────────────────────────────────────────────────
// Works in Electron (Discord desktop) AND browser extensions (Chrome/Firefox)

const IS_ELECTRON = typeof process !== "undefined" && process.versions?.electron;

let _electronNet: typeof import("electron")["net"] | null = null;
let _BrowserWindow: typeof import("electron")["BrowserWindow"] | null = null;

if (IS_ELECTRON) {
    try {
        const electron = require("electron");
        _electronNet = electron.net;
        _BrowserWindow = electron.BrowserWindow;
    } catch { }
}

// ─── Unified fetch (Electron net OR browser fetch) ────────────────────────────

async function netGet(url: string, headers?: Record<string, string>): Promise<string> {
    const defaultHeaders: Record<string, string> = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        "Accept": "application/json, text/javascript, */*; q=0.01",
        "Referer": "https://soundcloud.com/",
        ...(headers ?? {}),
    };

    if (_electronNet) {
        try {
            const resp = await _electronNet.fetch(url, { headers: defaultHeaders });
            if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
            return resp.text();
        } catch (electronErr: any) {
            const msg = String(electronErr?.message ?? electronErr);
            // Fall back to Node fetch on DNS/network hiccups (e.g. ERR_NAME_NOT_RESOLVED)
            if (/ERR_NAME_NOT_RESOLVED|ERR_CONNECTION|ERR_NETWORK|ERR_INTERNET/i.test(msg)) {
                try {
                    const resp = await fetch(url, { headers: defaultHeaders, signal: AbortSignal.timeout(10000) });
                    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
                    return resp.text();
                } catch (nodeErr: any) {
                    throw new Error(String(nodeErr?.message ?? msg));
                }
            }
            throw electronErr;
        }
    }

    // Browser extension mode: use standard fetch
    // SoundCloud API supports CORS for api-v2.soundcloud.com endpoints
    const resp = await fetch(url, { headers: defaultHeaders });
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    return resp.text();
}

// ─── Dynamic fetch of SoundCloud client_id ─────────────────────────────────
// Same logic as sc_fetch_client_id / sc_parse_js_for_clientid in C:
//   Step 1: GET soundcloud.com → extract <script src="...">
//   Step 2: GET latest JS bundle → search client_id:"XXXXXXXX"

export async function fetchSoundCloudClientId(_?: any): Promise<string | null> {
    try {
        // Step 1: load soundcloud.com
        const html = await netGet("https://soundcloud.com/", {
            "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            "Accept-Language": "en-US,en;q=0.5",
        });

        // Extract JS bundle URLs
        const scriptUrls: string[] = [];
        const re = /<script[^>]+src="(https:\/\/[^"]+\.js[^"]*)"[^>]*>/g;
        let m: RegExpExecArray | null;
        while ((m = re.exec(html)) !== null) {
            const url = m[1];
            if (!url.includes("cookielaw") && !url.includes("analytics") && !url.includes("st-f"))
                scriptUrls.push(url);
        }

        if (scriptUrls.length === 0) return null;

        // Step 2: test JS bundles (search in most recent ones)
        for (const jsUrl of scriptUrls.slice(-5).reverse()) {
            try {
                const js = await netGet(jsUrl);

                // Updated patterns for 2024/2025
                const patterns = [
                    /client_id\s*:\s*"([a-zA-Z0-9]{32})"/,
                    /client_id\s*=\s*"([a-zA-Z0-9]{32})"/,
                    /client_id\s*:\s*'([a-zA-Z0-9]{32})'/,
                    /client_id\s*=\s*'([a-zA-Z0-9]{32})'/,
                    /"client_id"\s*:\s*"([a-zA-Z0-9]{32})"/,
                ];
                for (const pat of patterns) {
                    const match = js.match(pat);
                    if (match?.[1]) return match[1];
                }
            } catch { /* try next */ }
        }

        return null;
    } catch (e: any) {
        console.error("[SoundCloudPlayer] fetchClientId error:", e?.message);
        return null;
    }
}

// ─── Track search ──────────────────────────────────────────────────────

export async function searchSoundCloud(
    _: any,
    query: string,
    clientId: string
): Promise<string | null> {
    try {
        const url = `https://api-v2.soundcloud.com/search/tracks?q=${encodeURIComponent(query)}&client_id=${clientId}&limit=50`;
        return await netGet(url);
    } catch (e: any) {
        const msg = String(e?.message ?? e);
        // Preserve HTTP 401/403 so renderer can refresh an expired client_id
        if (/HTTP\s*40[13]/.test(msg)) {
            throw new Error(msg);
        }
        console.warn("[SoundCloudPlayer] searchSoundCloud network error:", msg);
        return null;
    }
}

// ─── Stream URL resolution ───────────────────────────────────────────

export async function resolveStreamUrl(_: any, url: string, clientId: string): Promise<string | null> {
    try {
        const streamUrl = new URL(url);
        streamUrl.searchParams.set("client_id", clientId);

        const fetchHeaders = {
            "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            "Accept": "*/*",
            "Referer": "https://soundcloud.com/",
        };

        let resp: Response;
        if (_electronNet) {
            resp = await _electronNet.fetch(streamUrl.toString(), { redirect: "follow", headers: fetchHeaders });
        } else {
            resp = await fetch(streamUrl.toString(), { redirect: "follow", headers: fetchHeaders });
        }

        if (!resp.ok) {
            console.error(`[SoundCloudNative] Stream resolution failed: ${resp.status}`);
            return null;
        }

        const text = await resp.text();
        try {
            const json = JSON.parse(text);
            return json.url || null;
        } catch {
            return resp.url;
        }
    } catch (e: any) {
        console.error("[SoundCloudNative] resolveStreamUrl error:", e?.message);
        return null;
    }
}

export async function resolveTrack(
    _: any,
    trackId: string,
    clientId: string
): Promise<string | null> {
    try {
        const url = `https://api-v2.soundcloud.com/tracks/${trackId}?client_id=${clientId}`;
        return await netGet(url);
    } catch (e: any) {
        throw new Error(e?.message ?? String(e));
    }
}

// ─── Listening Together ─────────────────────────────────────────────────────────────────
// Electron : intercept navigation events on BrowserWindow
// Browser extension : intercept clicks on <a> tags pointing to 127.0.0.1/listen

const LISTEN_URL_PREFIX = "https://127.0.0.1/listen?";

export function setupListeningTogetherHandler(_?: any): void {
    // no-op
}

let _listenerInstalled = false;

function _dispatchListenEvent(url: string) {
    try {
        const params = new URL(url).searchParams;
        const scId = params.get("sc_id") ?? "";
        const start = params.get("start") ?? "";
        const userId = params.get("userId") ?? "";
        window.dispatchEvent(new CustomEvent("soundcord-listen-together", { detail: { scId, start, userId } }));
    } catch { }
}

// Browser extension: intercept anchor clicks
function _browserClickHandler(e: MouseEvent) {
    const target = (e.target as HTMLElement)?.closest("a") as HTMLAnchorElement | null;
    if (!target) return;
    const href = target.href || "";
    if (!href.startsWith(LISTEN_URL_PREFIX)) return;
    e.preventDefault();
    e.stopPropagation();
    _dispatchListenEvent(href);
}

export function installListeningTogetherIntercept(_?: any): void {
    if (_listenerInstalled) return;
    _listenerInstalled = true;

    if (IS_ELECTRON && _BrowserWindow) {
        const electron = require("electron") as typeof import("electron");

        // Override shell.openExternal to catch profile button link clicks
        const originalOpenExternal = electron.shell.openExternal;
        electron.shell.openExternal = (url: string, options?: any) => {
            if (typeof url === "string" && url.startsWith(LISTEN_URL_PREFIX)) {
                try {
                    const params = new URL(url).searchParams;
                    const scId = params.get("sc_id") ?? "";
                    const start = params.get("start") ?? "";
                    const userId = params.get("userId") ?? "";
                    electron.BrowserWindow.getAllWindows().forEach(w => {
                        try {
                            const safeId = JSON.stringify(scId);
                            const safeStart = JSON.stringify(start);
                            const safeUserId = JSON.stringify(userId);
                            w.webContents.executeJavaScript(
                                `window.dispatchEvent(new CustomEvent('soundcord-listen-together', { detail: { scId: ${safeId}, start: ${safeStart}, userId: ${safeUserId} } }))`
                            ).catch(() => {});
                        } catch { }
                    });
                } catch { }
                return Promise.resolve();
            }
            return originalOpenExternal.call(electron.shell, url, options);
        };

        // Electron mode: hook BrowserWindow navigation events
        const hook = (win: Electron.BrowserWindow) => {
            win.webContents.on("will-navigate" as any, (event: any, url: string) => {
                if (!url.startsWith(LISTEN_URL_PREFIX)) return;
                event.preventDefault();
                try {
                    const params = new URL(url).searchParams;
                    const scId = params.get("sc_id") ?? "";
                    const start = params.get("start") ?? "";
                    const userId = params.get("userId") ?? "";
                    _BrowserWindow!.getAllWindows().forEach(w => {
                        try {
                            const safeId = JSON.stringify(scId);
                            const safeStart = JSON.stringify(start);
                            const safeUserId = JSON.stringify(userId);
                            w.webContents.executeJavaScript(
                                `window.dispatchEvent(new CustomEvent('soundcord-listen-together', { detail: { scId: ${safeId}, start: ${safeStart}, userId: ${safeUserId} } }))`
                            ).catch(() => {});
                        } catch { }
                    });
                } catch { }
            });
            win.webContents.on("new-window" as any, (event: any, url: string) => {
                if (!url.startsWith(LISTEN_URL_PREFIX)) return;
                event.preventDefault();
                try {
                    const params = new URL(url).searchParams;
                    const scId = params.get("sc_id") ?? "";
                    const start = params.get("start") ?? "";
                    const userId = params.get("userId") ?? "";
                    _BrowserWindow!.getAllWindows().forEach(w => {
                        try {
                            const safeId = JSON.stringify(scId);
                            const safeStart = JSON.stringify(start);
                            const safeUserId = JSON.stringify(userId);
                            w.webContents.executeJavaScript(
                                `window.dispatchEvent(new CustomEvent('soundcord-listen-together', { detail: { scId: ${safeId}, start: ${safeStart}, userId: ${safeUserId} } }))`
                            ).catch(() => {});
                        } catch { }
                    });
                } catch { }
            });
        };
        _BrowserWindow.getAllWindows().forEach(hook);
        electron.app.on("browser-window-created" as any, (_e: any, win: Electron.BrowserWindow) => hook(win));
    } else {
        // Browser extension mode: intercept anchor clicks at document level
        document.addEventListener("click", _browserClickHandler, true);
    }
}


// ─── YouTube & Direct Link Support (using yt-dlp, matching FakeDeafenMute) ────

import { execFile as _execFile } from "node:child_process";
import { existsSync as _existsSync, mkdirSync as _mkdirSync, readFileSync as _readFileSync, writeFileSync as _writeFileSync, rmSync as _rmSync } from "node:fs";
import _path from "node:path";
import _os from "node:os";

const _SC_YTDLP_DIR = _path.join(
    process.env.LOCALAPPDATA || _path.join(_os.homedir(), "AppData", "Local"),
    "Darko FakeDeafenMute"
);
const _SC_LOCAL_YTDLP = _path.join(_SC_YTDLP_DIR, "yt-dlp.exe");
let _scYtDlpCmd: string | null = null;

function _checkYtDlp(bin: string): Promise<boolean> {
    return new Promise(resolve => {
        try {
            _execFile(bin, ["--version"], { timeout: 5000, windowsHide: true }, err => resolve(!err));
        } catch {
            resolve(false);
        }
    });
}

async function _getYtDlpCmd(): Promise<string | null> {
    if (_scYtDlpCmd && (_scYtDlpCmd === "yt-dlp" || _existsSync(_scYtDlpCmd))) {
        return _scYtDlpCmd;
    }
    if (_existsSync(_SC_LOCAL_YTDLP) && await _checkYtDlp(_SC_LOCAL_YTDLP)) {
        _scYtDlpCmd = _SC_LOCAL_YTDLP;
        return _scYtDlpCmd;
    }
    if (await _checkYtDlp("yt-dlp")) {
        _scYtDlpCmd = "yt-dlp";
        return _scYtDlpCmd;
    }
    const exeDirYtDlp = _path.join(_path.dirname(process.execPath), "yt-dlp.exe");
    if (_existsSync(exeDirYtDlp) && await _checkYtDlp(exeDirYtDlp)) {
        _scYtDlpCmd = exeDirYtDlp;
        return _scYtDlpCmd;
    }
    try {
        _mkdirSync(_SC_YTDLP_DIR, { recursive: true });
        const resp = await fetch("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe");
        if (resp.ok) {
            const buf = Buffer.from(await resp.arrayBuffer());
            _writeFileSync(_SC_LOCAL_YTDLP, buf);
            if (await _checkYtDlp(_SC_LOCAL_YTDLP)) {
                _scYtDlpCmd = _SC_LOCAL_YTDLP;
                return _scYtDlpCmd;
            }
        }
    } catch { }
    return null;
}

export async function resolveSoundCloudUrl(_: any, targetUrl: string, clientId: string): Promise<string | null> {
    try {
        const apiUrl = `https://api-v2.soundcloud.com/resolve?url=${encodeURIComponent(targetUrl)}&client_id=${clientId}`;
        return await netGet(apiUrl);
    } catch (e: any) {
        console.error("[SoundCloudPlayer] resolveSoundCloudUrl error:", e?.message);
        return null;
    }
}

export async function searchYouTube(_: any, query: string): Promise<string> {
    const cmd = await _getYtDlpCmd();
    if (!cmd) return JSON.stringify([]);
    const trimmed = query.trim();
    const isUrl = /^https?:\/\//i.test(trimmed);
    const args = isUrl
        ? ["--dump-single-json", "--no-playlist", "--no-warnings", trimmed]
        : [`ytsearch10:${trimmed}`, "--dump-json", "--flat-playlist", "--no-warnings"];

    return new Promise(resolve => {
        _execFile(cmd, args, { timeout: 25000, maxBuffer: 15 * 1024 * 1024, windowsHide: true }, (err, stdout) => {
            if (err || !stdout) {
                resolve(JSON.stringify([]));
                return;
            }
            const tracks: any[] = [];
            const lines = stdout.split(/\r?\n/).filter(Boolean);
            for (const line of lines) {
                try {
                    const info = JSON.parse(line);
                    const id = String(info.id || "");
                    if (!id) continue;
                    const pageUrl = info.webpage_url || info.url || `https://www.youtube.com/watch?v=${id}`;
                    const thumb = info.thumbnail
                        || (Array.isArray(info.thumbnails) && info.thumbnails.length ? info.thumbnails[info.thumbnails.length - 1].url : "")
                        || `https://i.ytimg.com/vi/${id}/hqdefault.jpg`;
                    tracks.push({
                        id: `yt_${id}`,
                        title: String(info.title || "YouTube Track"),
                        artist: String(info.uploader || info.channel || "YouTube"),
                        artworkUrl: String(thumb),
                        streamUrl: String(pageUrl),
                        durationMs: Math.round((Number(info.duration) || 0) * 1000),
                        source: "youtube",
                        externalUrl: String(pageUrl),
                    });
                } catch { }
            }
            resolve(JSON.stringify(tracks));
        });
    });
}

function _sniffAudioMime(buf: Buffer, fallback: string): string {
    if (buf.length >= 12) {
        if (buf[0] === 0x49 && buf[1] === 0x44 && buf[2] === 0x33) return "audio/mpeg"; // ID3
        if (buf[0] === 0xff && (buf[1] & 0xe0) === 0xe0) return "audio/mpeg"; // MP3 frame
        if (buf.slice(4, 8).toString("ascii") === "ftyp") return "audio/mp4"; // M4A / MP4
        if (buf[0] === 0x1a && buf[1] === 0x45 && buf[2] === 0xdf && buf[3] === 0xa3) return "audio/webm"; // WebM
        if (buf.slice(0, 4).toString("ascii") === "OggS") return "audio/ogg"; // Ogg
        if (buf.slice(0, 4).toString("ascii") === "RIFF") return "audio/wav"; // WAV
        if (buf.slice(0, 4).toString("ascii") === "fLaC") return "audio/flac"; // FLAC
    }
    return fallback;
}

function _runYtDlpDownload(cmd: string, pageUrl: string, extraArgs: string[] = [], fmt = "bestaudio[ext=webm]/bestaudio[acodec=opus]/bestaudio[ext=mp3]/bestaudio[ext=ogg]/bestaudio[ext=m4a]/bestaudio/18"): Promise<{ ok: boolean; base64?: string; mimeType?: string; error?: string }> {
    const tmpBase = _path.join(_os.tmpdir(), `dc_yt_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`);
    return new Promise(resolve => {
        _execFile(
            cmd,
            ["--no-playlist", "--no-warnings", "--quiet", "--no-progress", "--no-part", "--force-overwrites", "-f", fmt, ...extraArgs, "-o", `${tmpBase}.%(ext)s`, pageUrl],
            { timeout: 60000, maxBuffer: 5 * 1024 * 1024, windowsHide: true },
            err => {
                const exts = ["m4a", "webm", "opus", "mp3", "ogg", "mp4", "aac"];
                for (const ext of exts) {
                    const candidate = `${tmpBase}.${ext}`;
                    if (_existsSync(candidate)) {
                        try {
                            const data = _readFileSync(candidate);
                            _rmSync(candidate, { force: true });
                            if (data.length > 0) {
                                const extMime = (ext === "m4a" || ext === "mp4" || ext === "aac") ? "audio/mp4"
                                    : ext === "mp3" ? "audio/mpeg"
                                    : (ext === "ogg" || ext === "opus") ? "audio/ogg"
                                    : "audio/webm";
                                const mime = _sniffAudioMime(data, extMime);
                                resolve({ ok: true, base64: data.toString("base64"), mimeType: mime });
                                return;
                            }
                        } catch (e: any) {
                            resolve({ ok: false, error: e?.message || "Failed reading audio" });
                            return;
                        }
                    }
                }
                resolve({ ok: false, error: err?.message || "Audio file not produced" });
            }
        );
    });
}

function _extractYouTubeId(url: string): string | null {
    const m = url.match(/(?:v=|youtu\.be\/|shorts\/|embed\/)([A-Za-z0-9_-]{11})/);
    return m ? m[1] : null;
}

async function _fetchPipedAudioUrl(videoId: string): Promise<string | null> {
    const instances = [
        "https://pipedapi.kavin.rocks",
        "https://pipedapi.adminforge.de",
        "https://api.piped.private.coffee",
    ];
    for (const base of instances) {
        try {
            const resp = await fetch(`${base}/streams/${videoId}`, { signal: AbortSignal.timeout(6000) });
            if (!resp.ok) continue;
            const data: any = await resp.json();
            const streams: any[] = Array.isArray(data?.audioStreams) ? data.audioStreams : [];
            const sorted = streams
                .filter(s => typeof s?.url === "string" && s.url.startsWith("http"))
                .sort((a, b) => (Number(b.bitrate || 0) - Number(a.bitrate || 0)));
            const best = sorted.find(s => /webm|opus|ogg|mpeg|mp3/i.test(String(s.mimeType || ""))) || sorted.find(s => /mp4|m4a/i.test(String(s.mimeType || ""))) || sorted[0];
            if (best?.url) return best.url;
        } catch {}
    }
    return null;
}

async function _fetchInvidiousAudioUrl(videoId: string): Promise<string | null> {
    const instances = [
        "https://inv.nadeko.net",
        "https://invidious.nerdvpn.de",
        "https://iv.ggtyler.dev",
    ];
    for (const base of instances) {
        try {
            const resp = await fetch(`${base}/api/v1/videos/${videoId}`, { signal: AbortSignal.timeout(6000) });
            if (!resp.ok) continue;
            const data: any = await resp.json();
            const formats: any[] = Array.isArray(data?.adaptiveFormats) ? data.adaptiveFormats : [];
            const audio = formats
                .filter(f => typeof f?.url === "string" && String(f.type || "").startsWith("audio/"))
                .sort((a, b) => (Number(b.bitrate || 0) - Number(a.bitrate || 0)));
            const best = audio.find(f => /audio\/webm|opus|ogg|mpeg/i.test(String(f.type || ""))) || audio.find(f => /audio\/mp4/i.test(String(f.type || ""))) || audio[0];
            if (best?.url) return best.url;
        } catch {}
    }
    return null;
}

async function _downloadUrlToBase64(url: string): Promise<{ ok: boolean; base64?: string; mimeType?: string }> {
    try {
        const resp = await fetch(url, { signal: AbortSignal.timeout(25000), headers: { "User-Agent": "Mozilla/5.0" } });
        if (!resp.ok) return { ok: false };
        const ct = resp.headers.get("content-type") || "audio/mp4";
        const buf = Buffer.from(await resp.arrayBuffer());
        if (buf.length < 1024) return { ok: false };
        const mime = _sniffAudioMime(buf, ct.split(";")[0].trim() || "audio/mp4");
        return { ok: true, base64: buf.toString("base64"), mimeType: mime };
    } catch {
        return { ok: false };
    }
}

export async function downloadYouTubeAudio(_: any, pageUrl: string): Promise<{ ok: boolean; base64?: string; mimeType?: string; error?: string }> {
    try {
        const fdm = await _fdmResolveMusicStream(undefined, pageUrl);
        if (fdm?.ok && fdm.base64) {
            const buf = Buffer.from(fdm.base64, "base64");
            const mime = _sniffAudioMime(buf, fdm.mimeType || "audio/webm");
            return { ok: true, base64: fdm.base64, mimeType: mime };
        }
    } catch {}
    const cmd = await _getYtDlpCmd();
    if (cmd) {
        const strategies: string[][] = [
            [],
            ["--force-ipv4"],
            ["--extractor-args", "youtube:player_client=android"],
            ["--extractor-args", "youtube:player_client=ios"],
            ["--extractor-args", "youtube:player_client=tv_embedded"],
            ["--extractor-args", "youtube:player_client=web_safari"],
            ["-x", "--audio-format", "mp3"],
        ];
        for (const extra of strategies) {
            const res = await _runYtDlpDownload(cmd, pageUrl, extra);
            if (res.ok) return res;
        }
    }

    // API fallbacks (Piped / Invidious) -> fetch to base64 so Electron <audio> plays reliably
    const vid = _extractYouTubeId(pageUrl);
    if (vid) {
        const pipedUrl = await _fetchPipedAudioUrl(vid);
        if (pipedUrl) {
            const dl = await _downloadUrlToBase64(pipedUrl);
            if (dl.ok) return dl;
        }
        const invUrl = await _fetchInvidiousAudioUrl(vid);
        if (invUrl) {
            const dl = await _downloadUrlToBase64(invUrl);
            if (dl.ok) return dl;
        }
    }

    return { ok: false, error: cmd ? "All YouTube audio fallbacks failed" : "yt-dlp not found and API fallbacks failed" };
}

export async function resolveYouTubeAudio(_: any, pageUrl: string): Promise<{ ok: boolean; url?: string; base64?: string; mimeType?: string; error?: string }> {
    // Primary path: local yt-dlp download preferring WebM/Opus/MP3 (always decodes in Electron <audio>)
    const cmd = await _getYtDlpCmd();
    if (cmd) {
        const strategies: string[][] = [
            [],
            ["--force-ipv4"],
            ["--extractor-args", "youtube:player_client=android"],
            ["--extractor-args", "youtube:player_client=tv_embedded"],
            ["--extractor-args", "youtube:player_client=web_safari"],
            ["--extractor-args", "youtube:player_client=ios"],
            ["-x", "--audio-format", "mp3"],
        ];
        for (const extra of strategies) {
            const dl = await _runYtDlpDownload(cmd, pageUrl, extra);
            if (dl.ok) return dl;
        }
    }

    // Secondary path: reuse Darkos Utility Plugin's proven resolver (yt-dlp + InnerTube candidates)
    try {
        const fdm = await _fdmResolveMusicStream(undefined, pageUrl);
        if (fdm?.ok && fdm.base64) {
            const buf = Buffer.from(fdm.base64, "base64");
            const mime = _sniffAudioMime(buf, fdm.mimeType || "audio/webm");
            return { ok: true, base64: fdm.base64, mimeType: mime };
        }
    } catch {}

    // Final fallback chain: Piped / Invidious APIs downloaded to base64
    return downloadYouTubeAudio(undefined, pageUrl);
}


export async function playYouTubeInWindow(_: any, pageUrl: string): Promise<{ ok: boolean; mode?: string; base64?: string; mimeType?: string; message?: string }> {
    try {
        try { await _fdmStopMusicPlayback(undefined); } catch {}
        return await _fdmStartMusicPlayback(undefined, pageUrl, "soundcord_player");
    } catch (e: any) {
        return { ok: false, message: String(e?.message ?? e) };
    }
}

export async function stopYouTubeWindow(_?: any): Promise<void> {
    try {
        await _fdmStopMusicPlayback(undefined);
    } catch {}
}

export async function getYouTubeWindowStatus(_?: any): Promise<{ playing: boolean }> {
    try {
        const st = await _fdmGetMusicPlaybackStatus(undefined);
        return { playing: Boolean(st?.playing) };
    } catch {
        return { playing: false };
    }
}

export async function controlYouTubeWindow(
    _: any,
    action: "pause" | "play" | "toggle" | "volume" | "seek" | "status",
    value?: number
): Promise<{ ok: boolean; playing?: boolean; paused?: boolean; ended?: boolean; currentTime?: number; duration?: number }> {
    try {
        return await _fdmControlMusicWindow(undefined, action, value);
    } catch {
        return { ok: false, playing: false, paused: true, currentTime: 0, duration: 0 };
    }
}
