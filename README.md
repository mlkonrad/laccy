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
- [Roadmap](#roadmap)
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

**Experimental.** Outside GNOME, `laccy-wayland` does the extension's job:
it records copies and puts picked items back on the clipboard, then pastes
them. It needs a compositor with `ext-data-control-v1` (for the clipboard) and
`zwp_virtual_keyboard_v1` (for pasting), such as Sway 1.11 or later, recent
Hyprland and Niri 26.04. It comes with Laccy (see [Install](#install), or `scripts/install-dev.sh`).
Start it with your session, bind a key to `laccy` and make the popup float.

Sway (`~/.config/sway/config`):

```
exec laccy-wayland
bindsym $mod+Shift+v exec laccy
for_window [app_id="io.github.mlkonrad.Laccy"] floating enable
```

Hyprland with a Lua config (`~/.config/hypr/hyprland.lua`, the default in
recent versions):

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

Older Hyprland (`~/.config/hypr/hyprland.conf`; the window rule syntax changes
between these versions, so check yours):

```
exec-once = laccy-wayland
bind = SUPER SHIFT, V, exec, laccy
windowrule = float, class:^(io\.github\.mlkonrad\.Laccy)$
windowrule = stayfocused, class:^(io\.github\.mlkonrad\.Laccy)$
```

Hyprland gives focus to the window under the mouse pointer, and the popup
closes when it loses focus, so without `stay_focused` it closes as soon as
the pointer leaves it. With the rule, clicking another window no longer
closes the popup; press Esc or the shortcut again instead. Sway follows the
mouse too by default: if the popup closes there when the pointer leaves it,
add `focus_follows_mouse no` to your Sway config.

Niri (`~/.config/niri/config.kdl`; its default config already uses
`Mod+Shift+V`, so this binds `Mod+Shift+C`):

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

Niri starts programs with the `PATH` of the systemd user manager, which
usually leaves out `~/.local/bin`. After `scripts/install-dev.sh`, write
the full paths there, such as `"/home/you/.local/bin/laccy-wayland"`.
`repeat=false` matters for [cycling](#keyboard-shortcuts): Niri repeats
held binds by default, which would race down the list.

To open the popup at the mouse pointer instead of the middle of the screen,
let the compositor place it (Laccy can't place its own window on Wayland;
on GNOME its extension does it, see **Position** in [Preferences](#preferences)).
Niri can't place windows at the pointer, so there it stays in the middle.
Sway, on the `for_window` line:

```
for_window [app_id="io.github.mlkonrad.Laccy"] floating enable, move position mouse
```

Hyprland with a Lua config, in the window rule:

```lua
    move = "(cursor_x-(window_w*0.5)) (cursor_y-(window_h*0.5))",
```

The compositor places the popup before its preview pane opens, so near the
edges of the screen part of it can end up off screen.

Dark mode: Laccy uses libadwaita, which follows the dark or light setting from
the desktop's settings portal. It doesn't follow GTK themes. Niri's default
portal (`xdg-desktop-portal-gnome`) supports this. On Sway and Hyprland,
install `xdg-desktop-portal-gtk` as well, because the wlroots and Hyprland
portals don't report the setting. Both portals read GNOME's setting, so switch
to dark with:

```
gsettings set org.gnome.desktop.interface color-scheme prefer-dark
```

Without such a portal, Laccy stays light. To change its colours further, use
`~/.config/gtk-4.0/gtk.css`.

Differences from GNOME:

- There's no top bar icon. Open [Preferences](#preferences) with **Ctrl+,**
  in the popup or with `laccy --preferences`; **Pause Recording** is on the
  History tab.
- The shortcut comes from your compositor's config, as above, so Preferences
  has no **Open Laccy** shortcut to set and no **Top Bar** settings. Popup
  placement comes from window rules, as above, so there's no **Position** setting.
- Wayland doesn't say which app made a copy, so there are no app icons and no
  **ignored apps** (nor **Ignore All Apps Except Listed**), and Preferences leaves them out. Ignored patterns still work.
- When the app that copied something quits, the clipboard empties (GNOME
  keeps the text). The copy is still in Laccy's history.
- Pasting waits a fixed 150 ms for focus to return to your window.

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

**Cycling:** keep the shortcut's modifier keys held after it opens Laccy,
like Super in Super+V, and press its last key again to select the next
item, then the next. Letting go of the modifiers picks the selected item,
like Enter. So Super+V, V, then letting go copies (or pastes) the copy
before your latest one. Laccy opens with the newest unpinned item selected,
below any pinned items; cycling goes down the list, past pinned items
listed at the bottom, then starts over at the top. Pressing the shortcut
after letting go closes Laccy, as before.

Each pinned item gets its own key: the first free one of
B D E F G H I J K L M N O P R S T U W, in that order. Unpinning frees the key
for the next pin. The letters the search field uses with Ctrl (A, C, V, X, Y,
Z) and Q (quit) aren't used. Past 19 pinned items, new pins get no key.

**Edit Pin** (Alt+E, or the pencil in the preview) gives a pinned item a
name, shown in the list instead of its content, and changes its key to any
free one, or to none. Search finds the item by its name or its content.
Unpinning removes the name. For text, it also edits the content.
Changing the text removes its formatting (bold, links and the like),
since the formatted version would no longer match; the dialog warns once
you change it. Images and files can't be edited.

The bottom of the popup has **Clear**, **Preferences…**,
**About** and **Quit**. Click one, or press Tab until it's focused, then ↑ / ↓
and Enter. About opens the About tab of [Preferences](#preferences). Quit
doesn't stop recording, which the extension and `laccyd` do; use
**Pause Recording** for that.

While you search, the matching text is highlighted. The **preview** shows
the selected item in full next to the list: the whole text, the image at
full size, or the paths of copied files, with the app it came from, when it
was first and last copied, and how often. Its buttons edit a pinned item,
pin or unpin, and delete, like Alt+E, Alt+P and Alt+Delete. It opens with
Ctrl+Space, or by itself once the selection rests for 1.5 seconds; after
you close it, it waits for Ctrl+Space until the popup opens again. The
popup widens to the right while it's open.

The popup is as tall as its items need, from about three rows up to
800 pixels (85% of the screen's height on smaller screens), and grows or shrinks as copies come in, items are deleted or a
search narrows the list. Longer lists scroll.

### Top bar icon

| Click | Action |
|---|---|
| Click | Open or close Laccy |
| Alt+click | Pause or resume recording (the icon dims while paused) |
| Alt+Shift+click | Don't record the next copy |
| Right-click | Menu: Open Clipboard History, Pause Recording, Ignore Next Copy, Clear History…, Preferences |

**Clear History…** asks whether to clear unpinned items or everything.

### Preferences

Open them with **Ctrl+,** in the popup, by right-clicking the clipboard icon
in the top bar, by right-clicking Laccy in the app grid and choosing
**Preferences**, or with `laccy --preferences`. The window has four tabs:
General, Appearance, History and About.

General:

- **Open Laccy:** the shortcut. Click it and press the new key combination, or Backspace to remove it. None is set by default, because extensions.gnome.org doesn't let clipboard extensions come with one.
- **Search Mode:** Exact matches the words you type; Fuzzy also matches their letters in order, so `gco` finds `git checkout`; Regular Expression matches a pattern, ignoring case, so `^https?://` finds items with a line starting with a link; Mixed tries Exact, then Regular Expression, then Fuzzy, and lists the first that finds anything (Exact by default). While a pattern is invalid, the search field turns red, hovering it shows why, and the last results stay listed.
- **Paste Automatically:** also paste after picking an item (off by default).
- **Paste Without Formatting:** pick text as plain text, without formatting like bold or links; Alt+Shift+Enter keeps it (off by default).

Appearance, Popup (GNOME only):

- **Position:** where the popup opens. Automatic leaves it where GNOME puts new windows; At Mouse Pointer opens it with its top-left corner at the pointer; Screen Center centers it on the screen the pointer is on. Near a screen edge it's moved so it stays fully visible, also when the preview widens it. Once open, it keeps its top-left corner while it grows or shrinks (Automatic by default).

Appearance, List:

- **Highlight Matches:** Bold, Italic, Underline or Color (Bold by default).
- **Special Symbols:** show leading and trailing spaces as `·`, line breaks as `⏎` and tabs as `⇥` (on by default).
- **Color Swatches:** items that are only a hex color, like `#3584e4` (`#` and 3, 4, 6 or 8 digits), show a square of that color (on by default).
- **App Icons:** the icon of the app each item was copied from (off by default).

Appearance, Top Bar:

- **Show Icon:** see [Top bar icon](#top-bar-icon) (on by default).
- **Show Latest Copy:** the start of the most recently copied unpinned item next to the icon (off by default).

Appearance, Preview:

- **Open Automatically:** open the preview once the selection rests (on by default).
- **Delay:** how long it has to rest, in milliseconds (1500 by default).

History:

- **History Size:** unpinned items to keep (200 by default). Lowering it below the number of items you have deletes nothing by itself: the history stops growing, and Preferences shows how many items are over the limit, with a button that asks before deleting them.
- **Size on Disk:** how much space the history file takes. Deleting or clearing items makes the file smaller right away. While you copy, up to 1 MB of space freed by items dropping out of the history stays in the file for the next copies.
- **Sort By:** Last Copied, First Copied or Number of Copies (Last Copied by default), for items that aren't pinned.
- **Pinned Items Go To:** list pinned items at the Top or the Bottom, in the order you pinned them, with a line between them and the other items (Top by default). Search results are listed best match first, pinned or not, without the line.
- **Save:** Text, Images and Files, the kinds of copies that are recorded (all on by default).

History, Privacy:

- **Pause Recording:** copies aren't recorded until you turn it off (off by default).
- **Ignored Apps:** apps whose copies are never recorded. They're listed on a page of their own; **+** adds one. Turn on **Ignore All Apps Except Listed** there to do the opposite: only copies from the listed apps are recorded, and none from windows Laccy can't tie to an app (off by default).
- **Ignored Patterns:** regular expressions; text copies, and file copies by their paths, that match one are never recorded. Patterns are case-sensitive unless they start with `(?i)`, so `(?i)^sk-` skips keys starting with `sk-` or `SK-`. They're listed on a page of their own; **+** adds one.
- **Clear History on Logout:** start each login with only your pinned items (off by default). Laccy clears when it first starts after you log in again, so it also works after a shutdown, a crash or a power cut; until then the old history stays in the history file.
- **Clear the Clipboard Too:** clearing the history, from the popup or the top bar menu, also empties what's currently copied (off by default).

About: the version, links to the [source code](https://github.com/mlkonrad/laccy)
and [issue tracker](https://github.com/mlkonrad/laccy/issues), and a
[Buy Me a Coffee](https://buymeacoffee.com/mlkonrad) button if you'd like to
support the project.

Changes apply immediately. Settings are stored in GSettings with the
extension's schema, so they also work from the command line:

```sh
gsettings --schemadir ~/.local/share/gnome-shell/extensions/laccy@mlkonrad.github.com/schemas \
  list-recursively org.gnome.shell.extensions.laccy
```

### Images, files and formatted text

- **Files** copied in Files (or any app that copies a list of `file://` URIs) are recorded as files. Picking them copies the files again, so you can paste them into a folder or an upload dialog. Search matches their paths.
- **Images** (screenshots, *Copy Image* in a browser) are recorded when the app offers an image and no text. Apps that offer text next to an image, like spreadsheets, are recorded as text. Images have no text to search, so they only show while the search is empty.
- Images are recorded as PNG, JPEG, GIF, WebP, BMP or TIFF, and only if the data really is in that format: other formats would reach rarely used image decoders. Images over 100 megapixels aren't recorded either, since a small file can take gigabytes to decode.
- Images larger than 10 MB aren't recorded. Change the limit, in bytes, with the `max-image-bytes` setting (see [Preferences](#preferences)).
- **Formatted text** (bold, links, lists or tables copied from documents, web pages and mail) keeps its HTML and RTF next to the plain text, each up to the `max-item-bytes` limit (1 MB). Picking it pastes the formatting too; **Alt+Shift+Enter** or the **Paste Without Formatting** preference picks the plain text. Apps' own formats, like LibreOffice's, aren't kept, so copies between LibreOffice documents can lose some styling.
- GNOME Shell extensions can only put one format on the clipboard, and GNOME keeps only the plain text when an app that copied something quits. So after you pick formatted text, `laccy` keeps offering it, without a window, until something else is copied, then exits. Meanwhile it uses about 11 MB of private memory (53 MB resident, mostly shared libraries).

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
or type keys. On GNOME, Laccy is therefore three small parts:

```
 GNOME Shell extension (JS, runs inside gnome-shell)
   ├─ clipboard changed ──AddText/AddFormattedText/AddImage/AddFiles──▶ laccyd (Rust, no UI)
   │                                   └─ SQLite ~/.local/share/laccy/history.db
   ├─ top bar menu and label ──Clear/Latest──▶ laccyd
   ├─ your shortcut ──launches──▶ laccy popup (Rust, GTK 4 + libadwaita)
   │                                   └─ reads the same database, reloads on laccyd's HistoryChanged
   └─ ◀──SetClipboard/SetContent/Paste/ClearClipboard── laccy, when an item is picked
        sets the clipboard, then sends Ctrl+V if asked
```

On [Sway, Hyprland, Niri and other Wayland compositors](#sway-hyprland-niri-and-other-wayland-compositors),
`laccy-wayland` takes the extension's place: it watches the clipboard through
`ext-data-control-v1` and pastes through a virtual keyboard, offering the same
D-Bus methods. Your compositor launches `laccy` on the shortcut instead.

| Part | Where | Role |
|---|---|---|
| `extension/laccy@mlkonrad.github.com` | inside gnome-shell | Watches the clipboard, handles the shortcut, sets the clipboard and pastes |
| `crates/laccy-wayland` | background, started by your compositor | Does the extension's clipboard work outside GNOME |
| `crates/laccyd` | background, D-Bus activated | Stores copies; only glib and SQLite, no GTK |
| `crates/laccy` | runs only while a window is open | The popup (search, pick, pin, delete) and the preferences window |
| `crates/laccy-core` | library | History database, search, settings, D-Bus names |

**Keeping it lightweight:** no GTK process runs while the popup is hidden.
`laccy` starts on the shortcut and exits when it closes, `laccyd` is the only
thing that stays running besides the extension or `laccy-wayland` (except after
you pick [formatted text](#images-files-and-formatted-text)),
and the popup loads only a 10,000-character excerpt
of each item. Images show as small thumbnails, made once when they're copied
by a `laccy --thumbnail` process that exits right away (image decoders hold on
to memory, so they never load in `laccyd`). The popup only decodes the
thumbnails on screen. It opens and closes without GNOME's window animations,
and its text cursor doesn't blink, because the fade redraws the whole popup
every frame.

The popup renders with GTK's Cairo renderer instead of the GPU. Measured on
GNOME 51 (GTK 4.24, Intel graphics) with 200 items, median of 8 warm launches,
startup CPU being the CPU time used in the popup's first second:

| Renderer | Startup CPU | Resident memory | Private memory |
|---|---|---|---|
| Vulkan (GTK default) | 320 ms | 170 MB | 43 MB |
| OpenGL | 285 ms | 159 MB | 43 MB |
| **Cairo (Laccy default)** | **215 ms** | **62 MB** | **18 MB** |

Set `GSK_RENDERER` to override it. `laccyd` uses about 10 MB resident, 1 MB private.
Copied images pass through it, so after large ones it keeps up to about two
images' worth of buffers: 11 MB more private memory after 6 MB images.

**Privacy:** copies marked as secret by password managers
(`x-kde-passwordManagerHint`) are never recorded, and you can ignore copies
matching a pattern, like API keys. On GNOME you can also ignore whole apps,
or record only the apps you list (see [Preferences](#preferences)); elsewhere
Laccy can't tell which app copied something. You can pause recording in
Preferences, and on GNOME pause it or skip just the next copy from the
[top bar icon](#top-bar-icon). On GNOME nothing is recorded while the screen
is locked, because GNOME disables extensions then. History never
leaves your machine. Deleted and cleared items are overwritten with zeros in
the history file (SQLite's `secure_delete`), so they can't be recovered from
it afterwards. The history file and its folder can only be read by you
(modes 0600 and 0700).

**Security:** any program on the session bus can call D-Bus methods, so each
side checks who is calling. laccyd only answers GNOME Shell (the owner of
`org.gnome.Shell`) or a process running the `laccy-wayland` binary installed
next to it, so other programs can't add fake items, read the latest copy or
clear the history. The extension only sets the clipboard or pastes for a
process running the `laccy` binary that Laccy's desktop file launches, and
`laccy-wayland` only for the `laccy` binary installed next to it, so other
programs can't use them to replace what you copied or type into the focused
app.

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
See the [roadmap](#roadmap).

## Roadmap

- [x] Preferences window (shortcut, auto-paste, history size, ignored apps)
- [ ] Terminal-aware paste (Ctrl+Shift+V when a terminal is focused)
- [x] Images and file copies
- [x] Fuzzy search mode
- [x] Regex search mode
- [x] Mixed search mode
- [x] Formatted text (HTML/RTF) and paste without formatting
- [x] Live refresh while the popup is open
- [x] Pause recording, ignore next copy, ignored patterns, and choosing which kinds of copies are saved
- [x] Sort order, preview, highlighted matches, special symbols, color swatches, app icons
- [x] Clear all history, latest copy in the top bar
- [x] App icon
- [x] RPM packages in COPR
- [x] Arch Linux package in the AUR
- [x] Ubuntu 26.04 packages in a PPA
- [x] openSUSE Tumbleweed packages in the Open Build Service
- [x] NixOS flake (experimental)
- [x] Extension released on [extensions.gnome.org](https://extensions.gnome.org/extension/11759/laccy/)
- [x] Sway, Hyprland, Niri and other Wayland compositors (experimental, `laccy-wayland`)

## Support

Laccy is free and open source. Bugs and ideas go to the
[issue tracker](https://github.com/mlkonrad/laccy/issues). If Laccy saves you
time, you can [buy me a coffee](https://buymeacoffee.com/mlkonrad).

## License

MIT. See [LICENSE](LICENSE).
