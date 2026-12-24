/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2026 Darko
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { definePluginSettings } from "@api/Settings";
import definePlugin, { OptionType } from "@utils/types";

const UNMIRROR_STYLE_ID = "darkos-qol-unmirror-camera";

const UNMIRROR_CSS = `
/* Fallback CSS for any remaining mirrored self-camera elements */
video[class*="mirror_"],
video[class*="mirror-"],
[class*="cameraPreview"] video {
    transform: scaleX(1) !important;
    scale: 1 1 !important;
}
`;

function applyUnmirrorCss(enabled: boolean) {
    const existing = document.getElementById(UNMIRROR_STYLE_ID);
    if (enabled) {
        if (!existing) {
            const style = document.createElement("style");
            style.id = UNMIRROR_STYLE_ID;
            style.textContent = UNMIRROR_CSS;
            document.head.appendChild(style);
        }
    } else if (existing) {
        existing.remove();
    }
}

const settings = definePluginSettings({
    unmirrorSelfCamera: {
        type: OptionType.BOOLEAN,
        description: "Flip your own camera preview so you see yourself the same way other users see you.",
        default: true,
        restartNeeded: true,
        onChange: (value: boolean) => applyUnmirrorCss(value)
    }
});

export default definePlugin({
    name: "Darko's Quality Of Life",
    description: "A collection of toggleable Discord quality-of-life improvements.",
    authors: [{ name: "Darko", id: 1562110903434879088n }],
    enabledByDefault: true,
    settings,

    patches: [
        // When focused on voice channel or group chat voice call
        {
            find: ".STATUS_WARNING_BACKGROUND})})",
            predicate: () => settings.store.unmirrorSelfCamera,
            replacement: {
                match: /mirror:\i/,
                replace: "mirror:!1"
            }
        },
        // Popout camera when not focused on voice channel
        {
            find: "this.handleReady})",
            all: true,
            predicate: () => settings.store.unmirrorSelfCamera,
            replacement: {
                match: /(\[\i\.\i\]:)\i/,
                replace: "$1!1"
            }
        },
        // Preview Camera / Change Video Background popup
        {
            find: ".PREVIEW_CAMERA_MODAL,",
            predicate: () => settings.store.unmirrorSelfCamera,
            replacement: {
                match: /className:\i\.\i,(?=children:\()/,
                replace: "$&style:{transform:\"scaleX(1)\"},"
            }
        }
    ],

    start() {
        applyUnmirrorCss(settings.store.unmirrorSelfCamera);
    },

    stop() {
        applyUnmirrorCss(false);
    }
});
