# M6 evidence

What was run and measured for [M6](../plans/m6-publish-and-structure.md). The HTML handbook of 0.3.0
is recorded in [v0.3-linux.md](v0.3-linux.md).

## M6.2 Process map and drill-down (2026-12-27)

Checked on Windows 11 with a debug build. The three-level fixture is
`tests/fixtures/commands/landscape.json`: a map, a process it opens, and from there a called process
and a collapsed sub-process.

- `processcraft-core/tests/process_map.rs` and `drill_down.rs`: limits, cycles of maps, undo,
  checkpoints, targets left dangling by a delete; every resolution case, an external namespace stays
  opaque, each broken case gives exactly one problem.
- `processcraft-io/tests/native.rs`: a map in the project or only in a checkpoint declares
  `process-map-v1` and reads back; a file without the declaration is refused.
- `processcraft-render/tests/process_map.rs`: the scene is deterministic, names wrap inside their
  shapes, exports and hit regions agree.
- `processcraft-cli/tests/cli.rs`: `query maps` and `query drill-targets` equal the MCP pages; a map
  exports as SVG without a diagram ID.
- GUI unit tests (`app/navigation.rs`, `app/process_map.rs`, `app/canvas/tests.rs`): the fixture is
  walked down and back with key events only and without a change to the project; a name draft is
  committed before leaving and an open dictionary draft keeps the user in place; `Ctrl`+double-click
  and the arrow open, a plain double-click edits the label; after deleting the called model both
  problems lead to their elements.
- Map, model, Library and delete confirmation were looked at in the running app in light and dark,
  and the map at 760 px width (PrintWindow).

### Deviations from the plan

- A sub-process that has its own diagram cannot be replaced by another element type; it can now be
  deleted, which was refused before.
- The handbook, planned in M6.1, already uses the map.

### Limits

- The keyboard walk was tested with synthetic key events, not with a screen reader.
- The map cannot be edited by dragging; the outline is the editor.
- A map is not part of a BPMN export, and navigation links other than a called element are not either.

## M6.3 Semantic diff: core and CLI (2026-12-27)

`queries::compare_projects` holds the comparison; `compare_checkpoint` is a wrapper over it.
`processcraft-cli diff` loads both sides and prints them.

Checked on Windows 11 with a debug build. All workspace gates passed (1,323 tests, 3 ignored).

- `crates/processcraft-core/tests/checkpoint_compare.rs`: the existing checkpoint cases pass through
  the wrapper; unnamed elements of two independent states pair by position; a preserved-source
  document reports only `source_bytes_differ`, also when the other side is editable.
- `apps/processcraft-cli/tests/cli.rs`, module `diff`: a rename, a documentation edit, an added task,
  a deleted flow and a moved shape are each listed; BPMN against BPMN and project against BPMN give
  the same text; a project equals its own BPMN export; exit status 0, 2 and 3; control characters
  in names are escaped; `git difftool` prints the summary in a temporary repository.
- Every `.bpmn` file under `tests/fixtures/bpmn` compared with itself reports no differences, except
  `dtd.bpmn` and `malformed.bpmn`, which the importer refuses.

### Deviations from the plan

- When either side is BPMN, the native side is first exported to BPMN in memory. Content BPMN cannot
  carry is then absent from both sides and is not reported.
- The importer gives elements without an XML ID a random native ID. Both sides of a BPMN comparison
  replace those with IDs derived from the element's position (`queries::with_positional_ids`).
- The plan's `sourceBytesDiffer` is the list `source_bytes_differ`, spelled like the other fields.

### Limits

- Unnamed elements pair by position: inserting one before others can report the later ones as
  changed.
- Checkpoints are not compared.
- `git difftool` was exercised for modified files. For added or deleted files Git passes the null
  device, which is not a project; `--diff-filter=M` skips them.
- Timing, one run each with a debug build: two projects of 2,000 tasks, 1,999 flows and 10,000
  attribute values, 500 tasks renamed, 3.3 s; two BPMN files of 2,000 tasks, 1.7 s.
- Comparing a project with BPMN needs an export that succeeds; see the next section.
- Open in M6.3: the visual comparison in the desktop app and choosing two checkpoints.

## BPMN export of larger models (2026-12-27)

Found while timing the diff. The exporter repeated namespace declarations on every attribute value,
shape, bounds and waypoint, while the parser that checks its output accepts 1,024 per document. 320
tasks with a diagram, or 150 tasks with five values each, were refused. Import runs the same check,
so files of that size opened as preserved source, not editable.

`drop_redundant_namespaces` now removes each declaration that repeats the binding in scope, and the
plane declares the prefixes that all its shapes and edges share. The bindings visible on captured
extension content are unchanged. The refusal message now includes the parser's reason. All workspace
gates passed (1,325 tests, 3 ignored).

- `attributes_interchange.rs`: 400 tasks with 399 flows, five values per task and a diagram import as
  editable, export and read back with every value, without colours and with half the shapes coloured.
- Export succeeds for 1,000 tasks with a diagram (5 declarations, none per shape) and for 1,000 tasks
  with five values each.
- Import outcome of the 0.1.0 release against this build, on every `.bpmn` file under
  `tests/fixtures` and on generated diagrams: the same for every fixture; six generated files of 200
  to 600 tasks changed from preserved source to editable.

Limits that remain: `xsi` and `bpmn` are declared on each condition, so 500 conditional flows export
and 520 do not; `pc` is declared once per element with values, so about 1,000 such elements fit. The
parser's limit of 10,000 elements per document also applies.

## MCP file roots (2026-12-27)

`processcraft-cli mcp` follows rule 18 of the Craft suite's agent standard and RFC-0090
([storytold/craft-contrib](https://github.com/storytold/craft-contrib)). ProcessCraft is not part of
the suite; this records alignment with the rule, not admission.

- Standalone: no root, one root or a missing folder ends the process before it answers `initialize`;
  two existing roots start it, also under the older flag names (`cli.rs`,
  `mcp_starts_only_with_an_existing_read_root_and_write_root`). These are the six startup cases of
  the RFC, run by our own test and not by the suite's shared CI action.
- Attached: the CLI asks the app for its authorized folders before it serves. No folder, one kind
  only, an app that does not know the question and a closed endpoint are all refused (`cli.rs`,
  `mcp_attach_starts_only_when_the_app_confines_reads_and_writes`; the app's own answer in
  `attachment.rs`). The test uses a stand-in for the app; the visible app is part of the open manual
  check of M5.
- The app's channel has no tool that opens a file for reading; an authorized folder covers reading
  and writing.
