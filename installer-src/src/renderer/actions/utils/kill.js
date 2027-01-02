const path = require("path");
const fs   = require("fs");
const {execSync, spawn} = require("child_process");

function getProcName(resPath) {
    if (resPath.includes("DiscordPTB"))          return "DiscordPTB";
    if (resPath.includes("DiscordCanary"))        return "DiscordCanary";
    if (resPath.includes("DiscordDevelopment"))   return "DiscordDevelopment";
    return "Discord";
}

function killByName(name) {
    try { execSync(`taskkill /IM "${name}" /F /T`, { stdio: "ignore" }); } catch (_) {}
}

function isRunning(exeName) {
    try {
        const out = execSync(`tasklist /FI "IMAGENAME eq ${exeName}" /NH`, { encoding: "utf8" });
        return out.toLowerCase().includes(exeName.toLowerCase());
    } catch (_) { return false; }
}

async function waitForExit(exeName, timeoutMs) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
        if (!isRunning(exeName)) return true;
        await new Promise(r => setTimeout(r, 150));
    }
    return !isRunning(exeName);
}

export async function killDiscord(resPath, log) {
    const procName = getProcName(resPath);
    const exeName  = procName + ".exe";

    if (log) log(`Closing ${procName}...`);

    killByName(exeName);

    const helperVariants = [
        `${procName} Helper.exe`,
        `${procName} Helper (GPU).exe`,
        `${procName} Helper (Plugin).exe`,
        `${procName} Helper (Renderer).exe`,
        "crashpad_handler.exe",
    ];
    for (const h of helperVariants) killByName(h);

    try {
        const appVersionDir = path.join(resPath, "..");
        const channelDir    = path.join(appVersionDir, "..");
        const updateExe     = path.join(channelDir, "Update.exe");
        if (fs.existsSync(updateExe)) {
            killByName("Update.exe");
        }
    } catch (_) {}

    // Kill any leftover process whose executable lives inside this Discord app version folder
    if (process.platform === "win32") {
        try {
            const appVerDir = path.resolve(resPath, "..").replace(/'/g, "''");
            execSync(
                `powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith('${appVerDir}', [System.StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force -ErrorAction SilentlyContinue"`,
                { stdio: "ignore", windowsHide: true }
            );
        } catch (_) {}
    }

    await waitForExit(exeName, 5000);
    if (isRunning(exeName)) {
        killByName(exeName);
        await waitForExit(exeName, 2500);
    }
    await new Promise(r => setTimeout(r, 900));

    if (log) log(`${procName} closed.`);
}

export function startDiscord(resPath) {
    const procName = getProcName(resPath);
    const exeName  = procName + ".exe";
    const appDir   = path.resolve(resPath, "..");
    const directExe = path.join(appDir, exeName);
    const updateExe = path.resolve(resPath, "..", "..", "Update.exe");

    try {
        if (fs.existsSync(directExe)) {
            if (process.platform === "win32") {
                try {
                    const { shell } = require("electron");
                    if (shell && shell.openPath) {
                        shell.openPath(directExe).catch(() => {});
                        return true;
                    }
                } catch (_) {}
            }
            const child = spawn(directExe, [], {
                cwd: appDir,
                detached: true,
                stdio: "ignore",
                windowsHide: false,
            });
            child.unref();
            return true;
        }
        if (fs.existsSync(updateExe)) {
            const child = spawn(updateExe, ["--processStart", exeName], {
                cwd: path.dirname(updateExe),
                detached: true,
                stdio: "ignore",
                windowsHide: false,
            });
            child.unref();
            return true;
        }
    } catch (_) {}
    return false;
}