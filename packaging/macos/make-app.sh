#!/usr/bin/env bash
# 把 DocGrove GUI 可执行文件打包成 macOS 应用包「DocGrove.app」。
#
# 用法: make-app.sh <DocGrove 可执行文件> <输出目录> [版本号]
# 示例: packaging/macos/make-app.sh target/release/docgrove dist 0.1.15 # x-release-please-version
#
# 应用包放在哪里，配置文件 docgrove.toml 和默认根目录就以哪里为准（见 config.rs 的 exe_dir）。
set -euo pipefail

BIN="${1:?usage: make-app.sh <DocGrove executable> <output dir> [version]}"
OUT="${2:?usage: make-app.sh <DocGrove executable> <output dir> [version]}"
VER="${3:-0.1.15}" # x-release-please-version
APP="$OUT/DocGrove.app"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/docgrove"
chmod +x "$APP/Contents/MacOS/docgrove"
if [ ! -f "$SCRIPT_DIR/DocGrove.icns" ]; then
  echo "error: missing application icon: $SCRIPT_DIR/DocGrove.icns" >&2
  exit 1
fi
cp "$SCRIPT_DIR/DocGrove.icns" "$APP/Contents/Resources/DocGrove.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>DocGrove</string>
  <key>CFBundleDisplayName</key><string>DocGrove</string>
  <key>CFBundleIdentifier</key><string>local.docgrove</string>
  <key>CFBundleExecutable</key><string>docgrove</string>
  <key>CFBundleIconFile</key><string>DocGrove</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VER}</string>
  <key>CFBundleVersion</key><string>${VER}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# 临时（ad-hoc）签名：未签名的 arm64 程序无法在 macOS 上运行
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "warning: code signing failed; the app may not start" >&2

echo "Created: $APP"
