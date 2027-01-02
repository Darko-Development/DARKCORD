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

import { onceDefined } from "@shared/onceDefined";
import electron, { app, BrowserWindowConstructorOptions, Menu, session } from "electron";
import { existsSync as fsExistsSync, statSync as fsStatSync } from "original-fs";
import { dirname, join } from "path";

import { registerMediaPermissionsForSession } from "../darkcord/main/mediaPermissions";
import { RendererSettings } from "./settings";
import { patchTrayMenu } from "./trayMenu";
import { IS_VANILLA } from "./utils/constants";

console.log("[Darkcord] Starting up...");

// Isolate multi-client secondary profiles before Electron/Discord reads userData or acquires the single-instance lock.
const _explicitUserDataArg = process.argv.find(a => a.startsWith("--user-data-dir="))?.slice("--user-data-dir=".length);
const _explicitUserData = process.env.DISCORD_USER_DATA_DIR || _explicitUserDataArg;
const _isSecondaryProfile = process.env.DARKCORD_SECONDARY_PROFILE === "1" || Boolean(_explicitUserData);
if (_isSecondaryProfile && _explicitUserData) {
    try {
        if (process.env.APPDATA) {
            app.setPath("appData", process.env.APPDATA);
        }
        app.setPath("userData", _explicitUserData);
        app.setPath("sessionData", _explicitUserData);
        app.setPath("logs", join(_explicitUserData, "logs"));
        app.setPath("crashDumps", join(_explicitUserData, "Crashpad"));
        if (!_explicitUserDataArg) {
            app.commandLine.appendSwitch("user-data-dir", _explicitUserData);
        }
        app.requestSingleInstanceLock = () => true;
        (app as any).hasSingleInstanceLock = () => true;
        (app as any).releaseSingleInstanceLock = () => {};
        const _origSetPath = app.setPath.bind(app);
        app.setPath = ((name: Parameters<typeof app.setPath>[0], value: string) => {
            if (name === "userData" || name === "sessionData") {
                return _origSetPath(name, _explicitUserData);
            }
            if (name === "appData" && process.env.APPDATA) {
                return _origSetPath(name, process.env.APPDATA);
            }
            return _origSetPath(name, value);
        }) as typeof app.setPath;
        const _origShellOpenExternal = electron.shell.openExternal.bind(electron.shell);
        electron.shell.openExternal = ((url: string, options?: electron.OpenExternalOptions) => {
            try {
                const lower = String(url ?? "").toLowerCase();
                if (lower.includes("discord.com") || lower.includes("discordapp.com") || lower.includes("discord.gg")) {
                    if (
                        lower.includes("/login") ||
                        lower.includes("/oauth2") ||
                        lower.includes("/handoff") ||
                        lower.includes("/ra/") ||
                        lower.includes("/activate") ||
                        lower.includes("/auth")
                    ) {
                        console.log("[Darkcord] Blocked secondary profile external auth URL:", url);
                        return Promise.resolve();
                    }
                }
            } catch { }
            return _origShellOpenExternal(url, options);
        }) as typeof electron.shell.openExternal;
        console.log("[Darkcord] Secondary profile isolated at:", _explicitUserData);
    } catch (e) {
        console.error("[Darkcord] Failed to isolate secondary profile:", e);
    }
}

// Our injector file at app/index.js
const injectorPath = require.main!.filename;

// The original app.asar
const _asarFromInjector = join(dirname(injectorPath), "..", "_app.asar");
const _asarFromResources = join(process.resourcesPath, "_app.asar");
const asarPath = (fsExistsSync(_asarFromInjector) && !fsStatSync(_asarFromInjector).isDirectory())
    ? _asarFromInjector
    : _asarFromResources;

const discordPkg = require(join(asarPath, "package.json"));
require.main!.filename = join(asarPath, discordPkg.main);
if (IS_VESKTOP || IS_EQUIBOP) require.main!.filename = join(dirname(injectorPath), "..", "..", "package.json");

// @ts-expect-error Untyped method? Dies from cringe
app.setAppPath(asarPath);

