/*
 * Darkcord — Local un-injector & repair tool for Discord Desktop
 * Reverts the injection cleanly:
 * 1. Unlocks read-only/ACL locks and closes locked Discord/Update processes if needed
 * 2. Removes the app/ folder created by inject.mjs (or any broken app/ loader with --force/--repair)
 * 3. Restores _app.asar → app.asar so vanilla Discord launches properly
 * 4. Clears stale crash-guard / safe-mode flags
 *
 * Usage:
 *   pnpm uninject                     (or: node scripts/uninject.mjs)
 *   node scripts/uninject.mjs --force (also removes partial/corrupted app/ loaders)
 *   node scripts/uninject.mjs --repair (full repair: unlock, close locks, restore _app.asar, clear safe-mode)
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./checkNodeVersion.js";

import { execFileSync } from "child_process";
import { existsSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from "fs";
import { join } from "path";

const ARGS = new Set(process.argv.slice(2).map(a => a.toLowerCase()));
const IS_REPAIR = ARGS.has("--repair") || ARGS.has("-r");
const IS_FORCE = IS_REPAIR || ARGS.has("--force") || ARGS.has("-f");

function sleepSync(ms) {
    try {
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
    } catch {
        const end = Date.now() + ms;
        while (Date.now() < end) { }
    }
}

function tryUnlockResourcesDir(resourcesDir) {
    if (process.platform !== "win32") return;
    try { execFileSync("attrib", ["-R", "-H", "-S", join(resourcesDir, "*"), "/S", "/D"], { stdio: "ignore", windowsHide: true }); } catch { }
    try { execFileSync("icacls", [resourcesDir, "/grant", "*S-1-5-32-544:(OI)(CI)F", "/T", "/C", "/Q"], { stdio: "ignore", windowsHide: true }); } catch { }
    if (process.env.USERNAME) {
        try { execFileSync("icacls", [resourcesDir, "/grant", `${process.env.USERNAME}:(OI)(CI)F`, "/T", "/C", "/Q"], { stdio: "ignore", windowsHide: true }); } catch { }
    }
}

function tryCloseLockedDiscord() {
    if (process.platform !== "win32") return;
    try {
        execFileSync("taskkill", [
            "/F",
            "/IM", "Discord.exe",
            "/IM", "DiscordPTB.exe",
            "/IM", "DiscordCanary.exe",
            "/IM", "DiscordDevelopment.exe",
            "/IM", "Update.exe"
        ], { stdio: "ignore", windowsHide: true });
    } catch { }
}

function isLockOrPermError(err) {
    const code = err && err.code;
    return code === "EPERM" || code === "EBUSY" || code === "EACCES";
}

function retryFs(label, resourcesDir, fn) {
    let lastErr = null;
    for (let attempt = 0; attempt < 4; attempt++) {
        try {
            return fn();
        } catch (err) {
            lastErr = err;
            if (!isLockOrPermError(err) || attempt === 3) throw err;
            if (attempt === 0) {
                console.warn(`\x1b[33m[Darkcord] ${label} hit ${err.code} — clearing read-only/ACL locks and retrying...\x1b[0m`);
                tryUnlockResourcesDir(resourcesDir);
                sleepSync(350);
            } else if (attempt === 1) {
                console.warn(`\x1b[33m[Darkcord] ${label} still locked (${err.code}) — closing Discord/Update processes and retrying...\x1b[0m`);
                tryCloseLockedDiscord();
                sleepSync(1000);
                tryUnlockResourcesDir(resourcesDir);
            } else {
                sleepSync(1500);
            }
        }
    }
    throw lastErr;
}

function clearDarkcordStateFlags() {
    try {
        const appData = process.env.APPDATA || "";
        if (!appData) return;
        const dcDir = join(appData, "Darkcord");
        for (const f of ["safe-mode.flag", "crash-guard.json"]) {
            const p = join(dcDir, f);
            if (existsSync(p)) {
                try { rmSync(p, { force: true }); } catch { }
            }
        }
    } catch { }
}

// ── Locate Discord installations ─────────────────────────────────────────────
function findAllDiscordResources() {
    const platform = process.platform;
    const candidates = [];

    if (platform === "win32") {
        const localAppData = process.env.LOCALAPPDATA || "";

        for (const channel of ["Discord", "DiscordPTB", "DiscordCanary", "DiscordDevelopment"]) {
            const base = join(localAppData, channel);
            if (!existsSync(base)) continue;
            try {
                const versions = readdirSync(base)
                    .filter(d => /^app-\d+\.\d+\.\d+$/.test(d))
                    .sort()
                    .reverse();
                for (const ver of versions) {
                    candidates.push(join(base, ver, "resources"));
                }
            } catch { }
        }
    } else if (platform === "darwin") {
        candidates.push(
            "/Applications/Discord.app/Contents/Resources",
            "/Applications/Discord PTB.app/Contents/Resources",
            "/Applications/Discord Canary.app/Contents/Resources"
        );
    } else if (platform === "linux") {
        candidates.push(
            "/usr/share/discord/resources",
            "/usr/lib/discord/resources",
            "/opt/discord/resources",
            "/opt/Discord/resources"
        );
    }

    return candidates.filter(p => {
        if (!existsSync(p)) return false;
        return existsSync(join(p, "app")) || existsSync(join(p, "_app.asar"));
    });
}

// ── Uninject / Repair ────────────────────────────────────────────────────────
function uninject(resourcesDir) {
    const appDirPath = join(resourcesDir, "app");
    const backupPath = join(resourcesDir, "_app.asar");
    const appAsarPath = join(resourcesDir, "app.asar");

    if (existsSync(appDirPath)) {
        let shouldRemove = IS_FORCE;
        try {
            const indexPath = join(appDirPath, "index.js");
            if (existsSync(indexPath)) {
                const indexContent = readFileSync(indexPath, "utf-8");
                if (indexContent.includes("Darkcord Injector") || indexContent.includes("Darkcord")) {
                    shouldRemove = true;
                } else if (!IS_FORCE) {
                    console.warn("\x1b[33m[Darkcord] The app/ folder exists but does not appear to have been created by Darkcord.\x1b[0m");
                    console.warn("\x1b[33m            Re-run with --force or --repair to remove it anyway.\x1b[0m");
                    return false;
                }
            } else {
                // Empty/corrupted app/ folder without index.js — safe to remove
                shouldRemove = true;
            }
        } catch {
            shouldRemove = IS_FORCE;
        }

        if (shouldRemove) {
            console.log("[Darkcord] Removing injected app/ folder...");
            retryFs("Remove app/ folder", resourcesDir, () => rmSync(appDirPath, { recursive: true, force: true }));
        }
    } else {
        console.log("\x1b[33m[Darkcord] No injected app/ folder found.\x1b[0m");
    }

    // If app.asar is a directory left behind by a broken mod install, remove it when repairing/forcing
    if (existsSync(appAsarPath) && existsSync(backupPath)) {
        let isDir = false;
        try { isDir = statSync(appAsarPath).isDirectory(); } catch { }
        if (isDir) {
            console.log("[Darkcord] Removing broken app.asar directory...");
            retryFs("Remove broken app.asar directory", resourcesDir, () => rmSync(appAsarPath, { recursive: true, force: true }));
        }
    }

    // Restore original backup _app.asar → app.asar
    if (existsSync(backupPath) && !existsSync(appAsarPath)) {
        console.log("[Darkcord] Restoring _app.asar → app.asar...");
        retryFs("Restore _app.asar → app.asar", resourcesDir, () => renameSync(backupPath, appAsarPath));
    } else if (existsSync(backupPath) && existsSync(appAsarPath)) {
        console.log("[Darkcord] app.asar already present, cleaning up _app.asar backup...");
        retryFs("Remove stale _app.asar backup", resourcesDir, () => rmSync(backupPath, { force: true }));
    }

    if (!existsSync(appAsarPath)) {
        console.error(`\x1b[31m[Darkcord] WARNING: app.asar is still missing in ${resourcesDir}. Run Discord's official installer to restore it.\x1b[0m`);
        return false;
    }

    console.log(`\x1b[32m[Darkcord] Successfully ${IS_REPAIR ? "repaired" : "uninjected"}: ${resourcesDir}\x1b[0m`);
    return true;
}

// ── Main ─────────────────────────────────────────────────────────────────────
if (IS_REPAIR) {
    console.log("[Darkcord] Running Discord repair...");
    tryCloseLockedDiscord();
    sleepSync(800);
}

const allResources = findAllDiscordResources();

if (allResources.length === 0) {
    clearDarkcordStateFlags();
    console.log("\x1b[33m[Darkcord] No Discord installation with an active Darkcord injection found.\x1b[0m");
    console.log("\x1b[32m[Darkcord] Cleared stale Darkcord safe-mode/crash-guard flags.\x1b[0m");
    process.exit(0);
}

let uninjectCount = 0;
for (const res of allResources) {
    console.log(`\n[Darkcord] Found: ${res}`);
    try {
        if (uninject(res)) uninjectCount++;
    } catch (err) {
        console.error(`\x1b[31m[Darkcord] Failed for ${res}: ${err?.message || err}\x1b[0m`);
    }
}

clearDarkcordStateFlags();

if (uninjectCount === 0) {
    console.error("\x1b[31m[Darkcord] No successful uninjection/repair.\x1b[0m");
    process.exit(1);
}

console.log(`\n\x1b[32m[Darkcord] ${uninjectCount}/${allResources.length} ${IS_REPAIR ? "repair" : "uninjection"}(s) successful.\x1b[0m`);
console.log("\x1b[36m[Darkcord] Restart Discord to apply changes.\x1b[0m");
