#!/usr/bin/env bash
# Removes what install-dev.sh installed. The clipboard history in
# ~/.local/share/laccy and the settings in dconf are kept.
set -euo pipefail

bin_dir="$HOME/.local/bin"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
uuid="laccy@mlkonrad.github.com"

ext_dir="$data_dir/gnome-shell/extensions/$uuid"
# Only the link install-dev.sh made; an extension from extensions.gnome.org stays.
if [ -L "$ext_dir" ]; then
    gnome-extensions disable "$uuid" 2>/dev/null || true
    rm -f "$ext_dir"
fi
pkill -x laccyd || true
pkill -x laccy-wayland || true

rm -f "$bin_dir/laccy" "$bin_dir/laccyd" "$bin_dir/laccy-wayland" \
    "$data_dir/applications/io.github.mlkonrad.Laccy.desktop" \
    "$data_dir/dbus-1/services/io.github.mlkonrad.Laccy.Daemon.service" \
    "$data_dir/icons/hicolor/scalable/apps/io.github.mlkonrad.Laccy.svg"
# Without the schema install-dev.sh added, a packaged Laccy's applies again.
schema_dir="$data_dir/glib-2.0/schemas"
if [ -f "$schema_dir/org.gnome.shell.extensions.laccy.gschema.xml" ]; then
    rm -f "$schema_dir/org.gnome.shell.extensions.laccy.gschema.xml"
    if compgen -G "$schema_dir/*.xml" >/dev/null; then
        glib-compile-schemas "$schema_dir"
    else
        rm -f "$schema_dir/gschemas.compiled"
    fi
fi
# Refresh the user icon cache too, or it keeps pointing at the removed icon and
# hides the packaged one in /usr/share/icons (the About page shows no icon).
if [ -f "$data_dir/icons/hicolor/icon-theme.cache" ]; then
    gtk4-update-icon-cache -qtf "$data_dir/icons/hicolor" 2>/dev/null \
        || gtk-update-icon-cache -qtf "$data_dir/icons/hicolor" 2>/dev/null || true
fi

echo "Laccy uninstalled. Your history and settings are kept. To remove them too:"
echo "  rm -r ~/.local/share/laccy"
echo "  dconf reset -f /org/gnome/shell/extensions/laccy/"
