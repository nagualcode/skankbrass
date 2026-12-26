#!/bin/bash
# Signs the Audio Unit for this machine, puts it where hosts look for it and
# lets Apple's validator have a look at it. --install-only leaves that out.
set -euo pipefail
cd "$(dirname "$0")"
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || { echo 'This build is for Apple Silicon. Run in a native terminal.'; exit 1; }
src=Skankbrass.component
if [[ ! -d "$src" && -d target/bundles/Skankbrass.component ]]; then
    src=target/bundles/Skankbrass.component
fi
test -f "$src/Contents/MacOS/Skankbrass"
plugs="$HOME/Library/Audio/Plug-Ins"
dst="$plugs/Components/Skankbrass.component"
mkdir -p "$plugs/Components"
# Finish signing outside the scan path before the registrar sees the bundle.
stage=$(mktemp -d "$plugs/.skankbrass.XXXXXXXX")
trap 'rmdir "$stage" 2>/dev/null || true' EXIT
unit="$stage/Skankbrass.component"
ditto "$src" "$unit"
xattr -cr "$unit"
chmod +x "$unit/Contents/MacOS/Skankbrass"
codesign --force --sign - "$unit"
codesign --verify --strict "$unit"
if [[ -e "$dst" ]]; then
    # Nothing is deleted: the one before is kept where no host looks.
    old=$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$dst/Contents/Info.plist" 2>/dev/null || echo old)
    keep="$plugs/Skankbrass before/$old $(date +%Y-%m-%d-%H%M%S).component"
    mkdir -p "$(dirname "$keep")"
    mv "$dst" "$keep"
    echo "The one before is now in: $keep"
fi
mv "$unit" "$dst"
killall -9 AudioComponentRegistrar 2>/dev/null || true
echo 'The section is in place. Restart your host.'
if [[ "${1:-}" != "--install-only" ]]; then
    for _ in {1..15}; do
        if auval -a 2>/dev/null | grep -E 'aumu[[:space:]]+SkBr[[:space:]]+JdSn'; then break; fi
        sleep 1
    done
    auval -strict -v aumu SkBr JdSn | tail -4
fi
