# M6 evidence

What was run and measured for [M6](../plans/m6-publish-and-structure.md). The HTML handbook of 0.3.0
is recorded in [v0.3-linux.md](v0.3-linux.md).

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
- Open in M6.3: the visual comparison in the desktop app and choosing two checkpoints.
