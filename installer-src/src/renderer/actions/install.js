import {progress, status} from "../stores/installation";
import {remote} from "electron";
import {promises as fs} from "fs";
import {createWriteStream} from "fs";
import path from "path";
import phin from "phin";
import https from "https";
import {execSync} from "child_process";
import {killDiscord, startDiscord} from "./utils/kill";
import {log, lognewline} from "./utils/log";
const MAKE_DIR_PROGRESS = 5;
const FETCH_RELEASE_PROGRESS = 15;
const DOWNLOAD_PACKAGE_PROGRESS = 75;
const EXTRACTION_PROGRESS = 90;
const INJECT_SHIM_PROGRESS = 98;
const RESTART_DISCORD_PROGRESS = 100;


const RELEASE_API = "https://api.github.com/repos/Darko-Development/DARKCORD/releases/latest";
const DIRECT_DIST_URL = "https://github.com/Darko-Development/DARKCORD/releases/latest/download/darkcord-dist.zip";
const DIST_ZIP = "darkcord-dist.zip";
const LOCAL_APP_DATA = process.env.LOCALAPPDATA || path.join(require("os").homedir(), "AppData", "Local");
const distDir = path.join(LOCAL_APP_DATA, "Darkcord", "dist");

const safeExists = async (p) => {
    try { await fs.access(p); return true; } catch { return false; }
};

const safeStat = async (p) => {
    try { return await fs.stat(p); } catch { return null; }
};

const safeDelete = async (p) => {
    try { await fs.unlink(p); } catch {}
};

async function copyDirectory(src, dest) {
    await fs.mkdir(dest, { recursive: true });
    const entries = await fs.readdir(src, { withFileTypes: true });
    for (const entry of entries) {
        const srcPath = path.join(src, entry.name);
        const destPath = path.join(dest, entry.name);
        if (entry.isDirectory()) {
            await copyDirectory(srcPath, destPath);
        } else {
            await fs.copyFile(srcPath, destPath);
        }
    }
}

async function cleanModulePatches(resourcesPath) {
    try {
        const appBase = path.dirname(resourcesPath);
        const modulesSearchPaths = [
            path.join(appBase, "modules"),
            path.join(resourcesPath, "modules")
        ];

        for (const modulesDir of modulesSearchPaths) {
            if (!(await safeExists(modulesDir))) continue;

            const dirs = await fs.readdir(modulesDir);
            for (const d of dirs) {
                if (!d.startsWith("discord_desktop_core")) continue;
                const corePath = path.join(modulesDir, d, "discord_desktop_core");
                if (!(await safeExists(corePath))) continue;

                const patchedFiles = [
                    path.join(corePath, "index.js"),
                    path.join(corePath, "app", "app_bootstrap", "splashScreen.js"),
                    path.join(corePath, "app", "app_bootstrap", "index.js"),
                ];

                for (const pf of patchedFiles) {
                    if (!(await safeExists(pf))) continue;
                    const content = await fs.readFile(pf, "utf-8");
                    const isPatched = content.toLowerCase().includes("vencord") ||
                                      content.toLowerCase().includes("equicord") ||
                                      content.includes('require("vencord') ||
                                      content.includes("require('vencord") ||
                                      content.includes("VencordNative") ||
                                      content.includes("equilotl");

                    if (!isPatched) continue;

                    const backupExts = [".orig", ".bak", ".vanilla"];
                    let restored = false;
                    for (const ext of backupExts) {
                        const bk = pf + ext;
                        if (await safeExists(bk)) {
                            await fs.copyFile(bk, pf);
                            await fs.unlink(bk);
                            restored = true;
                            break;
                        }
                    }
                    if (!restored) {
                        await safeDelete(pf);
                    }
                }

                const innerAppDir = path.join(corePath, "app");
                if (await safeExists(innerAppDir)) {
                    const innerPkg = path.join(innerAppDir, "package.json");
                    if (await safeExists(innerPkg)) {
                        const pkgContent = await fs.readFile(innerPkg, "utf-8");
                        const isMod = pkgContent.toLowerCase().includes("vencord") ||
                                      pkgContent.toLowerCase().includes("equicord") ||
                                      pkgContent.toLowerCase().includes("openasar");
                        if (isMod) {
                            try { await fs.rm(innerAppDir, { recursive: true, force: true }); } catch {}
                        }
                    }
                }
            }
        }
    } catch (err) {
        log(`[Darkcord] CleanModulePatches warning: ${err.message}`);
    }
}

