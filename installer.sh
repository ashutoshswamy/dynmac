#!/bin/sh
# Builds dynmac.dmg: a window where you drag the app to Applications.
set -e
cd "$(dirname "$0")"
./bundle.sh

work=target/installer
rm -rf "$work"
mkdir -p "$work"
ditto dynmac.app "$work/dynmac.app"
# A development certificate carries your email address and is not trusted on other
# Macs, so the shared copy is signed without one.
codesign --force --sign - "$work/dynmac.app"

sips -s format png installer/background.svg --out "$work/background.png" >/dev/null
sips -s format png -z 740 1280 installer/background.svg --out "$work/background@2x.png" >/dev/null

# dmgbuild writes the window layout without needing control of Finder.
[ -x target/dmgbuild/bin/dmgbuild ] || {
    python3 -m venv target/dmgbuild
    target/dmgbuild/bin/pip -q --disable-pip-version-check install dmgbuild==2.0.0
}
target/dmgbuild/bin/dmgbuild -s installer/settings.py \
    -D app="$work/dynmac.app" -D background="$work/background.png" dynmac dynmac.dmg
echo "Built $PWD/dynmac.dmg"
