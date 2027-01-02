/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 o9
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import "./styles.css";

import { definePluginSettings } from "@api/Settings";
import { EquicordDevs } from "@utils/constants";
import definePlugin, { OptionType } from "@utils/types";

import { FloodPanelButton } from "./components/ChatBarButton";
import { FloodIcon } from "./components/Icons";

const settings = definePluginSettings({
    customMessage: {
        type: OptionType.STRING,
        description: "Custom message template saved for Auto DM.",
        default: ""
    },
    defaultDelay: {
        type: OptionType.SELECT,
        description: "Delay between messages (2s to 30s).",
        options: [
            { label: "2 seconds", value: 2000 },
            { label: "3 seconds", value: 3000 },
            { label: "5 seconds", value: 5000, default: true },
            { label: "8 seconds", value: 8000 },
            { label: "10 seconds", value: 10000 },
            { label: "15 seconds", value: 15000 },
            { label: "20 seconds", value: 20000 },
            { label: "30 seconds", value: 30000 },
        ]
    },
    defaultShuffle: {
        type: OptionType.BOOLEAN,
        description: "Randomize message order by default.",
        default: true
    }
});

export { settings };

export default definePlugin({
    name: "AutoDM",
    enabledByDefault: true,
    description: "Pick and insert a custom saved DM message template. Accessible from the chat bar.",
    authors: [EquicordDevs.nobody],
    settings,

    chatBarButton: {
        icon: FloodIcon,
        render: FloodPanelButton
    },
});
