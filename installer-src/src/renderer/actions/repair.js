import {progress} from "../stores/installation";
import {promises as fs} from "fs";
import path from "path";
import {killDiscord, startDiscord} from "./utils/kill";
import {log, lognewline} from "./utils/log";

const RESTART_DISCORD_PROGRESS = 100;
const distDir = path.join(process.env.LOCALAPPDATA || "", "Darkcord", "dist");

const safeExists = async (p) => {
    try { await fs.access(p); return true; } catch (e) { return false; }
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

async function writeLoader(appDir) {
    const patcher = path.join(distDir, "patcher.js").replace(/\\/g, "/");
    await fs.mkdir(appDir, { recursive: true });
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

async function repairShims(paths) {
    process.noAsar = true;
    const bundled = process.resourcesPath ? path.join(process.resourcesPath, "dist") : "";
    if (bundled && (await safeExists(path.join(bundled, "patcher.js")))) {
        log("Refreshing Darkcord files from standalone installer bundle...");
        await copyDirectory(bundled, distDir);
    }

    const progressPerLoop = (RESTART_DISCORD_PROGRESS - progress.value) / Math.max(1, paths.length);
    for (const resPath of paths) {
        log("Repairing Darkcord in: " + resPath);
        try {
            log("Closing Discord...");
            await killDiscord(resPath, log);

            const appDir = path.join(resPath, "app");
            const appAsar = path.join(resPath, "app.asar");
            const backup = path.join(resPath, "_app.asar");
            if ((await safeExists(appAsar)) && !(await safeExists(backup))) {
                await fs.rename(appAsar, backup);
            }

            if (await safeExists(path.join(distDir, "patcher.js"))) {
                log("Re-writing Darkcord loader shim...");
                await writeLoader(appDir);
            } else {
                log("Warning: dist/patcher.js not found — run Install Darkcord to download or restore it.");
            }

            log("Restarting Discord...");
            startDiscord(resPath);
            progress.set(progress.value + progressPerLoop);
        } catch (err) {
            log("Could not repair Darkcord in " + resPath);
            log(err && err.message ? err.message : String(err));
            return err;
        }
    }
}

export default async function(paths) {
    try {
        log("Starting Repair...");
        const err = await repairShims(Object.values(paths));
        if (err) return false;

        progress.set(RESTART_DISCORD_PROGRESS);
        lognewline("Repair complete!");
        return true;
    } catch (err) {
        lognewline("Repair failed");
        log(err && err.message ? err.message : String(err));
        return false;
    }
}
