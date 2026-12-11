#!/bin/sh
# rimalcord: turns the standalone Linux installer into .deb, .rpm and .AppImage packages.
# Run after package-linux.sh. Needs fpm (deb + rpm) and downloads appimagetool.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"
ARCH="${1:-x86_64}"
VERSION="$(awk -F'"' '/^\[workspace\.package\]/{in_pkg=1; next} /^\[/{in_pkg=0} in_pkg && /^version[[:space:]]*=/{print $2; exit}' "$ROOT/Cargo.toml")"
BIN="$DIST/RimalcordInstaller-linux-$ARCH"
[ -f "$BIN" ] || { echo "missing $BIN (run package-linux.sh first)" >&2; exit 1; }

case "$ARCH" in
  aarch64) DEB_ARCH=arm64 ;;
  *) DEB_ARCH=amd64 ;;
esac

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

# the files every package gets
PKG="$STAGE/pkg"
mkdir -p "$PKG/usr/bin" "$PKG/usr/share/applications" "$PKG/usr/share/icons/hicolor/128x128/apps"
install -m 0755 "$BIN" "$PKG/usr/bin/rimalcord-installer"
install -m 0644 "$ROOT/assets/phencord-128.png" "$PKG/usr/share/icons/hicolor/128x128/apps/rimalcord-installer.png"
cat > "$PKG/usr/share/applications/rimalcord-installer.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=rimalcord Installer
Comment=Install rimalcord into Discord (Phoenix or classic)
Exec=rimalcord-installer
Icon=rimalcord-installer
Categories=Utility;Network;
Terminal=false
DESKTOP

# AppStream info, so software centers (and appimagetool) know what this is
mkdir -p "$PKG/usr/share/metainfo"
cat > "$PKG/usr/share/metainfo/rimalcord-installer.appdata.xml" <<APPDATA
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>rimalcord-installer</id>
  <name>rimalcord Installer</name>
  <summary>Install rimalcord into Discord (Phoenix or classic)</summary>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>MIT</project_license>
  <developer id="wtf.rimals"><name>Rimals</name></developer>
  <description>
    <p>Puts rimalcord into your Discord app, repairs it after Discord updates or removes it again.</p>
  </description>
  <launchable type="desktop-id">rimalcord-installer.desktop</launchable>
  <url type="homepage">https://rimals.wtf</url>
  <content_rating type="oars-1.1"/>
  <releases><release version="$VERSION"/></releases>
</component>
APPDATA

COMMON="-s dir -n rimalcord-installer -v $VERSION --license MIT --url https://rimals.wtf --maintainer Rimals --description rimalcord-installer -C $PKG"
# shellcheck disable=SC2086
fpm $COMMON -t deb -a "$DEB_ARCH" -d libwebkit2gtk-4.1-0 -d libgtk-3-0 -p "$DIST/RimalcordInstaller-linux-$ARCH.deb" usr
# shellcheck disable=SC2086
fpm $COMMON -t rpm -a "$ARCH" -d webkit2gtk4.1 -d gtk3 -p "$DIST/RimalcordInstaller-linux-$ARCH.rpm" usr

# AppImage: the same files in an AppDir; WebKitGTK comes from the system like with the other packages
APPDIR="$STAGE/AppDir"
cp -r "$PKG" "$APPDIR"
cp "$PKG/usr/share/applications/rimalcord-installer.desktop" "$APPDIR/"
cp "$ROOT/assets/phencord-128.png" "$APPDIR/rimalcord-installer.png"
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/rimalcord-installer" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"
TOOL="$STAGE/appimagetool"
curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
chmod +x "$TOOL"
ARCH="$ARCH" "$TOOL" --appimage-extract-and-run "$APPDIR" "$DIST/RimalcordInstaller-linux-$ARCH.AppImage"

ls -la "$DIST"
