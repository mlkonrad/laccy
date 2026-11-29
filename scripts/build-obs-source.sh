#!/usr/bin/env bash
# Makes the files for the openSUSE package in the Open Build Service (OBS):
# target/obs/ gets the release tarball, the crates tarball (OBS builds
# offline) and packaging/opensuse/laccy.spec with Version set from
# Cargo.toml, and laccy.changes. The version's tag must exist.
#
#   scripts/build-obs-source.sh          make the files
#   scripts/build-obs-source.sh --test   also build the RPMs in an openSUSE
#                                        Tumbleweed container with no
#                                        network, like OBS, and run rpmlint
#   scripts/build-obs-source.sh --obs-checkout DIR
#                                        start from the package as it is on
#                                        OBS (an osc checkout): its
#                                        laccy.changes has the history, and
#                                        its tarballs are reused if they are
#                                        for this version
#   scripts/build-obs-source.sh --local --test
#                                        build this checkout instead of the
#                                        release, to try a change before
#                                        tagging; the files go to
#                                        target/obs-local/ and are not for
#                                        uploading
#
# Uploading is left to you (see the end of this script's output), or to
# .github/workflows/obs.yml for releases.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
image=registry.opensuse.org/opensuse/tumbleweed:latest
test_image=localhost/laccy-obs-build:tumbleweed

test_build=false
local_build=false
checkout=
while (($#)); do
    case $1 in
        --test) test_build=true ;;
        --local) local_build=true ;;
        --obs-checkout)
            [[ $# -ge 2 && -d $2 ]] || { echo "--obs-checkout needs a directory" >&2; exit 1; }
            checkout=$(cd "$2" && pwd); shift ;;
        *) echo "Unknown option $1" >&2; exit 1 ;;
    esac
    shift
done

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n1)
tag=v$version
out=$root/target/obs
tarball_time() { git -C "$root" log -1 --format=%ct "$tag"; }
if $local_build; then
    $test_build || { echo "--local is only for --test." >&2; exit 1; }
    [[ -z $checkout ]] || { echo "--local can't be used with --obs-checkout." >&2; exit 1; }
    out=$root/target/obs-local
    tarball_time() { git -C "$root" log -1 --format=%ct HEAD; }
    rm -rf "$out"
else
    git -C "$root" rev-parse -q --verify "refs/tags/$tag" >/dev/null ||
        { echo "No tag $tag; release first." >&2; exit 1; }
fi

mkdir -p "$out"
tarball=$out/laccy-$version.tar.gz
vendor=$out/vendor.tar.xz

if $local_build; then
    echo "Packing this checkout as $(basename "$tarball")"
    tar -C "$root" --exclude=./target --exclude=./.git \
        --transform="s|^\./|laccy-$version/|" -czf "$tarball" .
fi

# Reuse the tarballs OBS already has for this version: the crates tarball
# isn't byte-for-byte reproducible across cargo versions, and a new one
# would only cause a rebuild.
if [[ -n $checkout && -f $checkout/laccy-$version.tar.gz && -f $checkout/vendor.tar.xz ]] &&
    grep -q "^Version: *$version\$" "$checkout/laccy.spec" 2>/dev/null; then
    cp "$checkout/laccy-$version.tar.gz" "$tarball"
    cp "$checkout/vendor.tar.xz" "$vendor"
    echo "$version" >"$vendor.version"
    echo "Took the tarballs for $version from $checkout"
fi

# The tarball GitHub serves for the tag, so it matches the spec's Source0 URL.
if [[ ! -f $tarball ]]; then
    echo "Downloading $(basename "$tarball")"
    curl -fsSL -o "$tarball.part" "https://github.com/mlkonrad/laccy/archive/$tag/laccy-$version.tar.gz"
    mv "$tarball.part" "$tarball"
fi

# vendor.tar.xz has no version in its name, so remake it when the version
# changes. The stamp records which version it was made for.
if [[ ! -f $vendor || $(cat "$vendor.version" 2>/dev/null) != "$version" ]]; then
    echo "Making $(basename "$vendor") (cargo vendor)"
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    tar -C "$tmp" -xzf "$tarball"
    (cd "$tmp/laccy-$version" && cargo vendor --locked --versioned-dirs vendor >/dev/null)
    tar -C "$tmp/laccy-$version" --sort=name --mtime="@$(tarball_time)" \
        --owner=0 --group=0 --numeric-owner -cJf "$vendor" vendor
    echo "$version" >"$vendor.version"
    rm -rf "$tmp"
    trap - EXIT
fi

sed "s/^Version:\( *\).*/Version:\1$version/" "$root/packaging/opensuse/laccy.spec" >"$out/laccy.spec"
echo "Wrote laccy.spec for $version"

# OBS turns laccy.changes into the RPM's %changelog. A version without an
# entry gets one pointing to its release notes, dated like the tag.
changes=$root/packaging/opensuse/laccy.changes
[[ -n $checkout && -f $checkout/laccy.changes ]] && changes=$checkout/laccy.changes
if grep -q "version $version:\$\|Update to $version:\$" "$changes"; then
    cp "$changes" "$out/laccy.changes"
else
    tag_time=$(tarball_time)
    trailer=$(sed -n '2s/^.* - \(.*>\)$/\1/p' "$changes")
    {
        echo "-------------------------------------------------------------------"
        echo "$(LC_ALL=C TZ=UTC date -d "@$tag_time" '+%a %b %e %H:%M:%S UTC %Y') - $trailer"
        echo
        echo "- Update to $version:"
        echo "  https://github.com/mlkonrad/laccy/releases/tag/$tag"
        echo
        cat "$changes"
    } >"$out/laccy.changes"
    echo "Added a laccy.changes entry for $version"
fi

if $test_build; then
    if ! podman image exists "$test_image"; then
        echo "Making $test_image with the build dependencies"
        podman build -t "$test_image" -f - "$out" <<EOF
FROM $image
COPY laccy.spec /tmp/laccy.spec
RUN zypper -n install --no-recommends rpm-build rpmlint && \
    rpmspec -q --buildrequires /tmp/laccy.spec | tr -d ' ' | \
        xargs zypper -n install --no-recommends && \
    zypper clean -a
EOF
    fi
    echo "Building the RPMs with no network, like OBS"
    rm -rf "$out/test" && mkdir -p "$out/test"
    podman run --rm --network=none -v "$out:/build:z" "$test_image" bash -euc '
        rpmbuild -ba /build/laccy.spec \
            --define "_sourcedir /build" --define "_topdir /tmp/rpmbuild"
        cp /tmp/rpmbuild/RPMS/*/*.rpm /tmp/rpmbuild/SRPMS/*.rpm /build/test/
        rpmlint /build/test/*.rpm || true
    '
    echo "Test RPMs in $out/test"
fi

$local_build && exit 0

cat <<EOF

OBS files ready in $out:
  laccy.spec  laccy.changes  laccy-$version.tar.gz  vendor.tar.xz

To upload (Fedora: sudo dnf install osc), from a checkout of the package:
  osc checkout home:mlkonrad laccy && cd home:mlkonrad/laccy
  cp $out/{laccy.spec,laccy.changes,laccy-$version.tar.gz,vendor.tar.xz} .
  osc addremove && osc commit -m "Update to $version"
EOF
