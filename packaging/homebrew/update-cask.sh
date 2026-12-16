#!/bin/bash
# Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
# Point the Homebrew cask at a release: writes Casks/zigzag.rb in the tap
# (github.com/LordTricker/homebrew-blazestitch) for the version and the checksum of
# its disk image, and pushes it. publish-release.sh runs this after a
# release is out; run it by hand to redo one:
#
#   packaging/homebrew/update-cask.sh 0.1.3 <sha256 of BlazeStitch-0.1.3.dmg>
#   packaging/homebrew/update-cask.sh 0.1.3 <sha256> --print   # just show the cask
#
# With the tap, people install and update BlazeStitch with:
#
#   brew install --cask LordTricker/blazestitch/blazestitch
#
# One-time setup (the tap is an ordinary public repository; brew finds it
# by its name):
#
#   gh repo create LordTricker/homebrew-blazestitch --public \
#       --description "Homebrew tap for BlazeStitch, the machine embroidery editor"
#
# Until it exists this says so and does nothing: a release doesn't wait
# for it.
set -euo pipefail

version=${1:-}
sha=${2:-}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$sha" =~ ^[0-9a-f]{64}$ ]] || {
    echo "Usage: $0 <version x.y.z> <sha256 of BlazeStitch-x.y.z.dmg> [--print]" >&2
    exit 1
}
tap=LordTricker/homebrew-blazestitch
IFS=. read -r major minor patch <<< "$version"

cask() {
    cat <<RUBY
cask "zigzag" do
  version "$version"
  sha256 "$sha"

  url "https://github.com/LordTricker/BlazeStitch/releases/download/v#{version}/BlazeStitch-#{version}.dmg"
  name "BlazeStitch"
  desc "Machine embroidery editor: SVG to stitches, by hand or by agent"
  homepage "https://github.com/LordTricker/BlazeStitch"

  livecheck do
    url :url
    strategy :github_latest
  end

RUBY
    # Releases before 0.1.3 have no updater: Homebrew must still offer
    # their upgrades without requiring --greedy.
    if (( 10#$major > 0 || 10#$minor > 1 || (10#$minor == 1 && 10#$patch >= 3) )); then
        cat <<'RUBY'
  # BlazeStitch updates itself (BlazeStitch > Check for Updates): brew leaves a
  # newer copy alone unless asked to upgrade it (--greedy).
  auto_updates true
RUBY
    fi
    cat <<'RUBY'
  depends_on :macos

  app "BlazeStitch.app"

  # The version before the last in-app update, kept to go back to.
  uninstall delete: "#{appdir}/.BlazeStitch-previous"

  zap trash: "~/Library/Application Support/BlazeStitch"
end
RUBY
}

if [[ "${3:-}" == "--print" ]]; then
    cask
    exit 0
fi
command -v gh >/dev/null || { echo "Install the GitHub CLI: https://cli.github.com/" >&2; exit 1; }
if ! gh repo view "$tap" >/dev/null 2>&1; then
    echo "No Homebrew tap yet ($tap): the cask wasn't updated."
    echo "To make one:  gh repo create $tap --public"
    echo "Then:         $0 $version $sha"
    exit 0
fi
# The tap is pushed the way this repository's origin is, and committed under
# its author: an origin through an SSH host alias (git@github-<name>:, for
# another account's key) reaches the tap through the same alias, where
# plain github.com would push with the default key and be refused.
repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
origin=$(git -C "$repo_root" remote get-url origin 2>/dev/null || true)
push_url=
if [[ "$origin" =~ ^(git@[^:]+):LordTricker/BlazeStitch(\.git)?$ ]]; then
    push_url="${BASH_REMATCH[1]}:$tap.git"
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
gh repo clone "$tap" "$work/tap" -- --quiet 2>/dev/null || git clone --quiet "https://github.com/$tap.git" "$work/tap"
[[ -z "$push_url" ]] || git -C "$work/tap" remote set-url --push origin "$push_url"
for key in user.name user.email; do
    value=$(git -C "$repo_root" config "$key" 2>/dev/null || true)
    [[ -z "$value" ]] || git -C "$work/tap" config "$key" "$value"
done
mkdir -p "$work/tap/Casks"
cask > "$work/tap/Casks/zigzag.rb"
cd "$work/tap"
if [[ ! -f README.md ]]; then
    cat > README.md <<'MARKDOWN'
# BlazeStitch for Homebrew

[BlazeStitch](https://github.com/LordTricker/BlazeStitch) is a machine embroidery editor.
Requires macOS 11 or later, on Apple Silicon or Intel.

Install:

```sh
brew install --cask LordTricker/blazestitch/blazestitch
```

Update through Homebrew:

```sh
brew update
brew upgrade --cask --greedy LordTricker/blazestitch/blazestitch
```

BlazeStitch 0.1.3 and later can also install updates from inside the app:
BlazeStitch > Check for Updates.

The cask uses the signed, notarized DMG and its SHA-256 checksum from
[BlazeStitch's releases](https://github.com/LordTricker/BlazeStitch/releases).
MARKDOWN
fi
git add -A
if git diff --cached --quiet; then
    echo "The cask is already at $version."
    exit 0
fi
git commit --quiet -m "zigzag $version"
git push --quiet origin HEAD
echo "Homebrew: brew install --cask LordTricker/blazestitch/blazestitch  (now $version)"
