<p align="center">
  <img src="data/icons/hicolor/scalable/apps/io.github.mlkonrad.Laccy.svg" width="128" height="128" alt="Laccy icon: a clipboard">
</p>

# Laccy

<p align="center">
  <a href="LICENSE"><img alt="license: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <img alt="written in Rust" src="https://img.shields.io/badge/written_in-Rust-b7410e">
  <img alt="runs on GNOME, Niri, Hyprland and Sway" src="https://img.shields.io/badge/runs_on-GNOME_%C2%B7_Niri_%C2%B7_Hyprland_%C2%B7_Sway-4a86cf">
  <a href="https://github.com/mlkonrad/laccy/releases"><img alt="latest release" src="https://img.shields.io/github/v/release/mlkonrad/laccy"></a>
  <img alt="history stays local" src="https://img.shields.io/badge/history-stays_local-2e7d32">
</p>
<p align="center">
  <a href="#fedora-44-and-45"><img alt="Fedora: COPR" src="https://img.shields.io/badge/Fedora-COPR-51A2DA?logo=fedora&logoColor=white"></a>
  <a href="#fedora-44-and-45"><img alt="Fedora Atomic: rpm-ostree" src="https://img.shields.io/badge/Fedora_Atomic-rpm--ostree-3C6EB4?logo=fedora&logoColor=white"></a>
  <a href="#ubuntu-2604"><img alt="Ubuntu: PPA" src="https://img.shields.io/badge/Ubuntu-PPA-E95420?logo=ubuntu&logoColor=white"></a>
  <a href="#arch-linux"><img alt="Arch Linux: AUR" src="https://img.shields.io/badge/Arch_Linux-AUR-1793D1?logo=archlinux&logoColor=white"></a>
  <a href="#opensuse-tumbleweed"><img alt="openSUSE: OBS" src="https://img.shields.io/badge/openSUSE-OBS-73BA25?logo=opensuse&logoColor=white"></a>
  <a href="#nixos"><img alt="NixOS: flake" src="https://img.shields.io/badge/NixOS-flake-5277C3?logo=nixos&logoColor=white"></a>
</p>

A lightweight, keyboard-first clipboard manager for GNOME and for Wayland
compositors such as Niri, Hyprland and Sway, inspired by
[Maccy](https://github.com/p0deje/Maccy). Open it with a shortcut (or, on
GNOME, the clipboard icon in the top bar), type to search, press **Enter** to
copy, then paste wherever you like.

