#!/bin/bash
# Double-click in Finder to build BlazeStitch.app and install it in /Applications.
cd "$(dirname "$0")/../.." || exit 1
echo "Building BlazeStitch from $(pwd)…"
echo
if packaging/macos/make-app.sh --install; then
    echo
    echo "Done. Quit BlazeStitch if it's open, then open it again from Applications."
else
    echo
    echo "The build failed — review the error messages above."
fi
