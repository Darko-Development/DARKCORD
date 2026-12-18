/**
 * Native multi-account launcher & Music Notifications backend for FakeDeafenMute.
 * Runs in Vencord's Node process and exposes only fixed profile-management
 * and silent audio-stream resolution actions.
 * Login/session data stays in each account's local Discord profile directory.
 */
import { BrowserWindow, session } from "electron";
import { execFile, spawn } from "node:child_process";
import {
    cpSync,
    existsSync,
    mkdirSync,
    readFileSync,
    readdirSync,
    renameSync,
    rmSync,
    writeFileSync
} from "node:fs";
import path from "node:path";
import os from "node:os";
import { randomUUID } from "node:crypto";

const PROFILES_ROOT = path.join(
    process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local"),
    "Darko FakeDeafenMute",
    "Discord Profiles"
);
const ACCOUNTS_ROOT = path.join(PROFILES_ROOT, "Accounts");
const ACCOUNTS_FILE = path.join(PROFILES_ROOT, "accounts.json");
const LEGACY_PROFILE_ROOT = path.join(PROFILES_ROOT, "Second Account");
const MUSIC_NOTIFS_FILE = path.join(PROFILES_ROOT, "music-notifications.json");
const MUSIC_FILES_ROOT = path.join(PROFILES_ROOT, "music-files");

const DISCORD_VARIANTS = [
    { folder: "Discord", executable: "Discord.exe", dataName: "discord" },
    { folder: "DiscordPTB", executable: "DiscordPTB.exe", dataName: "discordptb" },
    { folder: "DiscordCanary", executable: "DiscordCanary.exe", dataName: "discordcanary" }
] as const;

interface StoredAccount {
    id: string;
    name: string;
    createdAt: string;
}

export interface AccountSummary {
    id: string;
    name: string;
    createdAt: string;
}

export interface AccountActionResult {
    ok: boolean;
    message: string;
    account?: AccountSummary;
    profileDirectory?: string;
}

export interface MusicNotificationEntry {
    enabled: boolean;
    url: string;
    updatedAt: string;
}

export type MusicNotificationMap = Record<string, MusicNotificationEntry>;

export interface MusicStreamResult {
    ok: boolean;
    base64?: string;
    mimeType?: string;
    source?: "youtube" | "soundcloud" | "yt-dlp";
    message?: string;
}

function accountProfileRoot(id: string): string {
    if (!/^[a-f0-9-]{36}$/i.test(id)) throw new Error("Invalid Discord profile identifier.");
    return path.join(ACCOUNTS_ROOT, id);
}

function normalizeAccountName(value: unknown): string {
    if (typeof value !== "string") return "";
    return value
        .replace(/[\u0000-\u001f\u007f]/g, "")
        .replace(/[<>:"/\\|?*]/g, "-")
        .trim()
        .slice(0, 32);
}

function readStoredAccounts(): StoredAccount[] {
    if (!existsSync(ACCOUNTS_FILE)) return [];
    try {
        const parsed: unknown = JSON.parse(readFileSync(ACCOUNTS_FILE, "utf8"));
        if (!Array.isArray(parsed)) return [];
        const accounts: StoredAccount[] = [];
        const seen = new Set<string>();
        for (const item of parsed) {
            if (!item || typeof item !== "object") continue;
            const candidate = item as Record<string, unknown>;
            if (typeof candidate.id !== "string" || !/^[a-f0-9-]{36}$/i.test(candidate.id)) continue;
            if (seen.has(candidate.id)) continue;
            const name = normalizeAccountName(candidate.name);
            if (!name) continue;
            accounts.push({
                id: candidate.id,
                name,
                createdAt: typeof candidate.createdAt === "string" ? candidate.createdAt : new Date(0).toISOString()
            });
            seen.add(candidate.id);
        }
        return accounts;
    } catch {
        return [];
    }
}

function writeStoredAccounts(accounts: StoredAccount[]): void {
    mkdirSync(PROFILES_ROOT, { recursive: true });
    const temporaryFile = `${ACCOUNTS_FILE}.${process.pid}.tmp`;
    writeFileSync(temporaryFile, JSON.stringify(accounts, null, 2), "utf8");
    renameSync(temporaryFile, ACCOUNTS_FILE);
}

/** Import the old fixed "Second Account" profile exactly once, without losing its login. */
function importLegacyProfile(accounts: StoredAccount[]): StoredAccount[] {
    if (accounts.length > 0 || !existsSync(LEGACY_PROFILE_ROOT)) return accounts;

    mkdirSync(ACCOUNTS_ROOT, { recursive: true });
    const id = randomUUID();
    const destination = accountProfileRoot(id);
    try {
        // Same-volume move preserves the existing account data without duplicating it.
        renameSync(LEGACY_PROFILE_ROOT, destination);
    } catch {
        // Fall back to a recursive copy if the OS/filesystem refuses the move.
        cpSync(LEGACY_PROFILE_ROOT, destination, { recursive: true, force: false, errorOnExist: true });
    }

    const imported: StoredAccount[] = [{
        id,
        name: "Second Discord",
        createdAt: new Date().toISOString()
    }];
    writeStoredAccounts(imported);
    return imported;
}

function getStoredAccounts(): StoredAccount[] {
    mkdirSync(PROFILES_ROOT, { recursive: true });
    mkdirSync(ACCOUNTS_ROOT, { recursive: true });
    return importLegacyProfile(readStoredAccounts());
}

function toSummary(account: StoredAccount): AccountSummary {
    return { id: account.id, name: account.name, createdAt: account.createdAt };
}

function compareVersionFolders(a: string, b: string): number {
    const av = a.replace(/^app-/, "").split(".").map(Number);
    const bv = b.replace(/^app-/, "").split(".").map(Number);
    for (let i = 0; i < Math.max(av.length, bv.length); i++) {
        const diff = (bv[i] || 0) - (av[i] || 0);
        if (diff) return diff;
    }
    return b.localeCompare(a);
}

function findDiscordExecutable(): { executable: string; dataName: string } | null {
    if (process.platform !== "win32") return null;
    const exeName = path.basename(process.execPath).toLowerCase();
    for (const variant of DISCORD_VARIANTS) {
        if (exeName === variant.executable.toLowerCase() && existsSync(process.execPath)) {
            return { executable: process.execPath, dataName: variant.dataName };
        }
    }
    const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");

    for (const variant of DISCORD_VARIANTS) {
        const installRoot = path.join(localAppData, variant.folder);
        if (!existsSync(installRoot)) continue;

        let appFolders: string[];
        try {
            appFolders = readdirSync(installRoot, { withFileTypes: true })
                .filter(entry => entry.isDirectory() && /^app-\d/.test(entry.name))
                .map(entry => entry.name)
                .sort(compareVersionFolders);
        } catch {
            continue;
        }

        for (const appFolder of appFolders) {
            const executable = path.join(installRoot, appFolder, variant.executable);
            if (existsSync(executable)) return { executable, dataName: variant.dataName };
        }
    }
    return null;
}

function prepareAccountProfile(profileRoot: string, dataName: string): string {
    const profileRoaming = path.join(profileRoot, "Roaming");
    mkdirSync(profileRoaming, { recursive: true });
    const discordData = path.join(profileRoaming, dataName);
    mkdirSync(discordData, { recursive: true });

    // Keep the updater isolated/disabled for this profile; preserve other settings.
    const settingsFile = path.join(discordData, "settings.json");
    let settings: Record<string, unknown> = {};
    if (existsSync(settingsFile)) {
        try {
            const parsed: unknown = JSON.parse(readFileSync(settingsFile, "utf8"));
            if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
                settings = parsed as Record<string, unknown>;
            }
        } catch {
            settings = {};
        }
    }
    settings.SKIP_HOST_UPDATE = true;
    settings.SKIP_MODULE_UPDATE = true;
    settings.NO_UPDATE_CHECK = true;
    settings.OPEN_ON_STARTUP = false;
    settings.MINIMIZE_TO_TRAY = false;
    writeFileSync(settingsFile, JSON.stringify(settings, null, 2), "utf8");

    // Older Discord builds used versioned resources under the roaming data folder.
    const mainAppData = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
    const mainDiscordData = path.join(mainAppData, dataName);
    if (existsSync(mainDiscordData)) {
        try {
            for (const entry of readdirSync(mainDiscordData, { withFileTypes: true })) {
                if (!entry.isDirectory() || !/^\d+\.\d+\.\d+$/.test(entry.name)) continue;
                const source = path.join(mainDiscordData, entry.name);
                const destination = path.join(discordData, entry.name);
                if (!existsSync(destination)) cpSync(source, destination, { recursive: true, errorOnExist: true });
            }
        } catch {
            // Missing legacy resources are non-fatal; Discord can recreate them.
        }
    }

    return profileRoaming;
}

function cleanupLingeringProfileProcesses(accountId: string): Promise<void> {
    if (process.platform !== "win32" || !/^[a-f0-9-]{36}$/i.test(accountId)) {
        return Promise.resolve();
    }
    return new Promise(resolve => {
        const psScript = `Get-CimInstance Win32_Process -Filter "Name LIKE 'Discord%.exe'" | Where-Object { $_.CommandLine -like '*${accountId}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`;
        execFile("powershell.exe", ["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", psScript], { timeout: 3000 }, () => {
            setTimeout(resolve, 350);
        });
    });
}

function spawnDetached(executable: string, args: string[], env: NodeJS.ProcessEnv): Promise<void> {
    return new Promise((resolve, reject) => {
        const child = spawn(executable, args, {
            cwd: path.dirname(executable),
            detached: true,
            stdio: "ignore",
            env
        });
        child.once("error", reject);
        child.once("spawn", () => {
            child.unref();
            resolve();
        });
    });
}

function findAccount(id: string): StoredAccount | undefined {
    if (typeof id !== "string") return undefined;
    return getStoredAccounts().find(account => account.id === id);
}

export async function listAccounts(_event: unknown): Promise<AccountSummary[]> {
    return getStoredAccounts().map(toSummary);
}

export async function createAccount(_event: unknown, requestedName?: string): Promise<AccountActionResult> {
    try {
        const accounts = getStoredAccounts();
        const baseName = normalizeAccountName(requestedName);
        let name = baseName;
        if (!name) {
            let number = 1;
            const existing = new Set(accounts.map(account => account.name.toLocaleLowerCase()));
            while (existing.has(`account ${number}`)) number++;
            name = `Account ${number}`;
        }
        if (accounts.some(account => account.name.toLocaleLowerCase() === name.toLocaleLowerCase())) {
            return { ok: false, message: `A profile named "${name}" already exists. Choose a different name.` };
        }

        const account: StoredAccount = {
            id: randomUUID(),
            name,
            createdAt: new Date().toISOString()
        };
        mkdirSync(accountProfileRoot(account.id), { recursive: true });
        accounts.push(account);
        writeStoredAccounts(accounts);
        return { ok: true, message: `${name} was added. Sign in once and Discord will remember it in this profile.`, account: toSummary(account) };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not create the Discord profile: ${message}` };
    }
}

export async function renameAccount(_event: unknown, accountId: string, requestedName: string): Promise<AccountActionResult> {
    try {
        const accounts = getStoredAccounts();
        const target = accounts.find(account => account.id === accountId);
        if (!target) {
            return { ok: false, message: "That saved Discord profile could not be found." };
        }
        const name = normalizeAccountName(requestedName);
        if (!name) {
            return { ok: false, message: "Enter a valid profile name." };
        }
        if (accounts.some(account => account.id !== accountId && account.name.toLocaleLowerCase() === name.toLocaleLowerCase())) {
            return { ok: false, message: `A profile named "${name}" already exists. Choose a different name.` };
        }
        const previousName = target.name;
        target.name = name;
        writeStoredAccounts(accounts);
        return {
            ok: true,
            message: previousName === name ? `Profile name kept as "${name}".` : `Renamed "${previousName}" to "${name}".`,
            account: toSummary(target)
        };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not rename profile: ${message}` };
    }
}


