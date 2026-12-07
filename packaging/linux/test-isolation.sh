#!/bin/sh
# Install and uninstall in an isolated synthetic home, never the CI user's real home.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
export HOME="$tmp/home"
export XDG_BIN_HOME="$HOME/.local/bin"
export XDG_DATA_HOME="$HOME/.local/share"
export XDG_CONFIG_HOME="$HOME/.config"
export XDG_CACHE_HOME="$HOME/.cache"
unset DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR
mkdir -p "$XDG_BIN_HOME" "$XDG_DATA_HOME/applications" "$XDG_DATA_HOME/icons/hicolor/256x256/apps" "$XDG_CONFIG_HOME/rustcord" "$XDG_CACHE_HOME/rustcord"
printf 'upstream executable\n' > "$XDG_BIN_HOME/rustcord"
printf 'upstream desktop entry\n' > "$XDG_DATA_HOME/applications/rustcord.desktop"
printf 'upstream icon\n' > "$XDG_DATA_HOME/icons/hicolor/256x256/apps/rustcord.png"
printf 'upstream settings\n' > "$XDG_CONFIG_HOME/rustcord/sentinel"
printf 'upstream cache\n' > "$XDG_CACHE_HOME/rustcord/sentinel"
manifest="$tmp/upstream.sha256"
find "$HOME" -type f -exec sha256sum {} + > "$manifest"
set -- dist/DIsRust-*-linux-x86_64.tar.gz
[ "$#" -eq 1 ] && [ -f "$1" ]
tar -xzf "$1" -C "$tmp"
set -- "$tmp"/DIsRust-*-linux-x86_64
[ "$#" -eq 1 ] && [ -d "$1" ]
sh "$1/install.sh"
test -x "$XDG_BIN_HOME/disrust"
test -f "$XDG_DATA_HOME/applications/disrust.desktop"
sha256sum -c "$manifest"
sh "$1/install.sh" --uninstall
test ! -e "$XDG_BIN_HOME/disrust"
test ! -e "$XDG_DATA_HOME/applications/disrust.desktop"
sha256sum -c "$manifest"
echo 'Installation isolation verified'
