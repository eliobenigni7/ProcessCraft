#!/usr/bin/env bash
# Build the native Linux archive from the workspace, or package existing binaries.
set -euo pipefail
export LC_ALL=C
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
dist=${DIST:-"$root/dist/release"}
bin=${CARGO_TARGET_DIR:-"$root/target"}/release

usage() {
    echo 'Usage: packaging/linux/package.sh [--no-build [BIN_DIRECTORY]]'
    echo 'Set DIST to override the output directory (default dist/release).'
}
case "${1-}" in
    --help|-h) usage; exit 0 ;;
    --no-build)
        if (( $# > 2 )); then usage >&2; exit 2; fi
        bin=${2:-"$bin"}
        ;;
    "")
        (cd "$root" && cargo build --profile release --locked --offline -p processcraft -p processcraft-cli)
        ;;
    *) usage >&2; exit 2 ;;
esac
version=$(awk -F '"' '/^\[/ { pkg = ($0 == "[workspace.package]") }
    pkg && /^version *=/ { print $2; exit }' "$root/Cargo.toml")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+[-+.a-zA-Z0-9]*$ ]] || {
    echo 'Cannot read the workspace version.' >&2; exit 1;
}
name="processcraft-$version-linux-x86_64"
mkdir -p -- "$dist"
stage=$(mktemp -d -- "$dist/.processcraft.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
bundle="$stage/$name"
install -d -m 755 "$bundle" "$bundle/licenses"

for program in processcraft processcraft-cli; do
    binary="$bin/$program"
    header=$(readelf -h -- "$binary")
    if ! grep -Eq 'Class: +ELF64' <<<"$header" ||
       ! grep -Eq 'Machine: +Advanced Micro Devices X86-64' <<<"$header"; then
        echo "Expected an x86_64 ELF binary at $binary" >&2
        exit 1
    fi
    install -m 755 -- "$binary" "$bundle/$program"
done
actual=$("$bundle/processcraft-cli" --version)
[[ $actual == "processcraft-cli $version" ]] || {
    echo "Expected processcraft-cli $version, found $actual" >&2; exit 1;
}
install -m 755 "$root/packaging/linux/install.sh" "$bundle/"
install -m 644 "$root/packaging/linux/processcraft.desktop" "$root/LICENSE" "$bundle/"
install -m 644 "$root/docs/book/src/analysts/linux.md" "$bundle/README.md"
install -m 644 "$root/assets/app-icon/processcraft-256.png" "$bundle/processcraft.png"
install -m 644 "$root/assets/fonts/"*.txt "$root/assets/fonts/ATTRIBUTION.md" "$bundle/licenses/"
install -m 644 "$root/assets/ui-icons/LICENSE" "$bundle/licenses/Lucide-LICENSE.txt"
python3 -I "$root/scripts/third_party_licenses.py" --target x86_64-unknown-linux-gnu \
    --out "$bundle/licenses/THIRD-PARTY-LICENSES.txt"

archive="$name.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" \
    -C "$stage" -cf - "$name" | gzip -n > "$stage/$archive"
(cd "$stage" && sha256sum "$archive" > "$archive.sha256")
mv -f -- "$stage/$archive" "$stage/$archive.sha256" "$dist/"
printf 'Created %s/%s and its SHA-256 checksum.\n' "$dist" "$archive"
