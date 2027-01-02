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

import ErrorBoundary from "@components/ErrorBoundary";
import { Tooltip } from "@webpack/common";
import { ComponentType } from "react";

export const enum ServerListRenderPosition {
    Above,
    In,
    Below,
}

const componentsIn = new Set<ComponentType>();
const componentsAbove = new Set<ComponentType>();
const componentsBelow = new Set<ComponentType>();

function getRenderFunctions(position: ServerListRenderPosition) {
    switch (position) {
        case ServerListRenderPosition.Above:
            return componentsAbove;
        case ServerListRenderPosition.In:
            return componentsIn;
        case ServerListRenderPosition.Below:
            return componentsBelow;
    }
}

export function addServerListElement(position: ServerListRenderPosition, renderFunction: ComponentType) {
    getRenderFunctions(position).add(renderFunction);
}

export function removeServerListElement(position: ServerListRenderPosition, renderFunction: ComponentType) {
    getRenderFunctions(position).delete(renderFunction);
}

export const renderAll = (position: ServerListRenderPosition) => {
    return Array.from(
        getRenderFunctions(position),
        (Component, i) => (
            <ErrorBoundary noop key={i}>
                <Component />
            </ErrorBoundary>
        )
    );
};

export function ServerListItem({ id, icon: IconComponent, tooltip, onClick }: {
    id?: string;
    icon: ComponentType<any>;
    tooltip: string;
    onClick: () => void;
}) {
    return (
        <div id={id} className="vc-server-list-item" style={{ display: "flex", justifyContent: "center", marginBottom: 8 }}>
            <Tooltip text={tooltip} position="right">
                {props => (
                    <div
                        {...props}
                        role="button"
                        tabIndex={0}
                        onClick={onClick}
                        style={{
                            width: 48,
                            height: 48,
                            borderRadius: "50%",
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "center",
                            cursor: "pointer",
                            backgroundColor: "var(--background-secondary, #2b2d31)",
                            color: "var(--interactive-normal, #b5bac1)",
                        }}
                    >
                        <IconComponent width={24} height={24} />
                    </div>
                )}
            </Tooltip>
        </div>
    );
}