export async function resetAccountSession(_event: unknown, accountId: string): Promise<AccountActionResult> {
    const account = findAccount(accountId);
    if (!account) {
        return { ok: false, message: "That saved Discord profile could not be found." };
    }
    try {
        const profileRoot = accountProfileRoot(account.id);
        const roamingDir = path.join(profileRoot, "Roaming");
        let warning = "";
        for (const variant of DISCORD_VARIANTS) {
            const dataDir = path.join(roamingDir, variant.dataName);
            if (!existsSync(dataDir)) continue;
            const targets = [
                "Partitions",
                "Local Storage",
                "Session Storage",
                "IndexedDB",
                "Cache",
                "Code Cache",
                "GPUCache",
                "Service Worker",
                "Network",
                "Cookies",
                "Cookies-journal",
                ".darkcord-profile-initialized",
                ".darkcord-profile-initialized-v2",
            ];
            for (const target of targets) {
                const full = path.join(dataDir, target);
                if (existsSync(full)) {
                    try {
                        rmSync(full, { recursive: true, force: true });
                    } catch {
                        warning = " (Close that Discord window first if some files were locked.)";
                    }
                }
            }
        }
        return {
            ok: true,
            message: `Cleared saved login/cache for "${account.name}".${warning}`,
            account: toSummary(account)
        };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not reset profile session: ${message}` };
    }
}

export async function deleteAccount(_event: unknown, accountId: string): Promise<AccountActionResult> {
    try {
        const accounts = getStoredAccounts();
        const index = accounts.findIndex(account => account.id === accountId);
        if (index === -1) {
            return { ok: false, message: "That saved Discord profile could not be found." };
        }
        const [removed] = accounts.splice(index, 1);
        writeStoredAccounts(accounts);

        let folderWarning = "";
        try {
            const directory = accountProfileRoot(removed.id);
            if (existsSync(directory)) {
                rmSync(directory, { recursive: true, force: true });
            }
        } catch {
            folderWarning = " (Note: some profile files may still be in use if that Discord client is currently open.)";
        }

        return {
            ok: true,
            message: `Deleted "${removed.name}".${folderWarning}`,
            account: toSummary(removed)
        };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not delete profile: ${message}` };
    }
}

