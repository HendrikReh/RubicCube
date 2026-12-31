#!/bin/zsh
# Builds dist/RubicCube.app. Needs only Rust and the Command Line Tools.
set -euo pipefail
cd "${0:A:h}/.."

# The oldest system the app may ask for. Changing it needs a complete rebuild.
export MACOSX_DEPLOYMENT_TARGET=13.0
# Error messages in the program name source files. Leave out where yours are.
cargo build --locked --release -p rubiccube \
    --config "target.aarch64-apple-darwin.rustflags=['--remap-path-prefix=$HOME=~']"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
copyright=$(sed -n 's/^copyright = "\(.*\)"/\1/p' Cargo.toml)
terms=$(sed -n 's/^terms = "\(.*\)"/\1/p' Cargo.toml)
thanks=$(sed -n 's/^thanks = "\(.*\)"/\1/p' Cargo.toml)
repository=$(sed -n 's/^repository = "\(.*\)"/\1/p' Cargo.toml)
tagline=$(sed -n 's/^description = "\(.*\)"/\1/p' crates/app/Cargo.toml)
bevy=$(sed -n '/^name = "bevy"$/{n;s/^version = "\(.*\)"/\1/p;}' Cargo.lock)
rust=$(rustc --version | cut -d ' ' -f 2)

app=dist/RubicCube.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp -f "${CARGO_TARGET_DIR:-target}/release/rubiccube" "$app/Contents/MacOS/RubicCube"
# Cargo should have done this, but its tool does not start in every toolchain.
strip "$app/Contents/MacOS/RubicCube"
cp LICENSE THIRD_PARTY_NOTICES.txt "$app/Contents/Resources/"

icons=$(mktemp -d)/RubicCube.iconset
mkdir -p "$icons"
for size in 16 32 128 256 512; do
    sips -z $size $size art/icon.png --out "$icons/icon_${size}x${size}.png" > /dev/null
    sips -z $((size * 2)) $((size * 2)) art/icon.png --out "$icons/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/RubicCube.icns"
rm -rf "${icons:h}"

# macOS shows this in its own About panel, below the version.
cat > "$app/Contents/Resources/Credits.html" <<HTML
<!DOCTYPE html>
<meta charset="utf-8">
<div style="font: 11px -apple-system; text-align: center">
<p>${tagline}</p>
<p>Bevy ${bevy}, written in Rust ${rust}<br>
Models made with Blender</p>
<p>${terms}<br>
${thanks}</p>
<p><a href="${repository}">${repository#https://}</a></p>
</div>
HTML

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>RubicCube</string>
    <key>CFBundleDisplayName</key><string>RubicCube</string>
    <key>CFBundleIdentifier</key><string>local.rubiccube</string>
    <key>CFBundleExecutable</key><string>RubicCube</string>
    <key>CFBundleIconFile</key><string>RubicCube</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${version}</string>
    <key>CFBundleVersion</key><string>${version}</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.puzzle-games</string>
    <key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET}</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>${copyright}</string>
</dict>
</plist>
PLIST

# Signed for this Mac only. scripts/release.py signs the app for everyone.
codesign --force --sign - "$app"
echo "$app"
