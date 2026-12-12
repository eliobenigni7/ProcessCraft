#!/usr/bin/env bash
# Open a portable project again through the packaged CLI and check both exports.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
cli=$(realpath -- "${1:-target/release/processcraft-cli}")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export HOME="$work" XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state"
cd "$work"
project="Acquisti à Milano.processcraft"
"$cli" run --new "Acquisti à Milano" --batch "$root/tests/fixtures/commands/procurement.json" --out "$project"
"$cli" info "$project" > info.json
"$cli" export-handbook "$project" --out handbook.html --acknowledge-diagnostics
"$cli" export-bpmn "$project" --document-id 11111111-1111-4111-8111-111111111111 --out project.bpmn --acknowledge-native-fields
python -I "$root/scripts/check_bpmn20_xsd.py" project.bpmn
"$cli" import-bpmn project.bpmn --out roundtrip.processcraft
"$cli" info roundtrip.processcraft > reopened.json
python -I - <<'PY'
import json
from pathlib import Path
from lxml import html

for file in ("info.json", "reopened.json"):
    assert json.loads(Path(file).read_text())
document = html.fromstring(Path("handbook.html").read_bytes())
assert "Acquisti à Milano" in document.text_content()
assert document.xpath("//svg")
ids = document.xpath("//@id")
assert len(ids) == len(set(ids))
for link in document.xpath("//@href"):
    assert link.startswith("#") and link[1:] in ids, link
assert not document.xpath("//script|//@src")
print("Project, handbook and BPMN round trip passed.")
PY
