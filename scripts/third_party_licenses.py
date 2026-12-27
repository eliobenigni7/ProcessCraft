"""Write the licence texts of the Rust crates linked into the released programs.

python -I scripts/third_party_licenses.py --target x86_64-pc-windows-msvc --out THIRD-PARTY-LICENSES.txt

Reads the crates Cargo resolved for the target (normal dependencies only) and copies the licence and
notice files each one ships. A crate without any is listed with its declared licence and authors.
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROGRAMS = {"processcraft", "processcraft-cli"}
NAME = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.I)


def license_files(package):
    """Licence files of the crate, or of the repository around it for a Git dependency."""
    folder = pathlib.Path(package["manifest_path"]).parent
    found = {}
    while True:
        for path in sorted(folder.iterdir()):
            inside = sorted(path.iterdir()) if path.is_dir() and NAME.match(path.name) else [path]
            for file in inside:
                if file.is_file() and (NAME.match(file.name) or path.is_dir()):
                    found.setdefault(file.name, file)
        declared = package.get("license_file")
        if declared and (file := pathlib.Path(package["manifest_path"]).parent / declared).is_file():
            found.setdefault(file.name, file)
        git = (package["source"] or "").startswith("git+")
        if found or not git or (folder / ".git").exists() or folder.parent.name == "checkouts":
            return list(found.values())
        folder = folder.parent


def linked_packages(metadata):
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [i for i in metadata["workspace_members"] if packages[i]["name"] in PROGRAMS]
    assert len(todo) == len(PROGRAMS), "released programs not found in the workspace"
    seen = set(todo)
    while todo:
        for dep in nodes[todo.pop()]["deps"]:
            if dep["pkg"] not in seen and any(k["kind"] is None for k in dep["dep_kinds"]):
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    third_party = [packages[i] for i in seen if packages[i]["source"]]
    return sorted(third_party, key=lambda p: (p["name"], p["version"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", required=True)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args()
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version=1", "--locked",
             "--filter-platform", args.target],
            cwd=ROOT, check=True, capture_output=True, encoding="utf-8",
        ).stdout
    )
    packages = linked_packages(metadata)
    texts, missing = {}, []
    for package in packages:
        files = license_files(package)
        if not files:
            missing.append(package)
        for file in files:
            text = file.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
            texts.setdefault(text, []).append(f"{package['name']} {package['version']}")
    lines = [
        "Third-party Rust crates in ProcessCraft",
        "",
        f"The programs for {args.target} contain these crates, each under its own license.",
        "Their license texts follow the list.",
        "",
    ]
    lines += [f"{p['name']} {p['version']}: {p['license'] or 'see its text'}" for p in packages]
    if missing:
        lines += ["", "These crates ship no license file. Their declared license, authors and source (the MIT and "
                  "Apache-2.0 texts are among those below):", ""]
        for p in missing:
            who = ", ".join(p["authors"]) or "no authors named"
            lines.append(f"{p['name']} {p['version']}: {p['license']}; {who}; {p['repository']}")
    for text, users in texts.items():
        lines += ["", "=" * 80, "Used by: " + ", ".join(dict.fromkeys(users)), "-" * 80, text]
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(packages)} crates, {len(texts)} license texts, {len(missing)} without a file")
    return 0


if __name__ == "__main__":
    sys.exit(main())
