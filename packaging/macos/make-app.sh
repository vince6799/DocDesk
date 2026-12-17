#!/usr/bin/env bash
# 把 DocDesk GUI 可执行文件打包成 macOS 应用包「DocDesk.app」。
#
# 用法: make-app.sh <DocDesk 可执行文件> <输出目录> [版本号]
# 示例: packaging/macos/make-app.sh target/release/docdesk dist 0.1.10
#
# 应用包放在哪里，配置文件 docdesk.toml 和默认根目录就以哪里为准（见 config.rs 的 exe_dir）。
set -euo pipefail

BIN="${1:?用法: make-app.sh <DocDesk 可执行文件> <输出目录> [版本号]}"
OUT="${2:?用法: make-app.sh <DocDesk 可执行文件> <输出目录> [版本号]}"
VER="${3:-0.1.10}"
APP="$OUT/DocDesk.app"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/docdesk"
chmod +x "$APP/Contents/MacOS/docdesk"
if [ -f "$SCRIPT_DIR/DocDesk.icns" ]; then
  cp "$SCRIPT_DIR/DocDesk.icns" "$APP/Contents/Resources/DocDesk.icns"
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>DocDesk</string>
  <key>CFBundleDisplayName</key><string>DocDesk</string>
  <key>CFBundleIdentifier</key><string>local.docdesk</string>
  <key>CFBundleExecutable</key><string>docdesk</string>
  <key>CFBundleIconFile</key><string>DocDesk</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VER}</string>
  <key>CFBundleVersion</key><string>${VER}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# 临时（ad-hoc）签名：未签名的 arm64 程序无法在 macOS 上运行
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "警告: 代码签名失败，应用可能无法启动" >&2

echo "已生成: $APP"
