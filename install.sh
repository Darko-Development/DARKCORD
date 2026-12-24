#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
export PATH="$HOME/.local/share/pnpm:$HOME/.npm-global/bin:$HOME/.nvm/versions/node/$(ls "$HOME/.nvm/versions/node" 2>/dev/null | sort -V | tail -n1)/bin:$PATH"

echo ""
echo "  ============================================="
echo "   DARKCORD - Build & Install"
echo "  ============================================="
echo ""

# Ensure we are inside the extracted DARKCORD folder (has package.json)
if [[ ! -f "package.json" ]]; then
    for d in */; do
        if [[ -f "${d}package.json" && -d "${d}src" ]]; then
            echo "  [INFO] Found project inside ${d}. Switching directory..."
            cd "$d"
            break
        fi
    done
fi

if [[ ! -f "package.json" ]]; then
    echo "  [ERROR] No package.json found in $(pwd)"
    echo "  Please extract the full DARKCORD archive and run ./install.sh from inside it."
    exit 1
fi

MISSING_FILES=()
for req in "src/utils/constants.ts" "src/Vencord.ts" "src/main/patcher.ts" "scripts/build/build.mjs" "scripts/generatePluginList.ts" "scripts/inject.mjs"; do
    if [[ ! -f "$req" ]]; then
        MISSING_FILES+=("$req")
    fi
done
if [[ "${#MISSING_FILES[@]}" -gt 0 ]]; then
    echo "  [ERROR] Your DARKCORD source folder is incomplete. Missing files:"
    for mf in "${MISSING_FILES[@]}"; do
        echo "    - $mf"
    done
    echo "  Please re-extract the full DARKCORD source archive (do not copy partial folders)."
    exit 1
fi

have_node18() {
    command -v node >/dev/null 2>&1 || return 1
    local major
    major="$(node -p "process.versions.node.split('.')[0]" 2>/dev/null || echo 0)"
    [[ "$major" -ge 18 ]]
}

run_as_root() {
    if [[ "$(id -u)" -eq 0 ]]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    else
        echo "  [ERROR] Need root/sudo privileges to run: $*"
        return 1
    fi
}

install_node() {
    echo "  [INFO] Node.js 18+ not found. Installing automatically..."

    if [[ "$(uname -s)" == "Darwin" ]]; then
        if ! command -v brew >/dev/null 2>&1; then
            echo "  [INFO] Installing Homebrew..."
            NONINTERACTIVE=1 /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)" || true
            eval "$(/opt/homebrew/bin/brew shellenv 2>/dev/null || /usr/local/bin/brew shellenv 2>/dev/null || true)"
        fi
        if command -v brew >/dev/null 2>&1; then
            brew install node && return 0
        fi
    fi

    if command -v apt-get >/dev/null 2>&1; then
        run_as_root apt-get update -y || true
        run_as_root apt-get install -y curl ca-certificates git || true
        curl -fsSL https://deb.nodesource.com/setup_20.x | run_as_root bash - || true
        run_as_root apt-get install -y nodejs && have_node18 && return 0
    fi

    if command -v dnf >/dev/null 2>&1; then
        run_as_root dnf install -y curl git nodejs npm && have_node18 && return 0
    fi

    if command -v pacman >/dev/null 2>&1; then
        run_as_root pacman -Sy --noconfirm curl git nodejs npm && have_node18 && return 0
    fi

    if command -v zypper >/dev/null 2>&1; then
        run_as_root zypper install -y curl git nodejs npm && have_node18 && return 0
    fi

    if command -v apk >/dev/null 2>&1; then
        run_as_root apk add --no-cache curl git nodejs npm && have_node18 && return 0
    fi

    # Fallback: nvm (no root required)
    if command -v curl >/dev/null 2>&1; then
        echo "  [INFO] Falling back to nvm..."
        curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash
        export NVM_DIR="$HOME/.nvm"
        # shellcheck disable=SC1091
        [[ -s "$NVM_DIR/nvm.sh" ]] && source "$NVM_DIR/nvm.sh"
        nvm install --lts
        nvm use --lts
        have_node18 && return 0
    fi

    return 1
}

