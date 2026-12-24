import {progress, status} from "../stores/installation";
import {remote, shell} from "electron";
import {promises as fs} from "fs";
import path from "path";
import os from "os";
import {spawn} from "child_process";
import {killDiscord, startDiscord} from "./utils/kill";
import {log, lognewline} from "./utils/log";
import {locations} from "./paths";

const safeExists = async (p) => {
    try { await fs.access(p); return true; } catch (e) { return false; }
};

async function copyDir(src, dest) {
    await fs.mkdir(dest, { recursive: true });
    const entries = await fs.readdir(src, { withFileTypes: true });
    let count = 0;
    for (const entry of entries) {
        if (entry.name === "node_modules" || entry.name === ".git") continue;
        const srcPath = path.join(src, entry.name);
        const destPath = path.join(dest, entry.name);
        if (entry.isDirectory()) {
            count += await copyDir(srcPath, destPath);
        } else if (entry.isFile()) {
            await fs.copyFile(srcPath, destPath);
            count++;
        }
    }
    return count;
}

async function listPluginNames(dir) {
    if (!(await safeExists(dir))) return [];
    const entries = await fs.readdir(dir, { withFileTypes: true });
    return entries
        .filter(e => !e.name.startsWith(".") && (e.isDirectory() || /\.(ts|tsx|js|jsx|mjs|cjs|css)$/i.test(e.name)))
        .map(e => e.name);
}

async function findSourceRoot() {
    const exeDir = path.dirname(process.execPath);
    const localAppData = process.env.LOCALAPPDATA || "";
    const candidates = [
        process.env.DARKCORD_SOURCE_DIR,
        process.cwd(),
        path.resolve(exeDir),
        path.resolve(exeDir, ".."),
        path.resolve(exeDir, "..", ".."),
        localAppData ? path.join(localAppData, "Darkcord", "source") : "",
        path.join(os.homedir(), "Downloads", "DARKCORD"),
        path.join(os.homedir(), "Desktop", "DARKCORD")
    ].filter(Boolean);

    for (const dir of candidates) {
        const pkgPath = path.join(dir, "package.json");
        const buildScript = path.join(dir, "scripts", "build", "build.mjs");
        if ((await safeExists(pkgPath)) && (await safeExists(buildScript))) {
            return dir;
        }
    }
    return null;
}

function runCommand(cmd, args, cwd) {
    return new Promise((resolve, reject) => {
        const child = spawn(cmd, args, {
            cwd,
            shell: true,
            env: Object.assign({}, process.env, {
                PATH: [
                    process.env.LOCALAPPDATA ? path.join(process.env.LOCALAPPDATA, "Darkcord", "node") : "",
                    process.env.APPDATA ? path.join(process.env.APPDATA, "npm") : "",
                    process.env.LOCALAPPDATA ? path.join(process.env.LOCALAPPDATA, "pnpm") : "",
                    path.join(os.homedir(), ".local", "share", "pnpm"),
                    process.env.ProgramFiles ? path.join(process.env.ProgramFiles, "nodejs") : "",
                    process.env.PATH || ""
                ].filter(Boolean).join(path.delimiter)
            })
        });

        let buffer = "";
        const flushLines = (chunk) => {
            buffer += chunk.toString();
            const lines = buffer.split(/\r?\n/);
            buffer = lines.pop() || "";
            for (const line of lines) {
                const trimmed = line.trim();
                if (trimmed) log(trimmed);
            }
        };

        if (child.stdout) child.stdout.on("data", flushLines);
        if (child.stderr) child.stderr.on("data", flushLines);

        child.on("error", reject);
        child.on("close", (code) => {
            if (buffer.trim()) log(buffer.trim());
            if (code === 0) resolve();
            else reject(new Error(cmd + " exited with code " + code));
        });
    });
}

async function mirrorMissingEntries(fromDir, toDir) {
    if (!(await safeExists(fromDir))) return 0;
    await fs.mkdir(toDir, { recursive: true });
    const entries = await fs.readdir(fromDir, { withFileTypes: true });
    let synced = 0;
    for (const entry of entries) {
        if (entry.name.startsWith(".")) continue;
        const src = path.join(fromDir, entry.name);
        const dst = path.join(toDir, entry.name);
        if (entry.isDirectory()) {
            synced += await copyDir(src, dst);
        } else if (entry.isFile()) {
            await fs.copyFile(src, dst);
            synced++;
        }
    }
    return synced;
}