if (!IS_VANILLA) {
    const settings = RendererSettings.store;

    patchTrayMenu();

    // Repatch after host updates on Windows
    if (process.platform === "win32") {
        require("./patchWin32Updater");

        if (settings.winCtrlQ) {
            const originalBuild = Menu.buildFromTemplate;
            Menu.buildFromTemplate = function (template) {
                if (template[0]?.label === "&File") {
                    const { submenu } = template[0];
                    if (Array.isArray(submenu)) {
                        submenu.push({
                            label: "Quit (Hidden)",
                            visible: false,
                            acceleratorWorksWhenHidden: true,
                            accelerator: "Control+Q",
                            click: () => app.quit()
                        });
                    }
                }
                return originalBuild.call(this, template);
            };
        }
    }

    class BrowserWindow extends electron.BrowserWindow {
        constructor(options: BrowserWindowConstructorOptions) {
            const titleLower = (options?.title ?? "").toLowerCase();
            const preloadLower = (options?.webPreferences?.preload ?? "").toLowerCase();
            const isOverlay = titleLower.includes("overlay") || preloadLower.includes("overlay") || (options as any)?.isOverlay;

            if (isOverlay) {
                options.transparent = true;
                options.backgroundColor = "#00000000";
                options.hasShadow = false;
                options.frame = false;
                super(options);

                if (_isSecondaryProfile) {
                    this.on("close", () => {
                        try { electron.session.defaultSession.flushStorageData(); } catch {}
                    });
                }
                try {
                    this.setBackgroundColor("#00000000");
                } catch {}
                return;
            }

            // On n'injecte le preload Darkcord QUE dans les fenêtres Discord/Darkcord légitimes.
            const ourPreload = join(__dirname, "preload.js");
            const preloadIsOurs = options.webPreferences.preload === ourPreload;
            const KNOWN_TITLES = /^(Discord|Vesktop|Equibop)$|^(Darkcord|Equicord)|Overlay/i;
            const isTrustedTitle = !!(options.title && KNOWN_TITLES.test(options.title));
            const isVBCable = !!(options.title && options.title.includes("VB-Cable"));

            if (options?.webPreferences?.preload && (isTrustedTitle || isVBCable || preloadIsOurs)) {
                const original = options.webPreferences.preload;
                const isMainWindow = options.title === "Discord";
                options.webPreferences.preload = join(__dirname, "preload.js");
                options.webPreferences.sandbox = false;
                options.webPreferences.backgroundThrottling = false;
                options.webPreferences.webviewTag = true;
                if (_isSecondaryProfile && _explicitUserData) {
                    registerMediaPermissionsForSession(electron.session.defaultSession);
                }

                let ses = options.webPreferences.session;
                if (!ses && options.webPreferences.partition) {
                    ses = electron.session.fromPartition(options.webPreferences.partition);
                }
                ses ??= electron.session.defaultSession;
                registerMediaPermissionsForSession(ses);

                if (settings.frameless) {
                    options.frame = false;
                } else if (settings.mainWindowFrameless && isMainWindow) {
                    options.frame = false;
                } else if (process.platform === "win32" && settings.winNativeTitleBar) {
                    delete options.frame;
                }

                if (settings.transparent) {
                    options.transparent = true;
                    options.backgroundColor = "#00000000";
                }

                // Windows 11 acrylic/mica effect
                const winMaterial = settings.windowMaterial as string | undefined;
                if (process.platform === "win32" && winMaterial && winMaterial !== "none") {
                    options.transparent = true;
                    options.backgroundColor = "#00000000";
                }

                if (settings.disableMinSize) {
                    options.minWidth = 0;
                    options.minHeight = 0;
                }

                const needsVibrancy = process.platform === "darwin" && settings.macosVibrancyStyle;

                if (needsVibrancy) {
                    options.backgroundColor = "#00000000";
                    if (settings.macosVibrancyStyle) {
                        options.vibrancy = settings.macosVibrancyStyle;
                    }
                }

                options.fullscreenable = true;

                process.env.DISCORD_PRELOAD = original;

                super(options);

                if (_isSecondaryProfile) {
                    this.on("close", () => {
                        try { ses.flushStorageData(); } catch {}
                        try { electron.session.defaultSession.flushStorageData(); } catch {}
                    });
                    if (isMainWindow) {
                        const _unlockWindowInput = () => {
                            try {
                                if (!this.isDestroyed()) {
                                    this.setIgnoreMouseEvents(false);
                                    if (typeof (this as any).setEnabled === "function") (this as any).setEnabled(true);
                                }
                            } catch {}
                        };
                        this.on("ready-to-show", () => {
                            _unlockWindowInput();
                            try { this.focus(); } catch {}
                        });
                        this.webContents?.on("did-finish-load", () => {
                            setTimeout(_unlockWindowInput, 300);
                            setTimeout(_unlockWindowInput, 1500);
                        });
                        this.on("closed", () => {
                            try { electron.session.defaultSession.flushStorageData(); } catch {}
                            setTimeout(() => {
                                try {
                                    const remaining = electron.BrowserWindow.getAllWindows().filter(w => !w.isDestroyed() && w.isVisible());
                                    if (remaining.length === 0) app.quit();
                                } catch {}
                            }, 250);
                        });
                    }
                }

                if (settings.streamProof) {
                    try {
                        this.setContentProtection(true);
                    } catch (e) {
                        console.error("Failed to set content protection on startup:", e);
                    }
                }

                const isTransparent = !!options.transparent;
                let isFakeFullScreen = false;
                let originalBounds: electron.Rectangle | null = null;
                let isMaximizedBefore = false;
                let transitioning = false;

                const superSetFullScreen = this.setFullScreen.bind(this);
                const superIsFullScreen = this.isFullScreen.bind(this);

                this.setFullScreen = (flag: boolean) => {
                    if (transitioning) return;
                    transitioning = true;
                    try {
                        if (isTransparent) {
                            if (flag) {
                                if (isFakeFullScreen) return;
                                isFakeFullScreen = true;
                                originalBounds = this.getBounds();
                                isMaximizedBefore = this.isMaximized();
                                const display = electron.screen.getDisplayMatching(originalBounds).bounds;
                                this.setResizable(false);
                                this.setBounds(display);
                                this.setAlwaysOnTop(true, "screen-saver");
                                this.emit("enter-full-screen");
                            } else {
                                if (!isFakeFullScreen) return;
                                isFakeFullScreen = false;
                                this.setAlwaysOnTop(false);
                                this.setResizable(true);
                                if (isMaximizedBefore) {
                                    this.maximize();
                                } else if (originalBounds) {
                                    this.setBounds(originalBounds);
                                }
                                this.emit("leave-full-screen");
                            }
                        } else {
                            superSetFullScreen(flag);
                        }
                    } finally {
                        transitioning = false;
                    }
                };

                this.isFullScreen = () => {
                    if (isTransparent) return isFakeFullScreen;
                    return superIsFullScreen();
                };

                if (isTransparent) {
                    this.on("enter-html-full-screen", () => {
                        if (!isFakeFullScreen) this.setFullScreen(true);
                    });
                    this.on("leave-html-full-screen", () => {
                        if (isFakeFullScreen) this.setFullScreen(false);
                    });
                } else {
                    this.on("enter-html-full-screen", () => {
                        if (!superIsFullScreen()) superSetFullScreen(true);
                    });
                    this.on("leave-html-full-screen", () => {
                        if (superIsFullScreen()) superSetFullScreen(false);
                    });
                }

                this.webContents.on("before-input-event", (event, input) => {
                    if (input.type === "keyDown" && input.key === "F11" && !input.control && !input.shift && !input.alt && !input.meta) {
                        event.preventDefault();
                        this.setFullScreen(!this.isFullScreen());
                    }
                });

                if (process.platform === "win32" && winMaterial && winMaterial !== "none") {
                    try {
                        let applied = false;
                        if (typeof this.setBackgroundMaterial === "function") {
                            this.setBackgroundMaterial(winMaterial);
                            applied = true;
                        }
                        if (!applied && typeof this.setVibrancy === "function") {
                            this.setVibrancy(winMaterial === "acrylic" ? "acrylic" : "under-window");
                            applied = true;
                        }
                        if (!applied) {
                            console.warn("[Darkcord] No background material API available on this system");
                        }
                    } catch (e) {
                        console.error("[Darkcord] setBackgroundMaterial failed:", e);
                    }
                }

                if (settings.disableMinSize) {
                    this.setMinimumSize = (_width: number, _height: number) => { };
                }

                if (process.platform === "win32" && typeof this.setThumbarButtons === "function") {
                    const superSetThumbarButtons = this.setThumbarButtons.bind(this);
                    (this as any).__darkcordSetThumbarButtons = superSetThumbarButtons;
                    this.setThumbarButtons = (buttons: electron.ThumbarButton[]) => {
                        const owned = (globalThis as any).__darkcordThumbarOwned as WeakSet<electron.BrowserWindow> | undefined;
                        if (owned?.has(this)) {
                            console.log("[VoiceThumbar] blocked external setThumbarButtons:", Array.isArray(buttons) ? buttons.length : 0);
                            return true;
                        }
                        return superSetThumbarButtons(buttons);
                    };
                }
            } else {
                if (options && options.title !== "Discord") {
                    options.backgroundColor ??= "#1e1f22";
                }
                super(options);
            }
        }
    }
    Object.assign(BrowserWindow, electron.BrowserWindow);
    Object.defineProperty(BrowserWindow, "name", { value: "BrowserWindow", configurable: true });

    const electronPath = require.resolve("electron");
    delete require.cache[electronPath]!.exports;
    require.cache[electronPath]!.exports = {
        ...electron,
        BrowserWindow
    };

    onceDefined(global, "appSettings", s => {
        s.set("DANGEROUS_ENABLE_DEVTOOLS_ONLY_ENABLE_IF_YOU_KNOW_WHAT_YOURE_DOING", true);
    });

function isInternalAppUrl(rawUrl: string): boolean {
    if (!rawUrl || rawUrl === "about:blank") return true;
    if (rawUrl.startsWith("file://") || rawUrl.startsWith("devtools://") || rawUrl.startsWith("about:")) return true;

    try {
        const u = new URL(rawUrl);
        const host = u.hostname.toLowerCase();
        const path = u.pathname.toLowerCase();

        // Captchas inside Discord
        if (host.includes("hcaptcha.com") || host.includes("recaptcha.net")) return true;
        if (host.includes("google.com") && path.startsWith("/recaptcha")) return true;
        if ((host === "discord.com" || host.endsWith(".discord.com")) && path.startsWith("/cdn-cgi/")) return true;

        // Legitimate Discord App routes (Main Client, Login, Auth, Handoff, Verify, & Chat/Voice Popouts)
        if (
            host === "discord.com" || host === "canary.discord.com" || host === "ptb.discord.com" ||
            host === "discordapp.com" || host.endsWith(".discord.com")
        ) {
            if (
                path === "/" ||
                path === "/app" || path.startsWith("/app/") ||
                path === "/login" || path.startsWith("/login/") ||
                path === "/register" || path.startsWith("/register/") ||
                path.startsWith("/oauth2/") ||
                path.startsWith("/handoff") ||
                path.startsWith("/verify") ||
                path.startsWith("/ra/") ||
                path.startsWith("/activate") ||
                path.startsWith("/channels/") ||
                path === "/popout" || path.startsWith("/popout/")
            ) {
                return true;
            }
        }
    } catch {}

    return false;
}

function patchWebContents(wc: electron.WebContents) {
    if ((wc as any)._darkcordMainPatched) return;
    (wc as any)._darkcordMainPatched = true;

    wc.setWindowOpenHandler(({ url, frameName }) => {
        const isOverlay = frameName && (frameName.toLowerCase().includes("overlay") || frameName.startsWith("DISCORD_"));
        if (isOverlay) {
            return {
                action: "allow",
                overrideBrowserWindowOptions: {
                    transparent: true,
                    backgroundColor: "#00000000",
                    frame: false,
                    hasShadow: false
                }
            };
        }
        if (!url || url === "about:blank" || url.startsWith("devtools://")) {
            return {
                action: "allow",
                overrideBrowserWindowOptions: {
                    show: false,
                    width: 0,
                    height: 0,
                    x: -9999,
                    y: -9999,
                    skipTaskbar: true,
                    frame: false,
                    transparent: true,
                    backgroundColor: "#00000000"
                }
            };
        }
        if (!isInternalAppUrl(url)) {
            if (_isSecondaryProfile && url.includes("discord")) {
                return { action: "allow" };
            }
            electron.shell.openExternal(url).catch(() => {});
            return { action: "deny" };
        }
        return { action: "allow" };
    });

    wc.on("did-create-window", (childWin, details) => {
        const title = childWin.getTitle();
        const isOverlay = title && title.toLowerCase().includes("overlay");

        if (isOverlay) {
            try {
                childWin.setBackgroundColor("#00000000");
            } catch {}
            return;
        }

        try {
            childWin.hide();
            childWin.setOpacity(0);
            childWin.setSkipTaskbar(true);
        } catch {}

        childWin.on("page-title-updated", (_e, t) => {
            if (t && (t === "discord" || t === "Discord Popup")) {
                try { childWin.destroy(); } catch {}
            } else if (t && t.toLowerCase().includes("overlay")) {
                try { childWin.setBackgroundColor("#00000000"); } catch {}
            }
        });

        const childWc = childWin.webContents;
        if ((childWc as any)._darkcordMainPatched) return;
        (childWc as any)._darkcordMainPatched = true;

        const openUrl = details && details.url;
        if (openUrl && openUrl !== "about:blank" && !openUrl.startsWith("devtools://") && !isInternalAppUrl(openUrl)) {
            if (!(_isSecondaryProfile && openUrl.includes("discord"))) {
                electron.shell.openExternal(openUrl).catch(() => {});
            }
            try { childWin.destroy(); } catch (_) {}
            return;
        }

        childWc.once("will-navigate", (event, url) => {
            if (!isInternalAppUrl(url)) {
                event.preventDefault();
                electron.shell.openExternal(url).catch(() => {});
                try { childWin.destroy(); } catch (_) {}
            }
        });

        childWc.once("did-navigate", (_event, url) => {
            if (!isInternalAppUrl(url)) {
                electron.shell.openExternal(url).catch(() => {});
                try { childWin.destroy(); } catch (_) {}
            }
        });

        childWc.setWindowOpenHandler(({ url }) => {
            if (!url || url === "about:blank" || url.startsWith("devtools://") || isInternalAppUrl(url)) {
                return {
                    action: "allow",
                    overrideBrowserWindowOptions: {
                        show: false,
                        skipTaskbar: true
                    }
                };
            }
            if (_isSecondaryProfile && url.includes("discord")) {
                return { action: "allow" };
            }
            electron.shell.openExternal(url).catch(() => {});
            return { action: "deny" };
        });

        childWc.once("did-finish-load", () => {
            const url = childWc.getURL();
            if (url && url !== "about:blank" && !isInternalAppUrl(url)) {
                electron.shell.openExternal(url).catch(() => {});
                try { childWin.destroy(); } catch (_) {}
            }
        });

        setImmediate(() => {
            try {
                if (!childWin.isDestroyed()) {
                    const u = childWc.getURL();
                    const t = childWin.getTitle();
                    if (!u || u === "about:blank" || u.includes("/popup") || t === "discord" || t === "Discord Popup") {
                        try { childWin.destroy(); } catch (_) {}
                    }
                }
            } catch (_) {}
        });
    });

    wc.on("will-navigate", (event, url) => {
        const currentUrl = wc.getURL();
        if (url !== currentUrl && !isInternalAppUrl(url)) {
            event.preventDefault();
            if (!_isSecondaryProfile || !url.includes("discord")) {
                electron.shell.openExternal(url).catch(() => {});
            }
        }
    });
}

app.on("browser-window-created", (_, win) => {
    patchWebContents(win.webContents);
});

app.on("web-contents-created", (_, wc) => {
    patchWebContents(wc);
});

process.env.DATA_DIR = process.env.DARKCORD_USER_DATA_DIR || join(app.getPath("userData"), "..", "Darkcord");

app.whenReady().then(() => {
    registerMediaPermissionsForSession(session.defaultSession);
    for (const wc of electron.webContents.getAllWebContents()) {
        patchWebContents(wc);
    }
});

if (_isSecondaryProfile) {
    const _flushSecondaryStorage = () => {
        try { session.defaultSession.flushStorageData(); } catch {}
    };
    app.on("before-quit", _flushSecondaryStorage);
    app.on("will-quit", _flushSecondaryStorage);
    app.whenReady().then(() => {
        const timer = setInterval(_flushSecondaryStorage, 15_000);
        timer.unref();
    });
}

    // ── Neutralisation de DISCORD_WINDOW_TOGGLE_FULLSCREEN ──
    //
    // PROBLÈME RACINE : Discord émet cet IPC automatiquement à chaque démarrage
    // ET à chaque rechargement de thème pour "synchroniser" son état interne.
    // L'ancien handler faisait `win.setFullScreen(!win.isFullScreen())` — un toggle
    // aveugle. Résultat : fenêtre maximisée + isFullScreen()=false → setFullScreen(true)
    // → overlay OS fullscreen → tous les inputs bloqués, app figée. F11 sortait du
    // fullscreen et débloquait. Le fix du délai de 2s ne suffisait pas car les thèmes
    // rechargent Discord après ce délai.
    //
    // SOLUTION : on intercepte le handler Discord et on le remplace par un no-op
    // complet. Le fullscreen utilisateur est désormais géré exclusivement via F11
    // intercepté dans before-input-event ci-dessus — ce qui est à la fois plus propre
    // et impossible à déclencher accidentellement par Discord.
    {
        const _originalHandle = electron.ipcMain.handle.bind(electron.ipcMain);
        const FULLSCREEN_CHANNEL = "DISCORD_WINDOW_TOGGLE_FULLSCREEN";
        let _fullscreenPatched = false;

        (electron.ipcMain as any).handle = function(channel: string, listener: any) {
            if (channel === FULLSCREEN_CHANNEL) {
                if (_fullscreenPatched) return;
                _fullscreenPatched = true;
                // No-op : on enregistre un handler vide pour que Discord ne crash pas
                // ("no handler registered"), mais on ne fait RIEN — le fullscreen est
                // géré par before-input-event (F11) côté main process.
                _originalHandle(FULLSCREEN_CHANNEL, (_event: electron.IpcMainInvokeEvent) => {
                    // Intentionnellement vide.
                });
                return;
            }
            try {
                return _originalHandle(channel, listener);
            } catch (e: any) {
                if (e?.message?.includes?.("Attempted to register a second handler")) {
                    console.warn(`[Darkcord] Ignored duplicate IPC handler for '${channel}'`);
                    return;
                }
                throw e;
            }
        };
    }

    let _lowResourceFlag = true;
    let _threadLimitsFlag = false;
    try {
        const _lrFs = require("original-fs");
        const _lrPath = join(app.getPath("appData"), "Darkcord", "low-resource.flag");
        if (_lrFs.existsSync(_lrPath)) {
            _lowResourceFlag = _lrFs.readFileSync(_lrPath, "utf-8").trim() !== "0";
        }
        const _tlPath = join(app.getPath("appData"), "Darkcord", "thread-limits.flag");
        if (_lrFs.existsSync(_tlPath)) {
            _threadLimitsFlag = _lrFs.readFileSync(_tlPath, "utf-8").trim() === "1";
        }
    } catch { }

    const originalAppend = app.commandLine.appendSwitch;
    const _ncDisabledFeatures = _lowResourceFlag
        ? new Set([
            "WidgetLayering",
            "SpareRendererForSitePerProcess",
            "BackForwardCache",
            "Translate",
            "OptimizationHints",
            "AutofillServerCommunication",
        ])
        : new Set(["WidgetLayering", "UseEcoQoSForBackgroundProcess", "CalculateNativeWinOcclusion"]);
    app.commandLine.appendSwitch = function (...args) {
        if (args[0] === "process-per-site") return;
        if (args[0] === "disable-features") {
            (args[1] ?? "").split(",").filter(Boolean).forEach((f: string) => _ncDisabledFeatures.add(f));
            args[1] = [..._ncDisabledFeatures].join(",");
        }
        return originalAppend.apply(this, args);
    };

    if (_threadLimitsFlag) {
        app.commandLine.appendSwitch("num-raster-threads", "2");
        app.commandLine.appendSwitch("v8-pool-size", "2");
        app.commandLine.appendSwitch("renderer-process-limit", "2");
    }

    if (_lowResourceFlag) {
        app.commandLine.appendSwitch("disable-background-networking");
        app.commandLine.appendSwitch("disable-component-update");
        app.commandLine.appendSwitch("disable-domain-reliability");
        app.commandLine.appendSwitch("disable-breakpad");
        app.commandLine.appendSwitch("disable-features", [..._ncDisabledFeatures].join(","));
        app.commandLine.appendSwitch("js-flags", "--max-old-space-size=2048");
    } else {
        app.commandLine.appendSwitch("disable-renderer-backgrounding");
        app.commandLine.appendSwitch("disable-background-timer-throttling");
        app.commandLine.appendSwitch("disable-backgrounding-occluded-windows");
    }
} else {
    console.log("[Darkcord] Running in vanilla mode. Not loading Darkcord");
}