if ! have_node18; then
    install_node || {
        echo "  [ERROR] Failed to auto-install Node.js 18+. Install from https://nodejs.org and re-run ./install.sh."
        exit 1
    }
    if ! have_node18; then
        echo "  [ERROR] Node.js 18+ still not available on PATH. Restart your terminal and re-run ./install.sh."
        exit 1
    fi
fi

if ! command -v git >/dev/null 2>&1; then
    echo "  [INFO] Git not detected. Attempting automatic install..."
    if [[ "$(uname -s)" == "Darwin" ]] && command -v brew >/dev/null 2>&1; then
        brew install git || true
    elif command -v apt-get >/dev/null 2>&1; then
        run_as_root apt-get install -y git || true
    elif command -v dnf >/dev/null 2>&1; then
        run_as_root dnf install -y git || true
    elif command -v pacman >/dev/null 2>&1; then
        run_as_root pacman -Sy --noconfirm git || true
    fi
fi

if [[ "${1:-}" == "--uninstall" || "${1:-}" == "-u" ]]; then
    echo "  Closing running Discord processes..."
    pkill -f -i "discord" >/dev/null 2>&1 || true
    sleep 1
    node scripts/uninject.mjs
    echo "  [DONE] DARKCORD has been removed from Discord."
    exit 0
fi

ensure_pnpm() {
    command -v pnpm >/dev/null 2>&1 && pnpm --version >/dev/null 2>&1 && return 0
    echo "  [1/5] Installing pnpm..."
    npm install -g --allow-scripts=pnpm pnpm@10 >/dev/null 2>&1 && command -v pnpm >/dev/null 2>&1 && return 0
    npm install -g pnpm@10 >/dev/null 2>&1 && command -v pnpm >/dev/null 2>&1 && return 0
    npm install -g --allow-scripts=pnpm pnpm >/dev/null 2>&1 && command -v pnpm >/dev/null 2>&1 && return 0
    if command -v corepack >/dev/null 2>&1; then
        corepack enable >/dev/null 2>&1 || true
        corepack prepare pnpm@10 --activate >/dev/null 2>&1 || true
        command -v pnpm >/dev/null 2>&1 && pnpm --version >/dev/null 2>&1 && return 0
    fi
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL https://get.pnpm.io/install.sh | sh - >/dev/null 2>&1 || true
        export PATH="$HOME/.local/share/pnpm:$PATH"
        command -v pnpm >/dev/null 2>&1 && pnpm --version >/dev/null 2>&1 && return 0
    fi
    return 1
}

if pnpm --version >/dev/null 2>&1; then
    echo "  [1/5] pnpm detected."
else
    ensure_pnpm || {
        echo "  [ERROR] Failed to install pnpm automatically."
        exit 1
    }
    echo "  [1/5] pnpm installed successfully."
fi

echo ""
echo "  [2/5] Installing dependencies..."
if ! pnpm install --no-frozen-lockfile; then
    echo "  [WARN] Retrying pnpm install with --force..."
    pnpm install --no-frozen-lockfile --force || npx --yes pnpm@10 install --no-frozen-lockfile
fi

echo ""
echo "  [3/5] Building DARKCORD..."
pnpm build

echo ""
echo "  [4/5] Closing running Discord processes..."
pkill -f -i "discord" >/dev/null 2>&1 || true
sleep 1

echo ""
echo "  [5/5] Injecting DARKCORD into Discord..."
set +e
node scripts/inject.mjs
INJECT_EXIT=$?
set -e
if [[ "$INJECT_EXIT" -eq 2 ]]; then
    if [[ "$(id -u)" -ne 0 ]] && command -v sudo >/dev/null 2>&1; then
        echo "  [INFO] Permission denied on system Discord folder — retrying with sudo..."
        sudo env "HOME=$HOME" "SUDO_USER=$USER" "DISCORD_PATH=${DISCORD_PATH:-}" "$(command -v node)" scripts/inject.mjs
    else
        exit 1
    fi
elif [[ "$INJECT_EXIT" -ne 0 ]]; then
    exit "$INJECT_EXIT"
fi

echo ""
echo "  [DONE] DARKCORD is built and injected! Start Discord to use DARKCORD."
echo ""
