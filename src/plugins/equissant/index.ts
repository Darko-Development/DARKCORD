/*
 * Vencord, a Discord client mod
 * Copyright (c) 2025 Vendicated and contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { definePluginSettings } from "@api/Settings";
import { Devs, EquicordDevs } from "@utils/constants";
import definePlugin, { OptionType } from "@utils/types";

let clickCount = 0;
let croissant: HTMLAudioElement | null = null;

function play() {
    const triggerAmount = settings.store.amount;
    clickCount++;

    if (clickCount % triggerAmount === 0) {
        if (croissant) {
            croissant.currentTime = 0;
            croissant.play().catch(() => { });
        }
        clickCount = 0;
    }
}

const settings = definePluginSettings({
    amount: {
        type: OptionType.NUMBER,
        description: "amount of clicks to trigger crossant",
        default: 10,
    }
});

export default definePlugin({
    name: "Equissant",
    description: "Crossant every specified amount of clicks :trolley:",
    tags: ["Fun"],
    authors: [EquicordDevs.SomeAspy, Devs.thororen],
    settings,
    start() {
        croissant = new Audio("https://github.com/Equicord/Equibored/raw/main/sounds/equissant/croissant.mp3");
        croissant.preload = "auto";
        document.addEventListener("click", play);
    },
    stop() {
        if (croissant) {
            croissant.pause();
            croissant.src = "";
            croissant = null;
        }
        document.removeEventListener("click", play);
    }
});