function downloadFileAsync(url, destPath, onProgress) {
    return new Promise((resolve, reject) => {
        const file = createWriteStream(destPath);
        https.get(url, { headers: { "User-Agent": "Darkcord-Installer/3.0" }, rejectUnauthorized: false }, (response) => {
            if ([301, 302, 303, 307, 308].includes(response.statusCode) && response.headers.location) {
                file.close();
                const nextUrl = response.headers.location.startsWith("http")
                    ? response.headers.location
                    : new URL(response.headers.location, url).toString();
                downloadFileAsync(nextUrl, destPath, onProgress).then(resolve).catch(reject);
                return;
            }
            if (response.statusCode !== 200) {
                file.close();
                reject(new Error(`Failed to download: HTTP ${response.statusCode}`));
                return;
            }
            const totalBytes = parseInt(response.headers["content-length"], 10) || 0;
            let downloadedBytes = 0;

            response.on("data", (chunk) => {
                downloadedBytes += chunk.length;
                if (totalBytes > 0) {
                    const percent = (downloadedBytes / totalBytes) * 100;
                    onProgress(percent, downloadedBytes, totalBytes);
                }
            });

            response.pipe(file);

            file.on("finish", () => {
                file.close();
                resolve();
            });
        }).on("error", (err) => {
            file.close();
            safeDelete(destPath);
            reject(err);
        });
    });
}

const getJSON = phin.defaults({
    method: "GET",
    parse: "json",
    followRedirects: true,
    core: { rejectUnauthorized: false },
    headers: { "User-Agent": "Darkcord-Installer/3.0", "Accept": "application/json" }
});

