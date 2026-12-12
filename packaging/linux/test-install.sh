#!/usr/bin/env bash
# Exercise the packaged files in an isolated home, including paths with spaces.
set -euo pipefail
archive=$(realpath -- "${1:?Pass the path to the packaged .tar.gz}")
(cd "$(dirname -- "$archive")" && sha256sum -c "$(basename -- "$archive").sha256")
sandbox=$(mktemp -d)
trap 'rm -r -- "$sandbox"' EXIT
export HOME="$sandbox/user home" XDG_DATA_HOME="$sandbox/user data"
mkdir -p "$HOME"
tar -C "$HOME" -xzf "$archive"
bundle="$HOME/$(basename -- "$archive" .tar.gz)"
desktop="$XDG_DATA_HOME/applications/processcraft.desktop"
icon="$XDG_DATA_HOME/icons/hicolor/256x256/apps/processcraft.png"
bin="$HOME/.local/bin"

"$bundle/install.sh"
[[ -x $bin/processcraft && -s $icon ]]
"$bin/processcraft-cli" --version
grep -Fx "Exec=\"$bundle/processcraft\" %f" "$desktop"
if command -v desktop-file-validate >/dev/null; then
    desktop-file-validate "$desktop"
fi
"$bundle/install.sh" --uninstall
[[ ! -L $bin/processcraft && ! -L $bin/processcraft-cli && ! -e $desktop && ! -L $icon ]]
[[ -x $bundle/processcraft ]]

# A local program with the same name must survive both operations.
echo 'user file' > "$bin/processcraft-cli"
if "$bundle/install.sh" 2>/dev/null; then
    echo 'Unexpectedly installed over another program' >&2
    exit 1
fi
"$bundle/install.sh" --uninstall
grep -Fx 'user file' "$bin/processcraft-cli"
[[ ! -L $bin/processcraft && ! -e $desktop && ! -L $icon ]]
echo 'Linux installation checks passed.'
