#!/usr/bin/env bash
set -euo pipefail

# Remove apenas os arquivos da suite orion-pkg.
# Os aplicativos ja instalados em /opt e seus manifestos em /var/lib/orion-apps sao preservados.

PREFIX="${PREFIX:-/usr}"
DESTDIR="${DESTDIR:-}"

if [ -z "$DESTDIR" ] && [ "$(id -u)" -ne 0 ]; then
    echo "ERRO: execute com sudo: sudo $0" >&2
    exit 1
fi

rm -f \
    "${DESTDIR}${PREFIX}/bin/orion-install" \
    "${DESTDIR}${PREFIX}/bin/orion-remove" \
    "${DESTDIR}${PREFIX}/bin/orion-apps-manager" \
    "${DESTDIR}/usr/local/bin/orion-install" \
    "${DESTDIR}/usr/local/bin/orion-remove" \
    "${DESTDIR}/usr/local/bin/orion-apps-manager" \
    "${DESTDIR}${PREFIX}/share/polkit-1/actions/br.com.quarkapps.orion-pkg.policy" \
    "${DESTDIR}${PREFIX}/share/applications/orion-apps-manager.desktop" \
    "${DESTDIR}${PREFIX}/share/applications/orion-install.desktop" \
    "${DESTDIR}${PREFIX}/share/kio/servicemenus/orion-install.desktop" \
    "${DESTDIR}/opt/kf6/share/kio/servicemenus/orion-install.desktop" \
    "${DESTDIR}${PREFIX}/share/mime/packages/orion-packages.xml" \
    "${DESTDIR}${PREFIX}/share/mime/packages/orion-aur.xml" \
    "${DESTDIR}${PREFIX}/share/pixmaps/orion-logo.png" \
    "${DESTDIR}${PREFIX}/share/pixmaps/orion-logo-512.png"

if [ -z "$DESTDIR" ]; then
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${PREFIX}/share/applications" 2>/dev/null || true
    command -v update-mime-database >/dev/null 2>&1 && update-mime-database "${PREFIX}/share/mime" 2>/dev/null || true
fi

echo "Suite orion-pkg removida."
echo "Nota: aplicativos instalados anteriormente em /opt e manifestos em /var/lib/orion-apps foram preservados."
