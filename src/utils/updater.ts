/*
 * DARKCORD, a Discord client mod
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { Logger } from "./Logger";
import { IpcRes } from "./types";

export const UpdateLogger = /* #__PURE__ */ new Logger("Updater", "white");
export const isOutdated = false;
export const isNewer = false;
export let updateError: any;
export const changes: Record<"hash" | "author" | "message", string>[] = [];

async function Unwrap<T>(p: Promise<IpcRes<T>>): Promise<T> {
    const res = await p;
    if (res.ok) return res.value as T;
    updateError = res.error;
    throw res.error;
}

export async function checkForUpdates(): Promise<boolean> {
    return false;
}

export async function update(): Promise<boolean> {
    return true;
}

export async function rebuild(): Promise<boolean> {
    return true;
}

export const getRepo = () => Unwrap(VencordNative.updater.getRepo());

export async function maybePromptToUpdate(_confirmMessage: string, _checkForDev = false) {
    return;
}
