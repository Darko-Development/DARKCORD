import {
    addBadgeVisibilityListener,
    BadgeSource,
    getOwnHiddenBadgeSources,
    removeBadgeVisibilityListener,
    setOwnHiddenBadgeSources,
} from "@api/BadgeVisibility";
import { useSettings } from "@api/Settings";
import { beginDiscordOAuth, checkOAuthToken, clearToken, getStoredToken, storeToken } from "@api/OAuth2";
import { authorizeCloud, deauthorizeCloud } from "@api/SettingsSync/cloudSetup";
import { deleteCloudSettings, eraseAllCloudData, getCloudSettings, putCloudSettings } from "@api/SettingsSync/cloudSync";

import { Button } from "@components/Button";
import { CheckedTextInput } from "@components/CheckedTextInput";
import { Divider } from "@components/Divider";
import { Flex } from "@components/Flex";
import { FormSwitch } from "@components/FormSwitch";
import { Heading } from "@components/Heading";
import { CloudDownloadIcon, CloudUploadIcon, DeleteIcon } from "@components/Icons";
import { Link } from "@components/Link";
import { Notice } from "@components/Notice";
import { Paragraph } from "@components/Paragraph";
import { SettingsTab, wrapTab } from "@components/settings/tabs/BaseTab";

import { localStorage } from "@utils/localStorage";
import { Margins } from "@utils/margins";
import { openModal } from "@utils/modal";
import { useForceUpdater } from "@utils/react";
import { findComponentByCodeLazy } from "@webpack";
import { Alerts, React, useState, OAuth2AuthorizeModal } from "@webpack/common";
import { SafeSearchableSelect } from "@components/SafeSearchableSelect";
import { t } from "@api/i18n";

const ICON_STYLE: React.CSSProperties = { width: 20, height: 20, borderRadius: 4, verticalAlign: "middle" };
const DARKCORD_ICON_STYLE: React.CSSProperties = { width: 20, height: 20, borderRadius: 4, verticalAlign: "middle" };

const DARKCORD_ICON_DATA_URI = "data:image/png;base64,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"

function DarkcordIcon() {
    return <img src={DARKCORD_ICON_DATA_URI} alt="Darkcord" style={DARKCORD_ICON_STYLE} />;
}

function EquicordIcon() {
    return <img src="https://equicord.org/assets/favicon.png" alt="Equicord" style={ICON_STYLE} />;
}

function VencordIcon() {
    return <img src="https://equicord.org/assets/icons/vencord/icon-light.png" alt="Vencord" style={ICON_STYLE} />;
}

function GlobalBadgesIcon() {
    return <img src="https://equicord.org/assets/icons/misc/userplugin.png" alt="GlobalBadges" style={ICON_STYLE} />;
}

const RefreshIcon = findComponentByCodeLazy("M4 12a8 8 0 0 1 14.93-4H15");
const TrashIcon = findComponentByCodeLazy("2.81h8.36a3");

function validateUrl(url: string) {
    try {
        new URL(url);
        return true;
    } catch {
        return "Invalid URL";
    }
}

const cloudBackendOptions = [
    { label: "Equicord Cloud", value: "https://cloud.equicord.org/" },
    { label: "Vencord Cloud", value: "https://api.vencord.dev/" }
];

const syncDirectionOptions = [
    { label: "Two-way sync (changes go both directions)", value: "both" },
    { label: "This device is the source (upload only)", value: "push" },
    { label: "The cloud is the source (download only)", value: "pull" },
    { label: "Do not sync automatically (manual sync via buttons below only)", value: "manual" }
];

const BADGE_OPTIONS: Array<{ label: string; value: BadgeSource }> = [
    { label: "DARKCORD Badges", value: "darkcord" },
    { label: "Equicord Badges", value: "equicord" },
    { label: "Vencord Badges", value: "vencord" },
    { label: "GlobalBadges", value: "globalbadges" },
];

function renderPrefix(option: { value: BadgeSource }) {
    switch (option.value) {
        case "darkcord": return <DarkcordIcon />;
        case "equicord": return <EquicordIcon />;
        case "vencord": return <VencordIcon />;
        case "globalbadges": return <GlobalBadgesIcon />;
        default: return null;
    }
}