**[Install](#install):** [Fedora](#fedora-44-and-45) ·
[Arch Linux](#arch-linux) · [Ubuntu](#ubuntu-2604) · [openSUSE](#opensuse-tumbleweed) · [NixOS](#nixos) · [extensions.gnome.org](https://extensions.gnome.org/extension/11759/laccy/) ·
[from source](#build-from-source)

![The Laccy popup with a pinned snippet, recent copies and an image in the preview, next to the preferences window](data/screenshots/hero.png)

![Searching the history for "git" in the Laccy popup, with the first match in the preview](data/screenshots/search.png)

Laccy is a separate project, written from scratch, and shares no code with
Maccy. Many thanks to [Alex](https://github.com/p0deje) for supporting it.

- [Install](#install)
- [Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors)
- [Usage](#usage)
  - [Keyboard shortcuts](#keyboard-shortcuts)
  - [Top bar icon](#top-bar-icon)
  - [Preferences](#preferences)
  - [Images, files and formatted text](#images-files-and-formatted-text)
- [Where your data lives](#where-your-data-lives)
- [Known limitations](#known-limitations)
- [How it works](#how-it-works)
- [Build from source](#build-from-source)
- [Status](#status)
- [Support](#support)
- [License](#license)

<!-- The extension's missing-app notice, and the extensions.gnome.org
     description before 0.1.7, link to #build-and-install, the old name of
     this section. -->
<a name="build-and-install"></a>

## Install

Laccy has two parts on GNOME: the **app** (the popup and the history daemon)
and the **GNOME Shell extension**, which watches the clipboard. On Niri,
Hyprland, Sway and other compositors, the app alone is enough: it includes
`laccy-wayland`, which does the extension's job there.

### Fedora 44 and 45

```sh
sudo dnf copr enable mlkonrad/laccy
sudo dnf install laccy
```

This installs the app from [COPR](https://copr.fedorainfracloud.org/coprs/mlkonrad/laccy/)
and, if GNOME is installed, the extension too. To get the extension from
extensions.gnome.org instead, install the app alone with
`sudo dnf install --setopt=install_weak_deps=False laccy`.

On Fedora Atomic desktops (Silverblue, Sway Atomic) and images built on
them, such as Bazzite, add the COPR repository by hand and layer the
package with rpm-ostree, then restart:

```sh
sudo curl -fsSL -o /etc/yum.repos.d/mlkonrad-laccy.repo \
  "https://copr.fedorainfracloud.org/coprs/mlkonrad/laccy/repo/fedora-$(rpm -E %fedora)/mlkonrad-laccy-fedora-$(rpm -E %fedora).repo"
rpm-ostree install laccy
systemctl reboot
```

### Arch Linux

```sh
yay -S laccy
```

The [AUR package](https://aur.archlinux.org/packages/laccy) is the app alone.
Use any AUR helper, or build it yourself with the PKGBUILD in this repository:

```sh
git clone https://github.com/mlkonrad/laccy.git
cd laccy/packaging/arch
makepkg -si
```

On GNOME, also install the extension from
[extensions.gnome.org](https://extensions.gnome.org/extension/11759/laccy/).

### Ubuntu 26.04

```sh
sudo add-apt-repository ppa:mlkonrad/laccy
sudo apt install laccy gnome-shell-extension-laccy
```

This installs the app and the extension from the
[PPA](https://launchpad.net/~mlkonrad/+archive/ubuntu/laccy). On Sway,
Hyprland or Niri, install `laccy` alone. To get the extension from
extensions.gnome.org instead, also install `laccy` alone.

### openSUSE Tumbleweed

```sh
sudo zypper addrepo https://download.opensuse.org/repositories/home:mlkonrad/openSUSE_Tumbleweed/home:mlkonrad.repo
sudo zypper install laccy
```

This installs the app from the
[Open Build Service](https://build.opensuse.org/package/show/home:mlkonrad/laccy)
and, if GNOME is installed, the extension too. To get the extension from
extensions.gnome.org instead, install the app alone with
`sudo zypper install --no-recommends laccy`.

### NixOS

Experimental. This repository is a Nix flake with two packages: `laccy` (the
app) and `gnome-shell-extension-laccy`. Add it to your system flake:

```nix
inputs.laccy.url = "github:mlkonrad/laccy";
inputs.laccy.inputs.nixpkgs.follows = "nixpkgs"; # build with your nixpkgs
```

and to your NixOS configuration:

```nix
{ inputs, pkgs, ... }:
let
  laccy = inputs.laccy.packages.${pkgs.stdenv.hostPlatform.system};
in
{
  environment.systemPackages = [
    laccy.laccy
    laccy.gnome-shell-extension-laccy # on GNOME
  ];
  services.dbus.packages = [ laccy.laccy ]; # starts the history daemon
  programs.dconf.enable = true; # saves the settings; GNOME turns it on already
}
```

On GNOME, log in again and run `gnome-extensions enable laccy@mlkonrad.github.com`.
On Sway, Hyprland or Niri, leave out the extension and see
[Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors).

### Other distributions

[Build from source](#build-from-source).

### After installing

- **GNOME:** log out and back in (GNOME Shell only finds new extensions at
  login), then switch Laccy on in the Extensions app or run
  `gnome-extensions enable laccy@mlkonrad.github.com`. Laccy has no shortcut
  until you set one under **Open Laccy** in [Preferences](#preferences); until
  then, click the clipboard icon in the top bar.
- **Niri, Hyprland, Sway and others:** start `laccy-wayland` with your
  session, bind a key to `laccy` and make the popup float; see
  [Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors)
  for each compositor's config.

On GNOME, the extension from extensions.gnome.org needs the app as well:
extensions.gnome.org only hosts extensions, never programs. If the app is
missing, the extension records nothing, and opening Laccy shows a notice that
links here.

## Sway, Hyprland, Niri and other Wayland compositors

**Experimental.** Outside GNOME, `laccy-wayland` takes the extension's place.
It needs a compositor with `ext-data-control-v1` and `zwp_virtual_keyboard_v1`,
such as Sway 1.11+, recent Hyprland or Niri 26.04, and comes with Laccy.
Start it with your session, bind a key to `laccy` and make the popup float.

Sway (`~/.config/sway/config`):

```
exec laccy-wayland
bindsym $mod+Shift+v exec laccy
for_window [app_id="io.github.mlkonrad.Laccy"] floating enable
```

Hyprland (`~/.config/hypr/hyprland.lua`):

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("laccy-wayland")
end)
hl.bind("SUPER + SHIFT + V", hl.dsp.exec_cmd("laccy"))
hl.window_rule({
    name = "laccy-float",
    match = { class = "^(io\\.github\\.mlkonrad\\.Laccy)$" },
    float = true,
    stay_focused = true,
})
```

Older Hyprland (`hyprland.conf`; rule syntax varies by version):

```
exec-once = laccy-wayland
bind = SUPER SHIFT, V, exec, laccy
windowrule = float, class:^(io\.github\.mlkonrad\.Laccy)$
windowrule = stayfocused, class:^(io\.github\.mlkonrad\.Laccy)$
```

Niri (`~/.config/niri/config.kdl`; `Mod+Shift+V` is taken by default):

```kdl
spawn-at-startup "laccy-wayland"

binds {
    Mod+Shift+C repeat=false hotkey-overlay-title="Clipboard History: laccy" { spawn "laccy"; }
}

window-rule {
    match app-id=r#"^io\.github\.mlkonrad\.Laccy$"#
    open-floating true
}
```

Tips:

- **Popup closes when the pointer leaves it:** that's focus-follows-mouse.
  Hyprland needs `stay_focused` as above (then close with Esc); on Sway add
  `focus_follows_mouse no`.
- **Niri can't find `laccy`:** after `scripts/install-dev.sh`, use full paths
  such as `"/home/you/.local/bin/laccy-wayland"`, since Niri's `PATH` usually
  leaves out `~/.local/bin`.
- **Open at the mouse pointer:** add `, move position mouse` to Sway's
  `for_window` line, or
  `move = "(cursor_x-(window_w*0.5)) (cursor_y-(window_h*0.5))",` to the
  Hyprland rule. Niri can't do this.
- **Dark mode:** install `xdg-desktop-portal-gtk` on Sway and Hyprland (Niri
  works as is), then run
  `gsettings set org.gnome.desktop.interface color-scheme prefer-dark`.

Differences from GNOME: no top bar icon (open Preferences with **Ctrl+,** in
the popup or `laccy --preferences`), no app icons or ignored apps, and the
clipboard empties when the app that copied something quits (the copy stays in
Laccy's history).

## Usage

### Keyboard shortcuts

| Keys | Action |
|---|---|
| Your shortcut (none by default) | Open or close Laccy |
| Your shortcut again, its modifiers still held | Select the next item; letting go picks it |
| Type anything | Search |
| ↑ / ↓ | Move the selection |
| Enter / click | Copy the item (and paste it, if Paste Automatically is on) |
| Alt+Enter | The opposite of Enter: copy and paste, or copy only |
| Alt+Shift+Enter | Paste the item with the opposite of Paste Without Formatting: as plain text, unless that's on |
| Ctrl+1 … Ctrl+9 | Pick the first nine unpinned items |
| Ctrl+B, Ctrl+D, … | Pick a pinned item by the key shown on its row |
| Alt+P | Pin or unpin (pinned items stay at the top, or the bottom if you choose) |
| Alt+E | Edit a pinned item's name, key and text |
| Alt+Delete | Delete the item |
| Ctrl+Space | Show or hide the preview |
| Ctrl+Shift+Delete | Clear unpinned history |
| Ctrl+Alt+Shift+Delete | Clear all history, including pinned items |
| Ctrl+, | Open preferences |
| Esc | Close |
| Ctrl+Q | Quit (also stops offering formatted text picked earlier) |

**Cycling:** keep the shortcut's modifiers held (like Super in Super+V) and
press its last key again to move down the list; letting go picks the selected
item. So Super+V, V, release picks the copy before your latest one.

**Pinned items** get their own Ctrl key, shown on their row. **Edit Pin**
(Alt+E) gives one a name, changes its key, or edits its text.

The **preview** (Ctrl+Space) shows the selected item in full, with where and
when it was copied. It also opens by itself when the selection rests for a
moment.

### Top bar icon

| Click | Action |
|---|---|
| Click | Open or close Laccy |
| Alt+click | Pause or resume recording (the icon dims while paused) |
| Alt+Shift+click | Don't record the next copy |
| Right-click | Menu: Open Clipboard History, Pause Recording, Ignore Next Copy, Clear History…, Preferences |

### Preferences

Open them with **Ctrl+,** in the popup, from the top bar menu, or with
`laccy --preferences`. Changes apply immediately.

- **General:** the shortcut to open Laccy (none by default), search mode
  (Exact, Fuzzy, Regular Expression or Mixed), Paste Automatically and Paste
  Without Formatting.
- **Appearance:** where the popup opens (GNOME only), how matches are
  highlighted, special symbols for spaces and line breaks, color swatches,
  app icons, the top bar icon and latest copy, and the preview delay.
- **History:** history size (200 by default), sort order, whether pinned items
  go at the top or bottom, and which kinds of copies to save.
- **History, Privacy:** pause recording, ignored apps (or only listed apps), ignored
  patterns such as `(?i)^sk-` for API keys, clear history on logout, and clear
  the clipboard too when clearing history.

Settings live in GSettings, so they also work from the command line:

```sh
gsettings --schemadir ~/.local/share/gnome-shell/extensions/laccy@mlkonrad.github.com/schemas \
  list-recursively org.gnome.shell.extensions.laccy
```

### Images, files and formatted text

- **Files** copied in a file manager are recorded as files; picking them lets
  you paste them into a folder or upload dialog.
- **Images** are recorded up to 10 MB (the `max-image-bytes` setting) and show
  as thumbnails. They don't appear in search results.
- **Formatted text** keeps its formatting when pasted. **Alt+Shift+Enter** or
  **Paste Without Formatting** pastes plain text instead. After you pick it,
  `laccy` stays running in the background until something else is copied, so
  the formatting survives.

## Where your data lives

Each user's history and settings stay in their own home folder, whichever way
Laccy was installed:

- **History** (text, images, files, pins and names): `~/.local/share/laccy/history.db`,
  readable only by you (see **Privacy** in [How it works](#how-it-works)).
- **Settings:** GNOME's settings database (dconf), under
  `/org/gnome/shell/extensions/laccy/`.

Uninstalling Laccy, with `dnf remove`, `pacman -R` or `scripts/uninstall-dev.sh`, keeps
both. To remove them too:

```sh
rm -r ~/.local/share/laccy
dconf reset -f /org/gnome/shell/extensions/laccy/
```

## Known limitations

- **Terminals** paste with Ctrl+Shift+V, so auto-paste (Alt+Enter, or Paste Automatically) doesn't work there yet.
- **Images are kept at full size** in the history database, so a long history of screenshots takes disk space.
- **Picked formatted text** loses its formatting if `laccy` is killed before something else is copied; GNOME then keeps only the plain text.
- The popup opens where GNOME places new windows unless **Preferences → Appearance → Position** says otherwise (at the mouse pointer or in the middle of the pointer's screen; the extension moves it, since Wayland apps can't choose their own position). The preview widens it to the right, and the extension shifts it back on screen if needed.
- **App icons** come from installed apps' desktop files, so copies from apps without one show no icon.
- **Highlights** only mark what's visible in a row, so an item can match further along without anything highlighted; the preview shows the rest.

## How it works

GNOME doesn't let regular apps watch the clipboard, register global shortcuts
or type keys, so Laccy comes in three small parts:

- a **GNOME Shell extension** that watches the clipboard, handles your shortcut and pastes;
- **`laccyd`**, a background service that stores your copies in a local SQLite database;
- **`laccy`**, the popup, which starts on the shortcut and exits when it closes.

On [Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors),
`laccy-wayland` takes the extension's place.

**Lightweight:** no GTK process runs while the popup is hidden; `laccyd` uses
about 10 MB. The popup draws with GTK's Cairo renderer, which needs about a
third of the memory of the GPU renderers (set `GSK_RENDERER` to override it).

**Privacy:** copies marked as secret by password managers are never recorded,
and you can ignore copies by pattern or, on GNOME, by app. History never
leaves your machine, only you can read it, and deleted items are overwritten
in the file. Each part checks who calls it, so other programs can't read your
history or paste through Laccy.

## Build from source

Requirements on Fedora: `sudo dnf install cargo rust gtk4-devel libadwaita-devel`;
on Arch: `sudo pacman -S --needed base-devel cargo gtk4 libadwaita`.

```sh
git clone https://github.com/mlkonrad/laccy.git
cd laccy
scripts/install-dev.sh     # builds, installs into ~/.local, links the extension
```

The script ends by printing what to do next on your desktop (see also
[After installing](#after-installing)).
`scripts/uninstall-dev.sh` removes everything except your history and settings.

Development:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
journalctl --user -f -o cat /usr/bin/gnome-shell   # extension logs
```

## Status

Early but usable. It records and pastes text, images and files on GNOME 50 and 51 (Wayland),
and experimentally on [Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors).
Expect rough edges and settings that may still change between releases.

## Support

Laccy is free and open source. Bugs and ideas go to the
[issue tracker](https://github.com/mlkonrad/laccy/issues). If Laccy saves you
time, you can [buy me a coffee](https://buymeacoffee.com/mlkonrad).

## License

MIT. See [LICENSE](LICENSE).
