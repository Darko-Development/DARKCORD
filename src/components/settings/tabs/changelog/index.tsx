/*
 * Vencord, a Discord client mod
 * Copyright (c) 2025 Vendicated and contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { Button } from "@components/Button";
import { Card } from "@components/Card";
import { Divider } from "@components/Divider";
import { ErrorCard } from "@components/ErrorCard";
import { Heading } from "@components/Heading";
import { CopyIcon, DeleteIcon } from "@components/Icons";
import { copyWithToast } from "@utils/discord";
import { relaunch } from "@utils/native";
import { Settings } from "@api/Settings";
import { startPlugin, stopPlugin } from "@api/PluginManager";
import { localStorage } from "@utils/localStorage";
import Plugins from "~plugins";
import { changes as updaterChanges, checkForUpdates as checkReleaseUpdates, rebuild as rebuildUpdate, update as downloadUpdate } from "@utils/updater";
import { Link } from "@components/Link";
import { Paragraph } from "@components/Paragraph";
import { SettingsTab, wrapTab } from "@components/settings/tabs/BaseTab";
import { HashLink } from "@components/settings/tabs/updater/Components";
import { Margins } from "@utils/margins";
import { UpdateLogger } from "@utils/updater";
import { Alerts, React, Toasts } from "@webpack/common";

import gitHash from "~git-hash";
import { t } from "@api/i18n";

import {
    ChangelogEntry,
    ChangelogHistory,
    clearChangelogHistory,
    clearIndividualLog,
    formatTimestamp,
    getChangelogHistory,
    getCommitsSinceLastSeen,
    getLastRepositoryCheckHash,
    getNewPlugins,
    getNewSettings,
    getNewSettingsEntries,
    getNewSettingsSize,
    getUpdatedPlugins,
    initializeChangelog,
    DARKCORD_REPO_URL,
    saveUpdateSession,
    UpdateSession,
} from "./changelogManager";
import { NewPluginsCompact, NewPluginsSection } from "./NewPluginsSection";

function ChangelogCard({
    entry,
    repo,
    repoPending,
}: {
    entry: ChangelogEntry;
    repo: string;
    repoPending: boolean;
}) {
    return (
        <Card className="vc-changelog-entry">
            <div
                style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "0.25em",
                }}
            >
                <div className="vc-changelog-entry-header">
                    <code className="vc-changelog-entry-hash">
                        <HashLink
                            repo={repo}
                            hash={entry.hash}
                            disabled={repoPending}
                        />
                    </code>
                    <span className="vc-changelog-entry-author">
                        by {entry.author}
                    </span>
                </div>
                <div className="vc-changelog-entry-message">
                    {entry.message}
                </div>
            </div>
        </Card>
    );
}

function formatUpdateLogForCopy(log: UpdateSession, repo: string): string {
    const lines: string[] = [];
    lines.push(`=== Darkcord Update/Repository Log ===`);
    lines.push(`ID: ${log.id}`);
    lines.push(`Type: ${log.type ?? "update"}`);
    lines.push(`Timestamp: ${formatTimestamp(log.timestamp)} (${new Date(log.timestamp).toISOString()})`);
    lines.push(`Repository: ${repo}`);
    lines.push(`From: ${log.fromHash} -> To: ${log.toHash}`);
    lines.push(`Commits (${log.commits.length}):`);
    if (log.commits.length === 0) {
        lines.push("  (none)");
    } else {
        for (const c of log.commits) {
            lines.push(`  - [${c.hash.slice(0, 7)}] ${c.message} (by ${c.author})`);
        }
    }
    if (log.newPlugins.length > 0) {
        lines.push(`New Plugins (${log.newPlugins.length}): ${log.newPlugins.join(", ")}`);
    }
    if (log.updatedPlugins.length > 0) {
        lines.push(`Updated Plugins (${log.updatedPlugins.length}): ${log.updatedPlugins.join(", ")}`);
    }
    if (log.newSettings && getNewSettingsSize(log.newSettings) > 0) {
        lines.push("New Settings:");
        for (const [pName, keys] of getNewSettingsEntries(log.newSettings)) {
            lines.push(`  - ${pName}: ${keys.join(", ")}`);
        }
    }
    return lines.join("\n");
}

const PLUGIN_TEST_BACKUP_KEY = "darkcord_plugin_test_backup";

function savePluginBackupIfNeeded(pluginEntries: Array<[string, any]>): number {
    if (localStorage.getItem(PLUGIN_TEST_BACKUP_KEY)) {
        try {
            return Object.keys(JSON.parse(localStorage.getItem(PLUGIN_TEST_BACKUP_KEY) || "{}")).length;
        } catch {
            // corrupted backup, overwrite it below
        }
    }
    const snapshot: Record<string, boolean> = {};
    for (const [key, p] of pluginEntries) {
        if (!p || typeof p !== "object") continue;
        const pName = p.name || key;
        if (!pName) continue;
        snapshot[pName] = Boolean(Settings.plugins?.[pName]?.enabled);
    }
    localStorage.setItem(PLUGIN_TEST_BACKUP_KEY, JSON.stringify(snapshot));
    return Object.keys(snapshot).length;
}

function restorePluginsFromBackup(): { restored: number; enabledRestored: number; disabledRestored: number; errors: string[]; } {
    let raw: string | null = null;
    try {
        raw = localStorage.getItem(PLUGIN_TEST_BACKUP_KEY);
    } catch (e: any) {
        return { restored: 0, enabledRestored: 0, disabledRestored: 0, errors: [`Could not read backup: ${e?.message || e}`] };
    }
    if (!raw) return { restored: 0, enabledRestored: 0, disabledRestored: 0, errors: ["No backup snapshot found."] };

    let snapshot: Record<string, boolean>;
    try {
        snapshot = JSON.parse(raw) as Record<string, boolean>;
        if (!snapshot || typeof snapshot !== "object") throw new Error("Invalid backup format.");
    } catch (e: any) {
        try { localStorage.removeItem(PLUGIN_TEST_BACKUP_KEY); } catch { }
        return { restored: 0, enabledRestored: 0, disabledRestored: 0, errors: [`Backup snapshot was corrupted: ${e?.message || e}`] };
    }

    let restored = 0;
    let enabledRestored = 0;
    let disabledRestored = 0;
    const errors: string[] = [];

    for (const [pName, wasEnabled] of Object.entries(snapshot)) {
        const p = (Plugins as any)?.[pName];
        if (!p || typeof p !== "object") continue;
        try {
            const prev = Boolean(Settings.plugins[pName]?.enabled);
            if (!Settings.plugins[pName]) Settings.plugins[pName] = { enabled: wasEnabled };
            else Settings.plugins[pName].enabled = wasEnabled;

            if (!p.required) {
                if (!wasEnabled && (prev || p.started)) disabledRestored++;
                else if (wasEnabled && (!prev || !p.started)) enabledRestored++;
            }
            restored++;
        } catch (e: any) {
            errors.push(`${pName}: ${e?.message || e}`);
        }
    }

    try { localStorage.removeItem(PLUGIN_TEST_BACKUP_KEY); } catch { }
    return { restored, enabledRestored, disabledRestored, errors };
}

async function runFullPluginEnableAndDiagnostics(): Promise<{ report: string; issueCount: number; totalCount: number; enabledCount: number; }> {
    const pluginEntries = Object.entries(Plugins || {}) as Array<[string, any]>;
    const totalCount = pluginEntries.length;
    savePluginBackupIfNeeded(pluginEntries);

    let enabledCount = 0;
    let alreadyEnabledCount = 0;
    let newlyEnabledOk = 0;
    let newlyEnabledFailed = 0;
    let startedCount = 0;
    let patchesChecked = 0;
    let skippedInvalid = 0;

    const issues: string[] = [];
    const warnings: string[] = [];
    const alreadyEnabledNames: string[] = [];
    const newlyEnabledNames: string[] = [];
    const failedNames: string[] = [];

    for (const [key, p] of pluginEntries) {
        if (!p || typeof p !== "object") {
            skippedInvalid++;
            issues.push(`[INVALID_PLUGIN] Key "${key}" maps to non-object value (${typeof p})`);
            continue;
        }
        const name = p.name || `(unnamed: key="${key}")`;
        const pKey = p.name || key;
        const pSettings = Settings.plugins?.[pKey];
        const wasEnabled = Boolean(p.required || pSettings?.enabled);

        if (!p.name) {
            issues.push(`[UNNAMED_PLUGIN] Key="${key}" | keys=[${Object.keys(p).join(", ")}] | hasStart=${typeof p.start === "function"} | hasStop=${typeof p.stop === "function"}`);
        }
        if (!p.description && !p.required && !name.endsWith("API")) {
            warnings.push(`[NO_DESC] ${name} has no description`);
        }
        if (Array.isArray(p.dependencies)) {
            for (const dep of p.dependencies) {
                if (!(Plugins as any)[dep]) {
                    issues.push(`[MISSING_DEP] ${name} requires missing plugin "${dep}"`);
                }
            }
        }
        if (Array.isArray(p.patches)) {
            for (let pi = 0; pi < p.patches.length; pi++) {
                const patch = p.patches[pi];
                patchesChecked++;
                if (!patch?.find) {
                    warnings.push(`[PATCH_WARN] ${name} patch #${pi} has empty "find"`);
                }
                const reps = Array.isArray(patch?.replacement) ? patch.replacement : (patch?.replacement ? [patch.replacement] : []);
                for (let ri = 0; ri < reps.length; ri++) {
                    const r = reps[ri];
                    if (r?.match instanceof RegExp) {
                        try {
                            new RegExp(r.match.source, r.match.flags);
                        } catch (e: any) {
                            issues.push(`[PATCH_REGEX] ${name} patch #${pi}.${ri} invalid regex: ${e?.message || e}`);
                        }
                    }
                    if (r?.replace !== undefined && typeof r.replace !== "string" && typeof r.replace !== "function") {
                        issues.push(`[PATCH_REPLACE] ${name} patch #${pi}.${ri} has invalid replace type (${typeof r.replace})`);
                    }
                }
            }
        }
        if (p.flux && typeof p.flux === "object") {
            for (const [ev, fn] of Object.entries(p.flux)) {
                if (typeof fn !== "function") {
                    issues.push(`[FLUX_ERR] ${name}.flux.${ev} is not a function (${typeof fn})`);
                }
            }
        }
        if (p.settings) {
            try {
                void Object.keys(p.settings.store || {});
            } catch (e: any) {
                issues.push(`[SETTINGS_ERR] ${name} settings threw: ${e?.message || e}`);
            }
        }

        // Truly enable and start every valid plugin
        if (p.name) {
            if (!Settings.plugins[p.name]) Settings.plugins[p.name] = { enabled: true };
            else Settings.plugins[p.name].enabled = true;
            enabledCount++;
        }

        if (wasEnabled) {
            alreadyEnabledCount++;
            alreadyEnabledNames.push(name);
            if (!p.started && p.name) {
                try {
                    const ok = startPlugin(p);
                    if (ok === false) warnings.push(`[START_FALSE] ${name} returned false on start()`);
                } catch (e: any) {
                    failedNames.push(name);
                    issues.push(`[START_ERR] ${name}: ${e?.message || e}`);
                }
            }
        } else if (p.name) {
            try {
                const ok = startPlugin(p);
                if (ok === false) {
                    warnings.push(`[START_FALSE] ${name} returned false on start()`);
                }
                newlyEnabledOk++;
                newlyEnabledNames.push(name);
            } catch (e: any) {
                newlyEnabledFailed++;
                failedNames.push(name);
                const stackLine = String(e?.stack || "").split("\n").slice(0, 2).join(" | ");
                issues.push(`[ENABLE_START_ERR] ${name}: ${e?.message || e}${stackLine ? ` (${stackLine})` : ""}`);
            }
        }

        if (p.started) startedCount++;
    }

    const guardEl = document.getElementById("darkcord-ui-click-guard");
    const mem = (performance as any)?.memory;
    const memStr = mem
        ? `${(mem.usedJSHeapSize / 1048576).toFixed(1)} MB / ${(mem.jsHeapSizeLimit / 1048576).toFixed(1)} MB`
        : "N/A";

    const lines: string[] = [
        "==========================================",
        "DARKCORD FULL PLUGIN DIAGNOSTICS REPORT",
        "==========================================",
        `Generated: ${new Date().toISOString()}`,
        `Git Hash: ${gitHash}`,
        `Repository: ${DARKCORD_REPO_URL}`,
        `Platform: ${navigator.platform || "unknown"}`,
        `User Agent: ${navigator.userAgent}`,
        `JS Heap Memory: ${memStr}`,
        `UI Click Guard Active: ${Boolean(guardEl)}`,
        `Active Online Themes: ${(Settings.enabledThemeLinks?.length ?? 0) + (Settings.themeLinks?.length ?? 0)}`,
        `Active Local Themes: ${Settings.enabledThemes?.length ?? 0}`,
        `QuickCSS Enabled: ${Boolean(Settings.useQuickCss)}`,
        `Stealth Mode Active: ${document.body.classList.contains("darkcord-stealth")}`,
        `Plugins Total: ${totalCount} | Enabled Now: ${enabledCount} | Started: ${startedCount} | Invalid Skipped: ${skippedInvalid}`,
        `Already Enabled: ${alreadyEnabledCount} | Newly Enabled OK: ${newlyEnabledOk} | Failed: ${newlyEnabledFailed}`,
        `Patches Validated: ${patchesChecked}`,
        `Errors Found: ${issues.length} | Warnings: ${warnings.length}`,
        "Backup Saved: Yes (click 'Restore Previous Plugins' to revert to your prior state)",
        "",
        "--- ERRORS ---",
        ...(issues.length > 0 ? issues : ["(none — all plugin checks passed!)"]),
        "",
        "--- WARNINGS ---",
        ...(warnings.length > 0 ? warnings : ["(none)"]),
        "",
        ...(failedNames.length > 0 ? [`--- FAILED TO START (${failedNames.length}) ---`, failedNames.sort().join(", "), ""] : []),
        `--- ALREADY ENABLED (${alreadyEnabledNames.length}) ---`,
        alreadyEnabledNames.sort().join(", ") || "(none)",
        "",
        `--- NEWLY ENABLED & TESTED (${newlyEnabledNames.length}) ---`,
        newlyEnabledNames.sort().join(", ") || "(none)",
        "=========================================="
    ];

    return { report: lines.join("\n"), issueCount: issues.length, totalCount, enabledCount };
}

function UpdateLogCard({
    log,
    repo,
    repoPending,
    isExpanded,
    onToggleExpand,
    onClearLog,
}: {
    log: UpdateSession;
    repo: string;
    repoPending: boolean;
    isExpanded: boolean;
    onToggleExpand: () => void;
    onClearLog: (logId: string) => void;
}) {
    const isRepositoryFetch =
        log.type === "repository_fetch" ||
        (log.type === undefined &&
            log.fromHash === log.toHash &&
            log.commits.length === 0);
    const isUpToDate = log.fromHash === log.toHash;

    return (
        <Card className="vc-changelog-log">
            <div className="vc-changelog-log-header" onClick={onToggleExpand}>
                <div className="vc-changelog-log-info">
                    <div className="vc-changelog-log-title">
                        <span>
                            {isRepositoryFetch
                                ? isUpToDate
                                    ? `Repository check: ${log.fromHash.slice(0, 7)} (up to date)`
                                    : `Repository check: ${log.fromHash.slice(0, 7)} → ${log.toHash.slice(0, 7)}`
                                : `Update: ${log.fromHash.slice(0, 7)} → ${log.toHash.slice(0, 7)}`}
                        </span>
                        <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                        <Button
                            size="min"
                            variant="secondary"
                            style={{
                                padding: "4px 6px",
                                opacity: 0.85,
                                cursor: "pointer",
                                display: "flex",
                                alignItems: "center",
                                justifyContent: "center",
                                gap: "4px"
                            }}
                            onClick={e => {
                                e.stopPropagation();
                                copyWithToast(formatUpdateLogForCopy(log, repo), "Log copied to clipboard!");
                            }}
                        >
                            <CopyIcon width={14} height={14} />
                        </Button>
                        <Button
                            size="min"
                            variant="secondary"
                            className="vc-changelog-delete-button"
                            style={{
                                padding: "4px",
                                color: "var(--status-danger)",
                                opacity: 0.6,
                                cursor: "pointer",
                                display: "flex",
                                alignItems: "center",
                                justifyContent: "center",
                            }}
                            onClick={e => {
                                e.stopPropagation();
                                onClearLog(log.id);
                            }}
                        >
                            <DeleteIcon width={16} height={16} />
                        </Button>
                        </div>
                    </div>
                    <div className="vc-changelog-log-meta">
                        {formatTimestamp(log.timestamp)}
                        {log.commits.length > 0 &&
                            ` • ${log.commits.length} commits available`}
                        {log.commits.length === 0 && " • No new commits"}
                        {log.newPlugins.length > 0 &&
                            ` • ${log.newPlugins.length} new plugins`}
                        {log.updatedPlugins.length > 0 &&
                            ` • ${log.updatedPlugins.length} updated plugins`}
                        {log.newSettings &&
                            getNewSettingsSize(log.newSettings) > 0 &&
                            ` • ${getNewSettingsEntries(log.newSettings).reduce((sum, [, arr]) => sum + arr.length, 0)} new settings`}
                    </div>
                </div>
                <div
                    className={`vc-changelog-log-toggle ${isExpanded ? "expanded" : ""}`}
                >
                    ▼
                </div>
            </div>

            {isExpanded && (
                <div className="vc-changelog-log-content">
                    {log.newPlugins.length > 0 && (
                        <div className="vc-changelog-log-plugins">
                            <NewPluginsCompact
                                newPlugins={log.newPlugins}
                                maxDisplay={50}
                            />
                        </div>
                    )}

                    {log.updatedPlugins.length > 0 && (
                        <div className="vc-changelog-log-plugins">
                            <Heading className={Margins.bottom8}>
                                Updated Plugins
                            </Heading>
                            <NewPluginsCompact
                                newPlugins={log.updatedPlugins}
                                maxDisplay={50}
                            />
                        </div>
                    )}

                    {log.newSettings &&
                        getNewSettingsSize(log.newSettings) > 0 && (
                            <div className="vc-changelog-log-plugins">
                                <Heading className={Margins.bottom8}>
                                    New Settings
                                </Heading>
                                <div className="vc-changelog-new-plugins-list">
                                    {getNewSettingsEntries(log.newSettings).map(
                                        ([pluginName, settings]) =>
                                            settings.map(setting => (
                                                <span
                                                    key={`${pluginName}-${setting}`}
                                                    className="vc-changelog-new-plugin-tag"
                                                    title={`New setting in ${pluginName}`}
                                                >
                                                    {pluginName}.{setting}
                                                </span>
                                            )),
                                    )}
                                </div>
                            </div>
                        )}

                    {log.commits.length > 0 && (
                        <div className="vc-changelog-log-commits">
                            <div className="vc-changelog-log-commits-list">
                                {log.commits.map(entry => (
                                    <ChangelogCard
                                        key={entry.hash}
                                        entry={entry}
                                        repo={repo}
                                        repoPending={repoPending}
                                    />
                                ))}
                            </div>
                        </div>
                    )}
                </div>
            )}
        </Card>
    );
}

function ChangelogContent() {
    const repo = DARKCORD_REPO_URL;
    const repoErr = null;
    const repoPending = false;
    const [changelog, setChangelog] = React.useState<ChangelogEntry[]>([]);
    const [changelogHistory, setChangelogHistory] =
        React.useState<ChangelogHistory>([]);
    const [newPlugins, setNewPlugins] = React.useState<string[]>([]);
    const [updatedPlugins, setUpdatedPlugins] = React.useState<string[]>([]);
    const [isLoading, setIsLoading] = React.useState(true);
    const [error, setError] = React.useState<string | null>(null);
    const [expandedLogs, setExpandedLogs] = React.useState<Set<string>>(
        new Set(),
    );
    const [showHistory, setShowHistory] = React.useState(false);
    const [recentlyChecked, setRecentlyChecked] = React.useState(false);
    const [diagReport, setDiagReport] = React.useState<string | null>(null);
    const [hasPluginBackup, setHasPluginBackup] = React.useState<boolean>(() => Boolean(localStorage.getItem(PLUGIN_TEST_BACKUP_KEY)));
    const [runningPluginTest, setRunningPluginTest] = React.useState(false);
    const [releaseUpdateMsg, setReleaseUpdateMsg] = React.useState<string | null>(null);
    const [installingRelease, setInstallingRelease] = React.useState(false);

    async function handleRunPluginTest() {
        setRunningPluginTest(true);
        try {
            const result = await runFullPluginEnableAndDiagnostics();
            setHasPluginBackup(true);
            setDiagReport(result.report);
            copyWithToast(
                result.report,
                result.issueCount === 0
                    ? `Enabled & tested ${result.enabledCount}/${result.totalCount} plugins — 0 errors! Report copied.`
                    : `Enabled ${result.enabledCount}/${result.totalCount} plugins (${result.issueCount} issue(s)) — report copied!`
            );
        } finally {
            setRunningPluginTest(false);
        }
    }

    function handleRestorePlugins() {
        try {
            const res = restorePluginsFromBackup();
            setHasPluginBackup(false);
            try {
                Toasts.show({
                    message: res.errors.length === 0
                        ? `Restored ${res.restored} plugins (${res.disabledRestored} off, ${res.enabledRestored} on). Reloading to apply cleanly...`
                        : `Restored ${res.restored} plugins with ${res.errors.length} error(s). Reloading...`,
                    id: Toasts.genId(),
                    type: res.errors.length === 0 ? Toasts.Type.SUCCESS : Toasts.Type.FAILURE,
                    options: { position: Toasts.Position.BOTTOM }
                });
            } catch { }
            if (res.restored > 0) {
                setTimeout(() => {
                    try { window.location.reload(); } catch { }
                }, 700);
            }
        } catch (e: any) {
            try {
                Toasts.show({
                    message: `Restore failed: ${e?.message || e}`,
                    id: Toasts.genId(),
                    type: Toasts.Type.FAILURE,
                    options: { position: Toasts.Position.BOTTOM }
                });
            } catch { }
        }
    }

    async function handleCheckReleaseAndInstall(autoInstall = false) {
        try {
            const hasRelease = await checkReleaseUpdates();
            if (hasRelease) {
                const msg = updaterChanges?.[0]?.message || "New Darkcord release available!";
                setReleaseUpdateMsg(msg);
                if (autoInstall) {
                    setInstallingRelease(true);
                    await downloadUpdate();
                    await rebuildUpdate();
                    Toasts.show({
                        message: "Update installed! Restarting Darkcord...",
                        id: Toasts.genId(),
                        type: Toasts.Type.SUCCESS,
                        options: { position: Toasts.Position.BOTTOM }
                    });
                    setTimeout(() => relaunch(), 1200);
                }
            } else {
                setReleaseUpdateMsg(null);
            }
        } catch (err) {
            UpdateLogger.error("Release check failed:", err);
        } finally {
            setInstallingRelease(false);
        }
    }

    React.useEffect(() => {
        const init = async () => {
            try {
                await initializeChangelog();
                await loadChangelogHistory();
            } catch (err) {
                console.error("Failed to initialize changelog:", err);
            }
        };
        init();
    }, []);

    React.useEffect(() => {
        if (repoErr) {
            UpdateLogger.error("Failed to retrieve repo", repoErr);
            setError("Failed to retrieve repository information");
        }
    }, [repoErr]);

    const loadChangelogHistory = React.useCallback(async () => {
        try {
            const history = await getChangelogHistory();
            setChangelogHistory(history);
        } catch (err) {
            console.error("Failed to load changelog history:", err);
        }
    }, []);

    const loadNewPlugins = React.useCallback(async () => {
        try {
            const newPlgs = await getNewPlugins();
            const updatedPlgs = await getUpdatedPlugins();
            setNewPlugins(newPlgs);
            setUpdatedPlugins(updatedPlgs);
        } catch (err) {
            console.error("Failed to load new plugins:", err);
        }
    }, []);

    const ensureLocalUpdateLogged = React.useCallback(async () => {
        if (repoPending || repoErr) return false;
        const repoUrl = repo;
        if (!repoUrl) return false;

        try {
            const commits = await getCommitsSinceLastSeen(repoUrl);
            if (commits.length === 0) return false;

            const newPlgs = await getNewPlugins();
            const updatedPlgs = await getUpdatedPlugins();
            const newSettings = await getNewSettings();

            await saveUpdateSession(commits, newPlgs, updatedPlgs, newSettings);

            setChangelog(commits);
            setNewPlugins(newPlgs);
            setUpdatedPlugins(updatedPlgs);
            await loadChangelogHistory();
            return true;
        } catch (err) {
            console.error("Failed to log local update:", err);
            return false;
        }
    }, [repo, repoErr, repoPending, loadChangelogHistory]);

    // check if the repository was recently refreshed
    React.useEffect(() => {
        const checkRecentStatus = async () => {
            try {
                const lastRepoCheck = await getLastRepositoryCheckHash();
                const updates = await VencordNative.updater.getUpdates();

                if (updates.ok) {
                    const currentRepoHash =
                        updates.value.length > 0
                            ? updates.value[0].hash
                            : gitHash;
                    setRecentlyChecked(lastRepoCheck === currentRepoHash);
                }
            } catch (err) {
                // ignore errors (hopefully there are none lol)
                setRecentlyChecked(false);
            }
        };

        if (!repoPending && !repoErr) {
            checkRecentStatus();
        }
    }, [repoPending, repoErr]);

    const fetchChangelog = React.useCallback(async () => {
        if (repoPending || repoErr) return;

        setIsLoading(true);
        setError(null);

        try {
            // check if the repository was recently refreshed and that nothing has changed
            const updates = await VencordNative.updater.getUpdates();
            const lastRepoCheck = await getLastRepositoryCheckHash();
            const currentRepoHash =
                updates.ok && updates.value.length > 0
                    ? updates.value[0].hash
                    : gitHash;

            // If repository state hasn't changed since last check
            if (lastRepoCheck === currentRepoHash) {
                setIsLoading(false);
                setRecentlyChecked(true);
                const logged = await ensureLocalUpdateLogged();
                if (!logged) {
                    setChangelog([]);
                    Toasts.show({
                        message: "Already up to date with repository",
                        id: Toasts.genId(),
                        type: Toasts.Type.MESSAGE,
                        options: {
                            position: Toasts.Position.BOTTOM,
                        },
                    });
                }
                return;
            }

            if (updates.ok && updates.value) {
                if (updates.value.length > 0) {
                    setChangelog(updates.value);

                    const newPlgs = await getNewPlugins();
                    const updatedPlgs = await getUpdatedPlugins();
                    const newSettings = await getNewSettings();
                    setNewPlugins(newPlgs);
                    setUpdatedPlugins(updatedPlgs);

                    await saveUpdateSession(
                        updates.value,
                        newPlgs,
                        updatedPlgs,
                        newSettings,
                        true,
                    );
                    await loadChangelogHistory();
                    setRecentlyChecked(true);

                    Toasts.show({
                        message: `Found ${updates.value.length} commit${updates.value.length === 1 ? "" : "s"} from repository`,
                        id: Toasts.genId(),
                        type: Toasts.Type.SUCCESS,
                        options: {
                            position: Toasts.Position.BOTTOM,
                        },
                    });
                } else {
                    const logged = await ensureLocalUpdateLogged();
                    setRecentlyChecked(true);
                    Toasts.show({
                        message: logged
                            ? "Logged commits from your latest update"
                            : "Repository is up to date with your local copy",
                        id: Toasts.genId(),
                        type: logged ? Toasts.Type.SUCCESS : Toasts.Type.MESSAGE,
                        options: {
                            position: Toasts.Position.BOTTOM,
                        },
                    });
                    if (!logged) {
                        setChangelog([]);
                    }
                }
            } else if (!updates.ok) {
                throw new Error(
                    updates.error?.message || "Failed to fetch from repository",
                );
            }
        } catch (err: any) {
            UpdateLogger.error("Failed to fetch commits from repository", err);
            const errorMessage =
                err?.message ||
                "Failed to connect to repository. Check your internet connection.";
            setError(errorMessage);

            // funny little error toast hopefully doesn't happen!
            Toasts.show({
                message: "Could not fetch commits from repository",
                id: Toasts.genId(),
                type: Toasts.Type.FAILURE,
                options: {
                    position: Toasts.Position.BOTTOM,
                },
            });
        } finally {
            setIsLoading(false);
        }
    }, [repoPending, repoErr, loadNewPlugins, loadChangelogHistory]);

    React.useEffect(() => {
        const loadInitialData = async () => {
            if (!repoPending && !repoErr) {
                await loadNewPlugins();
                const logged = await ensureLocalUpdateLogged();
                if (!logged) {
                    await fetchChangelog();
                } else {
                    setIsLoading(false);
                }
            } else if (!repoPending) {
                // perseverance
                await loadNewPlugins();
                setIsLoading(false);
            }
        };
        loadInitialData();
    }, [
        repoPending,
        repoErr,
        fetchChangelog,
        loadNewPlugins,
        ensureLocalUpdateLogged,
    ]);

    const toggleLogExpanded = (logId: string) => {
        const newExpanded = new Set(expandedLogs);
        if (newExpanded.has(logId)) {
            newExpanded.delete(logId);
        } else {
            newExpanded.add(logId);
        }
        setExpandedLogs(newExpanded);
    };

    const hasCurrentChanges =
        changelog.length > 0 ||
        newPlugins.length > 0 ||
        updatedPlugins.length > 0;

    return (
        <>
            <Heading className={Margins.top16}>{t("Fetch Changes")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Check the repository for new commits, plugin updates, and code changes. This will compare your current version with the latest available and show you what's new.")}
            </Paragraph>

            <div className="vc-changelog-controls">
                <Button
                    size="small"
                    disabled={isLoading || repoPending || !!repoErr}
                    onClick={() => { void fetchChangelog(); void handleCheckReleaseAndInstall(false); }}
                    variant={recentlyChecked ? "positive" : "primary"}
                >
                    {isLoading
                        ? t("Loading...")
                        : recentlyChecked
                            ? t("Repository Up to Date")
                            : t("Fetch from Repository")}
                </Button>

                {changelogHistory.length > 0 && (
                    <>
                        <Button
                            size="small"
                            variant={showHistory ? "primary" : "secondary"}
                            onClick={() => setShowHistory(!showHistory)}
                            style={{ marginLeft: "8px" }}
                        >
                            {showHistory ? t("Hide Logs") : t("Show Logs")}
                        </Button>
                        <Button
                            size="small"
                            variant="dangerPrimary"
                            onClick={() => {
                                Alerts.show({
                                    title: t("Clear All Logs"),
                                    body: t("Are you sure you would like to clear all logs? This can't be undone."),
                                    confirmText: t("Clear All"),
                                    confirmColor: "danger",
                                    cancelText: t("Cancel"),
                                    onConfirm: async () => {
                                        await clearChangelogHistory();
                                        await loadChangelogHistory();
                                        setShowHistory(false);
                                        Toasts.show({
                                            message: t("All logs have been cleared"),
                                            id: Toasts.genId(),
                                            type: Toasts.Type.SUCCESS,
                                            options: {
                                                position: Toasts.Position.BOTTOM,
                                            },
                                        });
                                    },
                                });
                            }}
                            style={{ marginLeft: "8px" }}
                        >
                            {t("Clear All Logs")}
                        </Button>
                    </>
                )}
                <Button
                    size="small"
                    variant="secondary"
                    disabled={runningPluginTest}
                    onClick={handleRunPluginTest}
                    style={{ marginLeft: "8px" }}
                >
                    {runningPluginTest ? "Enabling & Testing..." : "Test All Plugins & Copy Report"}
                </Button>
                <Button
                    size="small"
                    variant={hasPluginBackup ? "primary" : "secondary"}
                    disabled={!hasPluginBackup || runningPluginTest}
                    onClick={handleRestorePlugins}
                    style={{ marginLeft: "8px" }}
                >
                    Restore Previous Plugins
                </Button>
            </div>

            {releaseUpdateMsg && (
                <Card style={{ padding: "12px 16px", marginTop: "12px", borderLeft: "3px solid var(--status-positive)", display: "flex", alignItems: "center", justifyContent: "space-between", gap: "12px" }}>
                    <Paragraph style={{ margin: 0 }}>{releaseUpdateMsg}</Paragraph>
                    <Button
                        size="small"
                        variant="primary"
                        disabled={installingRelease}
                        onClick={() => handleCheckReleaseAndInstall(true)}
                    >
                        {installingRelease ? "Installing..." : "Update Now (Auto-Install)"}
                    </Button>
                </Card>
            )}

            {diagReport && (
                <Card style={{ padding: "12px 14px", marginTop: "12px" }}>
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "8px" }}>
                        <Heading style={{ margin: 0 }}>Full Plugin Diagnostics Log</Heading>
                        <div style={{ display: "flex", gap: "6px" }}>
                            <Button size="small" variant="primary" onClick={() => copyWithToast(diagReport, "Diagnostics report copied!")}>
                                Copy Report
                            </Button>
                            <Button size="small" variant="secondary" onClick={() => setDiagReport(null)}>
                                Hide
                            </Button>
                        </div>
                    </div>
                    <pre style={{
                        margin: 0,
                        maxHeight: "260px",
                        overflow: "auto",
                        fontSize: "11.5px",
                        lineHeight: 1.5,
                        userSelect: "text",
                        whiteSpace: "pre-wrap",
                        wordBreak: "break-word",
                        padding: "10px",
                        borderRadius: "8px",
                        background: "rgba(0, 0, 0, 0.35)"
                    }}>{diagReport}</pre>
                </Card>
            )}

            {error && (
                <ErrorCard style={{ padding: "1em", marginTop: "1em" }}>
                    <Paragraph>{error}</Paragraph>
                    <Paragraph color="text-subtle" style={{ marginTop: "0.5em" }}>
                        {t("Make sure you have an internet connection and try again.")}
                    </Paragraph>
                </ErrorCard>
            )}

            <Divider className={Margins.top20} />

            <Heading className={Margins.top20}>{t("Repository")}</Heading>
            <Paragraph className={Margins.bottom8}>
                {t("This is the GitHub repository where Darkcord fetches updates from.")}
            </Paragraph>
            <Paragraph color="text-subtle">
                {repoPending ? (
                    repo
                ) : repoErr ? (
                    "Failed to retrieve - check console"
                ) : (
                    <Link href={repo}>
                        {repo.split("/").slice(-2).join("/")}
                    </Link>
                )}
                {" "}(<HashLink repo={repo} hash={gitHash} disabled={repoPending} />)
            </Paragraph>

            {hasCurrentChanges && (
                <>
                    <Divider className={Margins.top20} />

                    <Heading className={Margins.top20}>{t("Recent Changes")}</Heading>
                    <Paragraph className={Margins.bottom16}>
                        {t("These are the new commits and plugin updates since your last version. You can see what features were added, bugs were fixed, and which plugins received updates.")}
                    </Paragraph>

                    {newPlugins.length > 0 && (
                        <div className={Margins.bottom16}>
                            <NewPluginsSection
                                newPlugins={newPlugins}
                                onPluginToggle={() => { }}
                            />
                        </div>
                    )}

                    {updatedPlugins.length > 0 && (
                        <div className={Margins.bottom16}>
                            <Heading className={Margins.bottom8}>
                                Updated Plugins ({updatedPlugins.length})
                            </Heading>
                            <NewPluginsCompact newPlugins={updatedPlugins} />
                        </div>
                    )}

                    {changelog.length > 0 && (
                        <div>
                            <Heading className={Margins.bottom8}>
                                Code Changes ({changelog.length} {changelog.length === 1 ? "commit" : "commits"})
                            </Heading>
                            <div className="vc-changelog-commits-list">
                                {changelog.map(entry => (
                                    <ChangelogCard
                                        key={entry.hash}
                                        entry={entry}
                                        repo={repo}
                                        repoPending={repoPending}
                                    />
                                ))}
                            </div>
                        </div>
                    )}
                </>
            )}

            {!hasCurrentChanges && !isLoading && !error && (
                <>
                    <Divider className={Margins.top20} />
                    <Heading className={Margins.top20}>{t("Recent Changes")}</Heading>
                    <Paragraph color="text-subtle">
                        {t("No commits available ahead of your current version. Click \"Fetch from Repository\" to check for new changes.")}
                    </Paragraph>
                </>
            )}

            {showHistory && changelogHistory.length > 0 && (
                <>
                    <Divider className={Margins.top20} />

                    <Heading className={Margins.top20}>
                        {t("Update Logs")} ({changelogHistory.length} {changelogHistory.length === 1 ? t("log") : t("logs")})
                    </Heading>
                    <Paragraph className={Margins.bottom16}>
                        {t("A history of your previous update sessions with their commit history and plugin changes. Click on a log to expand it and see the details.")}
                    </Paragraph>

                    <div className="vc-changelog-history-list">
                        {changelogHistory.map(log => (
                            <UpdateLogCard
                                key={log.id}
                                log={log}
                                repo={repo}
                                repoPending={repoPending}
                                isExpanded={expandedLogs.has(log.id)}
                                onToggleExpand={() => toggleLogExpanded(log.id)}
                                onClearLog={logId => {
                                    Alerts.show({
                                        title: "Clear Log",
                                        body: "Are you sure you would like to clear this log? This can't be undone.",
                                        confirmText: "Clear Log",
                                        confirmColor: "danger",
                                        cancelText: "Cancel",
                                        onConfirm: async () => {
                                            await clearIndividualLog(logId);
                                            await loadChangelogHistory();
                                            setExpandedLogs(
                                                new Set(
                                                    Array.from(expandedLogs).filter(id => id !== logId),
                                                ),
                                            );
                                            Toasts.show({
                                                message: "Log has been cleared",
                                                id: Toasts.genId(),
                                                type: Toasts.Type.SUCCESS,
                                                options: {
                                                    position: Toasts.Position.BOTTOM,
                                                },
                                            });
                                        },
                                    });
                                }}
                            />
                        ))}
                    </div>
                </>
            )}
        </>
    );
}

function ChangelogTab() {
    return (
        <SettingsTab>
            <ChangelogContent />
        </SettingsTab>
    );
}

export default wrapTab(ChangelogTab, "Changelog");
