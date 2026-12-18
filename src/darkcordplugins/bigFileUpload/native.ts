/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { dialog, IpcMainInvokeEvent } from "electron";
import { readFile } from "node:fs/promises";
import path from "node:path";

function toUint8Array(data: ArrayBuffer | Uint8Array | Buffer): Uint8Array {
    if (data instanceof Uint8Array) return data;
    if (typeof Buffer !== "undefined" && Buffer.isBuffer(data)) {
        return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    }
    return new Uint8Array(data);
}

function makeBlob(data: ArrayBuffer | Uint8Array | Buffer, fileType: string): Blob {
    const bytes = toUint8Array(data);
    const copy = bytes.slice().buffer;
    return new Blob([copy], { type: fileType || "application/octet-stream" });
}

function guessMime(fileName: string): string {
    const ext = path.extname(fileName).toLowerCase();
    const map: Record<string, string> = {
        ".png": "image/png",
        ".jpg": "image/jpeg",
        ".jpeg": "image/jpeg",
        ".gif": "image/gif",
        ".webp": "image/webp",
        ".mp4": "video/mp4",
        ".webm": "video/webm",
        ".mov": "video/quicktime",
        ".mkv": "video/x-matroska",
        ".mp3": "audio/mpeg",
        ".wav": "audio/wav",
        ".ogg": "audio/ogg",
        ".zip": "application/zip",
        ".rar": "application/vnd.rar",
        ".7z": "application/x-7z-compressed",
        ".pdf": "application/pdf",
        ".txt": "text/plain",
        ".json": "application/json",
    };
    return map[ext] || "application/octet-stream";
}

