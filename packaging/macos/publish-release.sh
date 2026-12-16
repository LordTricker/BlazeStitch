#!/bin/bash
# Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
# Build and publish a signed Mac release; --existing reuses the current DMG.
set -euo pipefail
cd "$(dirname "$0")/../.."

existing=0
case "${1:-}" in
    --existing) existing=1 ;;
    -h|--help) echo "Usage: bash packaging/macos/publish-release.sh [--existing]"; exit 0 ;;
    "") ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
esac
[[ $# -le 1 ]] || { echo "Too many arguments" >&2; exit 1; }
[[ $(uname) == Darwin ]] || { echo "Run this on a Mac." >&2; exit 1; }
command -v gh >/dev/null || { echo "Install the GitHub CLI: https://cli.github.com/" >&2; exit 1; }
gh auth status >/dev/null

repo=LordTricker/BlazeStitch
remote=$(git remote get-url origin)
# (git@github-<name>: is an SSH host alias for github.com, for pushing
# with another account's key.)
case "$remote" in
    git@github.com:LordTricker/BlazeStitch.git|git@github.com:LordTricker/BlazeStitch|https://github.com/LordTricker/BlazeStitch.git|https://github.com/LordTricker/BlazeStitch) ;;
    git@github-*:LordTricker/BlazeStitch.git|git@github-*:LordTricker/BlazeStitch) ;;
    *) echo "origin must point to $repo." >&2; exit 1 ;;
esac
[[ $(git branch --show-current) == main ]] || { echo "Check out main first." >&2; exit 1; }
[[ -z $(git status --porcelain) ]] || { echo "Commit all changes first." >&2; exit 1; }
head=$(git rev-parse HEAD)
remote_head=$(git ls-remote --exit-code origin refs/heads/main | cut -f1)
[[ "$head" == "$remote_head" ]] || { echo "Push main to origin first." >&2; exit 1; }
# BlazeStitch's own release: it talks to zigzag.diy and looks for updates among
# BlazeStitch's releases (a build without this leaves both alone).
export BLAZESTITCH_OFFICIAL_BUILD=1

version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Expected a stable x.y.z version." >&2; exit 1; }
tag="v$version"
notes="packaging/releases/$version.md"
[[ -f "$notes" ]] || { echo "Write $notes first." >&2; exit 1; }
if git rev-parse --verify --quiet "refs/tags/$tag" >/dev/null; then
    echo "$tag already exists locally; refusing to replace it." >&2
    exit 1
fi
remote_tag=$(git ls-remote --tags origin "refs/tags/$tag")
[[ -z "$remote_tag" ]] || { echo "$tag already exists on GitHub." >&2; exit 1; }

# The web release builds from this same tag, with three independent lockfiles.
# Check them before signing a DMG or reusing one built from this commit.
for manifest in wasm/Cargo.toml wasm/editor/Cargo.toml wasm/editor/icons/Cargo.toml; do
    cargo tree --manifest-path "$manifest" --locked --depth 0 >/dev/null
done

if [[ $existing == 0 ]]; then
    bash packaging/macos/make-app.sh --release
fi
[[ -z $(git status --porcelain) ]] || { echo "The build changed tracked files; commit and rebuild first." >&2; exit 1; }
dmg="dist/BlazeStitch-$version.dmg"
[[ -f "$dmg" ]] || { echo "Missing $dmg" >&2; exit 1; }
hdiutil verify "$dmg"
codesign --verify --strict "$dmg"
xcrun stapler validate "$dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
# Signed and notarized isn't the same as working: before anything is
# tagged, the app in the image is run, and the updater is tried.
bash packaging/macos/smoke-test.sh "$dmg"
if [[ "${SKIP_TESTS:-}" != 1 ]]; then
    cargo test --features gui
    bash packaging/macos/test-update.sh
    [[ -z $(git status --porcelain) ]] || { echo "The tests changed tracked files; commit and rebuild first." >&2; exit 1; }
fi
cp "$dmg" dist/BlazeStitch.dmg
(
    cd dist
    shasum -a 256 "BlazeStitch-$version.dmg" BlazeStitch.dmg > SHA256SUMS.txt
)

git tag -a "$tag" -m "BlazeStitch $version" "$head"
git push origin "refs/tags/$tag"
# Keep incomplete uploads out of the public latest-download link.
gh release create "$tag" --repo "$repo" --verify-tag --draft \
    --title "BlazeStitch $version" --notes-file "$notes" \
    "$dmg" dist/BlazeStitch.dmg dist/SHA256SUMS.txt
gh release edit "$tag" --repo "$repo" --draft=false --latest
echo "Download: https://github.com/$repo/releases/latest/download/BlazeStitch.dmg"
# (Copies of BlazeStitch from this release on find it themselves: BlazeStitch >
# Check for Updates reads the release just published. Nothing to do.)
# The Homebrew cask, if there's a tap for it: never a reason to fail a
# release that's already out.
bash packaging/homebrew/update-cask.sh "$version" \
    "$(awk -v f="BlazeStitch-$version.dmg" '$2 == f { print $1 }' dist/SHA256SUMS.txt)" \
    || echo "The Homebrew cask wasn't updated: run packaging/homebrew/update-cask.sh by hand." >&2
