#!/bin/sh
# Installs Legendar for the current user (or in PREFIX), from a release archive or from a built checkout.
#   ./install.sh              install in ~/.local
#   ./install.sh --uninstall  remove it (models and preferences stay; the paths are shown)
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
prefix=${PREFIX:-"$HOME/.local"}
bin="$prefix/bin/legendar"
desktop="$prefix/share/applications/legendar.desktop"
icon="$prefix/share/icons/hicolor/scalable/apps/legendar.svg"
info="$prefix/share/metainfo/io.github.lamarksribeiro.Legendar.metainfo.xml"

if [ "${1:-}" = --uninstall ]; then
    rm -f "$bin" "$desktop" "$icon" "$info"
    echo "Legendar removed. Still there, delete them if you want:"
    echo "  ${XDG_DATA_HOME:-$HOME/.local/share}/legendar (language models)"
    echo "  ${XDG_CONFIG_HOME:-$HOME/.config}/legendar (preferences)"
    echo "  ${XDG_STATE_HOME:-$HOME/.local/state}/legendar (where each video stopped)"
    exit 0
fi

if [ -f "$here/legendar" ]; then # release archive
    from_bin="$here/legendar" from_linux="$here" from_icon="$here"
else # checkout
    from_bin="$here/../target/release/legendar" from_linux="$here/../packaging/linux" from_icon="$here/../assets/icons"
    [ -f "$from_bin" ] || { echo "Build it first: cargo build --release" >&2; exit 1; }
fi

install -Dm755 "$from_bin" "$bin"
install -Dm644 "$from_linux/legendar.desktop" "$desktop"
install -Dm644 "$from_linux/io.github.lamarksribeiro.Legendar.metainfo.xml" "$info"
install -Dm644 "$from_icon/legendar.svg" "$icon"
echo "Installed: $bin"

for need in mpv ffmpeg; do
    command -v "$need" >/dev/null || echo "Missing: $need. Install it with your package manager."
done
command -v yt-dlp >/dev/null || echo "Optional: yt-dlp, to open video pages such as YouTube."
case ":$PATH:" in *":$prefix/bin:"*) ;; *) echo "Add $prefix/bin to your PATH to run “legendar” from a terminal." ;; esac
