/*
 * Vencord, a modification for Discord's desktop app
 * Copyright (c) 2022 Vendicated and contributors
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
*/

import { app, session } from "electron";
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from "original-fs";
import { basename, dirname, join } from "path";

function isNewer($new: string, old: string) {
    const newParts = $new.slice(4).split(".").map(Number);
    const oldParts = old.slice(4).split(".").map(Number);

    for (let i = 0; i < oldParts.length; i++) {
        if (newParts[i] > oldParts[i]) return true;
        if (newParts[i] < oldParts[i]) return false;
    }
    return false;
}

declare const __filename: string;
const OUR_PATCHER_PATH = __filename;

function detectDiscordChannelDirName(): string {
    const exeLower = process.execPath.toLowerCase();
    if (exeLower.includes("discordcanary")) return "discordcanary";
    if (exeLower.includes("discordptb")) return "discordptb";
    if (exeLower.includes("discorddevelopment")) return "discorddevelopment";
    return "discord";
}

/**
 * Layer 1: Enforces Discord's SKIP_HOST_UPDATE and NO_UPDATE_CHECK flags in
 * %APPDATA%\<channel>\settings.json so Discord stops forcing host updates.
 * Darkcord's own plugin updates are completely separate and continue working.
 */
function ensureSkipHostUpdate() {
    try {
        const appData = process.env.APPDATA;
        if (!appData) return;

        const allChannels = ["discord", "discordptb", "discordcanary", "discorddevelopment"];
        const activeChannel = detectDiscordChannelDirName();
        const targets = allChannels.filter(name => name === activeChannel || existsSync(join(appData, name)));

        for (const name of targets) {
            const channelDir = join(appData, name);
            const settingsPath = join(channelDir, "settings.json");
            mkdirSync(channelDir, { recursive: true });

            let settings: Record<string, any> = {};
            if (existsSync(settingsPath)) {
                try {
                    const parsed = JSON.parse(readFileSync(settingsPath, "utf-8"));
                    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
                        settings = parsed;
                    }
                } catch {
                    settings = {};
                }
            }

            let changed = false;
            if (settings.SKIP_HOST_UPDATE !== true) {
                settings.SKIP_HOST_UPDATE = true;
                changed = true;
            }
            if (settings.NO_UPDATE_CHECK !== true) {
                settings.NO_UPDATE_CHECK = true;
                changed = true;
            }
            if (changed) {
                writeFileSync(settingsPath, JSON.stringify(settings, null, 2), "utf-8");
            }
        }
    } catch (err) {
        console.error("[Darkcord] Failed to enforce SKIP_HOST_UPDATE:", err);
    }
}

/**
 * Layer 2: Blocks Discord HOST updater HTTP requests inside Electron's session.
 * Never blocks GitHub / Darkcord plugin updates, CDN media, or normal Discord API calls.
 */
function blockDiscordHostUpdateRequests() {
    try {
        const ses = session?.defaultSession;
        if (!ses?.webRequest) return;

        const hostUpdatePatterns = [
            "https://discord.com/api/updates/*",
            "https://ptb.discord.com/api/updates/*",
            "https://canary.discord.com/api/updates/*",
            "https://updates.discord.com/*",
            "https://dl.discordapp.net/distro/app/*"
        ];

        ses.webRequest.onBeforeRequest({ urls: hostUpdatePatterns }, (_details, callback) => {
            callback({ cancel: true });
        });
    } catch (err) {
        console.error("[Darkcord] Failed to block host update requests:", err);
    }
}

/**
 * Layer 3: Intercepts child_process.spawn / execFile on Windows to stop
 * Squirrel Update.exe from running host updates behind Darkcord's back.
 */
function interceptSquirrelProcesses() {
    if (process.platform !== "win32") return;
    try {
        const cp = require("child_process");
        const isUpdateExeCall = (cmd: any, args: any): boolean => {
            const c = String(cmd || "").toLowerCase();
            if (!c.endsWith("update.exe")) return false;
            const list = Array.isArray(args) ? args.map((a: any) => String(a || "").toLowerCase()) : [];
            return list.some(a =>
                a === "--update" ||
                a === "--checkinstall" ||
                a === "--download" ||
                a === "--apply" ||
                a === "--updaterollback" ||
                a.startsWith("--update=")
            );
        };

        const origSpawn = cp.spawn;
        cp.spawn = function (cmd: any, args: any, opts: any) {
            if (isUpdateExeCall(cmd, args)) {
                const { EventEmitter } = require("events");
                const fake: any = new EventEmitter();
                fake.pid = 0;
                fake.stdout = new EventEmitter();
                fake.stderr = new EventEmitter();
                fake.kill = () => true;
                fake.unref = () => fake;
                setImmediate(() => fake.emit("close", 0));
                return fake;
            }
            return origSpawn.call(this, cmd, args, opts);
        };

        const origExecFile = cp.execFile;
        cp.execFile = function (file: any, args: any, opts: any, cb: any) {
            if (isUpdateExeCall(file, args)) {
                const callback = typeof args === "function" ? args : typeof opts === "function" ? opts : cb;
                if (typeof callback === "function") setImmediate(() => callback(null, "", ""));
                return undefined;
            }
            return origExecFile.call(this, file, args, opts, cb);
        };
    } catch (err) {
        console.error("[Darkcord] Failed to intercept Update.exe calls:", err);
    }
}

