#!/bin/sh
# Installs the latest atolcalc release for this machine.
#
#   curl -fsSL https://github.com/rothleonardo/atolcalc/releases/latest/download/install.sh | sh
#
# Options, given after `sh -s --` when piped:
#   --uninstall    remove atolcalc instead of installing it
#
# Environment:
#   ATOLCALC_VERSION   release to install, such as 0.1.0 (default: the latest)
#   ATOLCALC_PREFIX    where to install (default: ~/.local)

set -eu

REPO=rothleonardo/atolcalc
APP_ID=io.github.rothleonardo.atolcalc

say() { printf '%s\n' "$*"; }
die() { printf 'atolcalc install: %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }

# Downloads $1 to the file $2.
fetch() {
    if has curl; then
        curl -fsSL --proto '=https' --tlsv1.2 -o "$2" "$1"
    elif has wget; then
        wget -q --https-only -O "$2" "$1"
    else
        die "needs curl or wget"
    fi
}

# Prints the tag of the latest release, read from the redirect of /releases/latest.
latest_tag() {
    url=https://github.com/$REPO/releases/latest
    if has curl; then
        location=$(curl -fsSI --proto '=https' "$url" | tr -d '\r' | sed -n 's/^[Ll]ocation: *//p' | tail -n1)
    else
        location=$(wget -q --max-redirect=0 -S -O /dev/null "$url" 2>&1 | sed -n 's/^ *[Ll]ocation: *//p' | tail -n1)
    fi
    tag=${location##*/}
    case $tag in
        v[0-9]*) printf '%s\n' "$tag" ;;
        *) die "could not find the latest release of $REPO" ;;
    esac
}

refresh_caches() {
    if has update-desktop-database; then
        update-desktop-database -q "$PREFIX/share/applications" 2>/dev/null || true
    fi
    if has gtk-update-icon-cache && [ -f "$PREFIX/share/icons/hicolor/index.theme" ]; then
        gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
    fi
}

uninstall() {
    rm -f "$PREFIX/bin/atolcalc" \
        "$PREFIX/share/applications/atolcalc.desktop" \
        "$PREFIX/share/metainfo/$APP_ID.metainfo.xml" \
        "$PREFIX"/share/icons/hicolor/*/apps/atolcalc.png \
        "$PREFIX/share/icons/hicolor/scalable/apps/atolcalc.svg"
    rm -rf "$PREFIX/share/licenses/atolcalc" "$PREFIX/share/doc/atolcalc"
    refresh_caches
    say "atolcalc was removed from $PREFIX."
    say "Your history and settings are kept in ~/.local/share/atolcalc and ~/.config/atolcalc."
}

install() {
    [ "$(uname -s)" = Linux ] || die "atolcalc runs only on Linux"

    case $(uname -m) in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) die "no release build for $(uname -m); build from source instead: https://github.com/$REPO#build-from-source" ;;
    esac

    if [ -n "${ATOLCALC_VERSION:-}" ]; then
        tag=v${ATOLCALC_VERSION#v}
    else
        tag=$(latest_tag)
    fi
    version=${tag#v}
    name=atolcalc-$version-$arch-linux
    base=https://github.com/$REPO/releases/download/$tag

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT INT TERM

    say "Downloading atolcalc $version for $arch..."
    fetch "$base/$name.tar.gz" "$tmp/$name.tar.gz" || die "download failed: $base/$name.tar.gz"
    fetch "$base/$name.tar.gz.sha256" "$tmp/$name.tar.gz.sha256" || die "download failed: $base/$name.tar.gz.sha256"

    if has sha256sum; then
        (cd "$tmp" && sha256sum -c --status "$name.tar.gz.sha256") || die "checksum does not match"
    elif has shasum; then
        (cd "$tmp" && shasum -a 256 -c --status "$name.tar.gz.sha256") || die "checksum does not match"
    else
        say "Warning: no sha256sum or shasum found, so the checksum was not checked."
    fi

    mkdir -p "$PREFIX"
    tar -xzf "$tmp/$name.tar.gz" -C "$PREFIX" --strip-components=1
    # The launcher entry gets the full path, so it works even when the
    # session's PATH lacks $PREFIX/bin.
    desktop=$PREFIX/share/applications/atolcalc.desktop
    sed "s|^Exec=atolcalc|Exec=$PREFIX/bin/atolcalc|" "$desktop" > "$tmp/atolcalc.desktop"
    cat "$tmp/atolcalc.desktop" > "$desktop"
    refresh_caches

    say "atolcalc $version is installed in $PREFIX/bin/atolcalc and in your app launcher."
    case :$PATH: in
        *":$PREFIX/bin:"*) ;;
        *) say "Note: $PREFIX/bin is not in your PATH. To run 'atolcalc' in a terminal, add it to PATH." ;;
    esac
    if [ -z "${WAYLAND_DISPLAY:-}" ]; then
        say "Note: atolcalc needs a Wayland session, and none was found here."
    fi
}

main() {
    PREFIX=${ATOLCALC_PREFIX:-$HOME/.local}
    case ${1:-} in
        "") install ;;
        --uninstall) uninstall ;;
        -h | --help) sed -n '2,13p' "$0" 2>/dev/null || say "See https://github.com/$REPO" ;;
        *) die "unknown option: $1" ;;
    esac
}

# Everything runs from here, so a download cut short does not run half a script.
main "$@"
