#!/usr/bin/env bash

install_ferry() (
    set -euo pipefail
    umask 077
    fail() { printf 'ferry: %s\n' "$*" >&2; exit 1; }

    case "$(uname -s):$(uname -m)" in
        Linux:x86_64) platform=linux-x86_64 ;;
        Darwin:arm64) platform=macos-aarch64 ;;
        Darwin:x86_64)
            platform=macos-x86_64
            if [[ $(sysctl -n sysctl.proc_translated 2>/dev/null || true) == 1 ]]; then
                platform=macos-aarch64
            fi ;;
        *) fail 'No prebuilt binary for this system. See Install from source in the README.' ;;
    esac

    root="${HOME:?HOME must be set}/.ferry"
    mkdir -p "$root/bin"
    tmp=$(mktemp -d "$root/.install.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    download() { curl -qfsSL --proto '=https' --retry 2 --connect-timeout 15 "$1" -o "$2"; }

    repo=feggaa/rustyferry-cli
    download "https://api.github.com/repos/$repo/releases/latest" "$tmp/release.json"
    if command -v jq >/dev/null; then
        metadata=$(jq -er --arg platform "$platform" '
            .tag_name as $tag | ($tag | ltrimstr("v")) as $version |
            .assets[] | select(.name == "rustyferry-cli-\($version)-\($platform).tar.gz") |
            [$tag, .digest] | @tsv' "$tmp/release.json") || fail "No release archive for $platform"
    elif command -v python3 >/dev/null; then
        metadata=$(python3 -I - "$tmp/release.json" "$platform" <<'PY'
import json, sys
with open(sys.argv[1], encoding='utf-8') as source:
    release = json.load(source)
tag = release['tag_name']
name = 'rustyferry-cli-{}-{}.tar.gz'.format(tag.lstrip('v'), sys.argv[2])
for asset in release['assets']:
    if asset['name'] == name:
        print(tag, asset.get('digest'), sep='\t')
        break
else:
    sys.exit('No release archive named ' + name)
PY
        )
    else
        fail 'Install jq or Python 3 to read GitHub release metadata.'
    fi
    IFS=$'\t' read -r tag digest <<< "$metadata"
    [[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'Unexpected release tag'
    [[ $digest =~ ^sha256:[a-f0-9]{64}$ ]] || fail 'Missing or invalid GitHub SHA-256 digest'
    archive="rustyferry-cli-${tag#v}-$platform.tar.gz"
    printf 'Downloading Ferry %s for %s...\n' "$tag" "$platform"
    download "https://github.com/$repo/releases/download/$tag/$archive" "$tmp/archive.tar.gz"
    if command -v sha256sum >/dev/null; then
        actual=$(sha256sum < "$tmp/archive.tar.gz")
    else
        actual=$(shasum -a 256 < "$tmp/archive.tar.gz")
    fi
    [[ ${actual%% *} == "${digest#sha256:}" ]] || fail 'SHA-256 mismatch; installation stopped'
    tar -xzf "$tmp/archive.tar.gz" -C "$tmp" ferry LICENSE THIRD_PARTY_NOTICES
    chmod 755 "$tmp/ferry"
    mv -f "$tmp/LICENSE" "$tmp/THIRD_PARTY_NOTICES" "$root/"
    mv -f "$tmp/ferry" "$root/bin/ferry"
    printf 'Installed Ferry %s at %s/bin/ferry\n' "$tag" "$root"

    if [[ :$PATH: != *":$root/bin:"* ]]; then
        line='export PATH="$HOME/.ferry/bin:$PATH"'
        shell=${SHELL:-bash}
        case "${shell##*/}" in
            zsh) profile="${ZDOTDIR:-$HOME}/.zshrc" ;;
            bash)
                profile="$HOME/.bashrc"
                if [[ $platform == macos-* ]]; then
                    profile="$HOME/.bash_profile"
                    for file in .bash_profile .bash_login .profile; do
                        if [[ -f $HOME/$file ]]; then profile="$HOME/$file"; break; fi
                    done
                fi ;;
            fish)
                profile="${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish"
                mkdir -p "$(dirname "$profile")"
                line='fish_add_path "$HOME/.ferry/bin"' ;;
            *) profile="$HOME/.profile" ;;
        esac
        if ! grep -Fqx "$line" "$profile" 2>/dev/null; then
            printf '\n# RustyFerry CLI\n%s\n' "$line" >> "$profile"
        fi
        printf 'Open a new terminal or run: %s\n' "$line"
    fi
    printf 'Get started: ferry --help\n'
)

install_ferry