export async function launchAccount(_event: unknown, accountId: string): Promise<AccountActionResult> {
    if (process.platform !== "win32") {
        return { ok: false, message: "The Discord profile launcher is currently configured for Windows." };
    }

    const account = findAccount(accountId);
    if (!account) return { ok: false, message: "That saved Discord profile could not be found. Refresh the profile list and try again." };
    const installed = findDiscordExecutable();
    if (!installed) return { ok: false, message: "Discord desktop was not found. Install Discord Stable, PTB, or Canary first." };

    try {
        await cleanupLingeringProfileProcesses(account.id);
        const profileRoot = accountProfileRoot(account.id);
        const profileRoaming = prepareAccountProfile(profileRoot, installed.dataName);
        const discordData = path.join(profileRoaming, installed.dataName);
        const mainAppData = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
        const darkcordDataDir = process.env.DARKCORD_USER_DATA_DIR || process.env.Darkcord_USER_DATA_DIR || path.join(mainAppData, "Darkcord");
        const env: NodeJS.ProcessEnv = {
            ...process.env,
            DARKCORD_SECONDARY_PROFILE: "1",
            DISCORD_USER_DATA_DIR: discordData,
            APPDATA: profileRoaming,
            DARKCORD_USER_DATA_DIR: darkcordDataDir,
            Darkcord_USER_DATA_DIR: darkcordDataDir,
            VENCORD_USER_DATA_DIR: darkcordDataDir
        };

        await spawnDetached(installed.executable, ["--multi-instance", `--user-data-dir=${discordData}`], env);
        return {
            ok: true,
            message: `${account.name} is starting. Its Discord login is saved separately from your other profiles.`,
            account: toSummary(account),
            profileDirectory: profileRoot
        };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not launch ${account.name}: ${message}` };
    }
}

export async function openAccountFolder(_event: unknown, accountId: string): Promise<AccountActionResult> {
    if (process.platform !== "win32") {
        return { ok: false, message: "Opening Discord profile folders is currently configured for Windows." };
    }
    const account = findAccount(accountId);
    if (!account) return { ok: false, message: "That saved Discord profile could not be found." };
    try {
        const directory = accountProfileRoot(account.id);
        mkdirSync(directory, { recursive: true });
        // Open the exact account folder instead of the default Explorer home.
        await new Promise<void>((resolve, reject) => {
            const explorer = spawn("explorer.exe", [directory], { detached: true, stdio: "ignore" });
            explorer.once("error", reject);
            explorer.once("spawn", () => {
                explorer.unref();
                resolve();
            });
        });
        return { ok: true, message: `Opened the ${account.name} profile folder.`, account: toSummary(account), profileDirectory: directory };
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        return { ok: false, message: `Could not open the profile folder: ${message}` };
    }
}

// Backward-compatible aliases for an older renderer version.
export async function launchSecondAccount(_event: unknown): Promise<AccountActionResult> {
    const accounts = getStoredAccounts();
    let account = accounts.find(candidate => candidate.name === "Second Discord") || accounts[0];
    if (!account) {
        const created = await createAccount(undefined, "Second Discord");
        if (!created.ok || !created.account) return created;
        account = created.account;
    }
    return launchAccount(undefined, account.id);
}

export async function openSecondAccountFolder(_event: unknown): Promise<AccountActionResult> {
    const accounts = getStoredAccounts();
    let account = accounts.find(candidate => candidate.name === "Second Discord") || accounts[0];
    if (!account) {
        const created = await createAccount(undefined, "Second Discord");
        if (!created.ok || !created.account) return created;
        account = created.account;
    }
    return openAccountFolder(undefined, account.id);
}

// ─── Music Notifications persistence & silent audio stream resolution ─────────

function readMusicNotificationsFile(): MusicNotificationMap {
    if (!existsSync(MUSIC_NOTIFS_FILE)) return {};
    try {
        const parsed: unknown = JSON.parse(readFileSync(MUSIC_NOTIFS_FILE, "utf8"));
        if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
        const clean: MusicNotificationMap = {};
        for (const [userId, value] of Object.entries(parsed as Record<string, unknown>)) {
            if (!/^\d{5,30}$/.test(userId) || !value || typeof value !== "object") continue;
            const rec = value as Record<string, unknown>;
            if (typeof rec.url !== "string" || !rec.url.trim()) continue;
            clean[userId] = {
                enabled: Boolean(rec.enabled),
                url: rec.url.trim(),
                updatedAt: typeof rec.updatedAt === "string" ? rec.updatedAt : new Date().toISOString()
            };
        }
        return clean;
    } catch {
        return {};
    }
}

function writeMusicNotificationsFile(map: MusicNotificationMap): void {
    mkdirSync(PROFILES_ROOT, { recursive: true });
    const temporaryFile = `${MUSIC_NOTIFS_FILE}.${process.pid}.tmp`;
    writeFileSync(temporaryFile, JSON.stringify(map, null, 2), "utf8");
    renameSync(temporaryFile, MUSIC_NOTIFS_FILE);
}

export async function getMusicNotifications(_event: unknown): Promise<MusicNotificationMap> {
    return readMusicNotificationsFile();
}

export async function setMusicNotification(
    _event: unknown,
    userId: string,
    enabled: boolean,
    url?: string
): Promise<{ ok: boolean; map: MusicNotificationMap; message?: string }> {
    const cleanId = String(userId ?? "").trim();
    if (!/^\d{5,30}$/.test(cleanId)) {
        return { ok: false, map: readMusicNotificationsFile(), message: "Invalid Discord user ID." };
    }
    const map = readMusicNotificationsFile();
    const existing = map[cleanId];
    const cleanUrl = typeof url === "string" ? url.trim() : (existing?.url ?? "");
    if (enabled && !cleanUrl) {
        return { ok: false, map, message: "A YouTube/SoundCloud link or audio file is required." };
    }
    if (!enabled) {
        clearCachedMusicForUser(cleanId);
    }
    if (cleanUrl) {
        map[cleanId] = {
            enabled: Boolean(enabled),
            url: cleanUrl,
            updatedAt: new Date().toISOString()
        };
        writeMusicNotificationsFile(map);
        if (enabled && isSoundCloudUrl(cleanUrl)) {
            void cacheSoundCloudForUser(cleanId, cleanUrl);
        }
    }
    return { ok: true, map };
}

function sniffAudioMime(buf: Buffer, fallback = "audio/mpeg", fileName = ""): string {
    if (buf.length >= 12) {
        if (buf.slice(0, 4).toString("ascii") === "RIFF" && buf.slice(8, 12).toString("ascii") === "WAVE") return "audio/wav";
        if (buf.slice(0, 4).toString("ascii") === "OggS") return "audio/ogg";
        if (buf.slice(0, 4).toString("ascii") === "fLaC") return "audio/flac";
        if (buf.slice(4, 8).toString("ascii") === "ftyp") return "audio/mp4";
        if (buf[0] === 0x1a && buf[1] === 0x45 && buf[2] === 0xdf && buf[3] === 0xa3) return "audio/webm";
        if (buf.slice(0, 3).toString("ascii") === "ID3" || (buf[0] === 0xff && (buf[1] & 0xe0) === 0xe0)) return "audio/mpeg";
    }
    const ext = path.extname(fileName || "").toLowerCase();
    const extMap: Record<string, string> = {
        ".mp3": "audio/mpeg",
        ".wav": "audio/wav",
        ".ogg": "audio/ogg",
        ".opus": "audio/ogg",
        ".m4a": "audio/mp4",
        ".mp4": "audio/mp4",
        ".aac": "audio/aac",
        ".webm": "audio/webm",
        ".flac": "audio/flac",
    };
    if (extMap[ext]) return extMap[ext];
    return fallback && fallback.startsWith("audio/") ? fallback : "audio/mpeg";
}

export async function saveMusicAudioFile(
    _event: unknown,
    userId: string,
    fileName: string,
    base64Data: string,
    mimeType: string
): Promise<{ ok: boolean; map: MusicNotificationMap; message?: string }> {
    const cleanId = String(userId ?? "").trim();
    if (!/^\d{5,30}$/.test(cleanId)) {
        return { ok: false, map: readMusicNotificationsFile(), message: "Invalid Discord user ID." };
    }
    try {
        const buf = Buffer.from(base64Data, "base64");
        if (!buf.length || buf.length > MAX_AUDIO_BYTES) {
            return { ok: false, map: readMusicNotificationsFile(), message: "Audio file must be between 1 byte and 50 MB." };
        }
        mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
        const safeName = String(fileName || "audio.mp3").replace(/[^a-zA-Z0-9._-]/g, "_").slice(0, 64);
        const filePath = path.join(MUSIC_FILES_ROOT, `${cleanId}.bin`);
        const metaPath = path.join(MUSIC_FILES_ROOT, `${cleanId}.meta.json`);
        clearCachedMusicForUser(cleanId);
        const resolvedMime = sniffAudioMime(buf, mimeType || "audio/mpeg", safeName);
        writeFileSync(filePath, buf);
        writeFileSync(metaPath, JSON.stringify({ fileName: safeName, mimeType: resolvedMime }), "utf8");

        const map = readMusicNotificationsFile();
        map[cleanId] = {
            enabled: true,
            url: `local:${safeName}`,
            updatedAt: new Date().toISOString()
        };
        writeMusicNotificationsFile(map);
        return { ok: true, map };
    } catch (err) {
        return { ok: false, map: readMusicNotificationsFile(), message: err instanceof Error ? err.message : String(err) };
    }
}

function clearCachedMusicForUser(userId: string): void {
    const suffixes = [".sc.bin", ".sc.url", ".sc.mime", ".yt.bin", ".yt.url", ".yt.mime"];
    for (const suffix of suffixes) {
        try {
            const p = path.join(MUSIC_FILES_ROOT, `${userId}${suffix}`);
            if (existsSync(p)) rmSync(p, { force: true });
        } catch { }
    }
}

function readCachedAudioForUser(userId: string, rawUrl: string, kind: "sc" | "yt"): { base64: string; mimeType: string } | null {
    try {
        const cacheFile = path.join(MUSIC_FILES_ROOT, `${userId}.${kind}.bin`);
        const urlFile = path.join(MUSIC_FILES_ROOT, `${userId}.${kind}.url`);
        if (!existsSync(cacheFile) || !existsSync(urlFile)) return null;
        if (readFileSync(urlFile, "utf8").trim() !== rawUrl) return null;
        const buf = readFileSync(cacheFile);
        if (!buf.length) return null;
        let mimeType = kind === "sc" ? "audio/mpeg" : "audio/mp4";
        const mimeFile = path.join(MUSIC_FILES_ROOT, `${userId}.${kind}.mime`);
        if (existsSync(mimeFile)) {
            const m = readFileSync(mimeFile, "utf8").trim();
            if (m) mimeType = m;
        }
        return { base64: buf.toString("base64"), mimeType };
    } catch {
        return null;
    }
}

async function cacheSoundCloudForUser(userId: string, rawUrl: string): Promise<{ base64: string; mimeType: string } | null> {
    try {
        let base64: string | undefined;
        let rawMime = "audio/mpeg";

        const scStream = await resolveSoundCloudStream(rawUrl);
        if (scStream) {
            const downloaded = await downloadAudioAsBase64(scStream, "audio/mpeg");
            if (downloaded.base64) {
                base64 = downloaded.base64;
                rawMime = downloaded.mimeType || rawMime;
            }
        }
        // Fallback to yt-dlp (same as Darkcord Music Tool / SoundCordPlayer)
        if (!base64) {
            const ytDlp = await tryYtDlpDownload(rawUrl, "audio/mpeg");
            if (ytDlp.base64) {
                base64 = ytDlp.base64;
                rawMime = ytDlp.mimeType || rawMime;
            }
        }
        if (!base64) return null;

        const buf = Buffer.from(base64, "base64");
        if (!buf.length) return null;
        const mime = sniffAudioMime(buf, rawMime);

        mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
        writeFileSync(path.join(MUSIC_FILES_ROOT, `${userId}.sc.bin`), buf);
        writeFileSync(path.join(MUSIC_FILES_ROOT, `${userId}.sc.url`), rawUrl, "utf8");
        writeFileSync(path.join(MUSIC_FILES_ROOT, `${userId}.sc.mime`), mime, "utf8");
        return { base64, mimeType: mime };
    } catch {
        return null;
    }
}

export async function getLocalMusicAudio(
    _event: unknown,
    userId: string
): Promise<{ ok: boolean; base64?: string; mimeType?: string; message?: string }> {
    const cleanId = String(userId ?? "").trim();
    if (!/^\d{5,30}$/.test(cleanId)) return { ok: false, message: "Invalid user ID." };
    try {
        const filePath = path.join(MUSIC_FILES_ROOT, `${cleanId}.bin`);
        const metaPath = path.join(MUSIC_FILES_ROOT, `${cleanId}.meta.json`);
        if (!existsSync(filePath)) return { ok: false, message: "Saved audio file not found." };
        const buf = readFileSync(filePath);
        let metaMime = "audio/mpeg";
        let metaName = "";
        if (existsSync(metaPath)) {
            try {
                const meta = JSON.parse(readFileSync(metaPath, "utf8")) as { mimeType?: string; fileName?: string };
                if (meta?.mimeType) metaMime = meta.mimeType;
                if (meta?.fileName) metaName = meta.fileName;
            } catch { }
        }
        const mimeType = sniffAudioMime(buf, metaMime, metaName);
        return { ok: true, base64: buf.toString("base64"), mimeType };
    } catch (err) {
        return { ok: false, message: err instanceof Error ? err.message : String(err) };
    }
}

let cachedSoundCloudClientId: string | null = null;

function extractYouTubeVideoId(rawUrl: string): string | null {
    try {
        const u = new URL(rawUrl);
        const host = u.hostname.toLowerCase().replace(/^www\./, "");
        if (host === "youtu.be") {
            const id = u.pathname.split("/").filter(Boolean)[0];
            return id && /^[a-zA-Z0-9_-]{11}$/.test(id) ? id : null;
        }
        if (host === "youtube.com" || host === "m.youtube.com" || host === "music.youtube.com") {
            const v = u.searchParams.get("v");
            if (v && /^[a-zA-Z0-9_-]{11}$/.test(v)) return v;
            const parts = u.pathname.split("/").filter(Boolean);
            if ((parts[0] === "shorts" || parts[0] === "live" || parts[0] === "embed") && parts[1] && /^[a-zA-Z0-9_-]{11}$/.test(parts[1])) {
                return parts[1];
            }
        }
    } catch { }
    return null;
}

function isSoundCloudUrl(rawUrl: string): boolean {
    try {
        const host = new URL(rawUrl).hostname.toLowerCase().replace(/^www\./, "");
        return host === "soundcloud.com" || host === "m.soundcloud.com" || host === "on.soundcloud.com";
    } catch {
        return false;
    }
}

const MAX_AUDIO_BYTES = 50 * 1024 * 1024;
const LOCAL_YTDLP_PATH = path.join(path.dirname(PROFILES_ROOT), "yt-dlp.exe");
let ytDlpDownloadPromise: Promise<string | null> | null = null;

function checkYtDlpBinary(cmd: string): Promise<boolean> {
    return new Promise(resolve => {
        execFile(cmd, ["--version"], { timeout: 5000, windowsHide: true }, err => resolve(!err));
    });
}

async function getYtDlpCommand(): Promise<string | null> {
    if (process.platform === "win32" && existsSync(LOCAL_YTDLP_PATH)) {
        return LOCAL_YTDLP_PATH;
    }
    if (await checkYtDlpBinary("yt-dlp")) {
        return "yt-dlp";
    }
    if (process.platform !== "win32") return null;

    if (!ytDlpDownloadPromise) {
        ytDlpDownloadPromise = (async () => {
            try {
                mkdirSync(path.dirname(LOCAL_YTDLP_PATH), { recursive: true });
                const resp = await fetch("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe", {
                    redirect: "follow",
                    headers: { "User-Agent": "Darko-FakeDeafenMute/1.0" }
                });
                if (!resp.ok) return null;
                const buf = Buffer.from(await resp.arrayBuffer());
                if (buf.length < 1_000_000) return null;
                const tmp = `${LOCAL_YTDLP_PATH}.${process.pid}.tmp`;
                writeFileSync(tmp, buf);
                renameSync(tmp, LOCAL_YTDLP_PATH);
                return LOCAL_YTDLP_PATH;
            } catch {
                return null;
            } finally {
                ytDlpDownloadPromise = null;
            }
        })();
    }
    return ytDlpDownloadPromise;
}

async function tryYtDlpDownload(
    rawUrl: string,
    fallbackMime: string
): Promise<{ base64: string; mimeType: string; error?: undefined } | { base64?: undefined; mimeType?: undefined; error: string }> {
    const cmd = await getYtDlpCommand();
    if (!cmd) return { error: "yt-dlp not available" };

    const tempBase = path.join(os.tmpdir(), `fdm_music_${process.pid}_${Date.now()}`);
    const outTemplate = `${tempBase}.%(ext)s`;

    return new Promise(resolve => {
        execFile(
            cmd,
            [
                "--no-playlist",
                "--no-warnings",
                "--quiet",
                "--no-progress",
                "--no-part",
                "--force-overwrites",
                "-f",
                "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio/18",
                "-o",
                outTemplate,
                rawUrl
            ],
            { timeout: 45000, windowsHide: true },
            (err, _stdout, stderr) => {
                try {
                    const dir = os.tmpdir();
                    const prefix = path.basename(tempBase) + ".";
                    const match = readdirSync(dir).find(name => name.startsWith(prefix));
                    if (!err && match) {
                        const fullPath = path.join(dir, match);
                        try {
                            const buf = readFileSync(fullPath);
                            if (buf.length > 0 && buf.length <= MAX_AUDIO_BYTES) {
                                const ext = path.extname(match).toLowerCase();
                                const mimeType = ext === ".webm" ? "audio/webm"
                                    : ext === ".mp3" ? "audio/mpeg"
                                    : ext === ".ogg" || ext === ".opus" ? "audio/ogg"
                                    : ext === ".mp4" || ext === ".m4a" ? "audio/mp4"
                                    : fallbackMime;
                                return resolve({ base64: buf.toString("base64"), mimeType });
                            }
                        } finally {
                            try { rmSync(fullPath, { force: true }); } catch { }
                        }
                    }
                } catch { }
                const errMsg = (stderr ? stderr.toString() : "") || (err instanceof Error ? err.message : "yt-dlp failed");
                resolve({ error: errMsg.trim().slice(0, 140) || "yt-dlp failed" });
            }
        );
    });
}

async function tryYtDlp(rawUrl: string): Promise<string | null> {
    const cmd = await getYtDlpCommand();
    if (!cmd) return null;
    return new Promise(resolve => {
        execFile(
            cmd,
            ["--no-playlist", "--no-warnings", "-f", "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio", "-g", rawUrl],
            { timeout: 10000, windowsHide: true },
            (err, stdout) => {
                if (err || !stdout) return resolve(null);
                const firstLine = stdout.split(/\r?\n/).map(s => s.trim()).find(Boolean);
                resolve(firstLine && /^https?:\/\//i.test(firstLine) ? firstLine : null);
            }
        );
    });
}

interface InnerTubeCandidate {
    url: string;
    mimeType: string;
    userAgent: string;
}

async function resolveYouTubeCandidates(videoId: string): Promise<InnerTubeCandidate[]> {
    const clients = [
        {
            clientName: "ANDROID_VR",
            clientVersion: "1.60.19",
            androidSdkVersion: 32,
            deviceMake: "Oculus",
            deviceModel: "Quest 3",
            userAgent: "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip"
        },
        {
            clientName: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
            clientVersion: "2.0",
            userAgent: "Mozilla/5.0 (SMART-TV; Linux; Tizen 5.0) AppleWebKit/538.1 (KHTML, like Gecko) Version/5.0 TV Safari/538.1",
            thirdPartyEmbedUrl: "https://www.youtube.com/"
        },
        {
            clientName: "IOS",
            clientVersion: "19.09.3",
            deviceModel: "iPhone14,3",
            userAgent: "com.google.ios.youtube/19.09.3 (iPhone14,3; U; CPU iOS 15_6 like Mac OS X)"
        },
        {
            clientName: "ANDROID",
            clientVersion: "19.09.37",
            androidSdkVersion: 30,
            userAgent: "com.google.android.youtube/19.09.37 (Linux; U; Android 11) gzip"
        }
    ];

    const candidates: InnerTubeCandidate[] = [];
    for (const client of clients) {
        try {
            const resp = await fetch("https://www.youtube.com/youtubei/v1/player?prettyPrint=false", {
                method: "POST",
                headers: {
                    "Content-Type": "application/json",
                    "User-Agent": client.userAgent
                },
                body: JSON.stringify({
                    videoId,
                    context: {
                        client: {
                            clientName: client.clientName,
                            clientVersion: client.clientVersion,
                            ...(client.androidSdkVersion ? { androidSdkVersion: client.androidSdkVersion } : {}),
                            ...(client.deviceMake ? { deviceMake: client.deviceMake } : {}),
                            ...(client.deviceModel ? { deviceModel: client.deviceModel } : {}),
                            hl: "en",
                            gl: "US"
                        },
                        ...(client.thirdPartyEmbedUrl ? { thirdParty: { embedUrl: client.thirdPartyEmbedUrl } } : {})
                    }
                })
            });
            if (!resp.ok) continue;
            const data = await resp.json() as any;

            const adaptive = (Array.isArray(data?.streamingData?.adaptiveFormats) ? data.streamingData.adaptiveFormats : [])
                .filter((f: any) => typeof f?.url === "string" && typeof f?.mimeType === "string" && f.mimeType.startsWith("audio/"))
                .sort((a: any, b: any) => (Number(b.bitrate) || 0) - (Number(a.bitrate) || 0));
            for (const f of adaptive.slice(0, 2)) {
                candidates.push({
                    url: f.url,
                    mimeType: String(f.mimeType || "audio/mp4").split(";")[0].trim(),
                    userAgent: client.userAgent
                });
            }

            const progressive = (Array.isArray(data?.streamingData?.formats) ? data.streamingData.formats : [])
                .filter((f: any) => typeof f?.url === "string" && typeof f?.mimeType === "string");
            for (const f of progressive.slice(0, 2)) {
                candidates.push({
                    url: f.url,
                    mimeType: String(f.mimeType || "video/mp4").split(";")[0].trim(),
                    userAgent: client.userAgent
                });
            }
        } catch { }
    }
    return candidates;
}

async function getSoundCloudClientId(html: string): Promise<string | null> {
    if (cachedSoundCloudClientId) return cachedSoundCloudClientId;
    const scriptUrls = Array.from(html.matchAll(/https:\/\/a-v2\.sndcdn\.com\/assets\/[^"'\s]+\.js/g)).map(m => m[0]);
    for (const scriptUrl of scriptUrls.slice(-6).reverse()) {
        try {
            const res = await fetch(scriptUrl, {
                headers: { "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36" }
            });
            if (!res.ok) continue;
            const js = await res.text();
            const match = js.match(/client_id\s*:\s*"([a-zA-Z0-9]{20,40})"/) || js.match(/client_id=([a-zA-Z0-9]{20,40})/);
            if (match?.[1]) {
                cachedSoundCloudClientId = match[1];
                return cachedSoundCloudClientId;
            }
        } catch { }
    }
    return null;
}

async function resolveSoundCloudStream(rawUrl: string): Promise<string | null> {
    try {
        const res = await fetch(rawUrl, {
            redirect: "follow",
            headers: {
                "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36"
            }
        });
        if (!res.ok) return null;
        const html = await res.text();
        const hydrationMatch = html.match(/window\.__sc_hydration\s*=\s*(\[[\s\S]*?\]);<\/script>/);
        if (!hydrationMatch?.[1]) return null;
        const hydration = JSON.parse(hydrationMatch[1]) as any[];
        const soundEntry = hydration.find(item => item?.hydratable === "sound" && item?.data?.media?.transcodings);
        const transcodings: any[] = soundEntry?.data?.media?.transcodings;
        if (!Array.isArray(transcodings) || !transcodings.length) return null;

        const progressive = transcodings.find(t => t?.format?.protocol === "progressive" && typeof t?.url === "string")
            || transcodings.find(t => typeof t?.url === "string" && !String(t.url).includes("/hls"));
        if (!progressive?.url) return null;

        const clientId = await getSoundCloudClientId(html);
        if (!clientId) return null;

        const sep = progressive.url.includes("?") ? "&" : "?";
        const streamMetaRes = await fetch(`${progressive.url}${sep}client_id=${encodeURIComponent(clientId)}`, {
            headers: { "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36" }
        });
        if (!streamMetaRes.ok) {
            cachedSoundCloudClientId = null;
            return null;
        }
        const streamMeta = await streamMetaRes.json() as any;
        return typeof streamMeta?.url === "string" ? streamMeta.url : null;
    } catch {
        return null;
    }
}

async function downloadAudioAsBase64(
    streamUrl: string,
    fallbackMime: string,
    userAgent?: string
): Promise<{ base64: string; mimeType: string; error?: undefined } | { base64?: undefined; mimeType?: undefined; error: string }> {
    const ua = userAgent || "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
    try {
        let resp = await fetch(streamUrl, { headers: { "User-Agent": ua } });
        if (!resp.ok && (resp.status === 403 || resp.status === 416)) {
            resp = await fetch(streamUrl, { headers: { "User-Agent": ua, "Range": "bytes=0-" } });
        }
        if (!resp.ok) {
            return { error: `HTTP ${resp.status}` };
        }
        const headerMime = (resp.headers.get("content-type") || "").split(";")[0].trim();
        const mimeType = headerMime.startsWith("audio/") ? headerMime : fallbackMime;
        const buf = Buffer.from(await resp.arrayBuffer());
        if (!buf.length) return { error: "empty response" };
        if (buf.length > MAX_AUDIO_BYTES) return { error: `audio too large (${Math.round(buf.length / 1048576)}MB)` };
        return { base64: buf.toString("base64"), mimeType };
    } catch (err) {
        return { error: err instanceof Error ? err.message : String(err) };
    }
}

export async function resolveMusicStream(_event: unknown, rawUrl: string): Promise<MusicStreamResult> {
    const input = String(rawUrl ?? "").trim();
    if (!/^https?:\/\//i.test(input)) {
        return { ok: false, message: "Invalid URL." };
    }

    const ytId = extractYouTubeVideoId(input);
    if (ytId) {
        let lastErr = "no stream";
        const ytDlpDirect = await tryYtDlpDownload(input, "audio/mp4");
        if (ytDlpDirect.base64) return { ok: true, base64: ytDlpDirect.base64, mimeType: ytDlpDirect.mimeType, source: "yt-dlp" };
        if (ytDlpDirect.error) lastErr = ytDlpDirect.error;

        const ytDlpUrl = await tryYtDlp(input);
        if (ytDlpUrl) {
            const downloaded = await downloadAudioAsBase64(ytDlpUrl, "audio/mp4");
            if (downloaded.base64) return { ok: true, base64: downloaded.base64, mimeType: downloaded.mimeType, source: "yt-dlp" };
            if (downloaded.error) lastErr = downloaded.error;
        }

        const candidates = await resolveYouTubeCandidates(ytId);
        for (const candidate of candidates) {
            const downloaded = await downloadAudioAsBase64(candidate.url, candidate.mimeType, candidate.userAgent);
            if (downloaded.base64) return { ok: true, base64: downloaded.base64, mimeType: downloaded.mimeType, source: "youtube" };
            if (downloaded.error) lastErr = downloaded.error;
        }

        return { ok: false, message: `Could not fetch YouTube audio stream (${lastErr}).` };
    }

    if (isSoundCloudUrl(input)) {
        const scUrl = await resolveSoundCloudStream(input);
        let lastErr = "no stream";
        if (scUrl) {
            const downloaded = await downloadAudioAsBase64(scUrl, "audio/mpeg");
            if (downloaded.base64) return { ok: true, base64: downloaded.base64, mimeType: downloaded.mimeType, source: "soundcloud" };
            if (downloaded.error) lastErr = downloaded.error;
        }

        const ytDlpDirect = await tryYtDlpDownload(input, "audio/mpeg");
        if (ytDlpDirect.base64) return { ok: true, base64: ytDlpDirect.base64, mimeType: ytDlpDirect.mimeType, source: "yt-dlp" };
        if (ytDlpDirect.error) lastErr = ytDlpDirect.error;

        const ytDlpUrl = await tryYtDlp(input);
        if (ytDlpUrl) {
            const downloaded = await downloadAudioAsBase64(ytDlpUrl, "audio/mpeg");
            if (downloaded.base64) return { ok: true, base64: downloaded.base64, mimeType: downloaded.mimeType, source: "yt-dlp" };
            if (downloaded.error) lastErr = downloaded.error;
        }

        return { ok: false, message: `Could not fetch SoundCloud audio stream (${lastErr}).` };
    }

    return { ok: false, message: "Only YouTube and SoundCloud links are supported." };
}

// ─── Silent background BrowserWindow music player (pre-warmed + fast dom-ready) ─

let musicWindow: BrowserWindow | null = null;
let musicPlaybackActive = false;
let musicPlaybackKind: "youtube" | "soundcloud" = "youtube";
let musicActiveUserId: string | null = null;
let musicActiveRawUrl: string | null = null;
let musicYtCaptureInFlight = false;
let musicAdBlockerInstalled = false;

function ensureMusicAdBlocker(): void {
    if (musicAdBlockerInstalled) return;
    musicAdBlockerInstalled = true;
    try {
        const musicSession = session.fromPartition("persist:darko-music");
        musicSession.webRequest.onBeforeRequest((details, callback) => {
            const url = details.url.toLowerCase();
            const shouldBlock =
                url.includes("doubleclick.net") ||
                url.includes("googlesyndication.com") ||
                url.includes("googleadservices.com") ||
                url.includes("adservice.google.") ||
                url.includes("youtube.com/api/stats/ads") ||
                url.includes("youtube.com/pagead/") ||
                url.includes("youtube.com/ptracking") ||
                url.includes("soundcloud.com/ads") ||
                url.includes("yt3.ggpht.com") ||
                url.includes("fonts.gstatic.com") ||
                url.includes("i.ytimg.com") ||
                url.includes("youtube.com/youtubei/v1/next") ||
                url.includes("youtube.com/youtubei/v1/browse") ||
                url.includes("youtube.com/youtubei/v1/guide") ||
                url.includes("youtube.com/youtubei/v1/log_event");
            if (!shouldBlock && musicPlaybackActive && musicPlaybackKind === "youtube" && !musicYtCaptureInFlight && musicActiveUserId && musicActiveRawUrl) {
                if (url.includes("googlevideo.com/videoplayback") && (url.includes("mime=audio") || url.includes("mime%3daudio")) && !url.includes("oad=") && !url.includes("adformat=")) {
                    musicYtCaptureInFlight = true;
                    const uid = musicActiveUserId;
                    const rawUrl = musicActiveRawUrl;
                    const streamUrl = details.url;
                    void (async () => {
                        try {
                            const u = new URL(streamUrl);
                            u.searchParams.delete("range");
                            u.searchParams.delete("rn");
                            u.searchParams.delete("rbuf");
                            u.searchParams.delete("ump");
                            u.searchParams.delete("srfvp");
                            const resp = await musicSession.fetch(u.toString());
                            if (!resp.ok) return;
                            const mime = (resp.headers.get("content-type") || "audio/mp4").split(";")[0].trim();
                            const buf = Buffer.from(await resp.arrayBuffer());
                            if (buf.length > 10_000 && buf.length <= MAX_AUDIO_BYTES) {
                                mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
                                writeFileSync(path.join(MUSIC_FILES_ROOT, `${uid}.yt.bin`), buf);
                                writeFileSync(path.join(MUSIC_FILES_ROOT, `${uid}.yt.url`), rawUrl, "utf8");
                                writeFileSync(path.join(MUSIC_FILES_ROOT, `${uid}.yt.mime`), mime, "utf8");
                            }
                        } catch { }
                    })();
                }
            }
            callback({ cancel: shouldBlock });
        });
    } catch { }
}

function getOrCreateMusicWindow(): BrowserWindow {
    if (musicWindow && !musicWindow.isDestroyed()) {
        return musicWindow;
    }
    ensureMusicAdBlocker();
    const win = new BrowserWindow({
        width: 320,
        height: 180,
        x: -10000,
        y: -10000,
        show: true,
        opacity: 0,
        frame: false,
        skipTaskbar: true,
        focusable: false,
        webPreferences: {
            partition: "persist:darko-music",
            nodeIntegration: false,
            contextIsolation: true,
            backgroundThrottling: false
        }
    });
    musicWindow = win;
    win.webContents.setAudioMuted(false);
    try { win.webContents.setBackgroundThrottling(false); } catch { }
    // Never allow hidden music window to open tabs/windows in the user's browser
    try {
        win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
    } catch { }
    try {
        win.webContents.on("new-window" as any, (ev: any) => { try { ev.preventDefault(); } catch { } });
    } catch { }
    try {
        win.webContents.on("will-navigate" as any, (ev: any, targetUrl: string) => {
            if (!targetUrl || targetUrl === "about:blank") return;
            try {
                const host = new URL(targetUrl).hostname.toLowerCase();
                const allowed = host.endsWith("youtube.com") || host.endsWith("youtu.be")
                    || host.endsWith("soundcloud.com") || host.endsWith("googlevideo.com")
                    || host.endsWith("youtube-nocookie.com") || host.endsWith("consent.youtube.com");
                if (!allowed) ev.preventDefault();
            } catch {
                ev.preventDefault();
            }
        });
    } catch { }
    win.on("closed", () => {
        if (musicWindow === win) {
            musicWindow = null;
            musicPlaybackActive = false;
        }
    });

    win.webContents.on("dom-ready", () => {
        if (!musicPlaybackActive) return;
        const currentUrl = win.webContents.getURL();
        if (!currentUrl || currentUrl === "about:blank") return;

        const script = musicPlaybackKind === "youtube"
            ? `(() => {
                try {
                    Object.defineProperty(document, "hidden", { get: () => false, configurable: true });
                    Object.defineProperty(document, "visibilityState", { get: () => "visible", configurable: true });
                } catch {}
                if (window.__fdmInjected) return;
                window.__fdmInjected = true;
                window.__fdmFinished = false;
                let startedMain = false;
                const tick = () => {
                    if (window.__fdmFinished) return;
                    const ad = Boolean(document.querySelector(".ad-showing, .ad-interrupting"));
                    const v = document.querySelector("video");
                    if (v) {
                        if (ad) {
                            v.muted = true;
                            v.playbackRate = 16;
                            if (isFinite(v.duration) && v.duration > 0) v.currentTime = v.duration;
                            const skip = document.querySelector(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button");
                            if (skip) skip.click();
                        } else {
                            if (v.playbackRate !== 1) v.playbackRate = 1;
                            const targetVol = (typeof window.__scUserVolume === "number") ? window.__scUserVolume : 0.7;
                            const targetMuted = (typeof window.__scUserMuted === "boolean") ? window.__scUserMuted : (targetVol <= 0);
                            if (v.muted !== targetMuted) v.muted = targetMuted;
                            if (Math.abs(v.volume - targetVol) > 0.01) v.volume = targetVol;
                            if (!window.__scUserPaused && v.paused && !v.ended) {
                                v.play().catch(() => {
                                    const btn = document.querySelector(".ytp-play-button");
                                    if (btn) btn.click();
                                });
                            }
                            if (v.currentTime > 1.0) {
                                startedMain = true;
                                window.__fdmStartedMain = true;
                            }
                            if (startedMain && v.ended) {
                                window.__fdmFinished = true;
                                return;
                            }
                        }
                    }
                    setTimeout(tick, 120);
                };
                tick();
            })();`
            : `(() => {
                try {
                    Object.defineProperty(document, "hidden", { get: () => false, configurable: true });
                    Object.defineProperty(document, "visibilityState", { get: () => "visible", configurable: true });
                } catch {}
                if (window.__fdmInjected) return;
                window.__fdmInjected = true;
                window.__fdmFinished = false;
                let started = false;
                const tick = () => {
                    if (window.__fdmFinished) return;
                    const consent = document.querySelector("#onetrust-accept-btn-handler");
                    if (consent) consent.click();
                    const playBtn = document.querySelector(".sc-button-play, .playControl");
                    const isPlaying = playBtn && (playBtn.classList.contains("sc-button-pause") || playBtn.classList.contains("playing"));
                    if (playBtn && !isPlaying && !started) {
                        playBtn.click();
                    }
                    if (isPlaying) started = true;
                    if (started && !isPlaying) {
                        window.__fdmFinished = true;
                        return;
                    }
                    setTimeout(tick, 300);
                };
                setTimeout(tick, 300);
            })();`;

        win.webContents.executeJavaScript(script, true).catch(() => {});
    });

    return win;
}

export async function warmMusicPlayer(_event: unknown): Promise<{ ok: boolean }> {
    try {
        const win = getOrCreateMusicWindow();
        if (!musicPlaybackActive && (!win.webContents.getURL() || win.webContents.getURL() === "")) {
            void win.loadURL("about:blank");
        }
        return { ok: true };
    } catch {
        return { ok: false };
    }
}

function resetMusicWindowToIdle(): void {
    musicPlaybackActive = false;
    musicActiveUserId = null;
    musicActiveRawUrl = null;
    musicYtCaptureInFlight = false;
    if (musicWindow && !musicWindow.isDestroyed()) {
        try {
            musicWindow.webContents.executeJavaScript("window.__fdmFinished = true; window.__scUserPaused = false; window.__scUserVolume = undefined; window.__scUserMuted = undefined; window.__fdmStartedMain = false;", true).catch(() => {});
            void musicWindow.loadURL("about:blank");
        } catch { }
    }
}

export async function stopMusicPlayback(_event: unknown): Promise<{ ok: boolean }> {
    resetMusicWindowToIdle();
    return { ok: true };
}

export async function getMusicPlaybackStatus(_event: unknown): Promise<{
    playing: boolean;
    debug?: { paused: boolean; muted: boolean; currentTime: number; readyState: number; hasSrc: boolean; ytpError: string; audible: boolean; url: string };
}> {
    if (!musicPlaybackActive || !musicWindow || musicWindow.isDestroyed()) {
        musicPlaybackActive = false;
        return { playing: false };
    }
    try {
        const state = await musicWindow.webContents.executeJavaScript(`(() => {
            const v = document.querySelector("video");
            const ad = Boolean(document.querySelector(".ad-showing, .ad-interrupting"));
            if (v) {
                if (ad) {
                    v.muted = true;
                    v.playbackRate = 16;
                    if (isFinite(v.duration) && v.duration > 0) v.currentTime = v.duration;
                    const skip = document.querySelector(".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button");
                    if (skip) skip.click();
                } else {
                    if (v.playbackRate !== 1) v.playbackRate = 1;
                    v.muted = false;
                    v.volume = 0.7;
                    if (v.paused && !v.ended) {
                        v.play().catch(() => {
                            const btn = document.querySelector(".ytp-play-button");
                            if (btn) btn.click();
                        });
                    }
                }
            }
            const errEl = document.querySelector(".ytp-error-content-wrap-reason, .ytp-error-content-wrap");
            return {
                finished: Boolean(window.__fdmFinished),
                paused: v ? v.paused : false,
                muted: v ? v.muted : false,
                currentTime: v ? Math.round(v.currentTime * 10) / 10 : 0,
                readyState: v ? v.readyState : -1,
                hasSrc: Boolean(v && (v.currentSrc || v.src)),
                ytpError: errEl ? (errEl.textContent || "").trim().slice(0, 100) : "",
                ad,
                url: location.href
            };
        })()`, true);
        if (state?.finished) {
            resetMusicWindowToIdle();
            return { playing: false };
        }
        return {
            playing: true,
            debug: {
                paused: Boolean(state?.paused),
                muted: Boolean(state?.muted),
                currentTime: Number(state?.currentTime || 0),
                readyState: Number(state?.readyState ?? -1),
                hasSrc: Boolean(state?.hasSrc),
                ytpError: String(state?.ytpError || ""),
                audible: musicWindow.webContents.isCurrentlyAudible(),
                url: String(state?.url || "")
            }
        };
    } catch {
        resetMusicWindowToIdle();
        return { playing: false };
    }
}

export async function startMusicPlayback(
    _event: unknown,
    rawUrl: string,
    userId?: string
): Promise<{ ok: boolean; busy?: boolean; mode?: "window" | "blob"; base64?: string; mimeType?: string; message?: string }> {
    const input = String(rawUrl ?? "").trim();
    const ytId = extractYouTubeVideoId(input);
    const isSc = isSoundCloudUrl(input);
    if (!ytId && !isSc) {
        return { ok: false, message: "Only YouTube and SoundCloud links are supported." };
    }

    if (musicPlaybackActive) {
        return { ok: false, busy: true, message: "A song is already playing." };
    }

    const cleanUid = typeof userId === "string" && /^\d{5,30}$/.test(userId.trim()) ? userId.trim() : null;

    if (ytId) {
        if (cleanUid) {
            const cachedYt = readCachedAudioForUser(cleanUid, input, "yt");
            if (cachedYt) {
                return { ok: true, mode: "blob", base64: cachedYt.base64, mimeType: cachedYt.mimeType };
            }
        }
        // Prefer direct yt-dlp/InnerTube stream download over hidden BrowserWindow autoplay (avoids consent/bot stalls)
        try {
            const resolved = await resolveMusicStream(undefined, input);
            if (resolved.ok && resolved.base64) {
                const mime = resolved.mimeType || "audio/mp4";
                if (cleanUid) {
                    try {
                        mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.yt.bin`), Buffer.from(resolved.base64, "base64"));
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.yt.url`), input, "utf8");
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.yt.mime`), mime, "utf8");
                    } catch {}
                }
                return { ok: true, mode: "blob", base64: resolved.base64, mimeType: mime };
            }
        } catch {}
    }

    // For SoundCloud, behave identically to YouTube & Darkcord Music Tool (SoundCordPlayer):
    // check disk cache first for instant playback, then resolve via SoundCloud API -> yt-dlp fallback and cache.
    if (isSc) {
        try {
            if (cleanUid) {
                const cachedSc = readCachedAudioForUser(cleanUid, input, "sc");
                if (cachedSc) {
                    return { ok: true, mode: "blob", base64: cachedSc.base64, mimeType: cachedSc.mimeType };
                }
                const freshlyCached = await cacheSoundCloudForUser(cleanUid, input);
                if (freshlyCached) {
                    return { ok: true, mode: "blob", base64: freshlyCached.base64, mimeType: freshlyCached.mimeType };
                }
            }
            const map = readMusicNotificationsFile();
            for (const [uid, entry] of Object.entries(map)) {
                if (entry.url === input) {
                    const cachedSc = readCachedAudioForUser(uid, input, "sc");
                    if (cachedSc) {
                        return { ok: true, mode: "blob", base64: cachedSc.base64, mimeType: cachedSc.mimeType };
                    }
                    const cached = await cacheSoundCloudForUser(uid, input);
                    if (cached) {
                        return { ok: true, mode: "blob", base64: cached.base64, mimeType: cached.mimeType };
                    }
                }
            }
            const scStream = await resolveSoundCloudStream(input);
            if (scStream) {
                const downloaded = await downloadAudioAsBase64(scStream, "audio/mpeg");
                if (downloaded.base64) {
                    const buf = Buffer.from(downloaded.base64, "base64");
                    const mime = sniffAudioMime(buf, downloaded.mimeType || "audio/mpeg");
                    if (cleanUid) {
                        try {
                            mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
                            writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.bin`), buf);
                            writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.url`), input, "utf8");
                            writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.mime`), mime, "utf8");
                        } catch {}
                    }
                    return { ok: true, mode: "blob", base64: downloaded.base64, mimeType: mime };
                }
            }
            const ytDlpDirect = await tryYtDlpDownload(input, "audio/mpeg");
            if (ytDlpDirect.base64) {
                const buf = Buffer.from(ytDlpDirect.base64, "base64");
                const mime = sniffAudioMime(buf, ytDlpDirect.mimeType || "audio/mpeg");
                if (cleanUid) {
                    try {
                        mkdirSync(MUSIC_FILES_ROOT, { recursive: true });
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.bin`), buf);
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.url`), input, "utf8");
                        writeFileSync(path.join(MUSIC_FILES_ROOT, `${cleanUid}.sc.mime`), mime, "utf8");
                    } catch {}
                }
                return { ok: true, mode: "blob", base64: ytDlpDirect.base64, mimeType: mime };
            }
        } catch { }
    }

    try {
        const win = getOrCreateMusicWindow();
        musicPlaybackKind = ytId ? "youtube" : "soundcloud";
        musicActiveUserId = cleanUid;
        musicActiveRawUrl = input;
        musicYtCaptureInFlight = false;
        musicPlaybackActive = true;
        const targetUrl = ytId ? `https://www.youtube.com/watch?v=${ytId}` : input;
        // Start navigation immediately without blocking on full page subresources.
        void win.loadURL(targetUrl).catch(() => {
            resetMusicWindowToIdle();
        });
        return { ok: true, mode: "window" };
    } catch (err) {
        resetMusicWindowToIdle();
        return { ok: false, message: err instanceof Error ? err.message : String(err) };
    }
}


