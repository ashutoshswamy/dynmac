#!/bin/sh
# Builds dynmac.app next to this script.
set -e
cd "$(dirname "$0")"
# Keep your home folder's name out of the program.
RUSTFLAGS="--remap-path-prefix=$HOME=~" cargo build --release
mkdir -p dynmac.app/Contents/MacOS dynmac.app/Contents/Resources target/dynmac.iconset
cp Info.plist dynmac.app/Contents/
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        [ $scale = 1 ] && suffix= || suffix=@2x
        sips -s format png -z $((size * scale)) $((size * scale)) logo/dynmac-icon.svg \
            --out "target/dynmac.iconset/icon_${size}x${size}$suffix.png" >/dev/null
    done
done
iconutil -c icns target/dynmac.iconset -o dynmac.app/Contents/Resources/dynmac.icns
touch dynmac.app # or Finder keeps showing the old icon
# A new file each time: macOS may kill a signed program that is overwritten in place.
rm -f dynmac.app/Contents/MacOS/dynmac
cp target/release/dynmac dynmac.app/Contents/MacOS/
# With a real certificate, macOS remembers the permissions you gave after a rebuild.
identity=$(security find-identity -v -p codesigning | awk '/Apple Development/ { print $2; exit }')
codesign --force --timestamp=none --sign "${identity:--}" dynmac.app ||
    codesign --force --sign - dynmac.app
echo "Built $PWD/dynmac.app"
