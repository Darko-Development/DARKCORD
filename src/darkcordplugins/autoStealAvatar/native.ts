/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { app, dialog, IpcMainInvokeEvent, shell } from "electron";
import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";

interface HistoryEntry {
    avatarHash: string;
    filename: string;
    savedAt: string;
    url: string;
    username: string;
    scope: string;
}

function getBaseDir(customDir?: string | null): string {
    const trimmed = typeof customDir === "string" ? customDir.trim() : "";
    if (trimmed) return trimmed;
    return path.join(app.getPath("userData"), "DarkcordAvatarCache");
}

function sanitizePart(input: string): string {
    const cleaned = (input || "user")
        .replace(/[<>:"/\\|?*\x00-\x1F]/g, "_")
        .replace(/\.+$/g, "")
        .trim();
    return cleaned || "user";
}

async function resolveUserFolder(baseDir: string, userId: string, username: string): Promise<string> {
    await mkdir(baseDir, { recursive: true });
    const safeId = sanitizePart(userId);
    const suffix = `_${safeId}`;
    try {
        const entries = await readdir(baseDir, { withFileTypes: true });
        const existing = entries.find(e => e.isDirectory() && (e.name === safeId || e.name.endsWith(suffix)));
        if (existing) {
            return path.join(baseDir, existing.name);
        }
    } catch { }
    const folderName = `${sanitizePart(username)}_${safeId}`;
    const folderPath = path.join(baseDir, folderName);
    await mkdir(folderPath, { recursive: true });
    return folderPath;
}

function formatTimestamp(date: Date): string {
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}_${pad(date.getHours())}-${pad(date.getMinutes())}-${pad(date.getSeconds())}`;
}

function inferExtension(avatarHash: string, contentType: string | null): string {
    if (avatarHash.startsWith("a_")) return "gif";
    const ct = (contentType || "").toLowerCase();
    if (ct.includes("gif")) return "gif";
    if (ct.includes("webp")) return "webp";
    if (ct.includes("jpeg") || ct.includes("jpg")) return "jpg";
    return "png";
}

export async function pickDirectory(_event: IpcMainInvokeEvent): Promise<string | null> {
    const res = await dialog.showOpenDialog({
        title: "Choose Auto Steal Avatar Cache Folder",
        properties: ["openDirectory", "createDirectory"]
    });
    if (res.canceled || !res.filePaths.length) return null;
    return res.filePaths[0];
}

export async function getDefaultCacheDir(_event: IpcMainInvokeEvent): Promise<string> {
    return getBaseDir(null);
}

export async function saveAvatar(
    _event: IpcMainInvokeEvent,
    payload: {
        userId: string;
        username: string;
        avatarHash: string;
        avatarUrl: string;
        scope?: string;
        baseDir?: string | null;
    }
): Promise<{ ok: boolean; skipped?: boolean; path?: string; folder?: string; filename?: string; error?: string }> {
    try {
        const baseDir = getBaseDir(payload.baseDir);
        const folder = await resolveUserFolder(baseDir, payload.userId, payload.username);
        const safeHash = sanitizePart(payload.avatarHash);
        const scope = payload.scope || "global";

        // Skip if this exact avatar hash is already saved in the user's folder
        try {
            const files = await readdir(folder);
            const dup = files.find(f => f.includes(`_${safeHash}.`));
            if (dup) {
                return { ok: true, skipped: true, path: path.join(folder, dup), folder, filename: dup };
            }
        } catch { }

        const res = await fetch(payload.avatarUrl);
        if (!res.ok) {
            return { ok: false, folder, error: `HTTP ${res.status}` };
        }

        const ext = inferExtension(safeHash, res.headers.get("content-type"));
        const buffer = Buffer.from(await res.arrayBuffer());
        const ts = formatTimestamp(new Date());
        const scopePrefix = scope === "global" ? "" : `${sanitizePart(scope)}_`;
        const filename = `${ts}_${scopePrefix}${safeHash}.${ext}`;
        const dest = path.join(folder, filename);

        await writeFile(dest, buffer);

        // Append metadata to history.json inside the user's cache folder
        const historyPath = path.join(folder, "history.json");
        let history: HistoryEntry[] = [];
        try {
            if (existsSync(historyPath)) {
                const raw = await readFile(historyPath, "utf8");
                const parsed = JSON.parse(raw);
                if (Array.isArray(parsed)) history = parsed;
            }
        } catch { }

        history.push({
            avatarHash: payload.avatarHash,
            filename,
            savedAt: new Date().toISOString(),
            url: payload.avatarUrl,
            username: payload.username,
            scope
        });
        await writeFile(historyPath, JSON.stringify(history, null, 2), "utf8");

        return { ok: true, skipped: false, path: dest, folder, filename };
    } catch (e: any) {
        return { ok: false, error: String(e?.message ?? e) };
    }
}

export async function openUserFolder(
    _event: IpcMainInvokeEvent,
    payload: { userId: string; username: string; baseDir?: string | null }
): Promise<{ ok: boolean; folder?: string; error?: string }> {
    try {
        const baseDir = getBaseDir(payload.baseDir);
        const folder = await resolveUserFolder(baseDir, payload.userId, payload.username);
        const err = await shell.openPath(folder);
        if (err) return { ok: false, folder, error: err };
        return { ok: true, folder };
    } catch (e: any) {
        return { ok: false, error: String(e?.message ?? e) };
    }
}

export async function getUserCacheStats(
    _event: IpcMainInvokeEvent,
    payload: { userId: string; username: string; baseDir?: string | null }
): Promise<{ folder: string; count: number }> {
    try {
        const baseDir = getBaseDir(payload.baseDir);
        const folder = await resolveUserFolder(baseDir, payload.userId, payload.username);
        const files = await readdir(folder);
        const count = files.filter(f => /\.(png|gif|webp|jpe?g)$/i.test(f)).length;
        return { folder, count };
    } catch {
        return { folder: "", count: 0 };
    }
}
