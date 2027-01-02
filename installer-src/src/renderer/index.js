document.title = "Darkcord Installer";
import App from "./App.svelte";
import spaceBg from "./spaceBg";

const appElement = document.getElementById("app");
const app = new App({
    target: appElement
});

// Paint the UI shell first, then attach the animated background to avoid first-frame delay
requestAnimationFrame(() => {
    appElement.style.setProperty("--background", `url("${spaceBg}")`);
});

window.refresh = () => window.location.href = `http://${window.location.host}/`;

// Disable user zooming
window.addEventListener("keydown", (e) => {
    if ((e.code === "Minus" || e.code === "Equal") && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
    }
});

export default app;