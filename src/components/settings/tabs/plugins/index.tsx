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

import "./styles.css";

import * as DataStore from "@api/DataStore";
import { isPluginEnabled, startPlugin, stopPlugin } from "@api/PluginManager";
import { Settings, useSettings } from "@api/Settings";
import { Button } from "@components/Button";
import { Card } from "@components/Card";
import { Notice } from "@components/Notice";
import { Divider } from "@components/Divider";
import ErrorBoundary from "@components/ErrorBoundary";
import { HeadingTertiary } from "@components/Heading";
import { Paragraph } from "@components/Paragraph";
import { SettingsTab } from "@components/settings";
import { debounce } from "@shared/debounce";
import { ChangeList } from "@utils/ChangeList";
import { classNameFactory } from "@utils/css";
import { isTruthy } from "@utils/guards";
import { Logger } from "@utils/Logger";
import { Margins } from "@utils/margins";
import { classes } from "@utils/misc";
import { relaunch, showItemInFolder } from "@utils/native";
import { useAwaiter } from "@utils/react";
import { Alerts, lodash, Parser, React, Select as DiscordSelect, TextInput, Toasts, Tooltip, useCallback, useMemo, useState } from "@webpack/common";
import { SafeSearchableSelect } from "@components/SafeSearchableSelect";
import { JSX } from "react";
import { t } from "@api/i18n";

import Plugins, { ExcludedPlugins, PluginMeta } from "~plugins";

import { PluginCard } from "./PluginCard";
import { openPluginModal, openResetDefaultsModal, openWarningModal } from "./PluginModal";
import { StockPluginsCard } from "./PluginStatCards";
import { TUTORIAL_PLUGIN_NAMES } from "./tutorialList";
import { UIElementsButton } from "./UIElements";

const DARKCORD_TAB_ICON = "data:image/png;base64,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";
const VENCORD_EQUICORD_TAB_ICON = "data:image/png;base64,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";
const UserPlugins_TAB_ICON = "data:image/png;base64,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";

function DarkcordTabIcon() {
    return <img src={DARKCORD_TAB_ICON} alt="Plugins" style={{ width: 18, height: 18, borderRadius: 4 }} />;
}

function VencordEquicordTabIcon() {
    return <img src={VENCORD_EQUICORD_TAB_ICON} alt="Vencord & Equicord" style={{ width: 18, height: 18, borderRadius: 4 }} />;
}

function UserPluginsTabIcon() {
    return <img src={UserPlugins_TAB_ICON} alt="Plugins" style={{ width: 18, height: 18, borderRadius: 4 }} />;
}

const makeCategoryOptions = (othersCount?: number) => [
    { label: "Vencord & Equicord", value: SearchStatus.OTHERS },
    { label: "Plugins", value: SearchStatus.DARKCORD },
    { label: t("User Plugins"), value: SearchStatus.USER_PLUGINS },
    { label: t("Community Plugins"), value: "community", disabled: true }
];
export const cl = classNameFactory("vc-plugins-");
export const logger = new Logger("PluginSettings", "#a6d189");

function showErrorToast(message: string) {
    Toasts.show({
        message,
        type: Toasts.Type.FAILURE,
        id: Toasts.genId(),
        options: {
            position: Toasts.Position.BOTTOM
        }
    });
}

function ReloadRequiredCard({ required, enabledPlugins, openWarningModal, resetCheckAndDo, applyDefaultConfigCheckAndDo }) {
    return (
        <Card className={classes(cl("info-card"), required && "vc-warning-card")}>
            {required ? (
                <>
                    <HeadingTertiary>{t("Restart required!")}</HeadingTertiary>
                    <Paragraph className={cl("dep-text")}>
                        {t("Restart now to apply new plugins and their settings")}
                    </Paragraph>
                    <Button variant="primary" className={cl("restart-button")} onClick={() => relaunch()}>
                        {t("Restart")}
                    </Button>
                </>
            ) : (
                <>
                    <HeadingTertiary>{t("Plugin Management")}</HeadingTertiary>
                    <Paragraph>{t("Press the cog wheel or info icon to get more info on a plugin")}</Paragraph>
                    <Paragraph>{t("Plugins with a cog wheel have settings you can modify!")}</Paragraph>
                </>
            )}
            <div style={{ display: "flex", gap: "8px" }}>
                {enabledPlugins.length > 0 && !required && (
                    <Button
                        variant="secondary"
                        size="small"
                        className={"vc-plugins-disable-warning vc-modal-align-reset"}
                        onClick={() => {
                            return openWarningModal(null, undefined, false, enabledPlugins.length, resetCheckAndDo);
                        }}
                    >
                        {t("Disable All Plugins")}
                    </Button>
                )}
                {!required && (
                    <Button
                        variant="secondary"
                        size="small"
                        className={"vc-plugins-disable-warning vc-modal-align-reset"}
                        onClick={() => {
                            return openResetDefaultsModal(applyDefaultConfigCheckAndDo);
                        }}
                    >
                        {t("Apply Default Config")}
                    </Button>
                )}
            </div>
        </Card>
    );
}