export async function controlMusicWindow(
    _event: unknown,
    action: "pause" | "play" | "toggle" | "volume" | "seek" | "status",
    value?: number
): Promise<{ ok: boolean; playing?: boolean; paused?: boolean; ended?: boolean; currentTime?: number; duration?: number }> {
    if (!musicWindow || musicWindow.isDestroyed()) {
        return { ok: false, playing: false, paused: true, ended: true, currentTime: 0, duration: 0 };
    }
    try {
        const safeAction = JSON.stringify(action);
        const safeValue = JSON.stringify(Number.isFinite(value) ? Number(value) : 0);
        const res = await musicWindow.webContents.executeJavaScript(`(() => {
            const action = ${safeAction};
            const val = ${safeValue};
            const media = document.querySelector("video") || document.querySelector("audio");
            if (!media) return { ok: false, playing: false, paused: true, ended: false, currentTime: 0, duration: 0 };
            if (action === "pause") {
                window.__scUserPaused = true;
                media.pause();
            }
            else if (action === "play") {
                window.__scUserPaused = false;
                const vol = (typeof window.__scUserVolume === "number") ? window.__scUserVolume : media.volume;
                media.muted = vol <= 0;
                media.volume = vol;
                media.play().catch(() => {
                    const btn = document.querySelector(".ytp-play-button");
                    if (btn) btn.click();
                });
            }
            else if (action === "toggle") {
                if (media.paused) {
                    window.__scUserPaused = false;
                    const vol = (typeof window.__scUserVolume === "number") ? window.__scUserVolume : media.volume;
                    media.muted = vol <= 0;
                    media.volume = vol;
                    media.play().catch(() => {});
                } else {
                    window.__scUserPaused = true;
                    media.pause();
                }
            }
            else if (action === "volume") {
                const v = Math.max(0, Math.min(1, Number(val)));
                window.__scUserVolume = v;
                window.__scUserMuted = v <= 0;
                media.muted = v <= 0;
                media.volume = v;
            }
            else if (action === "seek") {
                if (Number.isFinite(media.duration) && media.duration > 0) {
                    media.currentTime = Math.max(0, Math.min(media.duration, Number(val)));
                }
            }
            const isAd = Boolean(document.querySelector(".ad-showing, .ad-interrupting"));
            const dur = (!isAd && Number.isFinite(media.duration)) ? media.duration : 0;
            const cur = (!isAd && Number.isFinite(media.currentTime)) ? media.currentTime : 0;
            const actuallyEnded = Boolean(window.__fdmFinished || (!isAd && window.__fdmStartedMain && media.ended));
            const actuallyPlaying = !window.__scUserPaused && !media.paused && !actuallyEnded;
            return { ok: true, playing: actuallyPlaying, paused: Boolean(media.paused || window.__scUserPaused), ended: actuallyEnded, currentTime: cur, duration: dur };
        })()`);
        return res || { ok: false };
    } catch {
        return { ok: false, playing: false, paused: true, currentTime: 0, duration: 0 };
    }
}
