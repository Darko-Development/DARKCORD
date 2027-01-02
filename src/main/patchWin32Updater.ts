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
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, unlinkSync, writeFileSync } from "original-fs";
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

function logStabilityEvent(msg: string, extra?: any) {
    try {
        const appData = process.env.APPDATA;
        if (!appData) return;
        const dir = join(appData, "Darkcord");
        mkdirSync(dir, { recursive: true });
        const line = `[${new Date().toISOString()}] ${msg}${extra !== undefined ? " " + JSON.stringify(extra) : ""}\n`;
        appendFileSync(join(dir, "stability.log"), line, "utf-8");
    } catch {}
}

/**
 * Neutralizes any already-downloaded Squirrel update packages (.nupkg) so a PC
 * shutdown/reboot cannot apply a queued Discord host update before Darkcord loads.
 * Never touches modules/ or user data.
 */
function neutralizePendingSquirrelPackages() {
    if (process.platform !== "win32") return;
    try {
        const currentAppPath = dirname(process.execPath);
        const discordPath = join(currentAppPath, "..");
        const packagesDir = join(discordPath, "packages");
        if (!existsSync(packagesDir)) return;

        for (const entry of readdirSync(packagesDir)) {
            const lower = entry.toLowerCase();
            if ((lower.endsWith(".nupkg") && lower.includes("discord")) || lower === "releases") {
                const full = join(packagesDir, entry);
                try {
                    unlinkSync(full);
                    logStabilityEvent("Removed pending Squirrel host package/manifest", { entry });
                } catch {}
            }
        }
    } catch {}
}

/**
 * Ensures Windows Run-on-Startup launches the patched Discord.exe directly
 * instead of Update.exe --processStart Discord.exe (which checks for & applies
 * host updates on reboot and wipes Darkcord).
 */
function hardenWindowsStartupRunKey() {
    if (process.platform !== "win32") return;
    try {
        const cp = require("child_process");
        const runKey = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
        const channelName = detectDiscordChannelDirName();
        const valueName =
            channelName === "discordcanary" ? "DiscordCanary" :
            channelName === "discordptb" ? "DiscordPTB" :
            channelName === "discorddevelopment" ? "DiscordDevelopment" :
            "Discord";
        const out = String(cp.execFileSync("reg", ["query", runKey, "/v", valueName], { encoding: "utf-8", windowsHide: true }) || "");
        if (out.toLowerCase().includes("update.exe")) {
            const targetCmd = `"${process.execPath}" --start-minimized`;
            cp.execFileSync("reg", ["add", runKey, "/v", valueName, "/t", "REG_SZ", "/d", targetCmd, "/f"], { windowsHide: true });
            logStabilityEvent("Hardened Windows Startup Run key to bypass Update.exe", { valueName, targetCmd });
        }
    } catch {}
}

/**
 * Retargets Desktop, Start Menu, Startup, and Taskbar .lnk shortcuts from
 * `Update.exe --processStart Discord.exe` directly to the patched Discord.exe,
 * preventing Squirrel Update.exe from wiping Darkcord on manual restart or reboot.
 */