export const ExcludedReasons: Record<"web" | "discordDesktop" | "vesktop" | "equibop" | "desktop" | "dev", string> = {
    desktop: "Discord Desktop app or Vesktop/Equibop",
    discordDesktop: "Discord Desktop app",
    vesktop: "Vesktop/Equibop apps",
    equibop: "Vesktop/Equibop apps",
    web: "Vesktop/Equibop apps & Discord web",
    dev: "Developer version"
};

function ExcludedPluginsList({ search }: { search: string; }) {
    const matchingExcludedPlugins = search
        ? Object.entries(ExcludedPlugins)
            .filter(([name]) => name.toLowerCase().includes(search))
        : [];

    return (
        <Paragraph className={Margins.top16}>
            {matchingExcludedPlugins.length
                ? <>
                    <Paragraph>{t("Are you looking for:")}</Paragraph>
                    <ul>
                        {matchingExcludedPlugins.map(([name, reason]) => (
                            <li key={name}>
                                <b>{name}</b>: Only available on the {ExcludedReasons[reason]}
                            </li>
                        ))}
                    </ul>
                </>
                : t("No plugins meet the search criteria.")
            }
        </Paragraph>
    );
}

import { SearchStatus, TUTORIAL_CACHE } from "./components/Common";

// Fallback select natif si le composant Discord n'est pas trouvé
function NativeSelect({ options, select, isSelected }: any) {
    const currentVal = options.find((o: any) => isSelected(o.value))?.value ?? options.find((o: any) => o.default)?.value ?? options[0]?.value;
    return (
        <select
            style={{
                background: "var(--background-secondary)",
                color: "var(--text-normal)",
                border: "1px solid var(--background-modifier-accent)",
                borderRadius: 4,
                padding: "6px 10px",
                fontSize: 14,
                cursor: "pointer",
                outline: "none",
            }}
            value={currentVal}
            onChange={e => select(Number(e.target.value))}
        >
            {options.map((o: any) => (
                <option key={o.value} value={o.value}>{o.label}</option>
            ))}
        </select>
    );
}

const Select = DiscordSelect || NativeSelect;
interface PluginSettingsProps {
    premiumOnly?: boolean;
}

