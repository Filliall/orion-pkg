#!/usr/bin/env bash
set -euo pipefail

# Orion Package Integrator (orion-pkg) — Portable Build & Install Script
# Works on standard Linux distributions (Ubuntu/Debian, Fedora, Arch, openSUSE, LFS/Orion OS).
#
# Usage:
#   ./install.sh --build-only          # Build into ./build without installing (no root needed)
#   sudo ./install.sh                  # Build and install full suite (CLI + Qt 6 GUI)
#   sudo ./install.sh --no-gui         # Build and install CLI tools only (no Qt 6 required)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD_ONLY=0
NO_GUI=0
PREFIX="${PREFIX:-/usr}"
DESTDIR="${DESTDIR:-}"

for arg in "$@"; do
    case "$arg" in
        --build-only) BUILD_ONLY=1 ;;
        --no-gui)     NO_GUI=1 ;;
        -h|--help)
            sed -n '3,10p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Erro: opcao desconhecida '$arg'. Use --help." >&2
            exit 1
            ;;
    esac
done

# Adiciona caminhos opcionais (rustup do usuario e prefixos do Orion OS) sem sobrescrever o sistema
for p in "${HOME:-}/.cargo/bin" /opt/rustc/bin /opt/qt6/bin /opt/kf6/bin; do
    if [ -n "$p" ] && [ -d "$p" ] && [[ ":$PATH:" != *":$p:"* ]]; then
        export PATH="${PATH}:${p}"
    fi
done
if [ -d /opt/qt6/lib/pkgconfig ]; then
    export PKG_CONFIG_PATH="${PKG_CONFIG_PATH:+${PKG_CONFIG_PATH}:}/opt/qt6/lib/pkgconfig"
fi
if [ -d /opt/rustc/lib ]; then
    export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+${LD_LIBRARY_PATH}:}/opt/rustc/lib"
fi
if [ -d /opt/qt6/lib ]; then
    export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+${LD_LIBRARY_PATH}:}/opt/qt6/lib"
fi

if [ "$BUILD_ONLY" -eq 0 ] && [ -z "$DESTDIR" ] && [ "$(id -u)" -ne 0 ]; then
    echo "ERRO: execute a instalacao com sudo: sudo $0" >&2
    echo "Dica: para apenas compilar sem instalar, use: $0 --build-only" >&2
    exit 1
fi

require_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "ERRO: comando obrigatorio nao encontrado: $1 ($2)" >&2
        exit 1
    fi
}

require_cmd rustc "instale o compilador Rust (rustc)"
if [ "$NO_GUI" -eq 0 ]; then
    require_cmd g++ "instale o compilador C++ (g++)"
    require_cmd pkg-config "instale pkg-config"
    if ! pkg-config --exists Qt6Widgets; then
        echo "ERRO: bibliotecas de desenvolvimento do Qt 6 (Qt6Widgets) nao encontradas via pkg-config." >&2
        echo "Dica: instale qt6-base-dev / qt6-qtbase-devel / qt6-base, ou rode com --no-gui." >&2
        exit 1
    fi
fi

if [ "$BUILD_ONLY" -eq 1 ]; then
    BUILD_DIR="${SCRIPT_DIR}/build"
    mkdir -p "$BUILD_DIR"
else
    BUILD_DIR="$(mktemp -d /tmp/orion-pkg-build.XXXXXX)"
    trap 'rm -rf "$BUILD_DIR"' EXIT
fi

echo "==> 1. Compilando orion-install e orion-remove (Rust)..."
rustc -O -C strip=symbols "${SCRIPT_DIR}/src/orion_install.rs" -o "${BUILD_DIR}/orion-install"
rustc -O -C strip=symbols "${SCRIPT_DIR}/src/orion_remove.rs"  -o "${BUILD_DIR}/orion-remove"

if [ "$NO_GUI" -eq 0 ]; then
    echo "==> 2. Compilando orion-apps-manager (C++17 / Qt 6)..."
    QT_CFLAGS="$(pkg-config --cflags Qt6Widgets)"
    QT_LIBS="$(pkg-config --libs Qt6Widgets)"
    EXTRA_LDFLAGS=()
    if [ -d /opt/qt6/lib ] && [[ "$QT_LIBS" == *"/opt/qt6/lib"* ]]; then
        EXTRA_LDFLAGS+=("-Wl,-rpath,/opt/qt6/lib")
    fi
    # shellcheck disable=SC2086
    g++ -O2 -s -std=c++17 -fPIC \
        "${SCRIPT_DIR}/src/orion_apps_manager.cpp" \
        -o "${BUILD_DIR}/orion-apps-manager" \
        $QT_CFLAGS $QT_LIBS "${EXTRA_LDFLAGS[@]}"
