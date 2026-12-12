#!/usr/bin/env bash
# Register this extracted folder for the current account. No system changes.
set -euo pipefail
case "${1-}" in
    "") uninstall=false ;;
    --uninstall) uninstall=true ;;
    *) echo 'Usage: ./install.sh [--uninstall]' >&2; exit 2 ;;
esac

bundle=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
[[ $data == /* ]] || data="$HOME/.local/share"
desktop="$data/applications/processcraft.desktop"
sources=(processcraft processcraft-cli processcraft.png)
links=("$HOME/.local/bin/processcraft" "$HOME/.local/bin/processcraft-cli"
       "$data/icons/hicolor/256x256/apps/processcraft.png")

# Quote the Exec argument before applying Desktop Entry string escaping.
# An absolute path also works when a graphical session omits ~/.local/bin.
launcher() {
    local executable line
    executable=$(printf '%s' "$bundle/processcraft" | sed 's/[\\"$`]/\\&/g; s/\\/\\\\/g; s/%/%%/g')
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s" %%f\n' "$executable" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$bundle/processcraft.desktop"
}

if [[ $bundle == *$'\n'* || $bundle == *$'\r'* ]]; then
    echo 'Move the application to a directory without line breaks.' >&2
    exit 1
fi

if "$uninstall"; then
    for i in "${!links[@]}"; do
        link=${links[i]}
        if [[ -L $link && $(readlink -- "$link") == "$bundle/${sources[i]}" ]]; then
            rm -- "$link"
        fi
    done
    if [[ -f $desktop && ! -L $desktop ]] && cmp -s -- "$desktop" <(launcher); then
        rm -- "$desktop"
    fi
    echo 'Removed matching shortcuts. The application folder and your projects are unchanged.'
    exit 0
fi

for name in processcraft processcraft-cli; do
    [[ -x "$bundle/$name" ]] || { echo "Missing executable: $name" >&2; exit 1; }
done
for name in processcraft.png processcraft.desktop; do
    [[ -f "$bundle/$name" ]] || { echo "Missing file: $name" >&2; exit 1; }
done
# Check every destination before making the first shortcut.
for dest in "${links[@]}" "$desktop"; do
    if [[ -e $dest || -L $dest ]]; then
        echo "Already exists: $dest. Remove the old installation first." >&2
        exit 1
    fi
    mkdir -p -- "$(dirname -- "$dest")"
done

for i in "${!links[@]}"; do
    ln -sT -- "$bundle/${sources[i]}" "${links[i]}"
done
(set -o noclobber; launcher > "$desktop")
echo 'Installed ProcessCraft for this account. Keep this folder in place.'
echo 'For terminal use, include ~/.local/bin in your PATH.'
