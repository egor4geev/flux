#!/bin/bash
# The downloads of a release (part 10.8), from a Flux.app made by scripts/bundle-macos.sh:
#
#   scripts/package-macos.sh <Flux.app> <folder>
#     → <folder>/Flux-<version>-macos-<arch>.zip   the update archive Flux downloads itself
#     → <folder>/Flux-<version>-macos-<arch>.dmg   the first install: Flux and Applications
#
# The version is the bundle's (CFBundleShortVersionString), the processor its binary's (aarch64 or
# x86_64). The zip is made by ditto, which keeps what the signature covers (extended attributes,
# symlinks, modes); the disk image is compressed (ULMO, readable since macOS 10.15) and opens as
# "Flux <version>": Flux, an arrow, Applications over the mountains (scripts/dmg). Prints the two paths.
set -euo pipefail

if [ $# -ne 2 ]; then
    echo "usage: $0 <Flux.app> <folder>" >&2
    exit 2
fi
APP=$(cd "$1" && pwd)
mkdir -p "$2"
OUT=$(cd "$2" && pwd)

VERSION=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")
EXECUTABLE=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$APP/Contents/Info.plist")
case "$(lipo -archs "$APP/Contents/MacOS/$EXECUTABLE")" in
    arm64) ARCH=aarch64 ;;
    x86_64) ARCH=x86_64 ;;
    *)
        echo "error: $APP is neither arm64 nor x86_64 alone: $(lipo -archs "$APP/Contents/MacOS/$EXECUTABLE")" >&2
        exit 1
        ;;
esac
NAME=Flux-$VERSION-macos-$ARCH

# A broken signature would only show on the user's Mac.
codesign --verify --deep --strict "$APP"

ZIP=$OUT/$NAME.zip
rm -f "$ZIP"
ditto -c -k --keepParent --sequesterRsrc "$APP" "$ZIP"

DMG=$OUT/$NAME.dmg
VOLUME="Flux $VERSION"
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d "${TMPDIR:-/tmp}/flux-dmg.XXXXXX")
MOUNT=
cleanup() {
    [ -z "$MOUNT" ] || hdiutil detach -quiet -force "$MOUNT" || true
    rm -rf "$WORK"
}
trap cleanup EXIT

# Virus scanners and Spotlight look into a new image and hold it for a moment ("Resource busy").
again() {
    local try
    for try in 1 2 3 4 5 6; do
        "$@" && return 0
        sleep "$try"
    done
    echo "error: $* failed" >&2
    return 1
}

STAGE=$WORK/stage
mkdir -p "$STAGE/.background"
ditto "$APP" "$STAGE/Flux.app"
ln -s /Applications "$STAGE/Applications"
cp "$HERE/dmg/background.tiff" "$STAGE/.background/"
ICON=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$APP/Contents/Info.plist")
cp "$APP/Contents/Resources/${ICON%.icns}.icns" "$STAGE/.VolumeIcon.icns"
# The place for the window's layout: the image is made as large as its files.
mkfile 64k "$STAGE/.DS_Store"

# A writable image first: the layout names the picture by its place on the mounted volume.
again hdiutil create -quiet -volname "$VOLUME" -srcfolder "$STAGE" -fs HFS+ -format UDRW -ov "$WORK/rw.dmg"
again hdiutil attach "$WORK/rw.dmg" -nobrowse -noautoopen -readwrite -plist >"$WORK/mounted.plist" 2>"$WORK/attach.txt" || {
    cat "$WORK/attach.txt" >&2
    exit 1
}
MOUNT=$(python3 -c 'import plistlib, sys
print(next(e["mount-point"] for e in plistlib.load(open(sys.argv[1], "rb"))["system-entities"] if "mount-point" in e))' "$WORK/mounted.plist")
if [ "$MOUNT" != "/Volumes/$VOLUME" ]; then
    echo "error: another volume named «$VOLUME» is mounted: eject it" >&2
    exit 1
fi
python3 "$HERE/dmg/layout.py" "$MOUNT"
python3 "$HERE/dmg/layout.py" "$MOUNT" --check >"$WORK/layout.txt"
rm -rf "$MOUNT/.fseventsd" "$MOUNT/.Trashes"
sync
# Spotlight can hold the volume for longer than that. All of it is on the disk by now, so the last
# try doesn't ask.
again hdiutil detach -quiet "$MOUNT" || {
    sync
    hdiutil detach -quiet -force "$MOUNT"
}
MOUNT=
rm -f "$DMG"
again hdiutil convert "$WORK/rw.dmg" -quiet -format ULMO -ov -o "$DMG"

echo "$ZIP"
echo "$DMG"