function hardenWindowsShortcuts() {
    if (process.platform !== "win32") return;
    try {
        const cp = require("child_process");
        const exePath = process.execPath;
        const exeName = basename(exePath);
        const workDir = dirname(exePath);
        const discordRootLower = dirname(workDir).toLowerCase();

        const psScript = `
$ErrorActionPreference = 'SilentlyContinue'
$exePath = ${JSON.stringify(exePath)}
$exeName = ${JSON.stringify(exeName)}
$workDir = ${JSON.stringify(workDir)}
$rootLower = ${JSON.stringify(discordRootLower)}
$dirs = @(
    [Environment]::GetFolderPath('Desktop'),
    [Environment]::GetFolderPath('CommonDesktopDirectory'),
    [Environment]::GetFolderPath('Programs'),
    [Environment]::GetFolderPath('Startup'),
    (Join-Path $env:APPDATA 'Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar')
) | Where-Object { $_ -and (Test-Path $_) }
$ws = New-Object -ComObject WScript.Shell
foreach ($d in $dirs) {
    Get-ChildItem -Path $d -Filter '*.lnk' -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
        try {
            $sc = $ws.CreateShortcut($_.FullName)
            $t = [string]$sc.TargetPath
            $a = [string]$sc.Arguments
            if ($t.ToLower().EndsWith('\\update.exe') -and $t.ToLower().StartsWith($rootLower) -and $a -match [regex]::Escape($exeName)) {
                $sc.TargetPath = $exePath
                $sc.Arguments = ''
                $sc.WorkingDirectory = $workDir
                $sc.Save()
            }
        } catch {}
    }
}
`;
        cp.execFile("powershell", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", psScript], { windowsHide: true }, () => {});
    } catch {}
}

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
            if (settings.UPDATE_CHECK_INTERVAL_MINUTES !== 999999) {
                settings.UPDATE_CHECK_INTERVAL_MINUTES = 999999;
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
            "https://discord.com/api/*/updates/*",
            "https://discord.com/api/*/updates*",
            "https://ptb.discord.com/api/updates/*",
            "https://ptb.discord.com/api/*/updates/*",
            "https://canary.discord.com/api/updates/*",
            "https://canary.discord.com/api/*/updates/*",
            "https://updates.discord.com/*",
            "https://update.discordapp.net/*",
            "https://dl.discordapp.net/distro/app/*",
            "https://dl.discordapp.net/apps/win/*",
            "https://discord.com/api/download*",
            "https://*.discord.com/api/download*",
            "https://*.discord.com/api/updates/*",
            "https://*.discord.com/api/*/updates/*",
            "https://updates.discordapp.net/*",
            "https://*.discordapp.net/distro/app/*",
            "https://discord.com/api/updates/distributions/*",
            "https://discord.com/api/v9/updates/*"
        ];

        const attachBlocker = (targetSes: Electron.Session | undefined) => {
            try {
                targetSes?.webRequest?.onBeforeRequest({ urls: hostUpdatePatterns }, (_details, callback) => {
                    callback({ cancel: true });
                });
            } catch {}
        };

        attachBlocker(ses);
        app.on("session-created", newSes => attachBlocker(newSes));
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

        const origSpawnSync = cp.spawnSync;
        cp.spawnSync = function (cmd: any, args: any, opts: any) {
            if (isUpdateExeCall(cmd, args)) {
                return { pid: 0, output: [null, "", ""], stdout: "", stderr: "", status: 0, signal: null };
            }
            return origSpawnSync.call(this, cmd, args, opts);
        };

        const origExecFileSync = cp.execFileSync;
        cp.execFileSync = function (file: any, args: any, opts: any) {
            if (isUpdateExeCall(file, args)) return "";
            return origExecFileSync.call(this, file, args, opts);
        };

        const origExec = cp.exec;
        cp.exec = function (command: any, opts: any, cb: any) {
            const cmdLower = String(command || "").toLowerCase();
            if (cmdLower.includes("update.exe") && /--(?:update|checkinstall|download|apply|updaterollback)/i.test(cmdLower)) {
                const callback = typeof opts === "function" ? opts : cb;
                if (typeof callback === "function") setImmediate(() => callback(null, "", ""));
                return undefined;
            }
            return origExec.call(this, command, opts, cb);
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

        const appDirs = readdirSync(discordPath)
            .filter(name => name.startsWith("app-") && statSync(join(discordPath, name)).isDirectory());

        for (const ver of appDirs) {
            try {
                const resDir = join(discordPath, ver, "resources");
                const vAsar = join(resDir, "app.asar");
                const vOrig = join(resDir, "_app.asar");
                if (existsSync(vAsar) && !statSync(vAsar).isDirectory() && !existsSync(vOrig)) {
                    renameSync(vAsar, vOrig);
                    mkdirSync(vAsar);
                    writeFileSync(join(vAsar, "package.json"), JSON.stringify({ name: "discord", main: "index.js" }));
                    writeFileSync(join(vAsar, "index.js"), [
                        "// Darkcord persistent repatch",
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
                        "    if (fs.existsSync(originalAsar)) require(originalAsar);",
                        "}",
                        ""
                    ].join("\n"));
                    logStabilityEvent("Repatched sibling app folder", { ver });
                }
            } catch {}
        }

        if (latestVersion === currentVersion) return;

        const resources = join(discordPath, latestVersion, "resources");
        const appAsar = join(resources, "app.asar");
        const _appAsar = join(resources, "_app.asar");

        if (!existsSync(appAsar) || statSync(appAsar).isDirectory()) return;

        console.info("[Darkcord] Detected Host Update. Repatching...");
        logStabilityEvent("Detected host update, repatching", { from: currentVersion, to: latestVersion });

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
neutralizePendingSquirrelPackages();
hardenWindowsStartupRunKey();
interceptSquirrelProcesses();

// Neutralize Electron's built-in autoUpdater so Squirrel quitAndInstall() can never fire
try {
    const { autoUpdater } = require("electron");
    if (autoUpdater) {
        autoUpdater.checkForUpdates = () => {};
        autoUpdater.quitAndInstall = () => {};
        autoUpdater.setFeedURL = () => {};
    }
} catch {}

app.whenReady().then(() => {
    ensureSkipHostUpdate();
    blockDiscordHostUpdateRequests();
    patchLatest();
    hardenWindowsShortcuts();
}).catch(() => {});

// Periodically re-enforce flags and repatch any newly created app-* folder
const _keepFlagsTimer = setInterval(() => { ensureSkipHostUpdate(); neutralizePendingSquirrelPackages(); patchLatest(); }, 120_000);
if (typeof _keepFlagsTimer.unref === "function") _keepFlagsTimer.unref();

// Repatch any pending host update on quit
app.on("before-quit", () => {
    ensureSkipHostUpdate();
    neutralizePendingSquirrelPackages();
    hardenWindowsStartupRunKey();
    patchLatest();
});
app.on("will-quit", patchLatest);

// Layer 5: Intercept Electron's app.relaunch() on Windows so intentional restarts
// always respawn the current patched executable instead of letting Squirrel's
// Update.exe apply a host update. Never call app.exit(0) inside relaunch()
// itself, so background callers cannot randomly kill and restart the window.
const _bootTime = Date.now();
let _pendingRelaunch: { execPath: string; args: string[]; } | null = null;
let _didSpawnRelaunch = false;
if (process.platform === "win32") {
    const _origRelaunch = app.relaunch.bind(app);
    (app as any).relaunch = (options?: Electron.RelaunchOptions) => {
        try {
            ensureSkipHostUpdate();
            patchLatest();
            const requestedExe = (options?.execPath || "").toLowerCase();
            const rawArgsInput = options?.args || process.argv.slice(1);
            const hasUpdateFlag = rawArgsInput.some(a =>
                /^--(?:update|checkInstall|processStart|process-start-args)/i.test(String(a))
            );
            const isUserRelaunch = Boolean((globalThis as any).__darkcordUserRelaunch);
            const inStartupWindow = Date.now() - _bootTime < 60_000;
            const callStack = (new Error().stack || "").toLowerCase();
            const isUpdaterCaller = /autoupdater|hostupdater|updatemanager|squirrel/.test(callStack);

            if (!isUserRelaunch && (inStartupWindow || requestedExe.endsWith("update.exe") || hasUpdateFlag || isUpdaterCaller)) {
                console.warn(
                    `[Darkcord] [${new Date().toISOString()}] Blocked unwanted background relaunch`,
                    { requestedExe: requestedExe || process.execPath, hasUpdateFlag, inStartupWindow, isUpdaterCaller }
                );
                return;
            }

            const isSquirrel = !requestedExe || requestedExe.endsWith("update.exe");
            const execPath = isSquirrel ? process.execPath : options!.execPath!;
            const rawArgs = isSquirrel ? process.argv.slice(1) : rawArgsInput;
            const args = rawArgs.filter(a => !/^--(?:update|checkInstall|processStart|process-start-args)/i.test(a));
            _pendingRelaunch = { execPath, args };
        } catch (err) {
            console.error("[Darkcord] Failed to queue relaunch, falling back:", err);
            _origRelaunch(options);
        }
    };

    app.once("will-quit", () => {
        if (!_pendingRelaunch || _didSpawnRelaunch) return;
        _didSpawnRelaunch = true;
        try {
            const { spawn } = require("child_process");
            spawn(_pendingRelaunch.execPath, _pendingRelaunch.args, {
                detached: true,
                stdio: "ignore"
            }).unref();
        } catch (err) {
            console.error("[Darkcord] Deferred relaunch spawn failed:", err);
        }
    });
}

// Log renderer/child crashes with timestamps so random restarts can be diagnosed immediately
app.on("render-process-gone", (_event, _webContents, details) => {
    console.error(`[Darkcord] [${new Date().toISOString()}] Renderer process gone:`, details.reason, "exitCode:", details.exitCode);
    logStabilityEvent("render-process-gone", { reason: details.reason, exitCode: details.exitCode });
});
app.on("child-process-gone", (_event, details) => {
    if (details.reason !== "clean-exit") {
        console.error(`[Darkcord] [${new Date().toISOString()}] Child process gone:`, details.type, details.reason, "exitCode:", details.exitCode);
        logStabilityEvent("child-process-gone", { type: details.type, reason: details.reason, exitCode: details.exitCode });
    }
});

// Layer 6: Prevent non-fatal uncaught errors in main process from crash-looping Discord
process.on("uncaughtException", (err) => {
    console.error("[Darkcord] Caught main-process exception (prevented crash):", err);
    logStabilityEvent("uncaughtException", String(err));
});
process.on("unhandledRejection", (reason) => {
    console.error("[Darkcord] Caught unhandled main-process rejection:", reason);
    logStabilityEvent("unhandledRejection", String(reason));
});