export default function PluginSettings({ premiumOnly = false }: PluginSettingsProps) {
    const settings = useSettings();
    const changes = React.useMemo(() => new ChangeList<string>(), []);

    // Expand Discord's content column to fill the full available width
    React.useEffect(() => {
        const col = document.querySelector<HTMLElement>('[class*="contentColumn"]');
        if (!col) return;
        const prevPaddingLeft = col.style.paddingLeft;
        const prevPaddingRight = col.style.paddingRight;
        const prevMaxWidth = col.style.maxWidth;
        col.style.paddingLeft = "16px";
        col.style.paddingRight = "16px";
        col.style.maxWidth = "none";
        return () => {
            col.style.paddingLeft = prevPaddingLeft;
            col.style.paddingRight = prevPaddingRight;
            col.style.maxWidth = prevMaxWidth;
        };
    }, []);

    // Static list — no fetch, no CORS issues.
    // Also populate TUTORIAL_CACHE so the SearchStatus.TUTORIAL filter works.
    const tutorialPlugins = useMemo(() => {
        for (const name of Object.values(Plugins).map(p => p.name).filter(Boolean)) {
            TUTORIAL_CACHE.set(name, TUTORIAL_PLUGIN_NAMES.has(name));
        }
        return TUTORIAL_PLUGIN_NAMES;
    }, []);

    React.useEffect(() => {
        return () => {
            if (!changes.hasChanges) return;

            const allChanges = [...changes.getChanges()];
            const pluginNames = [...new Set(allChanges.map(s => s.split(":")[0]))];
            const maxDisplay = 15;
            const displayed = pluginNames.slice(0, maxDisplay);
            const remainingCount = pluginNames.length - displayed.length;

            Alerts.show({
                title: "Restart required",
                body: (
                    <div>
                        {displayed.map((s, i) => (
                            <span key={i}>
                                {i > 0 && ", "}
                                {Parser.parse("`" + s + "`")}
                            </span>
                        ))}
                        {remainingCount > 0 && <span> and {remainingCount} more</span>}
                    </div>
                ),
                confirmText: "Restart now",
                cancelText: "Later!",
                onConfirm: () => relaunch()
            });
        };
    }, []);

    const depMap = useMemo(() => {
        const o = {} as Record<string, string[]>;
        for (const plugin in Plugins) {
            const deps = Plugins[plugin].dependencies;
            if (deps) {
                for (const dep of deps) {
                    o[dep] ??= [];
                    o[dep].push(plugin);
                }
            }
        }
        return o;
    }, []);

    const sortedPlugins = useMemo(() => Object.values(Plugins)
        .filter(p => typeof p.name === "string")
        .sort((a, b) => (a.name ?? "").localeCompare(b.name ?? "")), []);

    const hasUserPlugins = useMemo(() => !IS_STANDALONE && Object.values(PluginMeta).some(m => m.userPlugin), []);

    const [searchValue, setSearchValue] = useState({ value: "", status: SearchStatus.DARKCORD });
    const [searchInput, setSearchInput] = useState("");

    const debouncedSetSearch = useMemo(
        () => debounce((query: string) => setSearchValue(prev => ({ ...prev, value: query })), 150),
        []
    );

    const search = searchValue.value.toLowerCase();
    const onSearch = useCallback((query: string) => {
        setSearchInput(query);
        debouncedSetSearch(query);
    }, [debouncedSetSearch]);

    const BATCH_SIZE = 40;
    const [visibleCount, setVisibleCount] = React.useState(BATCH_SIZE);

    const observer = React.useRef<IntersectionObserver>();
    const sentinelRef = React.useCallback((node: HTMLDivElement | null) => {
        if (observer.current) observer.current.disconnect();
        if (node) {
            observer.current = new IntersectionObserver(
                entries => {
                    if (entries[0].isIntersecting) {
                        const total = allDataLengthRef.current;
                        React.startTransition(() => {
                            setVisibleCount(v => Math.min(v + BATCH_SIZE, total));
                        });
                    }
                },
                { rootMargin: "400px" } // trigger loading before it comes into view
            );
            observer.current.observe(node);
        }
    }, []);

    const onStatusChange = useCallback((status: SearchStatus) => {
        setVisibleCount(BATCH_SIZE);
        React.startTransition(() => {
            setSearchValue(prev => ({ ...prev, status }));
        });
    }, []);

    const pluginFilter = useCallback((plugin: typeof Plugins[keyof typeof Plugins], newPluginsSet: Set<string> | null) => {
        // Filter by premium status first
        const isPremiumPlugin = !!plugin.premium;
        if (premiumOnly) {
            if (!isPremiumPlugin) return false;
        } else {
            if (isPremiumPlugin) return false;
        }

        const { status } = searchValue;
        const enabled = isPluginEnabled(plugin.name);

        const pluginMeta = PluginMeta[plugin.name];

        switch (status) {
            case SearchStatus.DISABLED:
                if (enabled) return false;
                break;
            case SearchStatus.ENABLED:
                if (!enabled) return false;
                break;
            case SearchStatus.DARKCORD:
                if (!pluginMeta?.folderName?.startsWith("src/darkcordplugins/")) return false;
                break;
            case SearchStatus.OTHERS:
                if (pluginMeta?.folderName?.startsWith("src/darkcordplugins/") || pluginMeta?.folderName?.startsWith("src/plugins/_")) return false;
                if (!pluginMeta?.folderName?.startsWith("src/plugins/")) return false;
                break;
            case SearchStatus.VENCORD:
                if (!pluginMeta?.folderName?.startsWith("src/plugins/")) return false;
                break;
            case SearchStatus.NEW:
                if (!newPluginsSet?.has(plugin.name)) return false;
                break;
            case SearchStatus.USER_PLUGINS:
                if (!pluginMeta?.userPlugin) return false;
                break;
            case SearchStatus.API_PLUGINS:
                if (!plugin.name.endsWith("API")) return false;
                break;
            case SearchStatus.TUTORIAL:
                if (!TUTORIAL_CACHE.get(plugin.name)) return false;
                break;
        }

        if (!search.length) return true;

        const isDarkcordPartner = (
            plugin.name === "DynamicIslande" ||
            plugin.name === "StereoInstaller" ||
            plugin.name === "ClientDiagnostics" ||
            plugin.name === "SecureBookmarks" ||
            plugin.name === "StatusCycler" ||
            plugin.name === "MutualScanner"
        );

        if ((search.includes("darkcord") || search.includes("night")) && isDarkcordPartner) {
            return true;
        }

        return (
            plugin.name.toLowerCase().includes(search.replace(/\s+/g, "")) ||
            plugin.description.toLowerCase().includes(search) ||
            plugin.tags?.some(t => t.toLowerCase().includes(search))
        );
    }, [searchValue, search]);

    const [newPluginsSet] = useAwaiter(() => DataStore.get("Vencord_existingPlugins").then((cachedPlugins: Record<string, number> | undefined) => {
        const now = Date.now() / 1000;
        const existingTimestamps: Record<string, number> = {};
        const sortedPluginNames = Object.values(sortedPlugins).map(plugin => plugin.name);

        const newPlugins: string[] = [];
        for (const { name: p } of sortedPlugins) {
            const time = existingTimestamps[p] = cachedPlugins?.[p] ?? now;
            if ((time + 60 * 60 * 24 * 2) > now) {
                newPlugins.push(p);
            }
        }
        DataStore.set("Vencord_existingPlugins", existingTimestamps);

        return lodash.isEqual(newPlugins, sortedPluginNames) ? null : new Set(newPlugins);
    }));

    const handleRestartNeeded = useCallback((name: string, key: string) => changes.handleChange(`${name}:${key}`), [changes]);

    // Only filter/categorize plugin DATA here — no JSX created yet
        const { darkcordData, othersData, requiredData } = useMemo(() => {
        const darkcordData: typeof sortedPlugins = [];
        const othersData: typeof sortedPlugins = [];
        const requiredData: typeof sortedPlugins = [];

        const showApi = searchValue.status === SearchStatus.API_PLUGINS;
        for (const p of sortedPlugins) {
            if (p.hidden || (!p.settings?.def && p.name.endsWith("API") && !showApi))
                continue;

            if (!pluginFilter(p, newPluginsSet)) continue;

            const isRequired = p.required || p.isDependency || depMap[p.name]?.some(d => isPluginEnabled(d));

            if (isRequired) {
                requiredData.push(p);
            } else {
                const folderName = PluginMeta[p.name]?.folderName ?? "";
                if (folderName.startsWith("src/darkcordplugins/")) {
                    darkcordData.push(p);
                } else {
                    othersData.push(p);
                }
            }
        }
        return { darkcordData, othersData, requiredData };
    }, [sortedPlugins, searchValue, newPluginsSet, depMap, pluginFilter]);

    const allDataLength = darkcordData.length + othersData.length;
    const hasMore = visibleCount < allDataLength;

    // Store allDataLength in a ref so the observer callback always sees the latest value
    // without needing it as a dependency (which would cause reconnect loops).
    const allDataLengthRef = React.useRef(allDataLength);
    allDataLengthRef.current = allDataLength;

    // Sentinel ref and observer are now defined using a callback ref above.

    function resetCheckAndDo() {
        let restartNeeded = false;

        for (const plugin of enabledPlugins) {
            const pluginSettings = settings.plugins[plugin];

            if (Plugins[plugin].patches?.length) {
                pluginSettings.enabled = false;
                changes.handleChange(plugin);
                restartNeeded = true;
                continue;
            }

            const result = stopPlugin(Plugins[plugin]);

            if (!result) {
                logger.error(`Error while stopping plugin ${plugin}`);
                showErrorToast(`Error while stopping plugin ${plugin}`);
                continue;
            }

            pluginSettings.enabled = false;
        }

        if (restartNeeded) {
            Alerts.show({
                title: "Restart Required",
                body: (
                    <>
                        <p style={{ textAlign: "center" }}>Some plugins require a restart to fully disable.</p>
                        <p style={{ textAlign: "center" }}>Would you like to restart now?</p>
                    </>
                ),
                confirmText: "Restart Now",
                cancelText: "Later",
                onConfirm: () => relaunch()
            });
        }
    }

    function applyDefaultConfigCheckAndDo() {
        try {
            let restartNeeded = false;
            let modifiedCount = 0;

            for (const pluginName in Plugins) {
                const plugin = Plugins[pluginName];

                // Les plugins APIs ne peuvent pas être configurés directement
                if (pluginName.endsWith("API")) continue;

                const shouldBeEnabled = Boolean(plugin.required) || Boolean(plugin.enabledByDefault);
                const currentlyEnabled = isPluginEnabled(pluginName);

                if (currentlyEnabled !== shouldBeEnabled) {
                    const pluginSettings = settings.plugins[pluginName];

                    if (plugin.patches?.length) {
                        pluginSettings.enabled = shouldBeEnabled;
                        changes.handleChange(pluginName);
                        restartNeeded = true;
                        modifiedCount++;
                        continue;
                    }

                    if (shouldBeEnabled) {
                        const result = startPlugin(plugin);
                        if (!result) {
                            logger.error(`Error while starting plugin ${pluginName}`);
                            showErrorToast(`Error while starting plugin ${pluginName}`);
                        } else {
                            pluginSettings.enabled = true;
                            modifiedCount++;
                        }
                    } else {
                        const result = stopPlugin(plugin);
                        if (!result) {
                            logger.error(`Error while stopping plugin ${pluginName}`);
                            showErrorToast(`Error while stopping plugin ${pluginName}`);
                        } else {
                            pluginSettings.enabled = false;
                            modifiedCount++;
                        }
                    }
                }
            }

            if (restartNeeded) {
                Alerts.show({
                    title: "Restart Required",
                    body: (
                        <>
                            <p style={{ textAlign: "center" }}>Some plugins require a restart to apply their default configuration.</p>
                            <p style={{ textAlign: "center" }}>Would you like to restart now?</p>
                        </>
                    ),
                    confirmText: "Restart Now",
                    cancelText: "Later",
                    onConfirm: () => relaunch()
                });
            } else {
                Toasts.show({
                    message: `Default config applied. ${modifiedCount} plugin(s) modified.`,
                    type: Toasts.Type.SUCCESS,
                    id: Toasts.genId(),
                    options: { position: Toasts.Position.BOTTOM }
                });
            }
        } catch (err: any) {
            Toasts.show({
                message: `Failed: ${err?.message ?? err}`,
                type: Toasts.Type.FAILURE,
                id: Toasts.genId(),
                options: { position: Toasts.Position.BOTTOM }
            });
            logger.error("Apply Default Config crashed:", err);
        }
    }

    // Code directly taken from supportHelper.tsx
    const { totalStockPlugins, totalUserPlugins, enabledStockPlugins, enabledUserPlugins, enabledPlugins } = useMemo(() => {
        const isApiPlugin = (plugin: string) => plugin.endsWith("API") || Plugins[plugin].required;

        const totalPlugins = Object.keys(Plugins).filter(p => !isApiPlugin(p));
        const enabledPlugins = Object.keys(Plugins).filter(p => isPluginEnabled(p) && !isApiPlugin(p));

        const totalStockPlugins = totalPlugins.filter(p => !PluginMeta[p].userPlugin && !Plugins[p].hidden).length;
        const totalUserPlugins = totalPlugins.filter(p => PluginMeta[p].userPlugin).length;
        const enabledStockPlugins = enabledPlugins.filter(p => !PluginMeta[p].userPlugin).length;
        const enabledUserPlugins = enabledPlugins.filter(p => PluginMeta[p].userPlugin).length;
        return { totalStockPlugins, totalUserPlugins, enabledStockPlugins, enabledUserPlugins, enabledPlugins };
    }, [settings.plugins]);

    // Slice DATA first, then create JSX only for visible items
    const darkcordVisibleData = darkcordData.slice(0, Math.min(visibleCount, darkcordData.length));
    const othersVisibleData = othersData.slice(0, Math.max(0, visibleCount - darkcordData.length));

    const makeCard = (p: typeof sortedPlugins[number]) => (
        <ErrorBoundary fallback={<div style={{ color: "red", padding: 8 }}>Failed to render {p.name}.</div>} key={p.name}>
            <PluginCard
                onRestartNeeded={handleRestartNeeded}
                disabled={false}
                plugin={p}
                isNew={newPluginsSet?.has(p.name)}
                hasTutorial={tutorialPlugins.has(p.name)}
            />
        </ErrorBoundary>
    );

    const makeRequiredCard = (p: typeof sortedPlugins[number]) => {
        const tooltipText = p.required || !depMap[p.name]
            ? "This plugin is required for DARKCORD to function."
            : <PluginDependencyList deps={depMap[p.name]?.filter(d => isPluginEnabled(d))} />;
        return (
            <ErrorBoundary fallback={<div style={{ color: "red", padding: 8 }}>Failed to render {p.name}.</div>} key={p.name}>
                <Tooltip text={tooltipText}>
                    {({ onMouseLeave, onMouseEnter }) => (
                        <PluginCard
                            onMouseLeave={onMouseLeave}
                            onMouseEnter={onMouseEnter}
                            onRestartNeeded={handleRestartNeeded}
                            disabled={true}
                            plugin={p}
                            hasTutorial={tutorialPlugins.has(p.name)}
                        />
                    )}
                </Tooltip>
            </ErrorBoundary>
        );
    };

    const darkcordPlugins = darkcordVisibleData.map(makeCard);
    const othersVisible = othersVisibleData.map(makeCard);
    const requiredPlugins = requiredData.map(makeRequiredCard);

    const totalDarkcordPlugins = React.useMemo(() => {
        return Object.values(Plugins).filter(p => PluginMeta[p.name]?.folderName?.startsWith("src/darkcordplugins/")).length;
    }, []);

    const totalOtherPlugins = React.useMemo(() => {
        const isDarkcordPlugin = (p: string) => PluginMeta[p]?.folderName?.startsWith("src/darkcordplugins/");
        const isCorePlugin = (p: string) => PluginMeta[p]?.folderName?.startsWith("src/plugins/_");
        return Object.values(Plugins).filter(p => !isDarkcordPlugin(p.name) && !isCorePlugin(p.name)).length;
    }, []);

    // Category-aware stats for the "ENABLED PLUGINS" card: reflects whichever tab
    // (DARKCORD / OTHERS / all) is currently selected, instead of always being global.
    const categoryStats = useMemo(() => {
        const isApiPlugin = (plugin: string) => plugin.endsWith("API") || Plugins[plugin].required;
        const isDarkcordPlugin = (p: string) => PluginMeta[p]?.folderName?.startsWith("src/darkcordplugins/");
        const isUserPlugin = (p: string) => PluginMeta[p]?.userPlugin === true;

        let plugins = Object.keys(Plugins).filter(p => !isApiPlugin(p) && !Plugins[p].hidden);

        if (searchValue.status === SearchStatus.DARKCORD) {
            plugins = plugins.filter(isDarkcordPlugin);
        } else if (searchValue.status === SearchStatus.OTHERS) {
            plugins = plugins.filter(p => !isDarkcordPlugin(p));
        } else if (searchValue.status === SearchStatus.USER_PLUGINS) {
            plugins = plugins.filter(isUserPlugin);
        }

        const total = plugins.length;
        const enabled = plugins.filter(p => isPluginEnabled(p)).length;
        return { total, enabled };
    }, [settings.plugins, searchValue.status]);

    const percent = categoryStats.total > 0 ? Math.round((categoryStats.enabled / categoryStats.total) * 100) : 0;
    const strokeDashoffset = 62.83 - (62.83 * percent / 100);

    return (
        <SettingsTab>
            <div className="vc-plugins-full-width-container">
                {!premiumOnly && (
                    <div className={cl("ecosystem-banner")}>
                        <div className={cl("ecosystem-banner-text")}>
                            <HeadingTertiary>{t("Plugin Management")}</HeadingTertiary>
                        </div>
                        <div className={cl("ecosystem-banner-buttons")}>
                            <Button
                                variant="secondary"
                                size="small"
                                onClick={() => openWarningModal(null, undefined, false, enabledPlugins.length, resetCheckAndDo)}
                            >
                                {t("Disable All")}
                            </Button>
                            <Button
                                variant="secondary"
                                size="small"
                                onClick={() => openResetDefaultsModal(applyDefaultConfigCheckAndDo)}
                            >
                                {t("Default Config")}
                            </Button>
                        </div>
                    </div>
                )}

                {!premiumOnly && (
                    <div className={cl("stats-banner")}>
                        <div className={cl("stat-item")}>
                            <div className={cl("stat-title")}>{t("TOTAL")}</div>
                            <div className={cl("stat-value")}>{totalStockPlugins + totalUserPlugins}</div>
                        </div>
                        <div className={cl("stat-item")}>
                            <div className={cl("stat-title")}>{t("ENABLED")}</div>
                            <div className={cl("stat-value")}>
                                {categoryStats.enabled} <span className={cl("stat-percent")}>({percent}%)</span>
                                <div className={cl("stat-chart")}>
                                    <svg width="24" height="24" viewBox="0 0 24 24" style={{ transform: "rotate(-90deg)" }}>
                                        <circle cx="12" cy="12" r="10" fill="transparent" stroke="var(--background-modifier-active)" strokeWidth="4" />
                                        <circle cx="12" cy="12" r="10" fill="transparent" stroke="var(--text-link)" strokeWidth="4" strokeDasharray="62.83" strokeDashoffset={strokeDashoffset} style={{ transition: "stroke-dashoffset 0.5s ease" }} />
                                    </svg>
                                </div>
                            </div>
                        </div>
                        <div
                            className={cl("stat-item")}
                            style={searchValue.status === SearchStatus.USER_PLUGINS ? { cursor: "pointer", transition: "0.2s" } : {}}
                            onClick={() => {
                                if (searchValue.status !== SearchStatus.USER_PLUGINS) return;
                                if (typeof (VencordNative.native as any)?.openUserPluginsFolder === "function") {
                                    void (VencordNative.native as any).openUserPluginsFolder();
                                    return;
                                }
                                const native = (window as any).DiscordNative || (window as any).VesktopNative;
                                const home = native?.process?.env?.USERPROFILE || native?.process?.env?.HOME;
                                if (home) {
                                    const isWindows = !!native.process.env.USERPROFILE;
                                    const folderPath = isWindows ? `${home}\\Documents\\Darkcord\\userplugins` : `${home}/Documents/Darkcord/userplugins`;
                                    showItemInFolder(folderPath);
                                }
                            }}
                            title={searchValue.status === SearchStatus.USER_PLUGINS ? "Click to open folder" : ""}
                        >
                            <div className={cl("stat-title")}>
                                {searchValue.status === SearchStatus.USER_PLUGINS ? t("USER PLUGINS") :
                                 searchValue.status === SearchStatus.OTHERS ? t("VENCORD & EQUICORD PLUGINS") :
                                 t("PLUGINS")}
                            </div>
                            <div className={cl("stat-value")}>
                                {searchValue.status === SearchStatus.USER_PLUGINS ? totalUserPlugins :
                                 searchValue.status === SearchStatus.OTHERS ? totalOtherPlugins :
                                 totalDarkcordPlugins}
                            </div>
                        </div>
                    </div>
                )}

                <div className={classes(Margins.bottom20, cl("filter-controls"))}>
                    <ErrorBoundary noop>
                        <TextInput autoFocus value={searchInput} placeholder={t("Find a plugin, tag, or author...")} onChange={onSearch} />
                    </ErrorBoundary>
                    <div className={cl("filter-buttons")} style={{ minWidth: 220 }}>
                        <SafeSearchableSelect
                            options={makeCategoryOptions(totalOtherPlugins)}
                            value={makeCategoryOptions(totalOtherPlugins).find(o => o.value === searchValue.status)?.value ?? SearchStatus.DARKCORD}
                            onChange={(v: any) => {
                                if (v === "community") return;
                                onStatusChange(v);
                            }}
                            closeOnSelect={true}
                            renderOptionPrefix={(o: any) => {
                                if (o?.value === SearchStatus.DARKCORD) return <DarkcordTabIcon />;
                                if (o?.value === SearchStatus.OTHERS) return <VencordEquicordTabIcon />;
                                if (o?.value === SearchStatus.USER_PLUGINS) return <UserPluginsTabIcon />;
                                return null;
                            }}
                        />
                    </div>
                </div>

            {premiumOnly ? (
                <>
                    <HeadingTertiary className={Margins.top20}>Premium Plugins</HeadingTertiary>
                    {darkcordData.length || othersData.length
                        ? (
                            <div className={cl("grid")}>
                                {[...darkcordPlugins, ...othersVisible].length
                                    ? [...darkcordPlugins, ...othersVisible]
                                    : <Paragraph>{t("No plugins meet the search criteria.")}</Paragraph>
                                }
                            </div>
                        )
                        : <ExcludedPluginsList search={search} />
                    }
                </>
            ) : (
                <>
                    {darkcordData.length > 0 && searchValue.status === SearchStatus.DARKCORD && (
                        <div className={cl("grid")}>
                            {darkcordPlugins}
                        </div>
                    )}

                    {othersData.length > 0 && searchValue.status === SearchStatus.OTHERS && (
                        <div className={cl("grid")}>
                            {othersVisible}
                        </div>
                    )}

                    {searchValue.status === SearchStatus.USER_PLUGINS && (
                        <>
                            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 12, marginBottom: 12, padding: "8px 0" }}>
                                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                                    <UserPluginsTabIcon />
                                    <span style={{ color: "var(--header-primary)", fontWeight: 600, fontSize: 14 }}>
                                        {t("User Plugins — from your local folder")}
                                    </span>
                                </div>
                                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                                    <Button
                                        size="small"
                                        variant="secondary"
                                        onClick={() => {
                                            if (typeof (VencordNative.native as any)?.openUserPluginsFolder === "function") {
                                                void (VencordNative.native as any).openUserPluginsFolder();
                                                return;
                                            }
                                            const native = (window as any).DiscordNative || (window as any).VesktopNative;
                                            const home = native?.process?.env?.USERPROFILE || native?.process?.env?.HOME;
                                            if (home) {
                                                const isWindows = !!native.process.env.USERPROFILE;
                                                const folderPath = isWindows ? `${home}\\Documents\\Darkcord\\userplugins` : `${home}/Documents/Darkcord/userplugins`;
                                                showItemInFolder(folderPath);
                                            }
                                        }}
                                    >
                                        {t("Open Folder")}
                                    </Button>
                                    <Button
                                        size="small"
                                        variant="primary"
                                        onClick={() => {
                                            const template = [
                                                'import definePlugin from "@utils/types";',
                                                '',
                                                'export default definePlugin({',
                                                '    name: "MyCustomPlugin",',
                                                '    description: "Describe what your plugin does.",',
                                                '    authors: [{ name: "You", id: 0n }],',
                                                '    start() {',
                                                '        console.log("[MyCustomPlugin] Started!");',
                                                '    },',
                                                '    stop() {',
                                                '        console.log("[MyCustomPlugin] Stopped!");',
                                                '    }',
                                                '});',
                                                ''
                                            ].join("\n");
                                            navigator.clipboard?.writeText(template).catch(() => {});
                                        }}
                                    >
                                        {t("Copy Starter Template")}
                                    </Button>
                                </div>
                            </div>
                            <div style={{
                                background: "rgba(16, 185, 129, 0.08)",
                                border: "1px solid rgba(139, 92, 246, 0.3)",
                                borderRadius: 8,
                                padding: "10px 14px",
                                marginBottom: 16,
                                fontSize: 13,
                                color: "var(--text-normal)",
                                display: "flex",
                                alignItems: "center",
                                gap: 10
                            }}>
                                <div>
                                    {t("Drop any .ts, .tsx, .js, .css file or plugin folder into")} <code>Documents/Darkcord/userplugins/</code> {t("then run install.bat (or add-userplugin.bat) to rebuild.")}
                                </div>
                            </div>
                            {darkcordPlugins.length > 0 || othersVisible.length > 0 ? (
                                <div className={cl("grid")}>
                                    {[...darkcordPlugins, ...othersVisible]}
                                </div>
                            ) : (
                                <div style={{ textAlign: "center", padding: "48px 16px", color: "var(--text-muted)" }}>
                                    <div style={{ fontWeight: 600, fontSize: 15, marginBottom: 8 }}>{t("No user plugins found")}</div>
                                    <div style={{ fontSize: 13 }}>
                                        {t("Click Open Folder above, paste a .tsx/.ts/.css file (or use Copy Starter Template), then rebuild.")}
                                    </div>
                                </div>
                            )}
                        </>
                    )}

                    {(searchValue.status !== SearchStatus.DARKCORD && searchValue.status !== SearchStatus.OTHERS && searchValue.status !== SearchStatus.USER_PLUGINS) && (
                        <div className={cl("grid")}>
                            {darkcordPlugins}
                            {othersVisible}
                        </div>
                    )}

                    {darkcordData.length === 0 && othersData.length === 0 && searchValue.status !== SearchStatus.USER_PLUGINS && (
                        <ExcludedPluginsList search={search} />
                    )}

                    {/* Sentinel: only rendered when there are more items to load */}
                    {hasMore && (
                        <div
                            ref={sentinelRef}
                            style={{ height: 40, display: "flex", alignItems: "center", justifyContent: "center", color: "var(--text-muted)", fontSize: 13 }}
                        >
                            {t("Loading more plugins…")}
                        </div>
                    )}
                </>
            )}

            {!premiumOnly && requiredPlugins.length > 0 && (
                <>
                    <Divider className={Margins.top20} />

                    <HeadingTertiary className={classes(Margins.top20, Margins.bottom8)}>
                        {t("Required Plugins")}
                    </HeadingTertiary>
                    <div className={cl("grid")}>
                        {requiredPlugins.length
                            ? requiredPlugins
                            : <Paragraph>{t("No plugins meet the search criteria.")}</Paragraph>
                        }
                    </div>
                </>
            )}
            </div>
        </SettingsTab>
    );
}

export function PluginDependencyList({ deps }: { deps: string[]; }) {
    return (
        <>
            <Paragraph>{t("This plugin is required by:")}</Paragraph>
            {deps.map((dep: string) => <Paragraph key={dep} className={cl("dep-text")}>{dep}</Paragraph>)}
        </>
    );
}