function CustomProfileSyncToggle() {
    const settings = useSettings();
    const [token, setToken] = React.useState<string | null>(null);
    const [checking, setChecking] = React.useState(true);
    const [busy, setBusy] = React.useState(false);

    React.useEffect(() => {
        let isMounted = true;
        getStoredToken().then(async t => {
            if (!isMounted) return;
            if (t) {
                const check = await checkOAuthToken(t);
                if (!isMounted) return;
                if (check?.valid) {
                    setToken(t);
                    settings.syncOwnCustomProfile = true;
                    settings.seeAllCustomProfile = true;
                } else {
                    await clearToken();
                    if (!isMounted) return;
                    settings.syncOwnCustomProfile = false;
                    settings.seeAllCustomProfile = false;
                }
            } else {
                settings.syncOwnCustomProfile = false;
                settings.seeAllCustomProfile = false;
            }
            setChecking(false);
        });
        return () => { isMounted = false; };
    }, []);

    const isEnabled = !!token;

    async function handleToggle(on: boolean) {
        if (busy) return;
        if (on) {
            setBusy(true);
            let oauthData: { url: string; redirectUri: string; scopes: string[]; clientId?: string; } | null = null;
            try {
                oauthData = await beginDiscordOAuth();
            } catch (e) {
                console.error("[CustomProfileSync] Failed to fetch OAuth config:", e);
                setBusy(false);
                return;
            }
            setBusy(false);

            let clientId = oauthData.clientId;
            if (!clientId) {
                try {
                    clientId = new URL(oauthData.url).searchParams.get("client_id") ?? undefined;
                } catch { }
            }
            if (!clientId) return;

            openModal(oauthProps => <OAuth2AuthorizeModal
                {...oauthProps}
                scopes={oauthData!.scopes}
                responseType="code"
                redirectUri={oauthData!.redirectUri}
                permissions={0n}
                clientId={clientId!}
                cancelCompletesFlow={false}
                callback={async ({ location }: any) => {
                    if (!location) return;
                    try {
                        const res = await fetch(location, { headers: { Accept: "application/json" } });
                        const { token: newToken } = await res.json();
                        if (newToken) {
                            await storeToken(newToken);
                            setToken(newToken);
                            settings.syncOwnCustomProfile = true;
                            settings.seeAllCustomProfile = true;
                        }
                    } catch (e) {
                        console.error("[CustomProfileSync] OAuth callback failed:", e);
                    }
                }}
            />);
        } else {
            setBusy(true);
            await clearToken();
            setToken(null);
            settings.syncOwnCustomProfile = false;
            settings.seeAllCustomProfile = false;
            setBusy(false);
        }
    }

    if (checking) return null;

    return (
        <div style={{ marginBottom: 16 }}>
            <FormSwitch
                value={isEnabled}
                onChange={handleToggle}
                title={t("Sync")}
                description={isEnabled
                    ? t("Your custom profile is synced. Other users can see your profile, and you can see theirs.")
                    : t("Enable to share your custom profile with other users and see their profiles.")}
                disabled={busy}
            />

            {isEnabled && (
                <div style={{ marginTop: 4 }}>
                    <a role="button" onClick={async () => {
                        await clearToken();
                        setToken(null);
                        settings.syncOwnCustomProfile = false;
                        settings.seeAllCustomProfile = false;
                    }} style={{ fontSize: 12, color: "var(--text-muted)", cursor: "pointer" }}>
                        {t("Disconnect account")}
                    </a>
                </div>
            )}
        </div>
    );
}

