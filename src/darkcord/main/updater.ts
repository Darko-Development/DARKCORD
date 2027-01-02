/*
 * DARKCORD, a Discord client mod
 * Copyright (c) 2026 Vendicated and contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { IpcEvents } from "shared/IpcEvents";
import { handle } from "./utils/ipcWrappers";

const DARKCORD_PREFS = { defaultPlugins: true, autoUpdate: false } as const;

export const installerPrefs = DARKCORD_PREFS;

handle(IpcEvents.GET_INSTALLER_PREFS, () => DARKCORD_PREFS);
handle(IpcEvents.UPDATER_IS_OUTDATED, () => false);
handle(IpcEvents.UPDATER_OPEN, () => {});