// ── DARKCORD_SAFE_MODE_GUARD: Crash-loop detector & main-process emergency hotkeys ──
try {
    const _origFs = require("original-fs");
    const _dcDataDir = join(app.getPath("appData"), "Darkcord");
    try { _origFs.mkdirSync(_dcDataDir, { recursive: true }); } catch {}
    const _safeFlagPath = join(_dcDataDir, "safe-mode.flag");
    const _crashStatePath = join(_dcDataDir, "crash-guard.json");

    let _bootHistory: number[] = [];
    try {
        if (_origFs.existsSync(_crashStatePath)) {
            const parsed = JSON.parse(_origFs.readFileSync(_crashStatePath, "utf-8"));
            if (Array.isArray(parsed?.boots)) _bootHistory = parsed.boots.filter((t: any) => typeof t === "number");
        }
    } catch {}

    const _now = Date.now();
    _bootHistory = _bootHistory.filter(t => _now - t < 90_000);
    _bootHistory.push(_now);
    try {
        _origFs.writeFileSync(_crashStatePath, JSON.stringify({ boots: _bootHistory, updatedAt: _now }), "utf-8");
    } catch {}

    const _flagPresent = _origFs.existsSync(_safeFlagPath);
    if (_flagPresent || _bootHistory.length >= 3) {
        process.env.DARKCORD_SAFE_MODE = "1";
        console.warn("[Darkcord] SAFE MODE ACTIVE (flag:", _flagPresent, "recentBoots:", _bootHistory.length, ")");
    }

    let _recentRendererCrashes: number[] = [];
    let _recentGpuCrashes: number[] = [];
    const _logMainCrash = (tag: string, err: unknown) => {
        try {
            const msg = err instanceof Error ? (err.stack || err.message) : String(err);
            console.error(`[Darkcord] [${tag}]`, msg);
            _origFs.appendFileSync(
                join(_dcDataDir, "stability.log"),
                `[${new Date().toISOString()}] [${tag}] ${msg}\n`,
                "utf-8"
            );
        } catch {}
    };

    process.on("uncaughtException", err => {
        _logMainCrash("uncaughtException", err);
    });
    process.on("unhandledRejection", reason => {
        _logMainCrash("unhandledRejection", reason);
    });

    app.on("child-process-gone", (_e, details) => {
        _logMainCrash("child-process-gone", `${details.type}:${details.reason}:${details.exitCode}`);
        if (details.type === "GPU" && details.reason !== "clean-exit") {
            const now = Date.now();
            _recentGpuCrashes = _recentGpuCrashes.filter(t => now - t < 60_000);
            _recentGpuCrashes.push(now);
            if (_recentGpuCrashes.length >= 3) {
                for (const w of electron.BrowserWindow.getAllWindows()) {
                    try { if (!w.isDestroyed()) w.webContents?.reload(); } catch {}
                }
            }
        }
    });

    app.on("browser-window-created", (_, win) => {
        try {
            if (_lowResourceFlag) {
                win.webContents?.setBackgroundThrottling(true);
            }
        } catch {}

        // Always unlock mouse/input on main window load
        const _unlockInput = () => {
            try {
                if (!win.isDestroyed()) {
                    win.setIgnoreMouseEvents(false);
                    if (typeof (win as any).setEnabled === "function") (win as any).setEnabled(true);
                }
            } catch {}
        };
        win.on("ready-to-show", _unlockInput);
        win.webContents?.on("did-finish-load", () => {
            setTimeout(_unlockInput, 250);
            setTimeout(_unlockInput, 1200);
        });

        let _didFailRetries = 0;
        win.webContents?.on("did-fail-load", (_e, errorCode, errorDesc, _url, isMainFrame) => {
            if (!isMainFrame || errorCode === -3) return; // ignore aborted navigations
            _logMainCrash("did-fail-load", `${errorCode} ${errorDesc}`);
            if (_didFailRetries < 2 && !win.isDestroyed()) {
                _didFailRetries++;
                setTimeout(() => {
                    try { if (!win.isDestroyed()) win.webContents?.reload(); } catch {}
                }, 2000);
            }
        });

        win.on("unresponsive", () => {
            _logMainCrash("window-unresponsive", win.getTitle?.() || "unknown");
        });

        // Main-process emergency hotkeys (work even when renderer JS is frozen or unclickable)
        win.webContents?.on("before-input-event", (event, input) => {
            if (input.type !== "keyDown" || !input.control || !input.shift || !input.alt) return;
            const key = String(input.key || "").toUpperCase();
            if (key === "R") {
                event.preventDefault();
                _unlockInput();
                win.webContents.executeJavaScript(`
                    (() => {
                        try {
                            document.documentElement.style.pointerEvents = "auto";
                            document.body.style.pointerEvents = "auto";
                            document.documentElement.style.webkitAppRegion = "no-drag";
                            document.body.style.webkitAppRegion = "no-drag";
                            const am = document.getElementById("app-mount");
                            if (am) { am.style.pointerEvents = "auto"; am.style.webkitAppRegion = "no-drag"; am.style.opacity = "1"; am.style.visibility = "visible"; }
                            for (const el of document.querySelectorAll("body > div, #app-mount > div")) {
                                const cs = getComputedStyle(el);
                                if (cs.position === "fixed" && el.getAttribute("role") !== "dialog" && !el.querySelector("[role='dialog']")) {
                                    const r = el.getBoundingClientRect();
                                    if (r.width >= innerWidth * 0.85 && r.height >= innerHeight * 0.85 && (parseFloat(cs.opacity || "1") === 0 || cs.backgroundColor === "rgba(0, 0, 0, 0)")) {
                                        el.style.pointerEvents = "none";
                                    }
                                }
                            }
                            if (typeof window.resetDarkcordThemes === "function") window.resetDarkcordThemes();
                        } catch {}
                    })();
                `, true).catch(() => {});
                console.warn("[Darkcord] Emergency UI Unblock triggered (Ctrl+Shift+Alt+R)");
            } else if (key === "S") {
                event.preventDefault();
                try { _origFs.writeFileSync(_safeFlagPath, String(Date.now()), "utf-8"); } catch {}
                process.env.DARKCORD_SAFE_MODE = "1";
                win.webContents.reloadIgnoringCache();
                console.warn("[Darkcord] Reloading into SAFE MODE (Ctrl+Shift+Alt+S)");
            } else if (key === "X") {
                event.preventDefault();
                try { if (_origFs.existsSync(_safeFlagPath)) _origFs.unlinkSync(_safeFlagPath); } catch {}
                delete process.env.DARKCORD_SAFE_MODE;
                win.webContents.reloadIgnoringCache();
                console.warn("[Darkcord] Exiting SAFE MODE and reloading normally (Ctrl+Shift+Alt+X)");
            }
        });

        // Renderer crash / freeze fallback
        win.webContents?.on("render-process-gone", (_e, details) => {
            if (details.reason === "clean-exit") return;
            const now = Date.now();
            _recentRendererCrashes = _recentRendererCrashes.filter(t => now - t < 120_000);
            _recentRendererCrashes.push(now);
            console.error("[Darkcord] Renderer gone:", details.reason, "countIn2m:", _recentRendererCrashes.length);
            if (_recentRendererCrashes.length >= 2) {
                try { _origFs.writeFileSync(_safeFlagPath, String(now), "utf-8"); } catch {}
                process.env.DARKCORD_SAFE_MODE = "1";
            }
            if (!win.isDestroyed()) {
                setTimeout(() => {
                    try { if (!win.isDestroyed()) win.reload(); } catch {}
                }, 1500);
            }
        });
    });

    // Clear boot counter once app stays healthy for 25s
    const _healthyTimer = setTimeout(() => {
        try {
            if (_origFs.existsSync(_crashStatePath)) {
                _origFs.writeFileSync(_crashStatePath, JSON.stringify({ boots: [], healthyAt: Date.now() }), "utf-8");
            }
        } catch {}
    }, 25_000);
    if (typeof _healthyTimer.unref === "function") _healthyTimer.unref();
} catch (e) {
    console.error("[Darkcord] Failed to install safe-mode guard:", e);
}

