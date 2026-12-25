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
dst="$dest/Skankbrass.component"
if [[ -e "$dst" ]]; then
    echo 'Skankbrass is already installed. Move the previous component out of the Components folder first.'
    exit 1
fi
# Finish signing outside the scan path before the AU registrar sees the bundle.
stage=$(mktemp -d "$HOME/Library/Audio/Plug-Ins/.skankbrass.XXXXXXXX")
trap 'rmdir "$stage" 2>/dev/null || true' EXIT
unit="$stage/Skankbrass.component"
ditto "$src" "$unit"
chmod +x "$unit/Contents/MacOS/Skankbrass"
codesign --force --sign - "$unit"
codesign --verify --strict "$unit"
mv "$unit" "$dst"
echo 'All four chairs are in place. Restart your DAW after validation.'
if [[ "${1:-}" != "--install-only" ]]; then
    for attempt in {1..15}; do
        if auval -a | grep -E 'aumu[[:space:]]+SkBr[[:space:]]+JdSn'; then break; fi
        sleep 1
    done
    auval -strict -v aumu SkBr JdSn
fi
