/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { net, safeStorage } from "electron";

// Verification token via Electron net.request (uses Electron's Chromium network engine with proper TLS fingerprint)
export async function checkToken(_: any, token: string): Promise<{ valid: boolean; user?: any; error?: string; }> {
    return new Promise(resolve => {
        try {
            const req = net.request({
                method: "GET",
                url: "https://discord.com/api/v9/users/@me"
            });

            req.setHeader("Authorization", token);
            req.setHeader("Content-Type", "application/json");

            req.on("response", res => {
                let data = "";
                res.on("data", (chunk: Buffer) => { data += chunk.toString(); });
                res.on("end", () => {
                    if (res.statusCode === 200) {
                        try { resolve({ valid: true, user: JSON.parse(data) }); }
                        catch { resolve({ valid: false, error: "parse_error" }); }
                    } else if (res.statusCode === 401 || res.statusCode === 403) {
                        resolve({ valid: false, error: "unauthorized" });
                    } else if (res.statusCode === 429) {
                        resolve({ valid: false, error: "rate_limited" });
                    } else {
                        resolve({ valid: false, error: `http_${res.statusCode}` });
                    }
                });
            });

            req.on("error", (e: any) => {
                console.error("[TokenImporter] net req error:", e?.message);
                resolve({ valid: false, error: "network_error" });
            });

            req.end();
        } catch (err: any) {
            console.error("[TokenImporter] net exception:", err);
            resolve({ valid: false, error: "exception" });
        }
    });
}

// Encryption du token (appele depuis le renderer)
export async function encryptToken(_: any, token: string): Promise<string | null> {
    try {
        if (!safeStorage.isEncryptionAvailable()) return null;
        const encrypted = safeStorage.encryptString(token);
        return "dQw4w9WgXcQ:" + encrypted.toString("base64");
    } catch {
        return null;
    }
}

export async function decryptTokenNative(_: any, encryptedBase64: string): Promise<string | null> {
    try {
        if (!safeStorage.isEncryptionAvailable()) return null;
        if (!encryptedBase64.startsWith("dQw4w9WgXcQ:")) return null;
        const raw = Buffer.from(encryptedBase64.split("dQw4w9WgXcQ:")[1], "base64");
        return safeStorage.decryptString(raw);
    } catch {
        return null;
    }
}
