/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { execFile, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import os from "node:os";
import path from "node:path";

export interface OllamaModelInfo {
    name: string;
    size?: number;
    parameterSize?: string;
    family?: string;
    quantization?: string;
}

export interface OllamaDetectionResult {
    ok: boolean;
    running: boolean;
    installed: boolean;
    baseUrl: string;
    models: OllamaModelInfo[];
    error?: string;
}

export interface OllamaChatMessage {
    role: "system" | "user" | "assistant";
    content: string;
    images?: string[];
}

export interface OllamaChatOptions {
    baseUrl?: string;
    model: string;
    messages: OllamaChatMessage[];
    temperature?: number;
    maxTokens?: number;
}

const DEFAULT_OLLAMA_URLS = ["http://127.0.0.1:11434", "http://localhost:11434"];

function normalizeBaseUrl(raw?: string): string {
    const trimmed = String(raw ?? "").trim().replace(/\/+$/, "");
    if (!trimmed) return DEFAULT_OLLAMA_URLS[0];
    if (/^https?:\/\//i.test(trimmed)) return trimmed;
    return `http://${trimmed}`;
}

function findOllamaBinary(): string | null {
    const candidates: string[] = ["ollama"];
    if (process.platform === "win32") {
        const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
        candidates.push(
            path.join(localAppData, "Programs", "Ollama", "ollama.exe"),
            "C:\\Program Files\\Ollama\\ollama.exe"
        );
    } else {
        candidates.push("/usr/local/bin/ollama", "/usr/bin/ollama", "/opt/homebrew/bin/ollama");
    }
    for (const candidate of candidates) {
        if (candidate === "ollama" || existsSync(candidate)) {
            return candidate;
        }
    }
    return null;
}

function runOllamaListCli(bin: string): Promise<{ ok: boolean; models: OllamaModelInfo[] }> {
    return new Promise(resolve => {
        try {
            execFile(bin, ["list"], { timeout: 5000, windowsHide: true }, (err, stdout) => {
                if (err || !stdout) {
                    resolve({ ok: false, models: [] });
                    return;
                }
                const lines = stdout.split(/\r?\n/).map(l => l.trim()).filter(Boolean);
                const models: OllamaModelInfo[] = [];
                for (const line of lines) {
                    if (/^NAME\s+ID\s+SIZE/i.test(line)) continue;
                    const parts = line.split(/\s{2,}/);
                    const name = parts[0]?.trim();
                    if (!name) continue;
                    models.push({ name });
                }
                resolve({ ok: true, models });
            });
        } catch {
            resolve({ ok: false, models: [] });
        }
    });
}

async function fetchTagsFromUrl(baseUrl: string, timeoutMs = 2500): Promise<OllamaModelInfo[] | null> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
        const res = await fetch(`${baseUrl}/api/tags`, {
            method: "GET",
            headers: { "Accept": "application/json" },
            signal: controller.signal,
        });
        if (!res.ok) return null;
        const data = await res.json().catch(() => null) as { models?: any[] } | null;
        if (!data || !Array.isArray(data.models)) return null;
        return data.models
            .map(m => ({
                name: String(m?.name || m?.model || "").trim(),
                size: typeof m?.size === "number" ? m.size : undefined,
                parameterSize: m?.details?.parameter_size ? String(m.details.parameter_size) : undefined,
                family: m?.details?.family ? String(m.details.family) : undefined,
                quantization: m?.details?.quantization_level ? String(m.details.quantization_level) : undefined,
            }))
            .filter(m => m.name.length > 0);
    } catch {
        return null;
    } finally {
        clearTimeout(timer);
    }
}

async function tryStartOllamaServer(bin: string, baseUrl: string): Promise<boolean> {
    try {
        const child = spawn(bin, ["serve"], {
            detached: true,
            stdio: "ignore",
            windowsHide: true,
        });
        child.unref();
    } catch {
        return false;
    }
    for (let i = 0; i < 8; i++) {
        await new Promise(r => setTimeout(r, 450));
        const models = await fetchTagsFromUrl(baseUrl, 1200);
        if (models !== null) return true;
    }
    return false;
}

