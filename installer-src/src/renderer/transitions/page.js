import {state} from "../stores/navigation";
import {cubicOut} from "svelte/easing";

export default function page(node, {delay = 0, duration = 180, easing = cubicOut, x = 22, out = false}) {
    const direction = out ? -1 : 1;
    const offset = direction * state.direction * x;

    return {
        delay,
        duration,
        easing,
        css: t => {
            const tx = (1 - t) * offset;
            return `opacity: ${t}; transform: translate3d(${tx}px, 0, 0);`;
        }
    };
}
