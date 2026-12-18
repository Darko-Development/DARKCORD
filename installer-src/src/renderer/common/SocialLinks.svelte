<script>
    import {tooltip} from "./tooltip";
    const githubUrl = "https://github.com/Darko-Development/DARKCORD";

    function openGithub(e) {
        e.preventDefault();
        try {
            const {shell} = require("electron");
            shell.openExternal(githubUrl);
        } catch {
            window.open(githubUrl, "_blank");
        }
    }
</script>

<div class="social-links">
    <a
        use:tooltip={{text: "GitHub"}}
        aria-label="GitHub"
        class="social"
        id="github"
        href={githubUrl}
        on:click={openGithub}
    >
        <svg tabindex="-1" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
            <path d="M16 .8C7.6.8.8 7.6.8 16c0 6.7 4.3 12.4 10.3 14.4.8.1 1.1-.3 1.1-.8v-2.8c-4.2.9-5.1-1.8-5.1-1.8-.7-1.7-1.7-2.2-1.7-2.2-1.4-.9.1-.9.1-.9 1.5.1 2.3 1.6 2.3 1.6 1.4 2.3 3.6 1.7 4.5 1.3.1-1 .5-1.7 1-2-3.3-.4-6.8-1.7-6.8-7.5 0-1.7.6-3 1.6-4.1-.2-.4-.7-1.9.2-4 0 0 1.3-.4 4.2 1.6 1.2-.3 2.5-.5 3.8-.5s2.6.2 3.8.5c2.9-2 4.2-1.6 4.2-1.6.8 2.1.3 3.6.2 4 1 1.1 1.6 2.4 1.6 4.1 0 5.8-3.5 7.1-6.8 7.5.5.5 1 1.4 1 2.9v4.3c0 .5.3.9 1.1.8C26.9 28.4 31.2 22.7 31.2 16 31.2 7.6 24.4.8 16 .8z"/>
        </svg>
    </a>
</div>

<style>
    .social-links {
        display: flex;
        align-items: center;
    }

    .social {
        width: 30px;
        height: 30px;
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.14);
        border-radius: 9px;
        color: #e4e0f2;
        display: flex;
        align-items: center;
        justify-content: center;
        transition: 150ms ease;
        outline: none;
        cursor: pointer;
    }

    .social:hover {
        color: #ffffff;
        background: rgba(139, 92, 246, 0.28);
        border-color: rgba(196, 181, 253, 0.5);
    }

    .social svg {
        width: 15px;
        height: 15px;
        fill: currentColor;
    }
</style>
