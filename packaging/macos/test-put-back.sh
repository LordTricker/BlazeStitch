#!/bin/bash
# Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
# Try the put-back for real: an "update" that quits as it starts (as a
# release that fails at launch would), with a working BlazeStitch kept beside
# it, opened by the updater's own relaunch step and the real `open`. The
# kept app has to end up back in place, open, and say what happened.
#
#   packaging/macos/test-put-back.sh
#
# A BlazeStitch window opens for a few seconds (the old app, saying an update
# didn't open) and closes by itself; its picture is left at
# dist/put-back.png. Both apps run with a scratch home folder: your
# settings, your open documents and a BlazeStitch that's already running are
# left alone. Needs dist/BlazeStitch.app (it builds one if there isn't).
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname) == Darwin ]] || { echo "Run this on a Mac." >&2; exit 1; }

if ! grep -q "zigzag-self-check ok" dist/BlazeStitch.app/Contents/MacOS/blazestitch-studio 2>/dev/null; then
    bash packaging/macos/make-app.sh
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/zigzag-put-back-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
new=99.0.0
apps="$work/Applications"
keep="$apps/.BlazeStitch-previous"
mkdir -p "$keep" "$work/home" "$work/shots"

# The version before, kept as the updater keeps it.
cp -R dist/BlazeStitch.app "$keep/BlazeStitch.kept"
codesign --force --deep --sign - "$keep/BlazeStitch.kept" 2>/dev/null
printf %s "$new" > "$keep/pending"

# The "update": BlazeStitch's bundle around a program that quits at once, as a
# Rust program that fails while starting does (exit code 101).
cp -R dist/BlazeStitch.app "$apps/BlazeStitch.app"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $new" "$apps/BlazeStitch.app/Contents/Info.plist"
cat > "$work/fails.c" <<'C'
#include <stdio.h>
int main(void) { fputs("a failure while starting, made on purpose\n", stderr); return 101; }
C
cc -o "$apps/BlazeStitch.app/Contents/MacOS/blazestitch-studio" "$work/fails.c"
codesign --force --deep --sign - "$apps/BlazeStitch.app" 2>/dev/null

# `open`, with the scratch home folder; and the old app takes a picture of
# itself three seconds in and quits (see src/studio/capture.rs).
cat > "$work/open.sh" <<SH
#!/bin/sh
exec /usr/bin/open -n --env HOME="$work/home" --env BLAZESTITCH_CAPTURE="$work/shots" --env BLAZESTITCH_CAPTURE_STILL=3 "\$@"
SH
chmod +x "$work/open.sh"

BLAZESTITCH_TEST_APP="$apps/BlazeStitch.app" BLAZESTITCH_TEST_OPENER="$work/open.sh" \
    cargo test --features gui --bin blazestitch-studio -- --ignored --exact update::tests::puts_the_old_app_back_for_real

for _ in $(seq 1 60); do
    [[ -s "$work/shots/still-001.png" ]] && break
    sleep 0.5
done
[[ -s "$work/shots/still-001.png" ]] || { echo "The old app took no picture of itself." >&2; exit 1; }
cp "$work/shots/still-001.png" dist/put-back.png
echo "An update that quit as it started had the old app put back; what it said is in dist/put-back.png."