export default async function(selectedPaths) {
    try {
        progress.set(5);
        status.set("Checking userplugins...");
        log("Starting Sync Plugins...");

        const docsUserPlugins = path.join(os.homedir(), "Documents", "Darkcord", "userplugins");
        const appDataUserPlugins = process.env.APPDATA
            ? path.join(process.env.APPDATA, "Darkcord", "userplugins")
            : "";

        await fs.mkdir(docsUserPlugins, { recursive: true });
        if (appDataUserPlugins && (await safeExists(appDataUserPlugins))) {
            const fromAppData = await listPluginNames(appDataUserPlugins);
            if (fromAppData.length > 0) {
                log("Found " + fromAppData.length + " item(s) in AppData userplugins; syncing to Documents...");
                await mirrorMissingEntries(appDataUserPlugins, docsUserPlugins);
            }
        }

        const pluginNames = await listPluginNames(docsUserPlugins);
        log("Documents/Darkcord/userplugins: " + docsUserPlugins);
        if (pluginNames.length === 0) {
            log("No user plugins found yet. Drop .ts, .tsx, .js, .css files or plugin folders there.");
            try { shell.openPath(docsUserPlugins); } catch (e) {}
            progress.set(100);
            status.set("Folder opened");
            lognewline("Sync finished (0 user plugins found — folder opened).");
            return true;
        }

        log("Detected " + pluginNames.length + " user plugin(s): " + pluginNames.join(", "));
        progress.set(20);

        // Locate Darkcord source folder (for rebuilding dist with new userplugins)
        let sourceRoot = await findSourceRoot();
        if (!sourceRoot) {
            lognewline("Darkcord source folder not auto-detected.");
            log("Select your extracted DARKCORD folder to compile and sync plugins into Discord...");
            const picked = await remote.dialog.showOpenDialog(remote.getCurrentWindow(), {
                title: "Select your extracted DARKCORD source folder",
                properties: ["openDirectory"]
            });
            if (!picked.canceled && picked.filePaths && picked.filePaths[0]) {
                const candidate = picked.filePaths[0];
                const hasPkg = await safeExists(path.join(candidate, "package.json"));
                const hasBuild = await safeExists(path.join(candidate, "scripts", "build", "build.mjs"));
                if (hasPkg && hasBuild) {
                    sourceRoot = candidate;
                } else {
                    log("Selected folder does not look like a DARKCORD source folder.");
                }
            }
        }

        if (!sourceRoot) {
            if (appDataUserPlugins) {
                await mirrorMissingEntries(docsUserPlugins, appDataUserPlugins);
            }
            lognewline("Synced plugin folder without rebuild (standalone mode).");
            log("To compile custom .ts/.tsx user plugins into Darkcord, point Sync Plugins at the extracted DARKCORD source folder.");
            progress.set(100);
            status.set("Synced folder");
            return true;
        }

        lognewline("Using source folder: " + sourceRoot);
        const srcUserPlugins = path.join(sourceRoot, "src", "userplugins");
        await fs.mkdir(srcUserPlugins, { recursive: true });
        await mirrorMissingEntries(docsUserPlugins, srcUserPlugins);
        if (appDataUserPlugins) {
            await mirrorMissingEntries(docsUserPlugins, appDataUserPlugins);
        }
        progress.set(40);

        status.set("Rebuilding Darkcord...");
        lognewline("Rebuilding Darkcord with synced plugins (pnpm build)...");
        await runCommand("pnpm", ["build"], sourceRoot);
        progress.set(80);

        const builtDist = path.join(sourceRoot, "dist", "desktop");
        const localDist = path.join(process.env.LOCALAPPDATA, "Darkcord", "dist");
        if (!(await safeExists(path.join(builtDist, "patcher.js")))) {
            throw new Error("Build finished but dist/desktop/patcher.js was not found.");
        }

        lognewline("Copying rebuilt files to " + localDist + "...");
        await fs.mkdir(localDist, { recursive: true });
        await copyDir(builtDist, localDist);
        progress.set(90);

        // Restart any installed/selected Discord channels
        let targets = selectedPaths ? Object.values(selectedPaths).filter(Boolean) : [];
        if (targets.length === 0) {
            try {
                targets = Object.values(locations || {}).filter(Boolean);
            } catch (e) {}
        }

        if (targets.length > 0) {
            status.set("Restarting Discord...");
            for (const resPath of targets) {
                const appDir = path.join(resPath, "app");
                if (await safeExists(appDir)) {
                    log("Reloading Discord at: " + resPath);
                    await killDiscord(resPath, log);
                    startDiscord(resPath);
                }
            }
        }

        progress.set(100);
        status.set("Plugins synced!");
        lognewline("Sync complete! Restarted Discord with " + pluginNames.length + " user plugin(s).");
        return true;
    } catch (err) {
        lognewline("Sync Plugins failed");
        log(err && err.message ? err.message : String(err));
        status.set("Sync failed");
        return false;
    }
}
