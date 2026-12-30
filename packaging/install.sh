#!/bin/sh
# Installs Smock for the current user. No sudo, nothing outside your home folder.
# usage: ./install.sh            install or update
#        ./install.sh --remove   uninstall (your pictures and settings stay)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" 2>/dev/null || true
    command -v update-mime-database >/dev/null 2>&1 && update-mime-database "$data/mime" 2>/dev/null || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
}
if [ "${1:-}" = "--remove" ]; then
    rm -f "$bin/smock" "$data/applications/smock.desktop" "$data/mime/packages/smock.xml" "$data/icons/hicolor/scalable/apps/smock.svg"
    refresh
    echo "Smock is removed."
    exit 0
fi
mkdir -p "$bin" "$data/applications" "$data/mime/packages" "$data/icons/hicolor/scalable/apps"
# Beside the old one first, so that an update works while the app is open.
install -m 755 "$here/smock" "$bin/.smock.new"
mv -f "$bin/.smock.new" "$bin/smock"
install -m 644 "$here/smock.svg" "$data/icons/hicolor/scalable/apps/smock.svg"
install -m 644 "$here/smock.xml" "$data/mime/packages/smock.xml"
# The full path works even when ~/.local/bin isn't on PATH.
sed "s|^Exec=.*|Exec=\"$bin/smock\" %F|" "$here/smock.desktop" >"$data/applications/smock.desktop"
refresh
missing=$(ldd "$bin/smock" 2>/dev/null | awk '/not found/{print $1}')
[ -z "$missing" ] || echo "These libraries are missing: $missing"
if ! ldconfig -p 2>/dev/null | grep -q libvulkan.so.1; then
    echo "Vulkan is missing. On Ubuntu or Zorin: sudo apt install libvulkan1 mesa-vulkan-drivers"
fi
if ! ldconfig -p 2>/dev/null | grep -q libxkbcommon-x11.so; then
    echo "X11 keyboard support is missing. On Ubuntu or Zorin: sudo apt install libxkbcommon-x11-0"
fi
echo "Smock is installed. Open it from the app menu, or run: $bin/smock"
