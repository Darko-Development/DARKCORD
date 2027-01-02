/*
 * Darkcord, a modification for Discord's desktop app
 * Zero-dependency Windows taskbar thumbnail toolbar click helper.
 * Compiles a tiny .NET UIAutomation + WH_MOUSE_LL listener using the built-in csc.exe
 * so all 7 taskbar hover preview buttons trigger on Windows 10 & 11.
 */

import { type ChildProcess, execFileSync, spawn } from "child_process";
import { existsSync, mkdirSync, writeFileSync } from "fs";
import os from "os";
import path from "path";

const HELPER_VERSION = "5";
const CS_SOURCE = `using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Automation;

internal static class Program
{
    private const int WH_MOUSE_LL = 14;
    private const int WM_LBUTTONDOWN = 0x0201;
    private const int GA_ROOT = 2;

    private static readonly string[] VOICE_ACTIONS = new string[]
    {
        "camera", "mute", "fakeMute", "deafen", "fakeDeafen", "antiMove", "disconnect"
    };

    [StructLayout(LayoutKind.Sequential)]
    private struct POINT { public int x; public int y; }

    [StructLayout(LayoutKind.Sequential)]
    private struct RECT { public int Left; public int Top; public int Right; public int Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    private struct MSLLHOOKSTRUCT
    {
        public POINT pt;
        public uint mouseData;
        public uint flags;
        public uint time;
        public IntPtr dwExtraInfo;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MSG
    {
        public IntPtr hwnd;
        public uint message;
        public IntPtr wParam;
        public IntPtr lParam;
        public uint time;
        public POINT pt;
    }

    private delegate IntPtr LowLevelMouseProc(int nCode, IntPtr wParam, IntPtr lParam);
    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern IntPtr SetWindowsHookEx(int idHook, LowLevelMouseProc lpfn, IntPtr hMod, uint dwThreadId);

    [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern bool UnhookWindowsHookEx(IntPtr hhk);

    [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern IntPtr GetModuleHandle(string lpModuleName);

    [DllImport("user32.dll")]
    private static extern int GetMessage(out MSG lpMsg, IntPtr hWnd, uint wMsgFilterMin, uint wMsgFilterMax);

    [DllImport("user32.dll")]
    private static extern IntPtr WindowFromPoint(POINT Point);

    [DllImport("user32.dll")]
    private static extern IntPtr GetAncestor(IntPtr hwnd, uint gaFlags);

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll")]
    private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    private static extern bool EnumChildWindows(IntPtr hWndParent, EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern IntPtr FindWindow(string lpClassName, string lpWindowName);

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);

    private static IntPtr _hookId = IntPtr.Zero;
    private static LowLevelMouseProc _proc;
    private static readonly BlockingCollection<POINT> _clicks = new BlockingCollection<POINT>(new ConcurrentQueue<POINT>());

    private static string MapTooltipToAction(string name)
    {
        if (string.IsNullOrEmpty(name)) return null;
        string n = name.Trim();
        if (n.Equals("Turn Off Camera", StringComparison.OrdinalIgnoreCase) ||
            n.Equals("Turn On Camera", StringComparison.OrdinalIgnoreCase)) return "camera";
        if (n.Equals("Unmute", StringComparison.OrdinalIgnoreCase) ||
            n.Equals("Mute", StringComparison.OrdinalIgnoreCase)) return "mute";
        if (n.StartsWith("Fake Mute", StringComparison.OrdinalIgnoreCase)) return "fakeMute";
        if (n.Equals("Undeafen", StringComparison.OrdinalIgnoreCase) ||
            n.Equals("Deafen", StringComparison.OrdinalIgnoreCase)) return "deafen";
        if (n.StartsWith("Fake Deafen", StringComparison.OrdinalIgnoreCase)) return "fakeDeafen";
        if (n.StartsWith("AntiMove", StringComparison.OrdinalIgnoreCase)) return "antiMove";
        if (n.Equals("Disconnect", StringComparison.OrdinalIgnoreCase)) return "disconnect";
        return null;
    }

    private static string GetWindowClass(IntPtr hwnd)
    {
        if (hwnd == IntPtr.Zero) return "";
        StringBuilder sb = new StringBuilder(128);
        int len = GetClassName(hwnd, sb, sb.Capacity);
        return len > 0 ? sb.ToString() : "";
    }

    private static bool LooksLikePreviewClass(string cls)
    {
        if (string.IsNullOrEmpty(cls)) return false;
        return cls.IndexOf("XamlExplorerHostIslandWindow", StringComparison.OrdinalIgnoreCase) >= 0 ||
               cls.IndexOf("TaskListThumbnailWnd", StringComparison.OrdinalIgnoreCase) >= 0 ||
               cls.IndexOf("Thumbnail", StringComparison.OrdinalIgnoreCase) >= 0;
    }

    private static void TryEmitAction(string action, string source)
    {
        if (string.IsNullOrEmpty(action)) return;
        Console.WriteLine("CLICK:" + action + ":" + source);
        Console.Out.Flush();
    }

    private static bool TryGetDiscordTaskbarButtonRect(out Rect outRect, out string info)
    {
        outRect = Rect.Empty;
        info = "no_tray";
        try
        {
            IntPtr tray = FindWindow("Shell_TrayWnd", null);
            if (tray == IntPtr.Zero) return false;
            AutomationElement trayEl = AutomationElement.FromHandle(tray);
            if (trayEl == null) { info = "no_tray_el"; return false; }
            Condition btnCond = new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Button);
            AutomationElementCollection btns = trayEl.FindAll(TreeScope.Descendants, btnCond);
            if (btns == null) { info = "no_tray_btns"; return false; }
            for (int i = 0; i < btns.Count; i++)
            {
                string nm = "";
                try { nm = btns[i].Current.Name ?? ""; } catch { }
                if (nm.IndexOf("Discord", StringComparison.OrdinalIgnoreCase) >= 0)
                {
                    Rect r = btns[i].Current.BoundingRectangle;
                    if (!r.IsEmpty && r.Width > 0 && r.Height > 0)
                    {
                        outRect = r;
                        info = nm.Replace("\\r", "").Replace("\\n", " ") + "@" + (int)r.Left + "," + (int)r.Top + "," + (int)r.Width + "x" + (int)r.Height;
                        return true;
                    }
                }
            }
            info = "not_found(" + btns.Count + ")";
        }
        catch (Exception ex) { info = "err:" + ex.Message; }
        return false;
    }

    private static string TryRawWalkerAtPoint(POINT pt)
    {
        try
        {
            AutomationElement el = AutomationElement.FromPoint(new Point(pt.x, pt.y));
            AutomationElement cur = el;
            for (int depth = 0; depth < 8 && cur != null; depth++)
            {
                string nm = "";
                try { nm = cur.Current.Name ?? ""; } catch { }
                string mapped = MapTooltipToAction(nm);
                if (mapped != null) return mapped;
                try { cur = TreeWalker.RawViewWalker.GetParent(cur); } catch { cur = null; }
            }
        }
        catch { }
        return null;
    }

    private static string TryScanChildWindows(IntPtr root, POINT pt)
    {
        string found = null;
        try
        {
            EnumChildWindows(root, (h, l) =>
            {
                try
                {
                    AutomationElement el = AutomationElement.FromHandle(h);
                    if (el != null)
                    {
                        AutomationElement c = TreeWalker.RawViewWalker.GetFirstChild(el);
                        int seen = 0;
                        while (c != null && seen < 40)
                        {
                            string nm = "";
                            try { nm = c.Current.Name ?? ""; } catch { }
                            string mapped = MapTooltipToAction(nm);
                            if (mapped != null)
                            {
                                try
                                {
                                    Rect br = c.Current.BoundingRectangle;
                                    if (!br.IsEmpty && pt.x >= br.Left - 2 && pt.x <= br.Right + 2 && pt.y >= br.Top - 2 && pt.y <= br.Bottom + 2)
                                    {
                                        found = mapped;
                                        return false;
                                    }
                                }
                                catch { }
                            }
                            seen++;
                            try { c = TreeWalker.RawViewWalker.GetNextSibling(c); } catch { c = null; }
                        }
                    }
                }
                catch { }
                return true;
            }, IntPtr.Zero);
        }
        catch { }
        return found;
    }

    private static string TryGeometryFallback(IntPtr root, POINT pt, out string dbg)
    {
        dbg = "";
        try
        {
            Rect btnRect;
            string trayInfo;
            if (!TryGetDiscordTaskbarButtonRect(out btnRect, out trayInfo))
            {
                dbg = "no_btn " + trayInfo;
                return null;
            }

            double scale = 1.0;
            try
            {
                uint dpi = GetDpiForWindow(root);
                if (dpi >= 96 && dpi <= 384) scale = dpi / 96.0;
            }
            catch { }

            // Windows 11 ITaskbarList3 thumbnail toolbar: 7 buttons centered above the taskbar button.
            // Verified at 1920x1080 / 100% DPI: pitch ~22px, y ~32px above taskbar top.
            double btnPitch = 22.0 * scale;
            double stripW = 7.0 * btnPitch;
            double centerX = (btnRect.Left + btnRect.Right) / 2.0;
            double stripLeft = centerX - stripW / 2.0;
            double stripTop = btnRect.Top - (62.0 * scale);
            double stripBottom = btnRect.Top - (4.0 * scale);

            int idx = (int)Math.Floor((pt.x - stripLeft) / btnPitch);
            dbg = "btn=[" + trayInfo + "] scale=" + scale.ToString("0.00") + " pt=" + pt.x + "," + pt.y +
                  " strip=[" + (int)stripLeft + "," + (int)stripTop + "," + (int)stripW + "x" + (int)(stripBottom - stripTop) + "] idx=" + idx;

            if (pt.y >= stripTop && pt.y <= stripBottom && idx >= 0 && idx < VOICE_ACTIONS.Length)
            {
                return VOICE_ACTIONS[idx];
            }
        }
        catch (Exception ex) { dbg = "geom_err:" + ex.Message; }
        return null;
    }

    private static void WorkerLoop()
    {
        foreach (var pt in _clicks.GetConsumingEnumerable())
        {
            try
            {
                IntPtr hwnd = WindowFromPoint(pt);
                if (hwnd == IntPtr.Zero) continue;
                IntPtr root = GetAncestor(hwnd, GA_ROOT);
                string rootCls = GetWindowClass(root);
                string hwndCls = GetWindowClass(hwnd);

                if (!LooksLikePreviewClass(rootCls) && !LooksLikePreviewClass(hwndCls))
                    continue;

                // 1) RawViewWalker upward from clicked point (works when XAML exposes names)
                string action = TryRawWalkerAtPoint(pt);
                if (action != null)
                {
                    TryEmitAction(action, "raw");
                    continue;
                }

                // 2) Child HWND scan (works on classic TaskListThumbnailWnd)
                action = TryScanChildWindows(root, pt);
                if (action != null)
                {
                    TryEmitAction(action, "child");
                    continue;
                }

                // 3) Exact taskbar-button-relative 7-button strip geometry (Windows 11 XamlExplorerHostIslandWindow)
                string geomDbg;
                action = TryGeometryFallback(root, pt, out geomDbg);
                if (action != null)
                {
                    Console.WriteLine("DBG:v5_hit " + geomDbg);
                    Console.Out.Flush();
                    TryEmitAction(action, "geom");
                    continue;
                }

                Console.WriteLine("DBG:v5_miss " + geomDbg);
                Console.Out.Flush();
            }
            catch (Exception ex)
            {
                Console.WriteLine("DBG:err " + ex.Message);
                Console.Out.Flush();
            }
        }
    }

    private static IntPtr HookCallback(int nCode, IntPtr wParam, IntPtr lParam)
    {
        if (nCode >= 0 && wParam == (IntPtr)WM_LBUTTONDOWN)
        {
            try
            {
                MSLLHOOKSTRUCT info = (MSLLHOOKSTRUCT)Marshal.PtrToStructure(lParam, typeof(MSLLHOOKSTRUCT));
                IntPtr hwnd = WindowFromPoint(info.pt);
                if (hwnd != IntPtr.Zero)
                {
                    IntPtr root = GetAncestor(hwnd, GA_ROOT);
                    string rootCls = GetWindowClass(root);
                    string hwndCls = GetWindowClass(hwnd);
                    if (LooksLikePreviewClass(rootCls) || LooksLikePreviewClass(hwndCls))
                    {
                        _clicks.TryAdd(info.pt);
                    }
                }
            }
            catch { }
        }
        return CallNextHookEx(_hookId, nCode, wParam, lParam);
    }

    [STAThread]
    private static void Main(string[] args)
    {
        int parentPid = 0;
        if (args.Length > 0) int.TryParse(args[0], out parentPid);

        if (parentPid > 0)
        {
            Thread parentWatch = new Thread(() =>
            {
                try
                {
                    Process p = Process.GetProcessById(parentPid);
                    p.WaitForExit();
                }
                catch { }
                Environment.Exit(0);
            });
            parentWatch.IsBackground = true;
            parentWatch.Start();
        }

        Thread worker = new Thread(WorkerLoop);
        worker.SetApartmentState(ApartmentState.STA);
        worker.IsBackground = true;
        worker.Start();

        _proc = HookCallback;
        using (Process curProcess = Process.GetCurrentProcess())
        using (ProcessModule curModule = curProcess.MainModule)
        {
            _hookId = SetWindowsHookEx(WH_MOUSE_LL, _proc, GetModuleHandle(curModule.ModuleName), 0);
        }

        if (_hookId == IntPtr.Zero)
        {
            Console.WriteLine("ERR:hook_failed");
            Console.Out.Flush();
            return;
        }

        Console.WriteLine("READY");
        Console.Out.Flush();

        MSG msg;
        while (GetMessage(out msg, IntPtr.Zero, 0, 0) > 0) { }

        UnhookWindowsHookEx(_hookId);
    }
}
`;

