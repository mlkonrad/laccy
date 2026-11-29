#!/usr/bin/env bash
# Builds packaging/arch/PKGBUILD with makepkg in a throwaway Arch Linux
# container, runs its check() (the test suite) and namcap, Arch's package
# checker. The package lands in target/arch/.
#
#   scripts/test-arch-package.sh          build the released tarball the
#                                         PKGBUILD names, checking its sha256
#   scripts/test-arch-package.sh --local  build this checkout instead, as the
#                                         version in the PKGBUILD, to try a
#                                         change before tagging a release
#                                         (skips the checksum)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
image=docker.io/library/archlinux:latest

local_build=false
for arg in "$@"; do
    case $arg in
        --local) local_build=true ;;
        *) echo "Unknown option $arg" >&2; exit 1 ;;
    esac
done

out=$root/target/arch
rm -rf "$out" && mkdir -p "$out"
cp "$root/packaging/arch/PKGBUILD" "$out/"
makepkg_opts=()
if $local_build; then
    pkgver=$(sed -n 's/^pkgver=//p' "$out/PKGBUILD")
    # makepkg uses a file with the source's name in its folder instead of
    # downloading it.
    echo "Packing this checkout as laccy-$pkgver.tar.gz"
    tar -C "$root" --exclude=./target --exclude=./.git \
        --transform="s|^\./|laccy-$pkgver/|" -czf "$out/laccy-$pkgver.tar.gz" .
    makepkg_opts+=(--skipchecksums)
fi

# The thumbnail tests decode images with glycin, which starts a bwrap
# sandbox; a rootless container can only do that with --privileged.
podman run --rm --privileged -v "$out:/build:z" "$image" bash -euc '
    # A pacman hook may report "command failed to execute correctly" here:
    # some hooks cannot run in a container, and it does not affect the build.
    pacman -Syu --noconfirm --needed base-devel namcap >/dev/null
    deps=$(source /build/PKGBUILD && printf "%s\n" "${depends[@]}" "${makedepends[@]}")
    pacman -S --noconfirm --needed $deps >/dev/null
    # makepkg refuses to run as root.
    useradd -m builder && chown -R builder /build
    su builder -c "cd /build && makepkg --noconfirm '"${makepkg_opts[*]:-}"'"
    echo "== namcap"
    namcap /build/PKGBUILD /build/*.pkg.tar.zst || true
'
echo "Package in $out:"
ls "$out"/*.pkg.tar.zst