export async function pickAndUploadFile(
    _event: IpcMainInvokeEvent,
    options: {
        uploader: string;
        gofileToken?: string;
        catboxUserHash?: string;
        litterboxTime?: string;
        custom?: {
            url: string;
            fileFormName: string;
            args: Record<string, string>;
            headers: Record<string, string>;
            responseType: string;
            urlPath: string[];
        };
    }
): Promise<{ canceled?: boolean; ok?: boolean; url?: string; fileName?: string; usedHost?: string; error?: string }> {
    const picked = await dialog.showOpenDialog({
        title: "Select a file to upload",
        properties: ["openFile"],
    });
    if (picked.canceled || !picked.filePaths.length) {
        return { canceled: true };
    }

    const filePath = picked.filePaths[0];
    const fileName = path.basename(filePath);
    const mime = guessMime(fileName);

    let fileBytes: Buffer;
    try {
        fileBytes = await readFile(filePath);
    } catch (e: any) {
        return { ok: false, fileName, error: `Could not read file: ${e?.message ?? e}` };
    }

    if (!fileBytes.length) {
        return { ok: false, fileName, error: "File is empty." };
    }

    const tryGoFile = async (): Promise<string> => {
        const res = await uploadFileToGofileNative(null, fileBytes, fileName, mime, options.gofileToken || undefined);
        const dl = res?.data?.downloadPage;
        if (res?.status === "ok" && typeof dl === "string" && dl.startsWith("http")) return dl;
        throw new Error(res?.status || "GoFile upload failed");
    };

    const tryLitterbox = async (): Promise<string> => {
        const url = await uploadFileToLitterboxNative(null, fileBytes, fileName, mime, options.litterboxTime || "24h");
        if (url && /^https?:\/\//.test(url)) return url.trim();
        throw new Error(`Litterbox returned: ${url}`);
    };

    const try0x0 = async (): Promise<string> => {
        const url = await uploadFileTo0x0Native(null, fileBytes, fileName, mime);
        if (url && /^https?:\/\//.test(url)) return url.trim();
        throw new Error(`0x0.st returned: ${url}`);
    };

    const tryCatbox = async (): Promise<string> => {
        const url = await uploadFileToCatboxNative(null, "https://catbox.moe/user/api.php", fileBytes, fileName, mime, options.catboxUserHash || "");
        if (url && /^https?:\/\//.test(url)) return url.trim();
        throw new Error(`Catbox returned: ${url}`);
    };

    if (options.uploader === "Custom" && options.custom?.url) {
        try {
            const url = await uploadFileCustomNative(
                null,
                options.custom.url,
                fileBytes,
                fileName,
                mime,
                options.custom.fileFormName || "file",
                options.custom.args || {},
                options.custom.headers || {},
                options.custom.responseType || "Text",
                options.custom.urlPath || []
            );
            return { ok: true, url, fileName, usedHost: "Custom" };
        } catch (e: any) {
            return { ok: false, fileName, error: String(e?.message ?? e) };
        }
    }

    // GoFile creates a brand-new unique link every single upload (no broken hash deduplication).
    // Catbox is excluded from automatic priority/fallback because it deduplicates by hash and can return broken 0-byte links.
    const order: Array<{ name: string; fn: () => Promise<string> }> = [
        { name: "GoFile", fn: tryGoFile },
        { name: "Litterbox", fn: tryLitterbox },
        { name: "0x0.st", fn: try0x0 },
    ];
    const requested = (options.uploader || "").toLowerCase();
    if (requested && requested !== "gofile" && requested !== "catbox") {
        const chosenIdx = order.findIndex(o => o.name.toLowerCase().startsWith(requested));
        if (chosenIdx > 0) {
            const [chosen] = order.splice(chosenIdx, 1);
            order.unshift(chosen);
        }
    }

    const errors: string[] = [];
    for (const host of order) {
        try {
            const url = await host.fn();
            return { ok: true, url, fileName, usedHost: host.name };
        } catch (e: any) {
            errors.push(`${host.name}: ${String(e?.message ?? e)}`);
        }
    }

    return { ok: false, fileName, error: errors.join(" | ") };
}

export async function uploadFileToGofileNative(
    _,
    fileBuffer: ArrayBuffer | Uint8Array | Buffer,
    fileName: string,
    fileType: string,
    token?: string
): Promise<any> {
    try {
        const serverRes = await fetch("https://api.gofile.io/servers");
        if (!serverRes.ok) throw new Error(`GoFile server lookup failed: HTTP ${serverRes.status}`);
        const serverData = await serverRes.json();
        const servers = serverData?.data?.servers;
        if (!Array.isArray(servers) || servers.length === 0) throw new Error("No GoFile servers available");
        const server = servers[Math.floor(Math.random() * servers.length)].name;

        const formData = new FormData();
        formData.append("file", makeBlob(fileBuffer, fileType), fileName);
        if (token) formData.append("token", token);

        const response = await fetch(`https://${server}.gofile.io/contents/uploadfile`, {
            method: "POST",
            body: formData,
        });
        if (!response.ok) {
            const legacyData = new FormData();
            legacyData.append("file", makeBlob(fileBuffer, fileType), fileName);
            if (token) legacyData.append("token", token);
            const legacy = await fetch(`https://${server}.gofile.io/uploadFile`, {
                method: "POST",
                body: legacyData,
            });
            return await legacy.json();
        }
        return await response.json();
    } catch (error) {
        console.error("[BigFileUpload] GoFile upload error:", error);
        throw error;
    }
}

export async function uploadFileTo0x0Native(
    _,
    fileBuffer: ArrayBuffer | Uint8Array | Buffer,
    fileName: string,
    fileType: string
): Promise<string> {
    try {
        const formData = new FormData();
        formData.append("file", makeBlob(fileBuffer, fileType), fileName);
        const response = await fetch("https://0x0.st", {
            method: "POST",
            body: formData,
            headers: { "User-Agent": "Darkcord/1.22" },
        });
        if (!response.ok) throw new Error(`0x0.st HTTP ${response.status}`);
        return (await response.text()).trim();
    } catch (error) {
        console.error("[BigFileUpload] 0x0.st upload error:", error);
        throw error;
    }
}

export async function uploadFileToCatboxNative(
    _,
    url: string,
    fileBuffer: ArrayBuffer | Uint8Array | Buffer,
    fileName: string,
    fileType: string,
    userHash: string
): Promise<string> {
    try {
        const formData = new FormData();
        formData.append("reqtype", "fileupload");
        if (userHash) formData.append("userhash", userHash);
        formData.append("fileToUpload", makeBlob(fileBuffer, fileType), fileName);
        const response = await fetch(url, { method: "POST", body: formData });
        if (!response.ok) throw new Error(`Catbox HTTP ${response.status}`);
        const resultUrl = (await response.text()).trim();
        // Verify Catbox didn't return a broken 0-byte deduplicated link
        if (/^https?:\/\//.test(resultUrl)) {
            try {
                const head = await fetch(resultUrl, { method: "HEAD" });
                const len = Number(head.headers.get("content-length") || "-1");
                if (!head.ok || len === 0) {
                    throw new Error(`Catbox returned empty/broken link (${resultUrl})`);
                }
            } catch (verifyErr: any) {
                if (String(verifyErr?.message || "").includes("empty/broken")) throw verifyErr;
            }
        }
        return resultUrl;
    } catch (error) {
        console.error("[BigFileUpload] Catbox upload error:", error);
        throw error;
    }
}

export async function uploadFileToLitterboxNative(
    _,
    fileBuffer: ArrayBuffer | Uint8Array | Buffer,
    fileName: string,
    fileType: string,
    time: string
): Promise<string> {
    try {
        const formData = new FormData();
        formData.append("reqtype", "fileupload");
        formData.append("time", time || "24h");
        formData.append("fileToUpload", makeBlob(fileBuffer, fileType), fileName);
        const response = await fetch("https://litterbox.catbox.moe/resources/internals/api.php", {
            method: "POST",
            body: formData,
        });
        if (!response.ok) throw new Error(`Litterbox HTTP ${response.status}`);
        return (await response.text()).trim();
    } catch (error) {
        console.error("[BigFileUpload] Litterbox upload error:", error);
        throw error;
    }
}

export async function uploadFileCustomNative(
    _,
    url: string,
    fileBuffer: ArrayBuffer | Uint8Array | Buffer,
    fileName: string,
    fileType: string,
    fileFormName: string,
    customArgs: Record<string, string>,
    customHeaders: Record<string, string>,
    responseType: string,
    urlPath: string[]
): Promise<string> {
    try {
        const formData = new FormData();
        formData.append(fileFormName, makeBlob(fileBuffer, fileType), fileName);
        for (const [key, value] of Object.entries(customArgs)) {
            if (key) formData.append(key, value);
        }
        delete customHeaders["Content-Type"];
        delete customHeaders["content-type"];
        const headers = new Headers(customHeaders);
        const uploadResponse = await fetch(url, { method: "POST", body: formData, headers });
        if (!uploadResponse.ok) {
            throw new Error(`HTTP error! status: ${uploadResponse.status}`);
        }
        const uploadResult = responseType === "JSON" ? await uploadResponse.json() : await uploadResponse.text();
        if (responseType === "JSON") {
            let current = uploadResult;
            for (const key of urlPath) {
                if (current[key] === undefined) throw new Error(`Invalid URL path: ${urlPath.join(".")}`);
                current = current[key];
            }
            return String(current).trim();
        }
        return String(uploadResult).trim();
    } catch (error) {
        console.error("[BigFileUpload] Custom upload error:", error);
        throw error;
    }
}
