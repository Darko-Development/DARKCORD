#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

INSTALL_BIN="${HOME}/.local/bin/discord-phoenix"
DESKTOP_FILE="${HOME}/.local/share/applications/darkcord.desktop"

echo ""
echo "  ============================================="
echo "   DARKCORD - Build & Install"
echo "  ============================================="
echo ""

if [[ "${1:-}" == "--uninstall" || "${1:-}" == "-u" ]]; then
    echo "  [INFO] Removing ${INSTALL_BIN}..."
    rm -f "${INSTALL_BIN}" "${DESKTOP_FILE}"
    echo "  [INFO] Uninstalled. Plugin config remains at \${XDG_CONFIG_HOME:-\$HOME/.config}/discord-phoenix/darkcord-plugins.json"
    exit 0
fi

# [1/5] Locate project root
if [[ ! -f "Cargo.toml" ]]; then
    for d in */; do
        if [[ -f "${d}Cargo.toml" && -d "${d}crates/phoenix-darkcord" ]]; then
            echo "  [INFO] Found project inside ${d}. Switching directory..."
            cd "$d"
            break
        fi
    done
fi

if [[ ! -f "Cargo.toml" ]]; then
    echo "  [ERROR] No Cargo.toml found in $(pwd)"
    echo "  Please extract the full darkcord-phoenix-src.zip and run ./install.sh from inside it."
    exit 1
fi

run_as_root() {
    if [[ "$(id -u)" -eq 0 ]]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    else
        echo "  [WARN] sudo not available; skipping: $*"
        return 1
    fi
}

# [2/5] Install system build dependencies
echo "  [1/5] Checking system dependencies..."
case "$(uname -s)" in
    Linux)
        if command -v apt-get >/dev/null 2>&1; then
            run_as_root apt-get update -y || true
            run_as_root apt-get install -y --no-install-recommends \
                build-essential git pkg-config cmake nasm clang libclang-dev curl \
                libssl-dev libasound2-dev libwayland-dev libxkbcommon-dev \
                libxkbcommon-x11-dev libfontconfig1-dev libfreetype-dev \
                libdbus-1-dev libvulkan-dev libxcb-shape0-dev libxcb-xfixes0-dev \
                || echo "  [WARN] Some apt packages failed; continuing..."
        elif command -v dnf >/dev/null 2>&1; then
            run_as_root dnf install -y gcc gcc-c++ make git pkgconf-pkg-config cmake nasm clang libclang-dev curl \
                openssl-devel alsa-lib-devel wayland-devel libxkbcommon-devel \
                libxkbcommon-x11-devel fontconfig-devel freetype-devel dbus-devel \
                vulkan-loader-devel || echo "  [WARN] Some dnf packages failed; continuing..."
        elif command -v pacman >/dev/null 2>&1; then
            run_as_root pacman -Sy --needed --noconfirm base-devel git pkgconf cmake nasm clang libclang-dev curl \
                openssl alsa-lib wayland libxkbcommon libxkbcommon-x11 fontconfig \
                freetype2 dbus vulkan-icd-loader || echo "  [WARN] Some pacman packages failed; continuing..."
        fi
        ;;
    Darwin)
        if ! xcode-select -p >/dev/null 2>&1; then
            echo "  [INFO] Installing Xcode Command Line Tools..."
            xcode-select --install || true
        fi
        ;;
esac

# [3/5] Ensure Rust / Cargo
echo "  [2/5] Checking Rust toolchain..."
if ! command -v cargo >/dev/null 2>&1; then
    echo "  [INFO] Installing rustup (stable)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
    export PATH="$HOME/.cargo/bin:$PATH"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "  [ERROR] cargo not found in PATH. Restart your shell and re-run ./install.sh."
    exit 1
fi

# [4/5] Run tests & build release binary
if [[ "${1:-}" != "--skip-tests" ]]; then
    echo "  [3/5] Running phoenix-darkcord plugin tests..."
    cargo test -p phoenix-darkcord || echo "  [WARN] Tests returned non-zero; continuing to build..."
fi

echo "  [4/5] Building DARKCORD (release)... this takes a few minutes on first build."
cargo build --release -p phoenix-app

# [5/5] Install binary & desktop entry
echo "  [5/5] Installing to ${INSTALL_BIN}..."
mkdir -p "$(dirname "${INSTALL_BIN}")"
cp -f "target/release/discord-phoenix" "${INSTALL_BIN}"
chmod +x "${INSTALL_BIN}"

if [[ "$(uname -s)" == "Linux" ]]; then
    mkdir -p "$(dirname "${DESKTOP_FILE}")"
    cat > "${DESKTOP_FILE}" <<DESKTOP
[Desktop Entry]
Name=DARKCORD
Comment=Native Rust Discord client with Darkcord plugin support
Exec=${INSTALL_BIN}
Terminal=false
Type=Application
Categories=Network;InstantMessaging;
DESKTOP
fi

echo ""
echo "  ============================================="
echo "   Done! Installed to: ${INSTALL_BIN}"
echo "   Plugin config: \${XDG_CONFIG_HOME:-\$HOME/.config}/discord-phoenix/darkcord-plugins.json"
echo "  ============================================="
echo ""

if [[ "${1:-}" != "--no-run" ]]; then
    echo "  Launching DARKCORD..."
    exec "${INSTALL_BIN}"
fi