async function downloadDist() {
    log("Fetching latest release information from GitHub...");
    let assetUrl;
    let darkcordVersion;
    try {
        const response = await getJSON(RELEASE_API);
        const release = response.body;
        const asset = release && release.assets && release.assets.find(a => a.name.toLowerCase() === DIST_ZIP);
        assetUrl = asset && asset.browser_download_url;
        darkcordVersion = release && release.tag_name;
        if (!assetUrl) {
            throw new Error(`Asset '${DIST_ZIP}' not found in the latest release`);
        }
        progress.set(FETCH_RELEASE_PROGRESS);
    }
    catch (error) {
        log(`Release API lookup failed (${error.message}) — trying direct release download...`);
        assetUrl = DIRECT_DIST_URL;
        darkcordVersion = "latest";
        progress.set(FETCH_RELEASE_PROGRESS);
    }

    const tmpZip = path.join(remote.app.getPath("temp"), "darkcord-dist.zip");
    log(`Downloading Darkcord ${darkcordVersion} package...`);
    try {
        await downloadFileAsync(assetUrl, tmpZip, (percent, downloaded, total) => {
            const dlMB = (downloaded / (1024 * 1024)).toFixed(1);
            const totalMB = (total / (1024 * 1024)).toFixed(1);
            const overall = FETCH_RELEASE_PROGRESS + (percent * (DOWNLOAD_PACKAGE_PROGRESS - FETCH_RELEASE_PROGRESS) / 100);
            progress.set(overall);
            status.set(`Downloading Darkcord... (${dlMB}/${totalMB} MB)`);
        });
        log("Package downloaded successfully");
        progress.set(DOWNLOAD_PACKAGE_PROGRESS);
    }
    catch (error) {
        log(`Failed to download package from ${assetUrl}`);
        log(`${error.message}`);
        throw error;
    }

    lognewline("Extracting package...");
    try {
        try { await fs.rm(distDir, { recursive: true, force: true }); } catch {}
        await fs.mkdir(distDir, { recursive: true });
        
        const psZip = tmpZip.replace(/'/g, "''");
        const psDest = distDir.replace(/'/g, "''");
        execSync(`powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -LiteralPath '${psZip}' -DestinationPath '${psDest}' -Force"`);
        // Handle nested folder inside release zip (e.g. desktop/patcher.js or dist/desktop/patcher.js)
        if (!(await safeExists(path.join(distDir, "patcher.js")))) {
            const nestedCandidates = [
                path.join(distDir, "desktop"),
                path.join(distDir, "dist", "desktop"),
                path.join(distDir, "dist")
            ];
            for (const nc of nestedCandidates) {
                if (await safeExists(path.join(nc, "patcher.js"))) {
                    await copyDirectory(nc, distDir);
                    break;
                }
            }
        }
        if (!(await safeExists(path.join(distDir, "patcher.js")))) {
            throw new Error("Downloaded package did not contain patcher.js");
        }
        log("Package extracted successfully");
        progress.set(EXTRACTION_PROGRESS);
        
        await safeDelete(tmpZip);
    }
    catch (error) {
        log("Failed to extract package");
        log(`${error.message}`);
        throw error;
    }
}

async function writeLoader(appDir) {
    const patcher = path.join(distDir, "patcher.js").replace(/\\/g, "/");
    await fs.writeFile(path.join(appDir, "package.json"), JSON.stringify({ name: "discord", main: "index.js" }));
    const loaderCode = `// Darkcord Injector
"use strict";
const fs = require('fs');
const path = require('path');
const primary = ${JSON.stringify(patcher)};
const exeDir = path.dirname(process.execPath);
const fallback = path.join(exeDir, 'resources', 'dist', 'patcher.js');
const fallback2 = path.join(exeDir, 'dist', 'patcher.js');
const patcherPath = fs.existsSync(primary) ? primary : fs.existsSync(fallback) ? fallback : fallback2;
if (!fs.existsSync(patcherPath)) throw new Error('[Darkcord] patcher.js not found. Expected at: ' + primary);
require(patcherPath);
`;
    await fs.writeFile(path.join(appDir, "index.js"), loaderCode);
}


async function ensureDiscordSkipHostUpdate(resPath) {
    try {
        const appData = process.env.APPDATA;
        if (!appData) return;
        const lower = String(resPath || "").toLowerCase();
        let channelName = "discord";
        if (lower.indexOf("discordcanary") !== -1) channelName = "discordcanary";
        else if (lower.indexOf("discordptb") !== -1) channelName = "discordptb";
        else if (lower.indexOf("discorddevelopment") !== -1) channelName = "discorddevelopment";

        const channelDir = path.join(appData, channelName);
        const settingsPath = path.join(channelDir, "settings.json");
        await fs.mkdir(channelDir, { recursive: true });

        let discordSettings = {};
        if (await safeExists(settingsPath)) {
            try {
                const parsed = JSON.parse(await fs.readFile(settingsPath, "utf-8"));
                if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
                    discordSettings = parsed;
                }
            } catch (e) {
                discordSettings = {};
            }
        }
        discordSettings.SKIP_HOST_UPDATE = true;
        discordSettings.NO_UPDATE_CHECK = true;
        await fs.writeFile(settingsPath, JSON.stringify(discordSettings, null, 2), "utf-8");
        log("Disabled Discord auto-updates (SKIP_HOST_UPDATE=true) for " + channelName);
    } catch (err) {
        log("Could not set SKIP_HOST_UPDATE: " + (err && err.message ? err.message : String(err)));
    }
}

async function applyDefaultPluginsSetting() {
    try {
        const settingsDir = path.join(process.env.APPDATA, "Darkcord", "settings");
        const settingsPath = path.join(settingsDir, "settings.json");
        await fs.mkdir(settingsDir, { recursive: true });

        // Preserve existing user plugin configurations across updates and reinstalls,
        // while disabling active themes so a broken theme cannot lock out the UI.
        let existing = null;
        try { existing = JSON.parse(await fs.readFile(settingsPath, "utf-8")); } catch { }
        if (existing && typeof existing === "object") {
            existing.enabledThemes = [];
            existing.themeLinks = [];
            existing.enabledThemeLinks = [];
            await fs.writeFile(settingsPath, JSON.stringify(existing, null, 2), "utf-8");
            log("Preserved plugin settings and disabled active themes");
        } else {
            log("Default plugins enabled (fresh install)");
        }
    } catch (err) {
        log(`Could not apply plugin settings: ${err.message}`);
    }
}

async function copyAssetsToDiscord(resPath) {
    log("Copying binaries...");
    const appBase = path.dirname(resPath);

    const filesToCopy = ["ffmpeg.exe", "ffmpeg.dll", "node.exe", "yt-dlp.exe"];
    for (const f of filesToCopy) {
        const src = path.join(distDir, f);
        if (await safeExists(src)) {
            await fs.copyFile(src, path.join(appBase, f));
        }
    }

    log("Copying directories...");
    const dirsToCopy = ["mac", "multi-instance-icons", "modules", "ghost-server"];
    for (const d of dirsToCopy) {
        const src = path.join(distDir, d);
        if (await safeExists(src)) {
            await copyDirectory(src, path.join(appBase, d));
        }
    }

    log("Copying assets...");
}

async function hardenUpdateBypass(resPath) {
    try {
        const appBase = path.dirname(resPath);
        const discordRoot = path.dirname(appBase);
        const packagesDir = path.join(discordRoot, "packages");

        if (await safeExists(packagesDir)) {
            const entries = await fs.readdir(packagesDir);
            for (const entry of entries) {
                const lower = entry.toLowerCase();
                if (lower.endsWith(".nupkg") && lower.includes("discord")) {
                    await safeDelete(path.join(packagesDir, entry));
                    log("Removed pending Squirrel package: " + entry);
                }
            }
        }

        if (process.platform === "win32") {
            const lowerRes = String(resPath || "").toLowerCase();
            const exeName =
                lowerRes.includes("discordcanary") ? "DiscordCanary.exe" :
                lowerRes.includes("discordptb") ? "DiscordPTB.exe" :
                lowerRes.includes("discorddevelopment") ? "DiscordDevelopment.exe" :
                "Discord.exe";
            const runValName = exeName.replace(/\.exe$/i, "");
            const exePath = path.join(appBase, exeName);
            const runKey = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

            try {
                const out = String(execSync(`reg query "${runKey}" /v "${runValName}"`, { encoding: "utf-8", windowsHide: true }) || "");
                if (out.toLowerCase().includes("update.exe")) {
                    execSync(`reg add "${runKey}" /v "${runValName}" /t REG_SZ /d "\\"${exePath}\\" --start-minimized" /f`, { windowsHide: true });
                    log("Hardened Windows Startup Run key to bypass Update.exe");
                }
            } catch {}

            try {
                const psScript = `
$ErrorActionPreference = 'SilentlyContinue'
$exePath = ${JSON.stringify(exePath)}
$exeName = ${JSON.stringify(exeName)}
$workDir = ${JSON.stringify(appBase)}
$rootLower = ${JSON.stringify(discordRoot.toLowerCase())}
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
                const { execFileSync } = require("child_process");
                execFileSync("powershell", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", psScript], { windowsHide: true });
                log("Hardened Desktop/Start Menu/Taskbar shortcuts to bypass Update.exe");
            } catch {}
        }
    } catch (err) {
        log("Update bypass warning: " + (err && err.message ? err.message : String(err)));
    }
}

async function ensureDiscordRunAsAdmin(resPath) {
    if (process.platform !== "win32") return;
    try {
        const appVersionDir = path.resolve(resPath, "..");
        const channelDir = path.resolve(appVersionDir, "..");
        let procName = "Discord.exe";
        if (resPath.includes("DiscordPTB")) procName = "DiscordPTB.exe";
        else if (resPath.includes("DiscordCanary")) procName = "DiscordCanary.exe";
        else if (resPath.includes("DiscordDevelopment")) procName = "DiscordDevelopment.exe";

        const targets = [
            path.join(appVersionDir, procName),
            path.join(channelDir, "Update.exe"),
        ];

        const regKey = "HKCU\\Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers";
        for (const exePath of targets) {
            if (!(await safeExists(exePath))) continue;
            try {
                execSync(`reg add "${regKey}" /v "${exePath}" /t REG_SZ /d "~ RUNASADMIN" /f`, {
                    stdio: "ignore",
                    windowsHide: true,
                });
            } catch (_) {}
        }
        log(`Configured ${procName} to always run as Administrator.`);
    } catch (err) {
        log("Run-as-admin config warning: " + (err && err.message ? err.message : String(err)));
    }
}

function getRawFs() {
    try {
        const r = typeof __non_webpack_require__ === "function" ? __non_webpack_require__ : require;
        const ofs = r("original-fs");
        if (ofs && ofs.promises) return ofs.promises;
        if (ofs) {
            return {
                stat: (p) => new Promise((res, rej) => ofs.stat(p, (e, s) => e ? rej(e) : res(s))),
                access: (p) => new Promise((res, rej) => ofs.access(p, (e) => e ? rej(e) : res())),
                unlink: (p) => new Promise((res, rej) => ofs.unlink(p, (e) => e ? rej(e) : res())),
                rename: (a, b) => new Promise((res, rej) => ofs.rename(a, b, (e) => e ? rej(e) : res())),
                copyFile: (a, b) => new Promise((res, rej) => ofs.copyFile(a, b, (e) => e ? rej(e) : res())),
                rm: (p, opts) => fs.rm(p, opts),
            };
        }
    } catch (_) {}
    return fs;
}

const rawFs = getRawFs();

function clearReadOnlyWin(filePath) {
    if (process.platform !== "win32") return;
    try {
        execSync(`attrib -R -S -H "${filePath}"`, { stdio: "ignore", windowsHide: true });
    } catch (_) {}
}

function grantFullAccessWin(targetPath) {
    if (process.platform !== "win32") return;
    const user = process.env.USERNAME || "";
    try {
        execSync(`takeown /F "${targetPath}" /A /R /D Y`, { stdio: "ignore", windowsHide: true });
    } catch (_) {
        try {
            execSync(`takeown /F "${targetPath}"`, { stdio: "ignore", windowsHide: true });
        } catch (_) {}
    }
    try {
        if (user) {
            execSync(`icacls "${targetPath}" /grant "${user}:(OI)(CI)F" /T /C /Q`, { stdio: "ignore", windowsHide: true });
        }
    } catch (_) {}
    try {
        if (user) {
            execSync(`icacls "${targetPath}" /grant "${user}:F" /C /Q`, { stdio: "ignore", windowsHide: true });
        }
    } catch (_) {}
}

function psEscapeSingle(s) {
    return String(s).replace(/'/g, "''");
}

function psCopyMoveRemove(action, src, dest) {
    if (process.platform !== "win32") return false;
    try {
        const s = psEscapeSingle(src);
        const d = dest ? psEscapeSingle(dest) : "";
        let cmd = "";
        if (action === "copy") {
            cmd = `Copy-Item -LiteralPath '${s}' -Destination '${d}' -Force -ErrorAction Stop`;
        } else if (action === "move") {
            cmd = `Move-Item -LiteralPath '${s}' -Destination '${d}' -Force -ErrorAction Stop`;
        } else if (action === "remove") {
            cmd = `Remove-Item -LiteralPath '${s}' -Recurse -Force -ErrorAction Stop`;
        }
        if (!cmd) return false;
        execSync(`powershell -NoProfile -ExecutionPolicy Bypass -Command "${cmd}"`, { stdio: "ignore", windowsHide: true });
        return true;
    } catch (_) {
        return false;
    }
}

async function rawStat(p) {
    try { return await rawFs.stat(p); } catch { return null; }
}

async function rawExists(p) {
    try { await rawFs.access(p); return true; } catch { return false; }
}

async function safeMoveOrCopy(src, dest, resPath) {
    let lastErr = null;
    process.noAsar = true;
    let srcStat = await rawStat(src);
    const destStat = await rawStat(dest);

    // If app.asar is actually a directory (leftover from another mod), remove it cleanly
    if (srcStat && srcStat.isDirectory()) {
        clearReadOnlyWin(src);
        grantFullAccessWin(src);
        try { await fs.rm(src, { recursive: true, force: true }); } catch (e) { lastErr = e; }
        if (await rawExists(src)) {
            psCopyMoveRemove("remove", src);
        }
        if (!(await rawExists(src))) {
            return { ok: true };
        }
        return { ok: false, err: lastErr || new Error("app.asar is a locked directory") };
    }

    // If backup (_app.asar) already exists and is a valid Discord archive (>2MB), keep it and just clear app.asar
    if (destStat && destStat.size > 2000000 && (!srcStat || srcStat.size > 0)) {
        clearReadOnlyWin(src);
        for (let i = 0; i < 6; i++) {
            try {
                await rawFs.unlink(src);
                return { ok: true };
            } catch (err) {
                lastErr = err;
                if (i === 1) grantFullAccessWin(src);
                if (resPath && i === 2) {
                    try { await killDiscord(resPath, log); } catch (_) {}
                }
                if (i === 3 && psCopyMoveRemove("remove", src)) {
                    return { ok: true };
                }
                await new Promise(r => setTimeout(r, 400));
            }
        }
        // Fallback: move locked app.asar aside so Discord loads from app/ + _app.asar
        const tempAside = `${src}.old.${Date.now()}`;
        try {
            await rawFs.rename(src, tempAside);
            rawFs.unlink(tempAside).catch(() => {});
            return { ok: true };
        } catch (err) {
            lastErr = err;
            if (psCopyMoveRemove("move", src, tempAside)) {
                return { ok: true };
            }
        }
    }

    clearReadOnlyWin(src);
    if (await rawExists(dest)) {
        clearReadOnlyWin(dest);
        try { await rawFs.unlink(dest); } catch (_) { psCopyMoveRemove("remove", dest); }
    }

    for (let i = 0; i < 15; i++) {
        try {
            await rawFs.rename(src, dest);
            return { ok: true };
        } catch (err) {
            lastErr = err;
            try {
                await rawFs.copyFile(src, dest);
                clearReadOnlyWin(src);
                try { await rawFs.unlink(src); } catch (_) { psCopyMoveRemove("remove", src); }
                return { ok: true };
            } catch (copyErr) {
                lastErr = copyErr;
            }
            if (process.platform === "win32" && i === 2) {
                grantFullAccessWin(resPath || path.dirname(src));
                clearReadOnlyWin(src);
                clearReadOnlyWin(dest);
            }
            if (process.platform === "win32" && i === 4) {
                try {
                    execSync(`cmd /c move /Y "${src}" "${dest}"`, { stdio: "ignore", windowsHide: true });
                    if (await rawExists(dest)) return { ok: true };
                } catch (_) {}
            }
            if (process.platform === "win32" && i === 6) {
                if (psCopyMoveRemove("move", src, dest) && (await rawExists(dest))) {
                    return { ok: true };
                }
                if (psCopyMoveRemove("copy", src, dest) && (await rawExists(dest))) {
                    psCopyMoveRemove("remove", src);
                    return { ok: true };
                }
            }
            if (resPath && (i === 3 || i === 8)) {
                try { await killDiscord(resPath, log); } catch (_) {}
            }
            await new Promise(r => setTimeout(r, 500));
        }
    }
    return { ok: false, err: lastErr };
}

async function injectShims(paths) {
    process.noAsar = true;
    const progressPerLoop = (INJECT_SHIM_PROGRESS - progress.value) / paths.length;
    for (const resPath of paths) {
        log(`Injecting into Discord at: ${resPath}`);
        try {
            const appDir = path.join(resPath, "app");
            const backup = path.join(resPath, "_app.asar");
            const appAsar = path.join(resPath, "app.asar");

            log("Closing Discord...");
            await killDiscord(resPath, log);

            log("1. Removing previous mod injection (Vencord / Equicord / OpenAsar)...");
            if (await safeExists(appDir)) {
                try { await fs.rm(appDir, { recursive: true, force: true }); } catch {}
            }

            const asarStat = await rawStat(appAsar);
            if (asarStat && !asarStat.isDirectory() && asarStat.size < 2000000) {
                clearReadOnlyWin(appAsar);
                try { await rawFs.unlink(appAsar); } catch (_) { psCopyMoveRemove("remove", appAsar); }
            }

            // Ensure a valid _app.asar backup exists WITHOUT double-copying back to app.asar
            let backupStat = await rawStat(backup);
            if (!backupStat || backupStat.size <= 2000000) {
                const thirdPartyBackups = ["original_app.asar", "app.asar.bak"];
                for (const bkName of thirdPartyBackups) {
                    const bkPath = path.join(resPath, bkName);
                    const bkStat = await rawStat(bkPath);
                    if (bkStat && bkStat.size > 2000000) {
                        clearReadOnlyWin(bkPath);
                        if (await rawExists(backup)) {
                            clearReadOnlyWin(backup);
                            try { await rawFs.unlink(backup); } catch (_) { psCopyMoveRemove("remove", backup); }
                        }
                        try {
                            await rawFs.copyFile(bkPath, backup);
                        } catch (_) {
                            grantFullAccessWin(resPath);
                            psCopyMoveRemove("copy", bkPath, backup);
                        }
                        backupStat = await rawStat(backup);
                        break;
                    }
                }
            }

            await cleanModulePatches(resPath);

            log("2. Configuring Darkcord loader...");
            if (!(await rawExists(appAsar)) && !(backupStat && backupStat.size > 2000000)) {
                throw new Error("Critical error: no valid app.asar found. Please reinstall Discord from discord.com/download and try again.");
            }

            if (await rawExists(appAsar)) {
                const res = await safeMoveOrCopy(appAsar, backup, resPath);
                if (!res.ok) {
                    const detail = res.err ? ` (${res.err.message || res.err.code || String(res.err)})` : "";
                    throw new Error(`Critical error: Could not process app.asar${detail}. Run Darkcord-Installer.exe as Administrator, close Discord in Task Manager, or pause antivirus/Controlled Folder Access briefly and try again.`);
                }
            }

            log("3. Creating app directory...");
            await fs.mkdir(appDir, { recursive: true });
            await writeLoader(appDir);
            await applyDefaultPluginsSetting();
            await ensureDiscordSkipHostUpdate(resPath);
            await hardenUpdateBypass(resPath);
            await ensureDiscordRunAsAdmin(resPath);
            await copyAssetsToDiscord(resPath);

            log("4. Starting Discord...");
            startDiscord(resPath);

            log("Injection successful!");
            progress.set(progress.value + progressPerLoop);
        }
        catch (err) {
            log(`Could not inject into ${resPath}`);
            log(`${err.message}`);
            return err;
        }
    }
}

export default async function(paths) {
    try {
        log("Starting Install...");
        lognewline("Creating required directories...");
        const localAppData = process.env.LOCALAPPDATA;
        if (!localAppData) throw new Error("LOCALAPPDATA environment variable is missing.");
        await fs.mkdir(path.join(localAppData, "Darkcord"), { recursive: true });
        log("Local AppData directory prepared");
        progress.set(MAKE_DIR_PROGRESS);
        lognewline("Preparing Darkcord package...");
        const candidateDirs = [
            process.env.DARKCORD_DIST_DIR,
            process.resourcesPath ? path.join(process.resourcesPath, "dist") : "",
            process.resourcesPath ? path.join(process.resourcesPath, "app.asar.unpacked", "dist") : "",
            path.join(path.dirname(process.execPath), "dist"),
            path.join(process.cwd(), "dist", "desktop"),
            path.join(process.cwd(), "dist")
        ].filter(Boolean);

        let foundLocalDir = null;
        for (const dir of candidateDirs) {
            if (await safeExists(path.join(dir, "patcher.js"))) {
                foundLocalDir = dir;
                break;
            }
        }

        if (foundLocalDir) {
            log(`Using local built dist folder: ${foundLocalDir}`);
            if (path.resolve(foundLocalDir).toLowerCase() !== path.resolve(distDir).toLowerCase()) {
                try { await fs.rm(distDir, { recursive: true, force: true }); } catch {}
                await fs.mkdir(distDir, { recursive: true });
                await copyDirectory(foundLocalDir, distDir);
            }
        } else {
            log("No bundled dist found — downloading latest GitHub release...");
            try {
                await downloadDist();
            } catch (dlErr) {
                const cachedDist = path.join(localAppData, "Darkcord", "dist");
                if (await safeExists(path.join(cachedDist, "patcher.js"))) {
                    log("Download failed — falling back to existing cached Darkcord dist.");
                } else {
                    throw dlErr;
                }
            }
        }

        lognewline("Injecting Darkcord shims...");
        const err = await injectShims(Object.values(paths));
        if (err) return false;

        progress.set(RESTART_DISCORD_PROGRESS);
        lognewline("Install complete!");
        return true;
    } catch (err) {
        lognewline("Installation failed");
        log(`${err.message}`);
        return false;
    }
}