let helperProc: ChildProcess | null = null;
let helperCompileTried = false;
let helperExePath: string | null = null;

function ensureHelperExe(log: (msg: string) => void): string | null {
    if (helperExePath && existsSync(helperExePath)) return helperExePath;
    if (helperCompileTried) return null;
    helperCompileTried = true;

    try {
        const csc = "C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\csc.exe";
        const uiaClient = "C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\WPF\\UIAutomationClient.dll";
        const uiaTypes = "C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\WPF\\UIAutomationTypes.dll";
        const winBase = "C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\WPF\\WindowsBase.dll";
        if (!existsSync(csc) || !existsSync(uiaClient) || !existsSync(uiaTypes) || !existsSync(winBase)) {
            log("uia helper skipped: .NET WPF assemblies not found");
            return null;
        }

        const dir = path.join(os.tmpdir(), "darkcord-thumbar-helper");
        mkdirSync(dir, { recursive: true });
        const csPath = path.join(dir, `helper_v${HELPER_VERSION}.cs`);
        const exePath = path.join(dir, `helper_v${HELPER_VERSION}.exe`);

        if (!existsSync(exePath)) {
            writeFileSync(csPath, CS_SOURCE, "utf8");
            execFileSync(csc, [
                "/nologo",
                "/target:winexe",
                "/optimize+",
                `/out:${exePath}`,
                `/reference:${uiaClient}`,
                `/reference:${uiaTypes}`,
                `/reference:${winBase}`,
                csPath
            ], { windowsHide: true, timeout: 20000 });
            log(`uia helper compiled: ${exePath}`);
        }

        helperExePath = exePath;
        return exePath;
    } catch (err) {
        log(`uia helper compile failed: ${String(err)}`);
        return null;
    }
}