export async function detectOllamaModels(_event: unknown, requestedUrl?: string): Promise<OllamaDetectionResult> {
    const primaryUrl = normalizeBaseUrl(requestedUrl);
    const urlsToTry = requestedUrl?.trim()
        ? [primaryUrl]
        : DEFAULT_OLLAMA_URLS;

    for (const url of urlsToTry) {
        const models = await fetchTagsFromUrl(url);
        if (models !== null) {
            return {
                ok: true,
                running: true,
                installed: true,
                baseUrl: url,
                models,
            };
        }
    }

    const bin = findOllamaBinary();
    if (bin) {
        const cli = await runOllamaListCli(bin);
        if (cli.ok) {
            return {
                ok: true,
                running: false,
                installed: true,
                baseUrl: primaryUrl,
                models: cli.models,
            };
        }
    }

    return {
        ok: false,
        running: false,
        installed: Boolean(bin && bin !== "ollama"),
        baseUrl: primaryUrl,
        models: [],
        error: "Ollama not detected or not running on localhost:11434",
    };
}

function isMemoryOrLoadError(msg: string): boolean {
    return /out-of-memory|failed to allocate|alloc_buffer|ggml_backend|more system memory|not enough memory|unable to load model|cuda error|out of memory|vram/i.test(msg);
}

export async function ollamaChat(
    _event: unknown,
    opts: OllamaChatOptions
): Promise<{ ok: boolean; content?: string; error?: string; usedModel?: string; fallbackFrom?: string; memoryError?: boolean }> {
    const baseUrl = normalizeBaseUrl(opts?.baseUrl);
    const model = String(opts?.model ?? "").trim();
    if (!model) {
        return { ok: false, error: "No Ollama model selected." };
    }

    const doRequest = async (
        targetModel: string,
        extraOptions: Record<string, unknown> = {}
    ): Promise<{ ok: boolean; content?: string; error?: string; connRefused?: boolean }> => {
        const controller = new AbortController();
        const timer = setTimeout(() => controller.abort(), 120_000);
        try {
            const res = await fetch(`${baseUrl}/api/chat`, {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({
                    model: targetModel,
                    messages: opts.messages,
                    stream: false,
                    options: {
                        temperature: typeof opts.temperature === "number" ? opts.temperature : 0.7,
                        num_predict: typeof opts.maxTokens === "number" ? opts.maxTokens : 1000,
                        ...extraOptions,
                    },
                }),
                signal: controller.signal,
            });

            if (!res.ok) {
                const body = await res.text().catch(() => "");
                return { ok: false, error: `Ollama API ${res.status}: ${body.slice(0, 300) || res.statusText}` };
            }

            const data = await res.json().catch(() => null) as any;
            const content = data?.message?.content;
            if (typeof content !== "string") {
                return { ok: false, error: "Ollama returned an invalid response." };
            }
            return { ok: true, content: content.trim() };
        } catch (err: any) {
            if (err?.name === "AbortError") {
                return { ok: false, error: "Ollama request timed out after 120 seconds." };
            }
            const msg = err?.message || String(err);
            const connRefused = /ECONNREFUSED|fetch failed|Failed to fetch|network/i.test(msg);
            return { ok: false, error: msg, connRefused };
        } finally {
            clearTimeout(timer);
        }
    };

    let result = await doRequest(model);
    if (!result.ok && result.connRefused) {
        const bin = findOllamaBinary();
        if (bin) {
            const started = await tryStartOllamaServer(bin, baseUrl);
            if (started) {
                result = await doRequest(model);
            }
        }
    }

    if (result.ok) {
        return { ok: true, content: result.content, usedModel: model };
    }

    // If the selected model failed due to out-of-memory / model-load error:
    // 1) Retry same model with minimal context window (num_ctx: 2048)
    // 2) Automatically fall back to smaller installed Ollama models (smallest first)
    const errMsg = result.error || "";
    if (isMemoryOrLoadError(errMsg)) {
        const lowMemRetry = await doRequest(model, { num_ctx: 2048 });
        if (lowMemRetry.ok) {
            return { ok: true, content: lowMemRetry.content, usedModel: model };
        }

        const tags = await fetchTagsFromUrl(baseUrl, 2500);
        if (tags && tags.length > 0) {
            const currentInfo = tags.find(m => m.name === model);
            const currentSize = currentInfo?.size ?? Infinity;
            const candidates = tags
                .filter(m => m.name !== model && (m.size === undefined || m.size < currentSize))
                .sort((a, b) => (a.size ?? Infinity) - (b.size ?? Infinity));

            for (const cand of candidates) {
                const fb = await doRequest(cand.name);
                if (fb.ok) {
                    return {
                        ok: true,
                        content: fb.content,
                        usedModel: cand.name,
                        fallbackFrom: model,
                    };
                }
            }
        }

        return { ok: false, error: errMsg, memoryError: true };
    }

    return { ok: false, error: errMsg };
}