/**
 * Layer 4: Repatches any newer app-X.X.XXXX folder if one was somehow installed.
 */
function patchLatest() {
    try {
        const currentAppPath = dirname(process.execPath);
        const currentVersion = basename(currentAppPath);
        const discordPath = join(currentAppPath, "..");

        if (!existsSync(discordPath)) return;

        const latestVersion = readdirSync(discordPath)
            .filter(name => name.startsWith("app-") && statSync(join(discordPath, name)).isDirectory())
            .reduce((prev, curr) => isNewer(curr, prev) ? curr : prev, currentVersion as string);

        if (latestVersion === currentVersion) return;

        const resources = join(discordPath, latestVersion, "resources");
        const appAsar = join(resources, "app.asar");
        const _appAsar = join(resources, "_app.asar");

        if (!existsSync(appAsar) || statSync(appAsar).isDirectory()) return;

        console.info("[Darkcord] Detected Host Update. Repatching...");

        renameSync(appAsar, _appAsar);
        mkdirSync(appAsar);
        writeFileSync(join(appAsar, "package.json"), JSON.stringify({
            name: "discord",
            main: "index.js"
        }));

        const indexJs = [
            "// Darkcord repatch",
            '"use strict";',
            'const path = require("path");',
            'const fs = require("fs");',
            "const primary = " + JSON.stringify(OUR_PATCHER_PATH) + ";",
            'const fallback = path.join(process.env.LOCALAPPDATA || "", "Darkcord", "dist", "patcher.js");',
            "const target = fs.existsSync(primary) ? primary : fallback;",
            "try {",
            '    if (!fs.existsSync(target)) throw new Error("Darkcord patcher.js not found");',
            "    require(target);",
            "} catch (e) {",
            '    console.error("[Darkcord] Repatch injection failed, falling back to vanilla Discord:", e);',
            '    const originalAsar = path.join(__dirname, "..", "_app.asar");',
            "    if (fs.existsSync(originalAsar)) {",
            "        require(originalAsar);",
            "    }",
            "}",
            ""
        ].join("\n");

        writeFileSync(join(appAsar, "index.js"), indexJs);
    } catch (err) {
        console.error("[Darkcord] Failed to repatch latest host update", err);
    }
}

// Activate all layers immediately
ensureSkipHostUpdate();
interceptSquirrelProcesses();

app.whenReady().then(() => {
    ensureSkipHostUpdate();
    blockDiscordHostUpdateRequests();
    patchLatest();
}).catch(() => {});

// Periodically re-enforce flags in case Discord resets settings.json
const _keepFlagsTimer = setInterval(ensureSkipHostUpdate, 60_000);
if (typeof _keepFlagsTimer.unref === "function") _keepFlagsTimer.unref();

// Repatch any pending host update on quit
app.on("before-quit", () => {
    ensureSkipHostUpdate();
    patchLatest();
});
app.on("will-quit", patchLatest);

// Layer 5: Intercept Electron's app.relaunch() on Windows so restarts triggered
// by Discord or plugins always respawn the current patched executable instead of
// letting Squirrel's Update.exe apply a host update and launch vanilla Discord.
let _darkcordRelaunching = false;
if (process.platform === "win32") {
    const _origRelaunch = app.relaunch.bind(app);
    (app as any).relaunch = (options?: Electron.RelaunchOptions) => {
        if (_darkcordRelaunching) return;
        _darkcordRelaunching = true;
        try {
            ensureSkipHostUpdate();
            patchLatest();
            const { spawn } = require("child_process");
            const requestedExe = (options?.execPath || "").toLowerCase();
            const isSquirrel = !requestedExe || requestedExe.endsWith("update.exe");
            const execPath = isSquirrel ? process.execPath : options!.execPath!;
            const args = isSquirrel ? process.argv.slice(1) : (options?.args || process.argv.slice(1));
            spawn(execPath, args, {
                detached: true,
                stdio: "ignore"
            }).unref();
            app.exit(0);
        } catch (err) {
            _darkcordRelaunching = false;
            console.error("[Darkcord] Direct relaunch failed, falling back:", err);
            _origRelaunch(options);
        }
    };
}

// Layer 6: Prevent non-fatal uncaught errors in main process from crash-looping Discord
process.on("uncaughtException", (err) => {
    console.error("[Darkcord] Caught main-process exception (prevented crash):", err);
});
process.on("unhandledRejection", (reason) => {
    console.error("[Darkcord] Caught unhandled main-process rejection:", reason);
});
