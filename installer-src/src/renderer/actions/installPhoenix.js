import {progress, status} from "../stores/installation";
import {log, lognewline} from "./utils/log";
import {spawn} from "child_process";
import fs from "fs";
import path from "path";

function findPhoenixRoot() {
    const localAppData = process.env.LOCALAPPDATA || "";
    const candidates = [
        process.env.DARKCORD_PHOENIX_DIR,
        process.resourcesPath ? path.join(process.resourcesPath, "phoenix", "project-phoenix-main") : "",
        process.resourcesPath ? path.join(process.resourcesPath, "phoenix") : "",
        process.resourcesPath ? path.join(process.resourcesPath, "app.asar.unpacked", "phoenix", "project-phoenix-main") : "",
        process.resourcesPath ? path.join(process.resourcesPath, "app.asar.unpacked", "phoenix") : "",
        path.join(path.dirname(process.execPath), "phoenix", "project-phoenix-main"),
        path.join(path.dirname(process.execPath), "phoenix"),
        path.join(process.cwd(), "phoenix", "project-phoenix-main"),
        path.join(process.cwd(), "phoenix"),
        localAppData ? path.join(localAppData, "Darkcord", "phoenix", "project-phoenix-main") : "",
        localAppData ? path.join(localAppData, "Darkcord", "phoenix") : ""
    ].filter(Boolean);

    for (let i = 0; i < candidates.length; i++) {
        const dir = candidates[i];
        const batPath = path.join(dir, "install.bat");
        if (fs.existsSync(batPath)) {
            return {root: dir, batPath: batPath};
        }
    }
    return null;
}

function updateProgressFromLine(line) {
    if (line.indexOf("[1/5]") !== -1) progress.set(10);
    else if (line.indexOf("[2/5]") !== -1) progress.set(22);
    else if (line.indexOf("[3/5]") !== -1) progress.set(35);
    else if (line.indexOf("[4/5]") !== -1) progress.set(55);
    else if (line.indexOf("Compiling phoenix-app") !== -1) progress.set(80);
    else if (line.indexOf("[5/5]") !== -1) progress.set(92);
}

export default function installPhoenix() {
    return new Promise(function (resolve) {
        if (process.platform !== "win32") {
            log("[ERROR] Discord Phoenix is Windows only.");
            status.set("error");
            resolve(false);
            return;
        }

        lognewline("Starting Discord Phoenix installer...");
        status.set("");
        progress.set(5);

        const found = findPhoenixRoot();
        if (!found) {
            log("[ERROR] Could not locate Phoenix build files (phoenix/project-phoenix-main/install.bat).");
            log("Make sure the phoenix folder is bundled with the installer or placed next to the EXE.");
            status.set("error");
            resolve(false);
            return;
        }

        log("Found Phoenix source: " + found.root);
        log("Running install.bat (all output streamed below)...");
        log("");

        const env = Object.assign({}, process.env, {
            DARKCORD_GUI_INSTALLER: "1"
        });

        let child;
        try {
            child = spawn("cmd.exe", ["/d", "/s", "/c", found.batPath], {
                cwd: found.root,
                env: env,
                windowsHide: true
            });
        } catch (err) {
            log("[ERROR] Failed to launch install.bat: " + (err && err.message ? err.message : String(err)));
            status.set("error");
            resolve(false);
            return;
        }

        let stdoutBuf = "";
        let stderrBuf = "";

        function flushLines(chunk, isErr) {
            const text = chunk.toString("utf8").replace(/\r\n/g, "\n").replace(/\r/g, "\n");
            if (isErr) stderrBuf += text;
            else stdoutBuf += text;

            const current = isErr ? stderrBuf : stdoutBuf;
            const parts = current.split("\n");
            const remainder = parts.pop();
            if (isErr) stderrBuf = remainder;
            else stdoutBuf = remainder;

            for (let i = 0; i < parts.length; i++) {
                const line = parts[i];
                if (line.length > 0) {
                    log(line);
                    updateProgressFromLine(line);
                }
            }
        }

        child.stdout.on("data", function (chunk) { flushLines(chunk, false); });
        child.stderr.on("data", function (chunk) { flushLines(chunk, true); });

        child.on("error", function (err) {
            log("[ERROR] Phoenix installer error: " + (err && err.message ? err.message : String(err)));
            status.set("error");
            resolve(false);
        });

        child.on("close", function (code) {
            if (stdoutBuf.trim().length > 0) log(stdoutBuf.trim());
            if (stderrBuf.trim().length > 0) log(stderrBuf.trim());

            if (code === 0) {
                progress.set(100);
                lognewline("Discord Phoenix build & install complete!");
                status.set("success");
                resolve(true);
            } else {
                lognewline("[ERROR] Discord Phoenix install.bat exited with code " + code);
                status.set("error");
                resolve(false);
            }
        });
    });
}
