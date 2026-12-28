#!/bin/bash
# emulator/build.sh
#
# Compila el emulador de Wavyn - Droid: un QEMU solo con lo que hace falta para el Android oculto. Deja en la carpeta de
# salida `emulator.zip` (lo que descarga la aplicación) y `emulator-sources.zip` (sus fuentes: lo piden la GPL y la LGPL).
#
# En MSYS2 (UCRT64), con los paquetes de .github/workflows/emulator.yml:
#   emulator/build.sh <carpeta de trabajo> <carpeta de salida>

set -euo pipefail

QEMU=11.2.0
QEMU_SHA256=baae6eac4a6dbeffaff194e23f0fe7f72514480071bb2d0f0e9b70c3b4aaded5
VIRGL=1.3.0
VIRGL_SHA256=62441bf5542431c93579beccf0e19012b4d9f244244b562911b06190bdc18e0a

here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1" "$2"
work=$(cd "$1" && pwd)
out=$(cd "$2" && pwd)
prefix=$work/prefix
sources=$work/sources
mkdir -p "$sources"

get() { # dirección, archivo, SHA-256
    [ -f "$sources/$2" ] || /usr/bin/curl -fsSL --retry 3 -o "$sources/$2" "$1"
    echo "$3 *$sources/$2" | sha256sum -c -
}

apply() { # carpeta, proyecto
    for patch in "$here"/patches/"$2"-*.patch; do
        patch -d "$1" -Np1 -i "$patch"
    done
}

get "https://download.qemu.org/qemu-$QEMU.tar.xz" "qemu-$QEMU.tar.xz" "$QEMU_SHA256"
# De MSYS2: GitLab genera el suyo cada vez, y su SHA-256 cambia
get "https://repo.msys2.org/mingw/sources/mingw-w64-virglrenderer-$VIRGL-1.src.tar.zst" \
    "mingw-w64-virglrenderer-$VIRGL-1.src.tar.zst" "$VIRGL_SHA256"

# ── virglrenderer: el OpenGL de Android, en la gráfica del PC ───────────────────────────────────────────────────────

rm -rf "$work"/virglrenderer* "$work/qemu-$QEMU" "$work/build" "$work/emulator" "$prefix"
tar -xOf "$sources/mingw-w64-virglrenderer-$VIRGL-1.src.tar.zst" \
    "mingw-w64-virglrenderer/virglrenderer-$VIRGL.tar.bz2" >"$work/virglrenderer.tar.bz2"
tar -C "$work" -xf "$work/virglrenderer.tar.bz2" 2>/dev/null || true # sus enlaces simbólicos no hacen falta
apply "$work/virglrenderer-$VIRGL" virglrenderer
meson setup --prefix="$(cygpath -m "$prefix")" --buildtype=release --wrap-mode=nodownload \
    "$work/virglrenderer-build" "$work/virglrenderer-$VIRGL"
meson install -C "$work/virglrenderer-build"

# ── QEMU ────────────────────────────────────────────────────────────────────────────────────────────────────────────

tar -C "$work" -xf "$sources/qemu-$QEMU.tar.xz" 2>/dev/null || true
apply "$work/qemu-$QEMU" qemu
mkdir "$work/build"
cd "$work/build"
PKG_CONFIG_PATH=$prefix/lib/pkgconfig:${PKG_CONFIG_PATH:-} "$work/qemu-$QEMU/configure" \
    --target-list=x86_64-softmmu --without-default-features --disable-download --disable-tests --disable-docs \
    --enable-whpx --enable-tools --enable-pixman --enable-png --enable-vnc --enable-vnc-jpeg --enable-gcrypt \
    --enable-slirp --enable-opengl --enable-virglrenderer --enable-zstd --enable-hmp
ninja qemu-system-x86_64.exe qemu-img.exe pc-bios/edk2-x86_64-code.fd

# ── Lo que se reparte ───────────────────────────────────────────────────────────────────────────────────────────────