function CloudIntegrationSection() {
    const settings = useSettings(["cloud.authenticated", "cloud.url", "cloud.settingsSync"]);
    const [inputKey, setInputKey] = useState(0);
    const forceUpdate = useForceUpdater();

    const { cloud } = settings;
    const isAuthenticated = cloud.authenticated;
    const syncEnabled = isAuthenticated && cloud.settingsSync;

    async function changeUrl(url: string) {
        cloud.url = url;
        cloud.authenticated = false;

        await deauthorizeCloud();
        await authorizeCloud();

        setInputKey(prev => prev + 1);
    }

    return (
        <>
            <Heading className={Margins.top16}>{t("Cloud Integration")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Cloud integration allows you to sync your settings across multiple devices and Discord installations. Your data is securely stored and can be easily restored at any time.")}
            </Paragraph>

            <Notice.Info className={Margins.bottom16}>
                {t("We use our own Cloud backend with enhanced features.")}
                {" "}
                {t("View our privacy policy to see what we store and how we use your data.")}
            </Notice.Info>

            <FormSwitch
                title={t("Enable Cloud Integration")}
                description={t("Connect to the cloud backend for settings synchronization. This will request authorization if you haven't set up cloud integration yet.")}
                value={isAuthenticated}
                onChange={v => {
                    if (v)
                        authorizeCloud();
                    else
                        cloud.authenticated = v;
                }}
                hideBorder
            />

            <Divider className={Margins.top20} />

            <Heading className={Margins.top20}>{t("Cloud Backend")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Choose which cloud backend to use for storing your settings.")}
            </Paragraph>

            <div className={Margins.bottom8}>
                <SafeSearchableSelect
                    options={cloudBackendOptions}
                    value={cloudBackendOptions.find(o => o.value === cloud.url)?.value}
                    onChange={v => changeUrl(v)}
                    closeOnSelect={true}
                    renderOptionPrefix={o => {
                        if (o?.value?.includes("darkcord")) return <DarkcordIcon />;
                        if (o?.value?.includes("equicord")) return <EquicordIcon />;
                        return <VencordIcon />;
                    }}
                />
            </div>

            <Flex gap="8px" alignItems="center">
                <div style={{ flex: 1 }}>
                    <CheckedTextInput
                        key={"backendUrl-" + inputKey}
                        value={cloud.url}
                        onChange={async v => {
                            cloud.url = v;
                            cloud.authenticated = false;
                            await deauthorizeCloud();
                        }}
                        validate={validateUrl}
                    />
                </div>
                <Button
                    disabled={!isAuthenticated}
                    onClick={async () => {
                        cloud.authenticated = false;
                        await deauthorizeCloud();
                        await authorizeCloud();
                    }}
                >
                    <Flex gap="8px" alignItems="center">
                        <RefreshIcon color="currentColor" />
                        {t("Reauthorize")}
                    </Flex>
                </Button>
            </Flex>

            <Divider className={Margins.top20} />

            <Heading className={Margins.top20}>{t("Settings Sync")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Synchronize your settings to the cloud. This makes it easy to keep your configuration consistent across multiple devices without manual import/export.")}
            </Paragraph>

            <FormSwitch
                title={t("Enable Settings Sync")}
                description={t("When enabled, your settings can be synced to and from the cloud. Use the actions below to manually sync.")}
                value={cloud.settingsSync}
                onChange={v => { cloud.settingsSync = v; }}
                disabled={!isAuthenticated}
                hideBorder
            />

            <Divider className={Margins.top20} />

            <Heading className={Margins.top20}>{t("Sync Rules for This Device")}</Heading>
            <Paragraph className={Margins.bottom16}>
                <span dangerouslySetInnerHTML={{ __html: t("This setting controls how settings move between <strong>this device</strong> and the cloud. You can let changes flow both ways, or choose one place to be the main source of truth.") }} />
            </Paragraph>

            <SafeSearchableSelect
                options={syncDirectionOptions}
                value={localStorage.Vencord_cloudSyncDirection ?? "both"}
                onChange={v => {
                    localStorage.Vencord_cloudSyncDirection = v;
                    forceUpdate();
                }}
                disabled={!syncEnabled}
                closeOnSelect={true}
            />

            <Flex gap="8px" className={Margins.top16}>
                <Button
                    style={{ flex: 1 }}
                    disabled={!syncEnabled}
                    onClick={() => putCloudSettings(true)}
                >
                    <Flex gap="8px" alignItems="center">
                        <CloudUploadIcon />
                        {t("Sync to Cloud")}
                    </Flex>
                </Button>
                <Button
                    style={{ flex: 1 }}
                    disabled={!syncEnabled}
                    onClick={() => getCloudSettings(true, true)}
                >
                    <Flex gap="8px" alignItems="center">
                        <CloudDownloadIcon />
                        {t("Sync from Cloud")}
                    </Flex>
                </Button>
            </Flex>

            {!isAuthenticated && (
                <Notice.Warning className={Margins.top8}>
                    {t("Enable cloud integration above to use settings sync features.")}
                </Notice.Warning>
            )}

            <Divider className={Margins.top20} />

            <Heading className={Margins.top20}>{t("Danger Zone")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Permanently delete all your data from the cloud. This action cannot be undone and will remove all synced settings and any other data stored on the cloud backend.")}
            </Paragraph>

            <Flex gap="8px">
                <Button
                    variant="dangerPrimary"
                    size="medium"
                    disabled={!syncEnabled}
                    onClick={() => deleteCloudSettings()}
                >
                    <Flex gap="8px" alignItems="center">
                        <TrashIcon color="currentColor" />
                        {t("Delete Cloud Settings")}
                    </Flex>
                </Button>
                <Button
                    variant="dangerSecondary"
                    size="medium"
                    disabled={!isAuthenticated}
                    onClick={() => Alerts.show({
                        title: t("Delete Cloud Account"),
                        body: t("Are you sure you want to permanently delete your cloud account and all associated data? This action cannot be undone."),
                        onConfirm: eraseAllCloudData,
                        confirmText: t("Delete Cloud Account"),
                        confirmColor: "vc-cloud-erase-data-danger-btn",
                        cancelText: t("Cancel")
                    })}
                >
                    <Flex gap="8px" alignItems="center">
                        <DeleteIcon />
                        {t("Delete Cloud Account")}
                    </Flex>
                </Button>
            </Flex>
        </>
    );
}

function SyncTab() {
    const [hidden, setHidden] = useState<BadgeSource[]>(getOwnHiddenBadgeSources());
    const [saving, setSaving] = useState(false);

    React.useEffect(() => {
        const listener = () => setHidden([...getOwnHiddenBadgeSources()]);
        addBadgeVisibilityListener(listener);
        return () => removeBadgeVisibilityListener(listener);
    }, []);

    async function onChange(next: BadgeSource[]) {
        setHidden(next);
        setSaving(true);
        try {
            await setOwnHiddenBadgeSources(next);
        } finally {
            setSaving(false);
        }
    }

    return (
        <SettingsTab>
            <CustomProfileSyncToggle />

            <Divider className={Margins.bottom16} />

            <CloudIntegrationSection />

            <Divider className={Margins.bottom16} />

            <Heading className={Margins.top16}>{t("Badges")}</Heading>
            <Paragraph className={Margins.bottom16}>
                {t("Choose which badge sources to hide on your own profile. Selected sources disappear from your profile for everyone — including yourself — wherever it's viewed.")}
            </Paragraph>

            <Notice.Info className={Margins.bottom16}>
                {t("This only affects your own profile. The first time you select a badge to hide, you'll be asked to sign in with Discord so your preference can be shared with others viewing your profile.")}
            </Notice.Info>

            <Divider className={Margins.bottom16} />

            <Heading className={Margins.bottom8} style={{ fontSize: 14 }}>{t("Hidden Badge Sources")}</Heading>
            <div className={Margins.bottom8}>
                <SafeSearchableSelect
                    multi
                    closeOnSelect={false}
                    options={BADGE_OPTIONS}
                    value={hidden}
                    placeholder={t("None hidden")}
                    onChange={onChange}
                    renderOptionPrefix={renderPrefix}
                />
            </div>

            {saving && (
                <Paragraph className={Margins.top8} style={{ color: "var(--text-muted)", fontSize: 12 }}>
                    {t("Saving...")}
                </Paragraph>
            )}
        </SettingsTab>
    );
}

export default wrapTab(SyncTab, "Synchronization");
