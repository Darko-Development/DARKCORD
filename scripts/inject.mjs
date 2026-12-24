/*
 * Darkcord — Local injector for Discord Desktop
 * Injects Darkcord into an existing Discord installation:
 * 1. Finds the Discord resources directory
 * 2. Renames app.asar → _app.asar (backup)
 * 3. Creates an app/ folder with a loader that requires Darkcord's patcher.js
 *
 * Usage: pnpm inject   (ou: node scripts/inject.mjs)
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./checkNodeVersion.js";

import { execFileSync } from "child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "fs";
import { dirname, join, resolve } from "path";
import { fileURLToPath } from "url";

const BASE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const DIST_DIR = join(BASE_DIR, "dist", "desktop");

// ── Locate Discord installations ─────────────────────────────────────────────
/**
 * Returns all Discord resources directories found on the machine.
 * @returns {string[]}
 */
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
        const home = process.env.HOME || (process.env.SUDO_USER ? `/home/${process.env.SUDO_USER}` : "");
        const addCandidate = (p) => {
            if (p && typeof p === "string") candidates.push(p);
        };
        // Expand versioned subdirectories (e.g. app-0.0.95/resources, 0.0.95/resources, current/resources)
        const addWithVersions = (base) => {
            if (!base) return;
            addCandidate(join(base, "resources"));
            addCandidate(base);
            if (!existsSync(base)) return;
            try {
                const subs = readdirSync(base)
                    .filter(d => /^(app-)?\d+\.\d+/.test(d) || d === "current" || d === "Discord" || d === "discord")
                    .sort()
                    .reverse();
                for (const sub of subs) {
                    const subPath = join(base, sub);
                    addCandidate(join(subPath, "resources"));
                    addCandidate(join(subPath, "files", "discord", "resources"));
                    addCandidate(join(subPath, "active", "files", "discord", "resources"));
                    addCandidate(subPath);
                }
            } catch { }
        };

        // 0. Explicit override via DISCORD_PATH
        if (process.env.DISCORD_PATH) {
            addCandidate(join(process.env.DISCORD_PATH, "resources"));
            addCandidate(process.env.DISCORD_PATH);
        }

        // 1. Standard distro, tarball, Flatpak, Snap, and user paths
        const channels = [
            "discord", "Discord",
            "discord-ptb", "discordptb", "DiscordPTB",
            "discord-canary", "discordcanary", "DiscordCanary",
            "discord-development", "DiscordDevelopment"
        ];
        for (const ch of channels) {
            addCandidate(`/usr/share/${ch}/resources`);
            addCandidate(`/usr/lib/${ch}/resources`);
            addCandidate(`/usr/lib64/${ch}/resources`);
            addCandidate(`/usr/local/share/${ch}/resources`);
            addCandidate(`/usr/local/lib/${ch}/resources`);
            addCandidate(`/opt/${ch}/resources`);
            addWithVersions(`/usr/share/${ch}`);
            addWithVersions(`/usr/lib/${ch}`);
            addWithVersions(`/usr/lib64/${ch}`);
            addWithVersions(`/opt/${ch}`);
            if (home) {
                for (const root of [
                    join(home, ".local/share", ch),
                    join(home, ".config", ch),
                    join(home, ".local/opt", ch),
                    join(home, ".local/bin", ch),
                    join(home, ch),
                    join(home, "Downloads", ch),
                    join(home, "Documents", ch),
                    join(home, "Applications", ch),
                    join(home, "Apps", ch),
                    join(home, "Desktop", ch),
                    join(home, "Programs", ch),
                    join(home, "opt", ch)
                ]) {
                    addWithVersions(root);
                }
            }
        }

        // 2. Flatpak CLI (handles custom Flatpak install dirs, XDG roots, user & system)
        for (const appId of ["com.discordapp.Discord", "com.discordapp.DiscordCanary", "com.discordapp.DiscordPTB"]) {
            addCandidate(`/var/lib/flatpak/app/${appId}/current/active/files/discord/resources`);
            addCandidate(`/var/lib/flatpak/app/${appId}/current/active/files/discord-canary/resources`);
            addCandidate(`/var/lib/flatpak/app/${appId}/current/active/files/discord-ptb/resources`);
            if (home) {
                addCandidate(join(home, `.local/share/flatpak/app/${appId}/current/active/files/discord/resources`));
                addCandidate(join(home, `.local/share/flatpak/app/${appId}/current/active/files/discord-canary/resources`));
                addCandidate(join(home, `.local/share/flatpak/app/${appId}/current/active/files/discord-ptb/resources`));
            }
            for (const scopeFlag of ["--system", "--user"]) {
                try {
                    const loc = execFileSync("flatpak", ["info", scopeFlag, "--show-location", appId], {
                        encoding: "utf8",
                        stdio: ["ignore", "pipe", "ignore"]
                    }).trim();
                    if (loc) {
                        addCandidate(join(loc, "files/discord/resources"));
                        addCandidate(join(loc, "files/discord-ptb/resources"));
                        addCandidate(join(loc, "files/discord-canary/resources"));
                    }
                } catch { }
            }
        }

        // 3. Snap (current + versioned dirs)
        for (const snapName of ["discord", "discord-ptb", "discord-canary"]) {
            addCandidate(`/snap/${snapName}/current/usr/share/${snapName}/resources`);
            addCandidate(`/snap/${snapName}/current/usr/share/discord/resources`);
        }

        // 4. Resolve via PATH / symlinks (and follow wrapper scripts!)
        for (const bin of ["discord", "Discord", "discord-ptb", "discord-canary", "discord-development"]) {
            try {
                const resolved = execFileSync("which", [bin], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
                if (!resolved) continue;
                const real = realpathSync(resolved);
                addCandidate(join(dirname(real), "resources"));
                // Inspect small shell wrapper scripts (common on Arch/Fedora/Gentoo/Nix)
                try {
                    const st = statSync(real);
                    if (st.isFile() && st.size < 16384) {
                        const body = readFileSync(real, "utf8");
                        const matches = body.match(/(\/(?:usr|opt|var|home|nix|snap)[^\s"'`;]+discord[^\s"'`;]*)/gi) || [];
                        for (const m of matches) {
                            addCandidate(m.endsWith("/resources") ? m : join(m, "resources"));
                            addCandidate(join(dirname(m), "resources"));
                        }
                    }
                } catch { }
            } catch { }
        }

        // 5. Parse .desktop files for Exec= paths
        const desktopDirs = [
            "/usr/share/applications",
            "/usr/local/share/applications",
            "/var/lib/flatpak/exports/share/applications",
            ...(home ? [
                join(home, ".local/share/applications"),
                join(home, ".local/share/flatpak/exports/share/applications")
            ] : [])
        ];
        for (const ddir of desktopDirs) {
            if (!existsSync(ddir)) continue;
            try {
                for (const fn of readdirSync(ddir)) {
                    if (!fn.toLowerCase().includes("discord") || !fn.endsWith(".desktop")) continue;
                    const txt = readFileSync(join(ddir, fn), "utf8");
                    const execMatch = txt.match(/^Exec=(.+)$/m);
                    if (!execMatch) continue;
                    const tokens = execMatch[1].trim().split(/\s+/);
                    const binToken = (tokens[0] || "").replace(/^["']|["']$/g, "");
                    if (binToken.startsWith("/") && existsSync(binToken)) {
                        try {
                            const real = realpathSync(binToken);
                            addCandidate(join(dirname(real), "resources"));
                        } catch {
                            addCandidate(join(dirname(binToken), "resources"));
                        }
                    }
                }
            } catch { }
        }

        // 6. Case-insensitive scan of top-level /opt, /usr/share, /usr/lib, /usr/lib64 for *discord*
        for (const parent of ["/opt", "/usr/share", "/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/local/share"]) {
            if (!existsSync(parent)) continue;
            try {
                for (const entry of readdirSync(parent)) {
                    if (entry.toLowerCase().includes("discord")) {
                        addCandidate(join(parent, entry, "resources"));
                    }
                }
            } catch { }
        }

        // 7. Running process check (/proc/*/exe) in case Discord is currently open in a custom path
        try {
            const psOut = execFileSync("ps", ["-eo", "args="], { encoding: "utf8", timeout: 2000, stdio: ["ignore", "pipe", "ignore"] });
            for (const line of psOut.split("\n")) {
                if (!line.toLowerCase().includes("discord")) continue;
                const first = line.trim().split(/\s+/)[0] || "";
                if (first.startsWith("/") && existsSync(first)) {
                    try {
                        addWithVersions(dirname(realpathSync(first)));
                    } catch {
                        addWithVersions(dirname(first));
                    }
                }
            }
        } catch { }

        // 8. Check ~/.var/app/com.discordapp.* (Flatpak user data / custom overrides)
        if (home) {
            const varApp = join(home, ".var/app");
            if (existsSync(varApp)) {
                try {
                    for (const entry of readdirSync(varApp)) {
                        if (entry.toLowerCase().includes("discord")) {
                            addWithVersions(join(varApp, entry));
                        }
                    }
                } catch { }
            }
        }

        // 9. Bounded filesystem fallback search for app.asar / _app.asar inside any *discord* path
        //    Handles arbitrary /home/<user>/.../app-<version>/resources/ layouts!
        const searchRoots = ["/opt", "/usr/share", "/usr/lib", "/usr/lib64", "/var/lib/flatpak"];
        if (home) searchRoots.unshift(home);
        for (const root of searchRoots) {
            if (!existsSync(root)) continue;
            try {
                const maxDepth = root === home ? "9" : "7";
                const out = execFileSync("find", [
                    root, "-maxdepth", maxDepth,
                    "-type", "f",
                    "(", "-name", "app.asar", "-o", "-name", "_app.asar", ")",
                    "-ipath", "*discord*"
                ], { encoding: "utf8", timeout: 6000, stdio: ["ignore", "pipe", "ignore"] }).trim();
                if (out) {
                    for (const line of out.split("\n")) {
                        const trimmed = line.trim();
                        if (trimmed) addCandidate(dirname(trimmed));
                    }
                }
            } catch { }
        }

        // Deduplicate preserving priority order
        const unique = [...new Set(candidates)];
        candidates.length = 0;
        candidates.push(...unique);
    }

    // Filter paths that exist and contain app.asar or app/
    return candidates.filter(p => {
        if (!existsSync(p)) return false;
        return existsSync(join(p, "app.asar")) || existsSync(join(p, "app")) || existsSync(join(p, "_app.asar"));
    });
}

// ── Check dist/ exists ───────────────────────────────────────────────────────
function checkBuild() {
    const patcherPath = join(DIST_DIR, "patcher.js");
    if (!existsSync(patcherPath)) {
        console.error("\x1b[31m[Darkcord] dist/desktop/patcher.js not found!\x1b[0m");
        console.error("\x1b[33m           Run 'pnpm build' first, then try again.\x1b[0m");
        process.exit(1);
    }
}

// ── Resilient FS helpers (Windows lock / ACL / rollback fallbacks) ───────────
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

// ── Inject ───────────────────────────────────────────────────────────────────
function inject(resourcesDir) {
    const appAsarPath = join(resourcesDir, "app.asar");
    const backupPath = join(resourcesDir, "_app.asar");
    const appDirPath = join(resourcesDir, "app");

    // If already injected by Darkcord, replace the existing app/ loader with the current path
    if (existsSync(appDirPath) && existsSync(join(appDirPath, "index.js"))) {
        try {
            const indexContent = readFileSync(join(appDirPath, "index.js"), "utf-8");
            if (indexContent.includes("Darkcord Injector") || indexContent.includes("Darkcord")) {
                console.log("\x1b[33m[Darkcord] Existing injection found — updating to current directory...\x1b[0m");
                rmSync(appDirPath, { recursive: true, force: true });
            }
        } catch { }
    }

    let backedUpJustNow = false;

    // Step 1: Backup app.asar → _app.asar (with retry/unlock/process-close fallbacks)
    if (existsSync(appAsarPath) && !existsSync(backupPath)) {
        let isDir = false;
        try { isDir = statSync(appAsarPath).isDirectory(); } catch { }
        if (isDir) {
            console.warn("\x1b[33m[Darkcord] app.asar is a folder — another mod may be installed.\x1b[0m");
            console.warn("\x1b[33m            Aborting. Use 'pnpm uninject' to clean up first.\x1b[0m");
            return false;
        }
        console.log("[Darkcord] Backing up app.asar → _app.asar...");
        retryFs("Backup app.asar", resourcesDir, () => renameSync(appAsarPath, backupPath));
        backedUpJustNow = true;
    } else if (!existsSync(backupPath)) {
        console.error("\x1b[31m[Darkcord] No app.asar or _app.asar found in resources!\x1b[0m");
        return false;
    }

    // Steps 2 & 3 with automatic rollback so Discord is NEVER left broken
    try {
        if (existsSync(appAsarPath)) {
            retryFs("Remove old app.asar", resourcesDir, () => rmSync(appAsarPath, { recursive: true, force: true }));
        }

        retryFs("Create app/ loader dir", resourcesDir, () => mkdirSync(appDirPath, { recursive: true }));

        retryFs("Write app/package.json", resourcesDir, () =>
            writeFileSync(join(appDirPath, "package.json"), JSON.stringify({
                name: "discord",
                main: "index.js"
            }, null, 2))
        );

        // The loader simply requires the Darkcord patcher from dist/
        const patcherPath = join(DIST_DIR, "patcher.js").replace(/\\/g, "\\\\");
        retryFs("Write app/index.js", resourcesDir, () =>
            writeFileSync(join(appDirPath, "index.js"),
                `// Darkcord Injector — auto-generated, do not edit\n"use strict";\nrequire("${patcherPath}");\n`
            )
        );

        if (!existsSync(join(appDirPath, "index.js")) || !existsSync(join(appDirPath, "package.json"))) {
            throw new Error("Verification failed: loader files missing after write");
        }
    } catch (err) {
        console.error(`\x1b[31m[Darkcord] Injection failed (${err?.code || "ERR"}): ${err?.message || err}\x1b[0m`);
        // Automatic rollback so Discord still opens normally
        try {
            if (existsSync(appDirPath)) rmSync(appDirPath, { recursive: true, force: true });
        } catch { }
        if (backedUpJustNow && existsSync(backupPath) && !existsSync(appAsarPath)) {
            try {
                renameSync(backupPath, appAsarPath);
                console.log("\x1b[33m[Darkcord] Rolled back _app.asar → app.asar so Discord stays working.\x1b[0m");
            } catch (rbErr) {
                console.error(`\x1b[31m[Darkcord] Rollback failed: ${rbErr?.message || rbErr}\x1b[0m`);
            }
        }
        throw err;
    }

    console.log(`\x1b[32m[Darkcord] Successfully injected into: ${resourcesDir}\x1b[0m`);
    console.log(`\x1b[32m[Darkcord] Darkcord dist directory: ${DIST_DIR}\x1b[0m`);
    console.log("\x1b[36m[Darkcord] Restart Discord to apply changes.\x1b[0m");
    return true;
}

// ── Main ─────────────────────────────────────────────────────────────────────
checkBuild();

const allResources = findAllDiscordResources();
if (allResources.length === 0) {
    console.error("\x1b[31m[Darkcord] No Discord installation found!\x1b[0m");
    console.error("\x1b[33m           Make sure Discord (Stable, PTB or Canary) is installed.\x1b[0m");
    console.error("\x1b[33m           If installed in a custom location, run: DISCORD_PATH=/path/to/Discord ./install.sh\x1b[0m");
    process.exit(1);
}

let hitPermissionError = false;
function safeInject(res) {
    try {
        return inject(res);
    } catch (err) {
        if (err && (err.code === "EACCES" || err.code === "EPERM" || err.code === "EROFS")) {
            hitPermissionError = true;
            console.error(`\x1b[31m[Darkcord] Permission denied writing to: ${res} (${err.code})\x1b[0m`);
            if (err.code === "EROFS") {
                console.error("\x1b[33m           Snap/read-only installs cannot be injected directly. Use the official .deb/.tar.gz or Flatpak Discord build.\x1b[0m");
            }
            return false;
        }
        throw err;
    }
}

if (allResources.length === 1) {
    // Only one Discord found: direct injection
    console.log(`[Darkcord] Discord found: ${allResources[0]}`);
    const ok = safeInject(allResources[0]);
    if (!ok) process.exit(hitPermissionError ? 2 : 1);
} else {
    // Multiple Discords found: inject into all
    console.log(`[Darkcord] ${allResources.length} Discord installations found:`);
    let injectedCount = 0;
    for (const res of allResources) {
        console.log(`\n  → ${res}`);
        if (safeInject(res)) injectedCount++;
    }
    console.log(`\n\x1b[32m[Darkcord] ${injectedCount}/${allResources.length} injection(s) successful.\x1b[0m`);
    if (injectedCount === 0) process.exit(hitPermissionError ? 2 : 1);
}