// Reliable main-process window drag fallback (immune to CSS themes, transforms, pseudo-elements, and --multi-instance)
try {
    const _dragState = new WeakMap<electron.BrowserWindow, { startX: number; startY: number; winX: number; winY: number; winW: number; winH: number }>();
    const _lastMaxToggle = new WeakMap<electron.BrowserWindow, number>();

    electron.ipcMain.on("darkcord:win-drag-start", event => {
        try {
            const win = electron.BrowserWindow.fromWebContents(event.sender);
            if (!win || win.isDestroyed()) return;
            const cursor = electron.screen.getCursorScreenPoint();
            const wasFullScreen = win.isFullScreen();
            const wasMaximized = win.isMaximized();
            if (wasFullScreen || wasMaximized) {
                const normal = win.getNormalBounds();
                const display = electron.screen.getDisplayNearestPoint(cursor).workArea;
                const relX = Math.max(0.15, Math.min(0.85, (cursor.x - display.x) / Math.max(1, display.width)));
                let targetW = normal.width || Math.round(display.width * 0.8);
                let targetH = normal.height || Math.round(display.height * 0.8);
                if (targetW >= display.width - 10) targetW = Math.round(display.width * 0.82);
                if (targetH >= display.height - 10) targetH = Math.round(display.height * 0.82);
                targetW = Math.max(400, targetW);
                targetH = Math.max(300, targetH);
                if (wasFullScreen) win.setFullScreen(false);
                if (wasMaximized) win.unmaximize();
                const targetX = Math.round(cursor.x - targetW * relX);
                const targetY = Math.max(display.y, Math.round(cursor.y - 16));
                _dragState.set(win, { startX: cursor.x, startY: cursor.y, winX: targetX, winY: targetY, winW: targetW, winH: targetH });
                win.setBounds({ x: targetX, y: targetY, width: targetW, height: targetH });
            } else {
                const bounds = win.getBounds();
                _dragState.set(win, { startX: cursor.x, startY: cursor.y, winX: bounds.x, winY: bounds.y, winW: bounds.width, winH: bounds.height });
            }
        } catch {}
    });

    electron.ipcMain.on("darkcord:win-drag-move", event => {
        try {
            const win = electron.BrowserWindow.fromWebContents(event.sender);
            if (!win || win.isDestroyed()) return;
            if (win.isFullScreen() || win.isMaximized()) return;
            const st = _dragState.get(win);
            if (!st) return;
            const cursor = electron.screen.getCursorScreenPoint();
            const nx = Math.round(st.winX + (cursor.x - st.startX));
            const ny = Math.round(st.winY + (cursor.y - st.startY));
            win.setPosition(nx, ny);
        } catch {}
    });

    electron.ipcMain.on("darkcord:win-drag-end", event => {
        try {
            const win = electron.BrowserWindow.fromWebContents(event.sender);
            if (win) _dragState.delete(win);
        } catch {}
    });

    electron.ipcMain.on("darkcord:win-toggle-maximize", event => {
        try {
            const win = electron.BrowserWindow.fromWebContents(event.sender);
            if (!win || win.isDestroyed()) return;
            const now = Date.now();
            const prev = _lastMaxToggle.get(win) ?? 0;
            if (now - prev < 350) return;
            _lastMaxToggle.set(win, now);
            if (win.isFullScreen()) {
                win.setFullScreen(false);
            } else if (win.isMaximized()) {
                win.unmaximize();
            } else {
                win.maximize();
            }
        } catch {}
    });
} catch (e) {
    console.error("[Darkcord] Failed to install IPC drag fallback:", e);
}

console.log("[Darkcord] Loading original Discord app.asar");
require(require.main!.filename);
