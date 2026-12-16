#!/usr/bin/env bash
# Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
# Package already-built Linux binaries and test the extracted download.
# Usage: bash packaging/linux/package.sh <source checkout> <version>
set -euo pipefail
[[ $# == 2 && "$2" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || {
    echo "Usage: $0 <source checkout> <version x.y.z>" >&2
    exit 1
}
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || {
    echo 'Package on x86-64 Linux.' >&2
    exit 1
}
source_dir=$(cd "$1" && pwd)
packaging_dir=$(cd "$(dirname "$0")" && pwd)
version=$2
name="BlazeStitch-$version-x86_64-linux"
bin="$source_dir/target/x86_64-unknown-linux-gnu/release"
dist="$source_dir/dist"
mkdir -p "$dist"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/$name"
for binary in blazestitch-studio zigzag blazestitch-mcp; do
    install -m 755 "$bin/$binary" "$work/$name/$binary"
done
cp "$source_dir/LICENSE" "$source_dir/NOTICE" "$source_dir/THIRD-PARTY-NOTICES.md" "$work/$name/"
cp "$packaging_dir/README.txt" "$work/$name/README.txt"
# BlazeStitch's icon, for a launcher of your own (blazestitch-studio installs it too).
cp "$source_dir/src/studio/AppIcon-256.png" "$work/$name/blazestitch-studio.png"
# The same for packagers (Flatpak, distributions): a desktop entry, AppStream
# metainfo and icons, laid out as they install under /usr or /app.
app_id=pl.blazecode.blazestitch
share="$work/$name/share"
install -Dm644 "$packaging_dir/$app_id.desktop" "$share/applications/$app_id.desktop"
install -d "$share/metainfo"
sed -e "s/@VERSION@/$version/" -e "s/@DATE@/$(date -u +%F)/" \
    "$packaging_dir/$app_id.metainfo.xml" > "$share/metainfo/$app_id.metainfo.xml"
install -Dm644 "$source_dir/src/studio/AppIcon-256.png" "$share/icons/hicolor/256x256/apps/$app_id.png"
install -Dm644 "$packaging_dir/AppIcon-512.png" "$share/icons/hicolor/512x512/apps/$app_id.png"
# The lettering fonts that come with BlazeStitch, beside the programs.
mkdir "$work/$name/fonts"
cp "$source_dir/fonts/fonts.json" "$source_dir"/fonts/*.ttf "$work/$name/fonts/"
tar -C "$work" -czf "$dist/$name.tar.gz" "$name"
(
    cd "$dist"
    sha256sum "$name.tar.gz" > SHA256SUMS-linux.txt
    sha256sum --check SHA256SUMS-linux.txt
)

# Test what users extract, including executable permissions and shared libraries.
mkdir "$work/extracted"
tar -C "$work/extracted" -xzf "$dist/$name.tar.gz"
app="$work/extracted/$name"
evidence="$dist/linux-smoke"
rm -rf "$evidence"
mkdir -p "$evidence"
for binary in blazestitch-studio zigzag blazestitch-mcp; do
    test -x "$app/$binary"
    ldd "$app/$binary" > "$evidence/$binary-libraries.txt"
    if grep -q 'not found' "$evidence/$binary-libraries.txt"; then
        cat "$evidence/$binary-libraries.txt" >&2
        exit 1
    fi
done
test -s "$app/blazestitch-studio.png"
test -s "$app/share/icons/hicolor/512x512/apps/pl.blazecode.blazestitch.png"
if grep -q '@VERSION@\|@DATE@' "$app/share/metainfo/pl.blazecode.blazestitch.metainfo.xml"; then
    echo 'The metainfo still has a placeholder in it.' >&2
    exit 1
fi
if command -v desktop-file-validate >/dev/null; then
    desktop-file-validate "$app/share/applications/pl.blazecode.blazestitch.desktop"
fi
if command -v appstreamcli >/dev/null; then
    appstreamcli validate --no-net "$app/share/metainfo/pl.blazecode.blazestitch.metainfo.xml"
fi
[[ $("$app/zigzag" --version) == "zigzag $version" ]]
"$app/blazestitch-studio" --help > "$evidence/studio-help.txt"
grep -q 'usage: blazestitch-studio' "$evidence/studio-help.txt"
"$app/zigzag" convert "$source_dir/examples/badge.svg" -o "$evidence/badge.pes" -o "$evidence/badge.png"
"$app/zigzag" info "$evidence/badge.pes" > "$evidence/pes-info.txt"
test -s "$evidence/badge.png"

# Exercise the shipped bridge and its adjacent studio, without a display.
python3 - "$app/blazestitch-mcp" <<'PY'
import json
import subprocess
import sys

request = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
    "protocolVersion": "2024-11-05", "capabilities": {},
    "clientInfo": {"name": "linux-release-check", "version": "1"},
}}
result = subprocess.run([sys.argv[1], "--headless"], input=json.dumps(request) + "\n",
                        text=True, capture_output=True, check=True, timeout=30)
replies = [json.loads(line) for line in result.stdout.splitlines() if line.strip()]
assert any(reply.get("id") == 1 and "result" in reply for reply in replies), result
PY

# Start the real OpenGL editor under Xvfb and require a rendered screenshot.
mkdir -m 700 "$work/runtime"
if ! timeout 60s xvfb-run -a -s '-screen 0 1440x1000x24' dbus-run-session -- \
    env -u WAYLAND_DISPLAY XDG_RUNTIME_DIR="$work/runtime" LIBGL_ALWAYS_SOFTWARE=1 \
    BLAZESTITCH_CAPTURE="$evidence" BLAZESTITCH_CAPTURE_STILL=2 BLAZESTITCH_CAPTURE_SHOW=settings \
    "$app/blazestitch-studio" "$source_dir/examples/badge.svg" --no-mcp \
    > "$evidence/studio-launch.log" 2>&1; then
    cat "$evidence/studio-launch.log" >&2
    exit 1
fi
test -s "$evidence/still-001.png"
echo "Verified $name.tar.gz: CLI, imports/exports, MCP, and graphical launch."
