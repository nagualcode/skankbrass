#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || { echo 'This build is for Apple Silicon. Run in a native terminal.'; exit 1; }
src=Skankbrass.component
dest="$HOME/Library/Audio/Plug-Ins/Components"
if [[ ! -d "$src" && -d target/bundles/Skankbrass.component ]]; then
    src=target/bundles/Skankbrass.component
fi
test -f "$src/Contents/MacOS/Skankbrass"
mkdir -p "$dest"
if [[ -e "$dest/Skankbrass.component" ]]; then
    echo 'Skankbrass is already installed. Move the previous component out of the Components folder first.'
    exit 1
fi
dst="$dest/Skankbrass.component"
ditto "$src" "$dst"
chmod +x "$dst/Contents/MacOS/Skankbrass"
codesign --force --sign - "$dst"
codesign --verify --strict "$dst"
echo 'All four chairs are in place. Restart your DAW after validation.'
auval -strict -v aumu SkBr JdSn
