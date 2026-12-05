#!/usr/bin/env bash
set -euo pipefail

VERSION="0.5.0"
ARCH="$(dpkg --print-architecture 2>/dev/null || uname -m)"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$DIST_DIR/notch-$VERSION"

cd "$ROOT_DIR"
cargo build --release

rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"
cp "$ROOT_DIR/target/release/notch" "$STAGE_DIR/notch"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/README.md"

cat > "$STAGE_DIR/notch.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Notch
Comment=Minimalist ambient notch micro-utility for Linux X11
Exec=notch
Terminal=false
Categories=Utility;
EOF

TAR_PATH="$DIST_DIR/notch-v${VERSION}-linux-${ARCH}.tar.gz"
tar -C "$DIST_DIR" -czf "$TAR_PATH" "notch-$VERSION"
echo "Created $TAR_PATH"

if command -v dpkg-deb >/dev/null 2>&1; then
    DEB_DIR="$DIST_DIR/deb-pkg"
    rm -rf "$DEB_DIR"
    mkdir -p "$DEB_DIR/DEBIAN" "$DEB_DIR/usr/local/bin" "$DEB_DIR/usr/share/applications"
    chmod 0755 "$DEB_DIR/DEBIAN"
    cp "$ROOT_DIR/target/release/notch" "$DEB_DIR/usr/local/bin/notch"
    chmod 0755 "$DEB_DIR/usr/local/bin/notch"
    cp "$STAGE_DIR/notch.desktop" "$DEB_DIR/usr/share/applications/notch.desktop"
    cat > "$DEB_DIR/DEBIAN/control" <<EOF
Package: notch
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Depends: libgtk-4-1, libx11-6, libdbus-1-3
Maintainer: Notch Contributors
Description: Minimalist Dynamic Island / Notch ambient micro-utility for Linux X11
EOF
    DEB_PATH="$DIST_DIR/notch_${VERSION}_${ARCH}.deb"
    dpkg-deb --build "$DEB_DIR" "$DEB_PATH"
    rm -rf "$DEB_DIR"
    echo "Created $DEB_PATH"
fi
