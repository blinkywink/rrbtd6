#!/bin/sh
# Packs the Linux launcher and game into one AppImage, then checks that it starts (--version).
# The release workflow's linux job runs this; pull requests that change it run it too (pr.yml).
#
#     sh tools/package_appimage.sh <launcher binary> <game binary> <output .AppImage>
#
# Running the AppImage starts the launcher (as RustTD6 in RustTD6-linux.tar.gz does); with --game first
# it starts the bundled game program instead. Nothing else is bundled: the X11, OpenGL and ALSA
# libraries come from the system, as for the other Linux downloads. Build on the oldest Ubuntu the
# release supports (the linux job's ubuntu-22.04) so its glibc works on newer systems.
#
# appimagetool is a pinned release, checked by SHA-256. The AppImage runtime is taken from the front
# of that same file (appimagetool is itself an AppImage), so nothing is downloaded unpinned.
set -eu
cd "$(dirname "$0")/.."

[ $# -eq 3 ] || { echo "usage: sh tools/package_appimage.sh <launcher> <game> <output.AppImage>" >&2; exit 2; }
launcher=$1 game=$2 out=$3

TOOL_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
TOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tool=$work/appimagetool
curl -fsSL --retry 3 -o "$tool" "$TOOL_URL"
echo "$TOOL_SHA256  $tool" | sha256sum -c -
chmod +x "$tool"
# The runtime: the ELF part before the squashfs, which ends where its section headers end.
python3 -I - "$tool" "$work/runtime" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
assert data[:4] == b"\x7fELF" and data[4] == 2, "appimagetool is not a 64-bit ELF file"
shoff, = struct.unpack_from("<Q", data, 0x28)
shentsize, shnum = struct.unpack_from("<HH", data, 0x3A)
end = shoff + shentsize * shnum
assert data[end:end + 4] == b"hsqs", "no squashfs after the runtime"
open(sys.argv[2], "wb").write(data[:end])
PY

app=$work/RustTD6.AppDir
mkdir -p "$app/usr/bin"
cp "$launcher" "$app/usr/bin/RustTD6"
cp "$game" "$app/usr/bin/rrbtd6-linux"
chmod +x "$app/usr/bin/RustTD6" "$app/usr/bin/rrbtd6-linux"
cp assets/icon/rusttd6.png "$app/rusttd6.png"
cat > "$app/rusttd6.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=RustTD6
Comment=Tower defense, played with data from your own BTD6 install
Exec=RustTD6
Icon=rusttd6
Categories=Game;StrategyGame;
Terminal=false
EOF
cat > "$app/AppRun" <<'EOF'
#!/bin/sh
here=$(dirname "$(readlink -f "$0")")
if [ "${1:-}" = "--game" ]; then
  shift
  exec "$here/usr/bin/rrbtd6-linux" "$@"
fi
exec "$here/usr/bin/RustTD6" "$@"
EOF
chmod +x "$app/AppRun"

# (APPIMAGE_EXTRACT_AND_RUN: no FUSE needed on the build machine.)
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$tool" --no-appstream --runtime-file "$work/runtime" "$app" "$out"
chmod +x "$out"

# Smoke test: both programs inside start and report a version.
want=$(tr -d ' \r\n' < VERSION)
for args in "--version" "--game --version"; do
  # shellcheck disable=SC2086
  got=$(APPIMAGE_EXTRACT_AND_RUN=1 "$out" $args)
  echo "$out $args: $got"
  case "$got" in
    *"$want"*) ;;
    *) echo "package_appimage.sh: '$out $args' printed '$got', not version $want" >&2; exit 1 ;;
  esac
done