bin=$work/emulator/bin
share=$work/emulator/share/qemu
licenses=$work/emulator/licenses
mkdir -p "$bin" "$share/keymaps" "$licenses"
cp qemu-system-x86_64.exe qemu-img.exe "$bin"
strip "$bin"/*.exe
cp pc-bios/edk2-x86_64-code.fd "$work/qemu-$QEMU"/pc-bios/{kvmvapic.bin,efi-virtio.rom} "$share"
cp "$work/qemu-$QEMU/pc-bios/keymaps/en-us" "$share/keymaps"
cp "$prefix/bin/libvirglrenderer-1.dll" "$bin"
# De ANGLE (OpenGL ES), que se abren al usarlas
cp "$MINGW_PREFIX"/bin/{libEGL,libGLESv2}.dll "$bin"

# Las bibliotecas de los programas, y las de esas bibliotecas
pending=("$bin"/*)
while [ ${#pending[@]} -gt 0 ]; do
    file=${pending[0]}
    pending=("${pending[@]:1}")
    for library in $(objdump -p "$file" | sed -n 's/.*DLL Name: //p'); do
        if [ -f "$MINGW_PREFIX/bin/$library" ] && [ ! -f "$bin/$library" ]; then
            cp "$MINGW_PREFIX/bin/$library" "$bin"
            pending+=("$bin/$library")
        fi
    done
done

# ── Licencias y fuentes ─────────────────────────────────────────────────────────────────────────────────────────────

cp "$work/qemu-$QEMU/COPYING" "$licenses/qemu.txt"
cp "$work/qemu-$QEMU/COPYING.LIB" "$licenses/qemu-lib.txt"
cp "$work/qemu-$QEMU/pc-bios/edk2-licenses.txt" "$licenses/edk2.txt"
cp "$work/virglrenderer-$VIRGL/COPYING" "$licenses/virglrenderer.txt"

for library in "$bin"/*.dll; do
    pacman -Qqo "$MINGW_PREFIX/bin/$(basename "$library")" 2>/dev/null || true
done | sort -u >"$work/packages.txt"

{
    echo "QEMU $QEMU (GPL-2.0): https://www.qemu.org/"
    echo "virglrenderer $VIRGL (MIT): https://gitlab.freedesktop.org/virgl/virglrenderer"
    while read -r package; do
        info=$(cat "/var/lib/pacman/local/$(pacman -Q "$package" | tr ' ' '-')/desc")
        field() { sed -n "/%$1%/{n;p}" <<<"$info"; }
        echo "$(field BASE) $(field VERSION) ($(field LICENSE)): $(field URL)"
        name=${package#"$MINGW_PACKAGE_PREFIX-"}
        cp -r "$MINGW_PREFIX/share/licenses/$name" "$licenses/" 2>/dev/null || true
        # Las de ANGLE, GCC y winpthreads ocupan cientos de MB, y sus licencias no obligan a repartirlas
        case $name in angleproject | libgcc | libstdc++ | libwinpthread | virglrenderer) continue ;; esac
        source=$(field BASE)-$(field VERSION).src.tar.zst
        [ -f "$sources/$source" ] ||
            /usr/bin/curl -fsSL --retry 3 -o "$sources/$source" "https://repo.msys2.org/mingw/sources/$source" >&2
    done <"$work/packages.txt"
    echo
    echo "Las fuentes están en emulator-sources.zip, junto a este archivo en"
    echo "https://github.com/Wavyn-Software/Wavyn-Droid/releases"
} >"$work/emulator/NOTICE.txt"

mkdir -p "$sources/emulator"
cp -r "$here/build.sh" "$here/patches" "$sources/emulator"
rm -f "$out"/emulator*.zip
(cd "$work/emulator" && zip -qr9 "$out/emulator.zip" .)
(cd "$sources" && zip -qr0 "$out/emulator-sources.zip" .)
cat "$work/emulator/NOTICE.txt"
sha256sum "$out"/*.zip
stat -c '%s %n' "$out"/*.zip