fi

if [ "$BUILD_ONLY" -eq 1 ]; then
    echo
    echo "==> Compilacao concluida em: ${BUILD_DIR}"
    ls -lh "${BUILD_DIR}"
    exit 0
fi

echo "==> 3. Instalando binarios em ${DESTDIR}${PREFIX}/bin..."
install -Dm755 "${BUILD_DIR}/orion-install" "${DESTDIR}${PREFIX}/bin/orion-install"
install -Dm755 "${BUILD_DIR}/orion-remove"  "${DESTDIR}${PREFIX}/bin/orion-remove"
if [ "$NO_GUI" -eq 0 ]; then
    install -Dm755 "${BUILD_DIR}/orion-apps-manager" "${DESTDIR}${PREFIX}/bin/orion-apps-manager"
fi

# Symlinks de compatibilidade em /usr/local/bin quando PREFIX=/usr
if [ "$PREFIX" = "/usr" ]; then
    mkdir -p "${DESTDIR}/usr/local/bin"
    ln -sfn /usr/bin/orion-install "${DESTDIR}/usr/local/bin/orion-install"
    ln -sfn /usr/bin/orion-remove  "${DESTDIR}/usr/local/bin/orion-remove"
    if [ "$NO_GUI" -eq 0 ]; then
        ln -sfn /usr/bin/orion-apps-manager "${DESTDIR}/usr/local/bin/orion-apps-manager"
    fi
fi

mkdir -p "${DESTDIR}/var/lib/orion-apps"

echo "==> 4. Instalando integracao de desktop (Polkit, .desktop, MIME, icones)..."
install -Dm644 "${SCRIPT_DIR}/polkit/br.com.quarkapps.orion-pkg.policy" \
    "${DESTDIR}${PREFIX}/share/polkit-1/actions/br.com.quarkapps.orion-pkg.policy"

install -Dm644 "${SCRIPT_DIR}/desktop/orion-install.desktop" \
    "${DESTDIR}${PREFIX}/share/applications/orion-install.desktop"

install -Dm644 "${SCRIPT_DIR}/mime/orion-packages.xml" \
    "${DESTDIR}${PREFIX}/share/mime/packages/orion-packages.xml"
install -Dm644 "${SCRIPT_DIR}/mime/orion-aur.xml" \
    "${DESTDIR}${PREFIX}/share/mime/packages/orion-aur.xml"

install -Dm644 "${SCRIPT_DIR}/assets/orion-logo.png" \
    "${DESTDIR}${PREFIX}/share/pixmaps/orion-logo.png"
install -Dm644 "${SCRIPT_DIR}/assets/orion-logo-512.png" \
    "${DESTDIR}${PREFIX}/share/pixmaps/orion-logo-512.png"

if [ "$NO_GUI" -eq 0 ]; then
    install -Dm644 "${SCRIPT_DIR}/desktop/orion-apps-manager.desktop" \
        "${DESTDIR}${PREFIX}/share/applications/orion-apps-manager.desktop"

    # Menu de botao direito no Dolphin (KF6 requer permissao 0755)
    install -Dm755 "${SCRIPT_DIR}/desktop/orion-install-servicemenu.desktop" \
        "${DESTDIR}${PREFIX}/share/kio/servicemenus/orion-install.desktop"
    if [ -z "$DESTDIR" ] && [ -d /opt/kf6/share ]; then
        install -Dm755 "${SCRIPT_DIR}/desktop/orion-install-servicemenu.desktop" \
            /opt/kf6/share/kio/servicemenus/orion-install.desktop
    fi
fi

if [ -z "$DESTDIR" ]; then
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${PREFIX}/share/applications" 2>/dev/null || true
    command -v update-mime-database >/dev/null 2>&1 && update-mime-database "${PREFIX}/share/mime" 2>/dev/null || true
    if [ -n "${SUDO_USER:-}" ] && [ "${SUDO_USER}" != "root" ]; then
        su - "${SUDO_USER}" -c 'PATH="/opt/kf6/bin:$PATH" XDG_RUNTIME_DIR="/run/user/$(id -u)" kbuildsycoca6 --noincremental 2>/dev/null || true' || true
    fi

    echo
    echo "==> Verificacao final:"
    "${PREFIX}/bin/orion-install" --version
    "${PREFIX}/bin/orion-remove" --version
    if [ "$NO_GUI" -eq 0 ]; then
        QT_QPA_PLATFORM=offscreen "${PREFIX}/bin/orion-apps-manager" --version
    fi
fi

echo "==> Orion Package Integrator instalado com sucesso!"
