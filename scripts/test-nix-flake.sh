#!/usr/bin/env bash
# Builds the Nix flake in the official Nix container and checks the result,
# without installing Nix here. The container is removed afterwards; Nix
# downloads about 2 GB into it on each run.
#
# Checks: the packages build and their tests pass, the binaries are real
# files (not wrapper scripts, which the D-Bus caller checks would refuse),
# thumbnails can be made, and laccyd finds its settings schema.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
image=docker.io/nixos/nix:latest

# A copy without target/ and .git: a path: flake copies the whole folder
# into the Nix store, and target/ is gigabytes.
src=$(mktemp -d)
trap 'rm -rf "$src"' EXIT
tar -C "$root" --exclude=./target --exclude=./.git -cf - . | tar -C "$src" -xf -

podman run --rm -v "$src:/src:z" "$image" sh -euc '
    nix() { command nix --extra-experimental-features "nix-command flakes" "$@"; }
    echo "== Building"
    nix build -L --print-out-paths "path:/src#laccy" "path:/src#gnome-shell-extension-laccy" >/tmp/out
    app=$(head -n1 /tmp/out)
    nix flake check path:/src

    echo "== Binaries are not wrappers"
    for bin in "$app"/bin/*; do
        [ "$(head -c4 "$bin")" = "$(printf "\177ELF")" ] || { echo "$bin is not an ELF file" >&2; exit 1; }
    done

    export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run XDG_DATA_DIRS=/nonexistent
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

    echo "== Thumbnail"
    "$app/bin/laccy" --thumbnail image/png </src/data/screenshots/search.png >/tmp/thumb.png
    [ "$(head -c4 /tmp/thumb.png | tail -c3)" = PNG ] || { echo "no PNG thumbnail" >&2; exit 1; }

    echo "== laccyd finds its schema"
    nix shell nixpkgs#dbus -c sh -c "
        conf=\$(dirname \$(command -v dbus-daemon))/../share/dbus-1/session.conf
        dbus-run-session --config-file=\$conf -- sh -c \"$app/bin/laccyd & sleep 2; kill %1\"
    " 2>/tmp/laccyd.log || true
    if grep -q "schema was not found" /tmp/laccyd.log; then
        cat /tmp/laccyd.log >&2
        exit 1
    fi
    [ -f "$HOME/.local/share/laccy/history.db" ] || { echo "laccyd did not start" >&2; cat /tmp/laccyd.log >&2; exit 1; }

    echo "All checks passed."
'