export function startThumbarClickHelper(onAction: (action: string) => void, log: (msg: string) => void) {
    if (process.platform !== "win32") return;
    if (helperProc && !helperProc.killed) return;

    const exe = ensureHelperExe(log);
    if (!exe) return;

    try {
        const proc = spawn(exe, [String(process.pid)], {
            stdio: ["ignore", "pipe", "ignore"],
            windowsHide: true
        });
        helperProc = proc;
        let buf = "";

        proc.stdout?.on("data", (chunk: Buffer) => {
            buf += chunk.toString("utf8");
            let idx: number;
            while ((idx = buf.indexOf("\n")) !== -1) {
                const line = buf.slice(0, idx).trim();
                buf = buf.slice(idx + 1);
                if (line === "READY") {
                    log("uia helper READY v" + HELPER_VERSION);
                } else if (line.startsWith("CLICK:")) {
                    const parts = line.split(":");
                    const action = (parts[1] || "").trim();
                    const src = (parts[2] || "uia").trim();
                    if (action) {
                        log(`uia helper CLICK action=${action} src=${src}`);
                        onAction(action);
                    }
                } else if (line.startsWith("DBG:") || line.startsWith("ERR:")) {
                    log(`uia helper ${line}`);
                }
            }
        });

        proc.on("exit", code => {
            log(`uia helper exited code=${String(code)}`);
            if (helperProc === proc) helperProc = null;
        });

        proc.on("error", err => {
            log(`uia helper spawn error: ${String(err)}`);
            if (helperProc === proc) helperProc = null;
        });
    } catch (err) {
        log(`uia helper start failed: ${String(err)}`);
    }
}

export function stopThumbarClickHelper() {
    if (!helperProc) return;
    try {
        helperProc.kill();
    } catch { }
    helperProc = null;
}
