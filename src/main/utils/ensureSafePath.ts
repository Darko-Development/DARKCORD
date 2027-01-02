/*
 * Darkcord, a Discord client mod
 * Copyright (c) 2024 Darkcord contributors
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

import { join, normalize } from "path";

export function ensureSafePath(basePath: string, path: string): string | null {
    const normalizedBasePath = normalize(basePath + "/");
    const newPath = join(basePath, path);
    const normalizedPath = normalize(newPath);
    const base = normalizedBasePath.toLowerCase();
    const target = normalizedPath.toLowerCase();
    return target.startsWith(base) ? normalizedPath : null;
}
