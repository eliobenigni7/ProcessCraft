# M5 evidence — Analyst foundations

Recorded 2026-11-13 on Windows 11 Pro (x64), Rust 1.98.1, `--locked --offline`.

## M5.1a — custom attributes: model, commands, native format, CLI and MCP

### What exists

- `crates/processcraft-core/src/attributes.rs` owns the whole attribute domain:
  `AttributeType` (`Text`, `Number`, `Duration`, `Currency`, `Enum`, `Date`,
  `DictionaryRef`, `Url`), `AttributeTarget` (`Activity`, `Event`, `Gateway`,
  `SequenceFlow`, `Lane`, `Participant`, `Process`, `DataObject`) with one shared
  `target_of(document, selector)` mapper, `AttributeDefinition`,
  `AttributeValue` (numbers, amounts and durations as canonical strings; never
  `f64`), `AttributeAssignment`, the update/delete resolution enums and the
  application functions called from `commands::mutate`. Starter definitions
  (Duration, Cost, SLA, Risk, Control, Process owner — decision 2) are pure data
  with fresh IDs; nothing creates them implicitly.
- Four new mutations with descriptors and generated JSON Schema:
  `createAttributeDefinition`, `updateAttributeDefinition`,
  `deleteAttributeDefinition`, `setAttributeValues`. `DeleteDictionaryEntry`
  also counts attribute usages for `Reject`, retargets them for `Replace` and
  turns them into `DictionaryTarget::Literal` for `Unlink`;
  `queries::dictionary_usages` includes those elements.
- The six project-level pruning sites in `commands/` (navigation reconciliation,
  choreography flow-element/artifact/data-association deletes, element delete,
  document delete) now call one `prune_removed_element_refs` helper that prunes
  navigation links, dictionary links and attribute values together;
  `element_identity_edit::set_xml_id` remaps attribute value sources like the
  other project-level keys.
- `ProjectData::validate()` (in `identity.rs`) calls `attributes::validate_project`:
  unique definition IDs and names, type-specific fields (unit only for
  Number/Currency, options only for Enum with at least one entry,
  `dictionary_kind` only for DictionaryRef), every value's definition exists,
  variant matches the type, enum options respected, canonical decimal/duration/
  date forms, dictionary entries exist with the right kind, the source element
  exists, no duplicate (source, definition). `applies_to` is deliberately not a
  structural invariant: it is enforced by `SetAttributeValues`, the restricted
  update resolutions and `MoveTo`, so `replaceElement` cannot make a project
  unloadable. A test loads a project whose value sits outside its definition's
  `applies_to`, validates it, renames the definition and clears the value;
  clearing never needs a target, and `queries::element_attributes` lists rows
  whose element lost its target with `target: null`.
- Same limits as planned, as constants: 200 definitions per project, 64 enum
  options, 16 dictionary references per value (no duplicates), all text
  (names, descriptions, units, options, values, literals) within the 16 KiB
  `short()` bound, at most one value per (source, definition). Definition
  names carry no leading or trailing whitespace, `applies_to` is not empty, and
  a `Currency` definition has an ISO 4217-shaped unit (three uppercase letters).
- Durations are normalized by elapsed time: `PT90M` is stored as `PT1H30M`
  and `PT24H` as `P1D`, so equal durations have one canonical string.
- `SetAttributeValues` replaces a value in place: re-setting an unchanged value
  keeps the generation and content identity (no undo step, no dirty state),
  and `compare_checkpoint` compares the two vectors as sets.
- `MoveTo` refuses a target that does not apply to a valued element, has a
  different unit (Number/Currency), or already holds a value for one of the
  moved elements; it never drops a value silently.
- Native format: `Manifest.schema` stays 3; the capability
  `analyst-attributes-v1` is written only when the project or any checkpoint has
  a definition or a value, is in the reader allow-list, and a payload carrying
  the data without the capability is refused ("analyst attributes require
  capability"). `FrozenProject` carries both vectors, `same_checkpoint`
  compares them, `history.rs` counts them in the retained-memory estimates.
- Queries: `queries::attribute_definitions` (definitions with usage counts),
  `queries::element_attributes` (per element: target, name, values),
  `ActivityRow.attributes` (additive cells, sorted by definition name like
  every other surface), `compare_checkpoint` gained
  `attributes_changed` and one `PropertyDifference` per changed value with
  `property = "attribute:<definition name>"` merged into the element's change.
- CLI `query attributes <document_id>` (definitions + per-element rows); MCP
  `Query::Attributes { document_id, offset, limit }` in `mcp.rs` and in the
  GUI's `attachment.rs`, both enforcing `limit` 1..100 and counting the
  definitions in the 3 MiB response budget; `query table` rows carry the values
  as additive cells.
- BPMN export treated attribute values as native-only in this phase; M5.1b
  (below) replaced that with `pc:attributes`.

### What is verified

- Quality gates on the final source: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets --all-features --locked --offline
  -- -D warnings`, `cargo test --workspace --all-targets --all-features
  --locked --offline` (117 test binaries, 0 failures), and
  `python scripts/check_text_hygiene.py` — all pass.
- New `crates/processcraft-core/tests/attributes.rs` (24 tests): every
  validator (accept/reject/canonical form, ISO 8601 duration subset without
  years or months, real calendar dates), target mapping, set/clear through
  mutations with canonical stored forms, `applies_to` enforcement at
  `SetAttributeValues` and non-invariance in `validate()`, every update and
  delete resolution (`Reject`/`Clear`/`MapOptions`, `Reject`/`Discard`/
  `MoveTo` with same-type, kind and enum-option checks), failed batch leaves
  state/history/generation unchanged (`Undo` then reports `NothingToUndo`),
  undo/redo, pruning on element and document delete plus remap on
  `setElementXmlId`, a delete of every element class (flow nodes, flows, lanes,
  data references through `Delete`; data objects through `DeleteDataObject`
  and `SetScopeDataObjects`), sequence flows inside expanded subprocesses as
  targets, in-place re-set with unchanged identity, unique dictionary
  references after a retarget, `MoveTo` refusals, definition text bounds, dictionary entry delete with
  each resolution, checkpoint capture/restore/compare, limits, definition shape
  violations, starter definitions, serde wire shape.
- `descriptors_match_protocol_tags` covers the four new tags;
  `analyst_workbench::request_schema_covers_all_discovered_tags` covers the
  generated schema automatically.
- New `crates/processcraft-io/tests/native.rs`
  `analyst_attributes_round_trip_and_capability_gate`: the pinned
  `identity-baseline-2f0f770.processcraft` loads with its unchanged content
  identity and re-saves without the new capability; a project with definitions
  and values round-trips through the ZIP format with the same content identity;
  a checkpoint-only usage also writes the capability (the archive loads);
  stripping the capability is refused both for checkpoint-only data and for the
  current project's data; `export_bpmn` refuses a document with values without
  the acknowledgement and reports the omission with it.
- New `apps/processcraft-cli/tests/cli.rs` tests: `run --batch
  tests/fixtures/commands/attributes.json` (a new fixture, registered in
  `tests/fixtures/manifest.json` with provenance, licence and SHA-256; no
  existing fixture was touched) then `query attributes` and `query table`
  return the eight definitions and the values; an MCP stdio session applies the
  same batch, answers the same values through `query`, saves, and a CLI query
  of the saved file serializes every row and every definition (with usage
  counts) to the same bytes as the MCP page.

### Exit criterion

A project with all eight attribute types (`tests/fixtures/commands/
attributes.json`) applies as one batch, saves, reopens with the same content
identity, and answers the same values through CLI `query attributes` and the
MCP stdio `query` (asserted equal in the test). Deleting a used definition
without a resolution fails with `InvalidParams` ("attribute definition is in
use"), as asserted in the core tests.

### Limits and what is not established

- Clipboard copy/paste and `duplicate` do not copy attribute values, matching
  dictionary links (decision 6); recorded here as a known limit.
- The content identity still depends on the order in which values are first
  set (two batches setting the same values in a different order differ);
  re-setting an existing value no longer moves it. The attached-mode
  `Query::Attributes` path is checked by code review only, not by a test.
- Values live at project level keyed by `ElementKey`; no per-node storage and
  no per-attribute permissions. Attributes on dictionary entries or documents
  stay out of scope (plan boundaries).
- Nothing in this phase touches BPMN interchange (M5.1b) or the desktop
  editing surfaces (M5.1c): the GUI only compiles and passes its tests with the
  new `ProjectData` fields; the `pc:attributes` namespace is not written or
  read yet, and no BPMN conformance claim follows from this phase.
- No performance measurements were taken in this phase; the M5.6 qualification
  step measures the 10,000-value save and the table view with ten columns.
- MCP file effects, grants and reconciliation behave as in M4; no new
  capability was added to the attachment protocol beyond the query.

## M5.1b — custom attributes in BPMN interchange

### What exists

- `PC_ATTRIBUTES_NS = "urn:processcraft:attributes:1"` in `interchange/mod.rs`; the
  reader, writer and commit planner live in the submodule
  `crates/processcraft-io/src/interchange/attributes.rs`.
- Export: `export_bpmn` passes the document's values to `export_document`, which
  appends one `pc:attributes` as the last child of each owner's
  `extensionElements` (through `visit_base_metadata_mut` /
  `visit_legacy_metadata_mut`, creating the extension when absent). Every
  `pc:attribute` carries the definition ID, name, type, unit and, for
  references, `dictionaryKind`; a `pc:ref` carries the entry ID and name, or
  the name alone for a literal. Values are no longer part of the native-only
  gate (navigation and dictionary links still are). The report lists "Custom
  attribute values written to the ProcessCraft extension namespace" under
  `transformed` and, when the project has definitions, one `omitted` line for
  definition metadata the values do not carry (description, `required`,
  `applies_to`, unused enum options) and for definitions without values; that
  line is informational and does not require the acknowledgement. The export
  re-parses its own output, lifts the `pc:attributes` back out and blocks the
  export unless the values read equal the values written and the rest of the
  typed model is unchanged. A value whose owner has no metadata writer blocks
  the export ("have no qualified metadata writer"); the same
  guard exists for a preserved-source document with values, but it is defensive
  and untested: `ProjectData::validate()` rejects values on a document without
  the element first, so `export_bpmn` cannot reach it.
- Import: `prepare_import` lifts well-formed `pc:attributes` of an editable
  document into `PreparedImport.attributes` (definitions and values) and removes
  them from the stored extension content; an extension left with only
  whitespace is dropped. An element that fails validation (unknown type or
  attribute, bad UUID, any `check_value` failure such as an invalid decimal or
  date, unexpected child, a definition set twice on one element, a definition
  redeclared with another name, type, unit or kind, more than 200 attributes, an
  owner without XML ID or attribute target) stays in the extension content and
  is named in `ImportReport.limitations`. Numbers, durations and currency
  amounts are normalized by the core validators (`12.50` becomes `12.5`,
  `PT90M` becomes `PT1H30M`) rather than rejected. The file carries no
  `applies_to`, `required`, description or option list, so an imported
  definition gets `applies_to` = the targets of the elements that carry its
  values and enum options = the options seen in values. Preserved-source
  documents are not read for `pc:attributes`.
- Commit: `plan_attribute_import(project, document, attributes)` returns the
  mutations (definitions first, then one `SetAttributeValues` per element) and
  the notes shown with the import status. The desktop import handler appends
  them to the `CreateDocument` batch; `import_bpmn_cli` applies them through the
  session. Rules: a definition ID the project lacks is created as read; an ID
  that exists with another type, unit or dictionary kind is created again under
  a fresh ID and "<name> (imported)"; a new name that collides with an existing
  name gets the same suffix ("(imported N)" if that collides too); values for an
  existing definition that does not apply to the element target, or do not fit
  it (for example an enum option it lacks), or whose definition could not be
  created (limit or invalid name), are not imported: `plan_attribute_import`
  takes the document mutably and puts the original `pc:attribute` back into the
  owner extension content (in a new trailing `pc:attributes`), so re-export
  writes it unchanged, and each one is named in the notes (definition, owner,
  reason). An existing definition is never widened; a `pc:ref` whose entry is
  not in the project (or has another kind) becomes
  `DictionaryTarget::Literal(name)`, never matched by spelling.
- One core change: `SetAttributeValues` now checks its document with
  `doc(.., false)` instead of `true`. Values live in project-level vectors and
  leave the document untouched, and with `true` a document carrying foreign
  extension XML (the fixture) refused the values with "opaque XML prevents safe
  structural edits". `AttributeDefinition::validate_shape` became `pub` so the
  importer applies the same shape rules.
- Fixtures `tests/fixtures/bpmn/attributes/foreign-and-processcraft.bpmn` and
  `foreign-and-processcraft-malformed.bpmn` (synthetic, CC0) with
  `foreign-and-processcraft.manifest.md` (provenance, licence, SHA-256, import
  mode).

### What is verified

- New `crates/processcraft-io/tests/attributes_interchange.rs` (11 tests):
  `native_to_bpmn_to_native_keeps_every_value_and_all_eight_types` (all eight
  types on one task plus a text value on a process, participant, lane, event,
  gateway, sequence flow, data object, data object reference, subprocess and a
  task nested in a subprocess; re-import into the same project binds
  definitions and the dictionary entry by ID with no duplicate definition, into
  an empty project creates the definitions under their file IDs and turns the
  entry into a literal; a second export writes all 18 values again);
  `pc_attributes_are_the_last_child_after_foreign_extensions_and_survive_in_order`
  (the fixture; foreign elements equal in the model before and after, written
  before `pc:attributes`);
  `malformed_pc_attributes_stay_extension_content_and_are_named`;
  `invalid_attribute_elements_are_never_lifted` (nine malformed variants, each
  kept and named); `import_bounds_definitions_and_whitespace` (201 attributes);
  `colliding_ids_and_names_and_inapplicable_targets_never_fail_the_import`;
  `dictionary_entry_of_another_kind_becomes_a_literal`;
  `a_value_on_a_missing_owner_blocks_the_export_instead_of_being_dropped`;
  `export_report_says_what_is_written_and_what_is_not`;
  `values_the_project_cannot_take_stay_in_the_document_and_are_written_back`
  (same-ID definition whose `applies_to` excludes the element: value stays as
  extension content, note names it, re-export contains it);
  `set_attribute_values_is_refused_on_preserved_source_documents`.
- `native.rs::analyst_attributes_round_trip_and_capability_gate` now asserts the
  export carries the namespace and the definition-metadata omission line; its
  baseline project still has links, so it passes the acknowledgement for those.
- `apps/processcraft-cli/tests/cli.rs::import_bpmn_lifts_attributes_and_export_writes_them_back`:
  `import-bpmn` of the fixture, `query attributes` returns four definitions and
  four canonical values with the unknown entry as literals, the saved file keeps
  its content identity, `export-bpmn` writes four `pc:attribute` after the
  foreign elements.
- `python scripts/check_bpmn20_xsd.py` (lxml 6.0.3) passed on two exports made
  with the CLI: the fixture round trip and the eight-type
  `tests/fixtures/commands/attributes.json` project. This checks XML schema
  validity only.
- Gates on the final source: `cargo fmt --all -- --check`, `cargo clippy
  --workspace --all-targets --all-features --locked --offline -- -D warnings`,
  `cargo test --workspace --all-targets --all-features --locked --offline`
  (118 test binaries, 0 failures, rerun after the review fixes) and `python scripts/check_text_hygiene.py`.

### Limits and what is not established

- A kept (unplaced) `pc:attribute` that conflicts with a definition the project
  writes for the same ID (for example another name) makes the export self-check
  fail, so that export is blocked with "Attribute values do not survive the BPMN
  round trip"; the export-side check accepts kept values only when they are
  consistent with the written ones.
- `SetAttributeValues` is allowed on documents with foreign XML or retained
  extensions, while `SetDictionaryLinks` is not: deliberate, values are
  project-level and leave the document untouched. It is still refused on a
  preserved-source document (tested).
- Exported XML repeated in-scope namespace declarations on foreign elements until
  2026-12-27 (see [m6-evidence.md](m6-evidence.md)); foreign nodes are equal in the typed model,
  not byte-identical text.
- A definition description, `required`, `applies_to` and unused enum options do
  not travel; enum options are rebuilt from the values.
- The commit rules are tested through the shared planner and the CLI; the
  desktop import handler only calls the planner and was not exercised by a GUI
  test.
- Owner kinds with no metadata writer cannot be reached from a valid project in
  the tests: every attribute target tested (listed above) has a writer. The
  block is exercised only for a value whose owner is missing.
- Import reads only the extension content of owners the importer already
  qualifies; `pc:attributes` elsewhere (preserved-source documents, unsupported
  owners) stays untouched source or extension content.
- No performance measurement; the bounds tested are the 200-attribute limit and
  the existing XML limits. No BPMN conformance claim follows from this phase.

## M5.1c — desktop editing of custom attributes

### What exists

- New `apps/processcraft/src/app/attributes.rs`; the shared table widget
  `data_table` in `analyst_views.rs` is now a wrapper over
  `data_table_editable`, which takes a per-cell callback (`true` = the callback
  drew the cell, `false` = default text label).
- Dictionary view: an "Entries / Attributes" tab. The Attributes tab lists
  definitions (name, type, applies to, value count), creates and edits them,
  and has "Add starter attributes" (`CreateAttributeDefinition` for the starter
  names the project lacks, one batch). The form shows `validate_shape` messages
  from core; the type is read-only on an existing definition. A save that core
  refuses as is but accepts with `Clear` (removed or renamed option in use,
  narrowed `applies_to` in use) is not submitted: it opens an inline prompt
  with "Clear the affected values", a per-option mapping (`MapOptions`) and
  Cancel. "Delete attribute…" always opens a prompt (Discard, "Move the
  values to…" for same-type definitions, or Delete when nothing uses it, plus
  Cancel).
- Inspector: an "Attributes" section for the selected element (and for the
  process when nothing is selected) with one typed editor per applicable
  definition (text, number, currency, date, URL and duration as text fields;
  option list as a combo; dictionary entries as checkboxes). Duration accepts
  `2h 30m` (units d, h, m, s) or ISO 8601 and shows the stored value in the
  friendly form. Text-like editors keep a draft and commit when the field
  loses focus; choices commit when changed; each commit is one
  `SetAttributeValues`. An invalid draft shows the core validator message,
  stays, and is not submitted; selecting another element or navigating is
  refused while it exists ("Discard edit" removes it). Values whose definition
  no longer applies are listed under "No longer applicable to this element"
  with a Clear button.
- Table: "Attribute columns…" menu (activity-applicable definitions; view state
  only), editable cells through the same typed editor, Ctrl/Shift+click toggles
  rows into a multi-row selection, and editing an attribute cell of one marked
  row submits one batch with one `SetAttributeValues` per marked row.
- Controls carry accessible names (`labelled_by` for labelled fields,
  `accessible_name` for table cells and combos); they are standard egui
  widgets, so they take keyboard focus like the dictionary controls.

### Tests

`cargo test -p processcraft` (167 passed). Added:

- `app::attributes::tests::invalid_draft_does_not_submit_and_is_kept`
- `app::attributes::tests::multi_row_edit_is_one_undo_step`
- `app::attributes::tests::drafts_survive_view_changes` (cell draft and
  definition draft across five view/tab switches rendered through
  `analyst_views_panel`; generation unchanged)
- `app::attributes::tests::durations_use_friendly_text_and_core_messages`
- `app::attributes::tests::starter_attributes_are_added_once`
- `app::attributes::tests::stale_value_is_shown_and_clearable` (renders the
  inspector section for a stale value without panicking, then clears it)
- `app::attributes::tests::editable_cell_callback_replaces_the_default_label`
- `app::attributes::tests::marked_rows_are_limited_to_visible_rows_each_frame`
- `app::attributes::tests::new_or_opened_project_discards_attribute_state`
- `app::attributes::tests::unusable_drafts_are_pruned_and_errors_name_the_element`
- `app::attributes::tests::move_targets_mirror_core_checks`
- `app::analyst_views::tests::restricted_definition_update_opens_the_prompt_instead_of_submitting`
- `app::analyst_views::tests::deleting_a_used_definition_opens_the_prompt_instead_of_submitting`
- `app::analyst_views::tests::attribute_tab_and_table_columns_render`

### Review fixes

- Attribute state is reset by `discard_property_drafts` (new/open/recovery) and
  counted by `has_drafts()`.
- Cell drafts whose element, definition or applicability is gone are dropped on
  commit; hiding a column drops its drafts; an invalid draft's message names
  the element, and the error area has "Discard attribute edits".
- Marked rows are `(document, element)` keys intersected with the visible rows
  every frame; Ctrl+click seeds only from a visible activity row. Setting the
  value a marked row already has still applies to all marked rows. Drafts
  committed by navigation/select/undo write their own element only, so marks
  are cleared first (no fan-out).
- The update prompt closes when the form is edited and keeps its option
  mappings after a refused resolution; the move-to list mirrors core's checks
  (type, unit, dictionary kind, option coverage, applies_to, free target);
  Save with no changes does not submit; the stale-value Clear button is named
  "Clear <definition>"; the Attributes section is hidden for elements without
  an attribute target and values.
- Not covered by tests: the Discard attribute edits button and the
  prompt-closes-on-edit behaviour (code only), and the force path of the
  table editors.

### Limits and what is not established

- No screenshot and no manual GUI session: pointer clicks, Ctrl+click row
  selection, Enter/blur commits and the visual layout were not exercised; the
  tests call the same methods the controls call and render frames without
  asserting pixels. Keyboard reachability and accessible names rest on the
  widget choice, not on a screen-reader or Tab-order test.
- The restricted-update check is a dry run of core's `apply_update` on a clone
  of the project (`Reject` refused and `Clear` accepted); core was not changed.
- Marked table rows are view state and are not cleared when the model changes
  underneath them; an edit that core refuses for any marked row fails the whole
  batch with core's message.
- The Attributes tab shows definitions in one stacked list/editor layout (no
  side-by-side panel as in Entries).
- Clipboard and duplicate still do not copy attribute values (decision 6).

## M5.2 — modeling conventions

### What exists

- `crates/processcraft-core/src/conventions.rs`: `ConventionsProfile { rules }` with at
  most one entry per rule and a closed `ConventionRule` enum (serde tag `type`, camelCase:
  `labelRequired`, `activityVerbObject`, `gatewayFlowsLabelled`, `noImplicitSplitJoin`,
  `singleStartEnd`, `maxElements`, `requiredAttributes`, `dictionaryTerms`), each carrying
  `severity` (`DiagnosticSeverity` now derives `Deserialize` and `JsonSchema`). A rule that is
  absent is off. `ConventionsProfile::recommended()` is all eight rules as warnings,
  `labelRequired` over activities, events, lanes and participants, `maxElements` 50.
- `ProjectData.conventions` and `FrozenProject.conventions` (serde default, skipped when
  `None`), so content identity of existing files is unchanged. `Mutation::SetConventionsProfile
  { profile: Option<_> }` is a whole-value setter with a descriptor and generated schema; bounds:
  one entry per rule, `labelRequired` needs one to eight distinct kinds, at most 2,000 verbs of
  one word and 1..=64 bytes, `maxElements.limit` 1..=10,000. `ProjectData::validate` applies the same
  bounds to a stored profile.
- Native format: capability `modeling-conventions-v1`, written only when the project or one of its
  checkpoints stores a profile; the reader refuses a profile without it.
- One result for all surfaces: `ProjectData::diagnostics()` is the built-in checks plus the stored
  profile; `diagnostics_with(&profile)` serves the CLI override. Convention codes:
  `conventionLabelRequired`, `conventionActivityVerbObject`, `conventionGatewayFlowLabel`,
  `conventionImplicitSplit`, `conventionImplicitJoin`, `conventionStartCount`,
  `conventionEndCount`, `conventionMaxElements`, `conventionRequiredAttribute`,
  `conventionDictionaryTerm`, plus `conventionOutputTruncated`.
- Supersede table (`SUPERSEDED_BUILTINS`): `missingStart` and `missingEnd` by `singleStartEnd`,
  `unnamedExclusiveGateway` by `labelRequired` (only when its kinds include `Gateway`). A built-in
  is dropped only for editable documents, which are the only ones the rules evaluate.
  `unconnectedNode` and `gatewayDoesNotSplitOrMerge` are kept.
- CLI: `validate --json` adds `diagnostics`, `errorCount`, `warningCount` (native and BPMN input, including preserved-source BPMN, where the rules skip the document and only the built-in coverage warning is reported);
  `--profile <FILE>` (strict JSON: duplicate keys and unknown fields refused, 4 MiB, bounds
  checked, exit 2) replaces the stored profile; exit 3 when an `error` diagnostic exists, or any
  diagnostic with `--fail-on warning`; the JSON is printed before the exit. New `query diagnostics`.
- MCP and attached MCP: `Query::Diagnostics { offset, limit }` (paginated like the others) in
  `mcp.rs` and `attachment.rs`; the `validate` tool keeps empty arguments and adds `errorCount`
  and `warningCount`.
- Desktop: a "Conventions…" button in the Problems tab header opens a window with Off/Warning/Error
  per rule, the label kinds, the verb list and the shape limit; Apply submits one
  `SetConventionsProfile` (all rules off stores `None`), values outside the core bounds are shown
  and not submitted. `DiagnosticsWorker` already called `ProjectData::diagnostics()`, so results
  arrive through the existing path.
- Fixtures `tests/fixtures/conventions/`: `pass.json` (satisfies all eight rules with
  warnings) and eight `fail-<rule>.json`, each with the profile of the one rule it violates as its
  last mutation; all nine in `tests/fixtures/manifest.json` (CC0-1.0, SHA-256).

### What is verified

- `crates/processcraft-core/tests/conventions.rs` (10 tests): `pass.json` yields no diagnostic at
  all; each failing fixture yields exactly the expected code, element and severity (including
  `error` for `labelRequired` and `singleStartEnd`); the same project with no profile yields no
  convention code; the full profile finds the same problems; configured severity, limit, label kinds
  and custom verb list (case-insensitive) are honoured; a default flow is exempt from the gateway
  label rule; sub-process scopes are checked on their own and ad-hoc sub-processes are skipped;
  a preserved-source document gets no convention diagnostic and keeps `missingStart`/`missingEnd`;
  10,100 unlabelled activities produce 10,000 diagnostics plus one `conventionOutputTruncated`
  entry; on a project that triggers every built-in code, the three superseded codes disappear while
  `unconnectedNode` and `gatewayDoesNotSplitOrMerge` stay, and no element has the same diagnostic
  twice; implicit split/join ignore gateways; `SetConventionsProfile` rejects each bound violation
  atomically (a failing second mutation rolls the batch back), clears with `None` and undoes in one
  step; profile JSON is strict and changes content identity.
- `crates/processcraft-io/tests/native.rs` `modeling_conventions_round_trip_and_capability_gate`: a
  file without a profile has no capability and unchanged content identity; a profile round-trips with
  the same identity, needs the capability to load, and a profile frozen only in a checkpoint writes
  and requires it too.
- `apps/processcraft-cli/tests/cli.rs` (3 tests): `validate` exits 0 for a clean project and for
  warnings, 3 for an error diagnostic and for a warning with `--fail-on warning`; `--profile`
  overrides the stored profile without changing it and exits 2 for an unknown field, a duplicate
  key, an out-of-bounds value and a file over 4 MiB; for each of the eight failing fixtures the
  `diagnostics` array of `validate`, of `query diagnostics` and of the MCP stdio `query` is the same
  JSON string, and the MCP `validate` tool reports the same counts.
- `apps/processcraft/src/jobs.rs`: `DiagnosticsWorker` returns exactly `project.diagnostics()` of the
  submitted snapshot, including convention results. `apps/processcraft/src/app/conventions.rs`:
  the draft round-trips with `recommended()`, Apply is one undo step, and an out-of-bounds draft is
  not submitted.
- Review fixes: `compare_checkpoint` reports `conventions_changed` (shown in the Review panel, tested
  by `checkpoint_comparison_reports_a_changed_profile`); the history memory estimate counts the profile
  (rule list, kinds and verb strings) for the live project and checkpoints, with no direct test; Apply
  with an unchanged draft submits nothing; `validate` on preserved-source BPMN is covered by
  `validate_on_preserved_source_bpmn_keeps_the_output_shape`.
- Gates in this worktree: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` and `python scripts/check_text_hygiene.py` pass; `cargo test --workspace --all-targets --all-features --locked --offline` reports 119 `test result: ok` lines, 1,209 tests passed, 0 failed.

### Limits and what is not established

- The verb + object rule is a built-in list of 227 English verbs compared with the first word of
  the label. Known misses: other languages, labels that start with an article or adverb
  ("Quickly review request"), nouns that are also verbs ("Order"), gerund labels, and verbs absent
  from the list. An empty label is left to `labelRequired`. The default severity is a warning for
  this reason and the message names the heuristic.
- `singleStartEnd` counts events per scope, so event sub-processes and process fragments without a
  start event are flagged; ad-hoc sub-processes are skipped. A scope without nodes (an empty process)
  is flagged.
- `labelRequired` over `SequenceFlow` flags every unnamed flow. `noImplicitSplitJoin` ignores
  gateways, and a boundary event counts as an event.
- `requiredAttributes` reports every element of an applicable target without a value, including
  elements inside non-lane scopes; `dictionaryTerms` reports one entry per free-text link or value.
- Convention results are not bounded per document, only in total (10,000 plus one entry); the
  built-in diagnostics are still unbounded as before.
- Not verified: the attached-session `Query::Diagnostics` and `validate` additions in
  `attachment.rs` (the code mirrors `mcp.rs` and compiles; there is no attach test for them); no
  GUI session or screenshot of the Conventions window or of the Problems header button, no keyboard
  or screen-reader check; BPMN export does not carry the profile
  (it is native-only, like dictionary links); no timing measurement of `diagnostics_with` was taken
  (M5.6).

## M5.3 RACI matrix

Scope: fixed RACI attribute definitions, `queries::raci_matrix` / `raci_csv`,
CLI `query raci` and `export-raci`, MCP and attached `query` kind `raci`, and a
RACI segment in the activity table. Statements below are what the named tests
assert; nothing else is claimed.

### What the tests establish

- `crates/processcraft-core/tests/raci.rs`:
  - `responsible_follows_lanes_and_attributes_fill_a_c_i`: on the pinned
    two-lane procurement fixture (`tests/fixtures/commands/raci.json`) the
    columns are the three dictionary roles by name then the literal "Legal",
    rows are the two activities only, and the cells are exactly R/A/C/I as
    authored (one role holds `R,A`).
  - `responsible_reads_the_link_target_not_the_label`: two role entries with
    the same name stay two columns; R lands on the lane's linked entry, A on the
    same-named twin.
  - `role_rename_is_reflected_in_the_column_name_only` and
    `rename_keeps_one_column_and_same_name_entries_stay_two`: a rename changes
    the column name, not the column key or its cells.
  - `literals_follow_entries_and_are_keyed_by_their_text`: literals sort after
    entries, by text; the same literal text is one column.
  - `activity_outside_any_lane_has_no_responsible_and_ghost_roles_are_skipped`:
    an activity in no lane has no R; rows keep the activity-table order.
  - `csv_matches_the_pinned_file_and_is_deterministic`: the CSV equals the
    byte-pinned `raci.expected.csv` (UTF-8 BOM, CRLF) and two calls agree.
  - `csv_quotes_fields_and_neutralises_formulas`: quotes, commas and newlines
    follow RFC 4180; fields starting with `=`, `+`, `-`, `@`, TAB or CR (activity names,
    role names, literals) are prefixed with `'`.
  - `raci_definitions_have_fixed_ids_and_are_valid_mutations`: the three IDs are
    distinct, match the fixture, round-trip through `from_id`, and all three are
    accepted by `CreateAttributeDefinition` (a second creation is refused).
  - `unknown_process_has_no_matrix`.
- `apps/processcraft-cli/tests/cli.rs`
  `export_raci_writes_the_pinned_csv_and_refuses_to_overwrite`: `export-raci`
  writes the pinned bytes, leaves an existing file untouched without
  `--overwrite`, replaces it with the flag, and `query raci` reports the same
  columns and the same cells for the checked row.
- `apps/processcraft` unit test
  `app::analyst_views::tests::toggling_a_raci_cell_is_one_undo_step_and_creates_the_definition_once`:
  the first toggle creates the fixed definition and the value in one batch
  (generation +1); a second toggle clears the value; each toggle is one undo
  step.

### Design decisions where the plan was silent

- Matrix cells are sparse per row (a role without a letter has no cell) and each
  cell carries its target and name, so a row is readable without the column
  list; the MCP and attached `raci` queries page the rows (`items`) and return
  the full `columns` list beside them, counted in the 3 MiB response budget like
  `definitions` of the attributes query. The CLI `query raci` returns
  `{columns, rows}`.
- A role is a column only when it holds at least one letter in the process. The
  desktop grid additionally offers "Add role column…" for dictionary roles not
  yet in use; those extra columns are view state and are not part of the query
  or the CSV.
- If a lane has several `Role` links, the first one in link order is the
  Responsible role (as `ActivityRow.role`). Dictionary targets that no longer
  resolve to a name are skipped.
- The fixed RACI definitions are created with their fixed ID by the first
  toggle, in the same batch as the value. If a project already has a different
  definition named "Accountable" (and so a different ID), creation is refused by
  core and the GUI shows core's message.
- The RACI segment selection is view state in egui memory, not project data.

### Limits and what is not established

- The RACI grid, its sticky name column, keyboard toggling and the "Export CSV"
  save dialog were not exercised manually and not rendered in a test; only the
  mutation path behind the toggle is tested. Keyboard reachability rests on the
  use of standard selectable labels, not on a Tab-order test.
- MCP and attached `query raci` compile against the same code as the other query
  kinds, but the `columns` header, its byte budget and the paging have no
  transport test; the CLI test covers the shared core projection only. The A/C/I
  toggles carry the accessible name "<Attribute> for <activity>: <role>" through
  `widget_info`; no accessibility tree was inspected. Leading TAB and CR are
  neutralised in CSV fields (`csv_neutralises_leading_tab_and_carriage_return`).
  Activities in nested lanes or subprocesses have no RACI-specific test.
- The matrix is recomputed when the model generation changes; no timing was
  measured (M5.6).
- Attribute values on activities are not copied by clipboard or duplicate
  (decision 6), so RACI assignments are not either.

## M5.4 - attribute overlay

What the tests prove (all run in the workspace gates):

- Core projection (`crates/processcraft-core/tests/overlay.rs`, 16 tests): ranking
  and bucketing use exact decimal arithmetic on the stored canonical strings (no
  `f64`). Five equal-width buckets with exact boundaries (0..10 gives
  0,0,1,1,2,3,3,4,4,4; the maximum falls in the last bucket; 0.1, 0.3, 0.6 gives
  0,2,4 where `f64` put 0.3 one bucket low). Legend items show the lowest and highest
  stored value of each non-empty bucket as written, so labels are never rounded:
  0.001/0.002/0.004 stay distinct, -0.001/0.001 never shows "-0", values above 2^53
  stay exact, and 400-digit decimals give no NaN or infinity. Equal values share
  bucket 0 with a one-item legend, a 3000-value projection finishes in under 5 s
  (activities are collected in one walk, so the cost is linear), durations rank by elapsed seconds (not text), enums get one bucket per
  option in option order, more than eight options fall back to badges, values on
  events and missing values do not enter the range, unknown document or
  definition gives an empty overlay, output is independent of value order.
- Render (`crates/processcraft-render/tests/export/overlay.rs`, 7 tests): with no
  overlay, or an empty one, SVG, PNG and PDF are byte-identical to `export_diagram`
  in all four appearances; with an overlay only the activity fill colour is removed
  from the scene and legend paths and labels are appended; an explicit imported
  fill and label colour are overridden only while the overlay is drawn (the
  document is untouched); badges are ink-coloured pills with paper-coloured text at
  contrast of at least 4.5; the legend grows the artboard and SVG, PNG and PDF
  report the same logical size; raster pixels show the ramp colour on the task and
  in the first legend swatch; the viewport raster fills activities; a badge is culled with its shape when the
  view does not intersect it and drawn when the view cuts the shape.
- Contrast (`render_regressions.rs`): label ink against all 5 sequential and 8
  categorical fills in all four appearances is at least 4.5:1; the measured worst
  case is 4.77:1.
- Identity with pre-M5.4 output rests on the `None` path being unchanged code plus
  the pre-existing render, export and text-parity tests passing unmodified. No
  pre-change byte golden was captured, so this is not a byte comparison against the
  previous commit.
- CLI (`export_image_overlay_flags_draw_legend_and_leave_the_default_untouched`):
  `--overlay-attribute` and `--overlay-mode` draw legend labels or value badges in
  SVG; the default export has neither; an unknown definition exits 2; the mode flag
  alone is a usage error.
- GUI (`switching_the_overlay_changes_neither_generation_nor_dirty_state`): choosing
  an overlay changes neither generation, dirty state, content identity nor undo
  count; a deleted definition drops the overlay. `export_option_is_cleared_when_the_overlay_is_dropped`:
  the "Include overlay and legend" flag is reset when the overlay is dropped (and when
  the capsule sets it Off), so it does not come back ticked.
- An independent Pillow and pypdf script (scratchpad, not committed) on a CLI export
  of the procurement fixture with a Cost attribute found all five light ramp colours
  in the PNG (legend swatches 10x10 pixels each) and in the PDF diagram XObject, the
  PNG grown by the legend height. Poppler is not installed here, so no rasterized
  PDF comparison was made.

Design decisions where the plan was silent:

- `Overlay` has an extra `scale` field (sequential or categorical) so the renderer
  knows which colour set to use; `OverlayMode` serializes as `heatmap` or `badge`.
- Only activities are covered (fill and badge); values on events, gateways and other
  targets are ignored by the projection. Heatmap on a text, date or URL attribute
  falls back to badges; dictionary references produce no entry.
- Legend items are the member values of each non-empty bucket, not boundary
  numbers, because exact boundaries are not generally short decimals and rounding them
  would misstate where a value falls.
- The legend is drawn by `BpmnScene::build_with_overlay` and therefore in exports;
  the live viewport raster has no legend, the Overlay capsule shows it instead.
- The overlay is skipped on layout previews. The export checkbox is off by default.
- MCP `export` gains optional `overlayAttribute` and `overlayMode` (standalone and
  attached); an unknown definition returns `overlayBlocked`. The fields are ignored
  for the BPMN format.

Known limits: equal-width buckets put most values in one bucket when an outlier is
present (quantile buckets are the recorded upgrade). The MCP and attached fields have
no dedicated test beyond compilation and the shared `export_overlay` function. The
Overlay capsule, popup menu and export checkbox were not exercised manually and no
screenshot was taken.

## M5.5 MCP prompt pack

Four agent instructions in `docs/prompts/` (`text-to-model`, `review-conventions`,
`explain-process`, `fill-attributes`, each a `SKILL.md`) and `docs/prompts/README.md` (the MCP
handshake and reply shapes, the tools and query kinds, the generation and request-ID rules, file
roots, save and reconcile). The server has no `prompts` capability. The first pass changed nothing
under `src/`; the independent runs below exposed two missing read-only queries, now `query
documents` and `query conventions` (see "What the independent runs exposed").

### What the test checks

`cargo test -p processcraft-cli --test prompt_pack` (no model, no network):

- `prompt_examples_match_live_schemas`: every fenced `json` block in the five documents declares
  its claim in the info string (`tool=apply`, `tool=request`, `tool=query`, or `output` for a reply
  sample). `apply` examples are checked against the `apply` input schema of a live MCP `tools/list`
  (unknown and missing top-level fields) and their `request` is deserialized as
  `processcraft_core::commands::Request` (`deny_unknown_fields`, so every mutation field is
  checked). `query` examples are checked against the matching variant of the `query` input schema
  (`offset` and `limit` are required only for the paged kinds). `commands --json` and `tools/list`
  are asserted to embed the same request schema. A block with no claim fails.
- `transcript_*_replays` (four): each transcript replays through a fresh `processcraft-cli mcp
  --new` stdio session. The tool replies must match the recorded `expect` fields; the session is
  then saved, reloaded with `native::load_bytes`, and must pass `ProjectData::validate` and match
  the recorded counts, including the number of findings under
  `ConventionsProfile::recommended()` (2, 0, 2 and 0 for the second-round runs; the runs do not all
  end clean, and the transcripts say so). The "no `error` diagnostic" check is structural only: every
  recommended rule is a warning, so it cannot fail; the exact warning count is the real check.
  A run that starts from a fixture saw generation 0 (it opened a saved file); the replay builds
  the same project with one setup batch and shifts every recorded generation by one.
- `transcripts_are_registered_in_the_manifest`: path, SHA-256, CC0-1.0 and the provenance text.

The earlier check that a documented `apply` example equals a recorded call was removed: the
documents and the runs are now independent, so the runs send their own requests.

`cargo test -p processcraft-cli --test cli mcp_documents_and_conventions_queries_expose_ids_and_profile`
covers the two new queries through a real stdio session (document, capability, process and lane
rows; the listed process ID is accepted by `query table`; `conventions` is `null` for a new project).

### Transcript provenance

The transcripts in the repository are the second-round independent runs, described under "Second
round" below. The first round, whose findings are kept as history under "First round", used the
same method on the documents of commit 194475a. Method of both rounds: one fresh Claude Sonnet
subagent per prompt, given only that prompt's `SKILL.md` and `docs/prompts/README.md`, a task
chosen by the coordinator, and MCP access through a local relay (not in
the repository) that forwards each request file unchanged as one JSON-RPC line and logs every
request and reply. The agents composed every call themselves. The transcripts are the relay logs
converted mechanically: the session ID replaced by `${sessionId}`, calls the server rejected with
a JSON-RPC error (no state change) and `save` calls (file effects) moved to `droppedCalls`,
`expect` fields taken from the replies, `answer` taken from the agent's output. Where the task
starts from a project, that project is a pinned fixture (`setup`); the agent opened it from a
saved file.

### First round (documents of commit 194475a; superseded as transcripts)

The first-round runs are no longer in the repository; this is their record. Harness flaw,
disclosed: the text-to-model and review-conventions agents wrote request files into
a shared directory, so a few read calls (`query dictionary` and `query diagnostics`, JSON-RPC ids
4 and 10) may have been forwarded to the other session. Every `apply` and `save` carried its own
run's `sessionId` and `requestId`, so state changes are not affected, and the replies of those
reads match the state of the session they are recorded in; they stay in the transcripts marked
`originAmbiguous`.

| Prompt | Task | Calls replayed / dropped | End state (nodes / flows / lanes / attribute values / definitions) | Warnings under the recommended profile | What the run did not achieve |
|---|---|---|---|---|---|
| `text-to-model` | the onboarding paragraph (parallel preparation, a checklist decision) | 10 / 1 | 11 / 11 / 0 / 0 / 0 | 1 | recorded no actors or lanes; invented a second end event, so `conventionEndCount` remains; renamed a label to satisfy the verb-object heuristic |
| `review-conventions` | `conventions/fail-activity-verb-object.json`; recommended profile if none | 8 / 3 | 7 / 7 / 2 / 3 / 1 | 0 | could not read the stored profile; reviewed against the findings only |
| `explain-process` | `commands/raci.json`; read only | 11 / 0 | 5 / 5 / 2 / 6 / 3 | 2 | nothing missed in the task; paged `query model` four times for the structure and had no query listing IDs |
| `fill-attributes` | `conventions/fail-required-attributes.json` plus a note whose names do not match the model | 6 / 5 | 7 / 7 / 2 / 2 / 1 | 1 | set no value: the note's names did not match, no `Risk` or duration definition existed; reported why |

The end counts were read from the saved `result.processcraft` / `start.processcraft` of each run
and agree with the replay. `explain-process` ends in the unchanged input; its two warnings are
existing findings of the fixture under the recommended profile, which the agent did not query
(the stored profile of that fixture is empty). These runs show where the documents failed a
cold agent; they do not show that every prompt reaches its goal.

### What the independent runs exposed, and how the documents and tools changed

The documents changed after the first round (this list), and again after the second round (see
"Second round").

- No way to get document and process IDs (`inspect` gives a count; every agent fell back to
  `processcraft-cli info` or paging `query model`). Added read-only `query documents`: per document
  `id`, `name`, `capability`, `editable` and its processes (`id`, `name`, `kind` process or
  subProcess, `lanes`), paged, in the MCP server and the attached session.
- No way to read the stored conventions profile. Added `query conventions`: `{"conventions":
  <profile or null>}`, not paged.
- README: which kinds need `document_id` or `process_id`; the `query model` row shape; the MCP
  handshake and `tools/call` reply (`structuredContent` and text); the `validate` and `save`
  replies and `committed`; when `reconcile` is needed; `contentId` is a byte array; closing stdin
  ends a stdio session.
- RACI: the real reply (one cell per role with booleans); R from the lane's Role link, A, C and I
  from attribute values; `DictionaryRefs` `Entry` against `Literal`.
- Empty diagnostics; parallel gateway flows need no labels (checked in the conventions rule: only
  exclusive and inclusive splits); how to create roles and lanes in `text-to-model` (an example
  batch, validated); what to do when the document says "ask" and nobody can answer (list the open
  point, do not invent); verb-object renames and the built-in English verb list; the single end
  event; fill-attributes matching rule for near-matching names, conflicting existing values
  ("different" against "changed"), nothing applicable, and definitions only with permission.
- `review-conventions` and `fill-attributes` worked examples started from generation 1 (an artifact
  of the replay setup); a project opened from a file starts at generation 0, and the examples now
  say so.

### Second round (documents of commit 076ee9c)

Four new fresh Claude Sonnet subagents re-ran the rewritten documents on 2026-11-13, each given
only one `SKILL.md` and `docs/prompts/README.md`, a task chosen by the coordinator, its own
request directory (no shared directory, so no call was ambiguous), a copy of the CLI built from
076ee9c and the same verbatim relay (not in the repository). Their transcripts replace the
first-round ones, converted the same way (session ID replaced, rejected calls, calls to a dead
server and `save` calls moved to `droppedCalls`). All four reached their goal.

| Prompt | Task | Calls replayed / dropped | End state (nodes / flows / lanes / attribute values / definitions) | Warnings under the recommended profile | Notes |
|---|---|---|---|---|---|
| `text-to-model` | the onboarding paragraph plus "show who does what", saved as `onboarding.processcraft` | 7 / 1 | 11 / 12 / 4 / 0 / 0 | 2 | four role lanes, one end event, saved at generation 2; remaining: verb-object on "Follow up on checklist" (word list lacked "follow"), implicit join at the single end event |
| `review-conventions` | `conventions/fail-activity-verb-object.json`; recommended profile if none | 9 / 2 | 7 / 7 / 2 / 3 / 1 | 0 | read the stored profile with `query conventions`, renamed "Requester notification" to "Notify requester", 0 findings, saved at generation 1; its first server died (a backgrounded subshell) and it restarted, the dead server's `inspect` is dropped |
| `explain-process` | `commands/raci.json`; read only | 11 / 1 | 5 / 5 / 2 / 6 / 3 | 2 | generation stayed 0; one `query conventions` with `offset` and `limit` was refused (`-32602`) and is dropped |
| `fill-attributes` | `conventions/fail-required-attributes.json` plus a note using the activity names, with permission for duration and risk definitions | 9 / 1 | 7 / 7 / 2 / 8 / 3 | 0 | created Duration and Risk, set 7 values in one batch, overwrote Review request cost (the note said "changed to 30"), kept Place order cost 40.5 (no change wording), 0 findings, saved at generation 1 |

The agents reported these gaps, and the documents were adjusted once more (one repair pass, not
re-run since): a complete `--in` startup example with the roots each task needs; `save` paths
must be absolute, inside a root, and are not resolved against it (checked in `RootGrant` and
`FileGrant`); the empty `<file>.lock` sidecar that a writable file leaves (the writer lock, kept
after the session); stop paging when the needed rows are found, and `conventions` takes no
`offset` or `limit` (stated in each step that uses it); `text-to-model`: several flows into the one
end event always trigger `conventionImplicitJoin`, so the documented pattern is a merge gateway
before the single end event, separate end events only when the outcomes differ and then reporting
`conventionEndCount`, gateway labels are optional under the recommended profile, and the lane
example is a complete `apply` call; `review-conventions`: the stored profile wins unless the user
asks to switch, the tool has no authorship signal (rename only when the finding and the model
support it, report every rename), predecessors come from `query model`; `explain-process`:
inferences allowed when labelled and grounded, `table` lists activities only; `fill-attributes`:
"changed to X" is enough to overwrite, a differing value without change wording is kept and
reported, natural-language durations map to ISO, and a `Duration` definition example. "follow"
is not in the built-in verb list and was left out on purpose: adding it would change the
diagnostics the recorded `text-to-model` run saw and break its replay, so it stays a documented
known miss (the document names it). The adjusted documents have not been run by an agent again.

### Limits and what is not established

- One run per prompt and round, by one model. The transcripts show what each agent did with the
  documents of that day; they say nothing about how often an agent does so, or about any other
  model. The documents were adjusted after the second round and have not been run again by an
  agent.
- The replay is deterministic: it replays recorded calls, it does not re-run an agent. If a
  mutation field is renamed, the examples are caught by the schema check, but the transcripts must
  be re-recorded by an agent following the updated documents.
- Not every run ends without findings (table above); `text-to-model` ends with two warnings. They
  are kept as recorded rather than edited.
- `explain-process` has a recorded answer text in its transcript, but the test does not check the
  prose, only that the session stayed read only and ended valid.
- The schema check of `query` examples covers field names and required fields of the variant and
  that document, entry and checkpoint IDs are UUIDs, not other value types; wrong types are caught only when the call is made (the transcripts do make theirs).
- The `lanes` list of `query documents` gives id and name only, not membership.
- The `activityVerbObject` heuristic's known misses (see M5.2) apply to `review-conventions`; the
  document tells the agent to report instead of rewording when the label is deliberate.

## M5.6 Qualification and evidence

Run on the final M5.1 to M5.5 source (`main` at `194475a`), 2026-11-13. This section records what
could be automated. The manual and external items are listed at the end as **not done**; M5 is not
closed.

### Machine

AMD Ryzen 5 5600X (6 cores, 12 threads), 17,099,001,856 bytes RAM, Samsung SSD 980 PRO 1 TB NVMe,
Windows 11 Pro 10.0.26300, x86-64, Rust 1.98.1. Same machine as the M1 qualification. Other builds
ran on the machine during some runs (see the file-save note).

### Quality gates

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` | pass |
| `cargo test --workspace --all-targets --all-features --locked --offline` | 122 `test result: ok` lines, 1,258 tests passed, 0 failed, 3 ignored |
| `python scripts/check_text_hygiene.py` | pass |

### CLI workflow (repeatable)

`python scripts/m5_cli_workflow.py` (needs a built `processcraft-cli`; exit 0 only when every check
passes) drives the fixtures through the CLI only. Project P is `conventions/pass.json` (stored
recommended-style profile, diagram, required `Cost` attribute) plus `commands/raci.json`
(procurement with Accountable, Consulted, Informed values). Project Q is `commands/raci.json` plus
`commands/attributes.json` (eight definitions covering every value type except the RACI ones). All
10 checks pass:

- Save, then `info` on the saved file: the content identity equals the identity returned by `run`
  (P and Q).
- `validate --json` on P with its stored profile and on Q with the recommended profile as a
  `--profile` file: no `error` diagnostics (warnings only: dictionary term, implicit join, required
  attribute). A convention failure fixture exits 3 under `--fail-on warning`.
- `query raci` gives 2 rows by 4 columns; `export-raci` is byte-identical to
  `tests/fixtures/commands/raci.expected.csv`.
- `export-image --format svg --overlay-attribute <Cost>` on P grows the SVG from 83,979 to 96,762
  bytes (legend added); the plain export is unchanged.
- `export-bpmn` of the attribute document of Q carries two `pc:attributes` blocks;
  `import-bpmn` of that file gives the same 8 definitions (name, type, usage count) and the same
  9 non-reference values. The one dictionary-reference value is excluded: dictionary entries are
  native-only, so the reference does not survive the BPMN trip (see M5.1b; the exporter needs
  `--acknowledge-native-fields`). Definitions used only by another document (the RACI ones) are not
  exported with this document and are not compared.

The script is a cross-check at the CLI boundary; the same behaviours are covered in-process by the
tests of M5.1 to M5.5.

### Measurements

`M5_PROBE=1 cargo run --release -p processcraft-cli --example workbench_qualify -- --out DIR`
(the existing M1 harness, which builds the M1 medium fixture: 20 documents, 5,000 nodes, 500 shapes
in the active diagram, a 20 MiB resource, 30 dictionary entries, lanes, flows with conditions;
native file 21.2 MB). The probe adds 10 attribute definitions on activities (two Number, Currency,
two Duration, two Text, Enum, Date, Url) and **10,000 values** (ten on each of the first 1,000
activities in document order: all 500 of the active document, the rest in the next documents), and
validates the project. Release build, warm memory, 5 warmups and 30 samples per row, nearest-rank
p95 of wall time. Two full runs; the table gives both.

| Measurement | p95 ms, run 1 | p95 ms, run 2 | Budget (design section 19) | Disposition |
|---|---|---|---|---|
| `diagnostics()` with `ConventionsProfile::recommended()` (5,041 findings) | 29.2 | 30.7 | none for diagnostics | recorded; no target missed |
| `diagnostics()` built-in only (comparison) | 21.4 | 22.0 | none | the profile adds about 8 ms |
| `attribute_overlay` heatmap, Number, 500 activities | 0.87 | 0.85 | full viewport raster p95 < 150 ms | well inside |
| `attribute_overlay` heatmap, Duration | 0.98 | 0.95 | same | well inside |
| `attribute_overlay` heatmap, Enum | 0.10 | 0.11 | same | well inside |
| `attribute_overlay` badge, Text | 0.14 | 0.14 | same | well inside |
| table projection, ten attribute columns | 9.3 | 9.3 | search < 100 ms; commit < 20 ms | inside |
| table projection, no attribute columns (comparison) | 8.2 | 8.6 | same | ten columns add about 1 ms |
| native save to memory, 10,000 values | 385 | 390 | open/save medium project < 1,000 ms | inside; baseline without values 273 / 279 (about +110 ms, +40 %) |
| native open from memory, 10,000 values | 313 | 323 | same | inside |
| `FileSession::save`, 10,000 values, with disk | 1,055 (min 934) | 2,209 (min 1,013) | same | **missed**, see below |
| `FileSession::save` without values (baseline) | 889 (min 703) | 1,367 (min 710) | same | missed already in M1 |

Notes and dispositions:

- The GUI table cannot be driven headless. What is measured is the projection the table builds
  before painting: `queries::activity_table` for the active process, then one lookup per attribute
  column per row as in `analyst_views.rs`. The cell text here is a `Debug` string, not the GUI
  `display_value`, so formatting cost is approximate. Painting and egui layout are not measured.
- Overlay timings are the projection (`attribute_overlay`) only, not a render. The M5.4 render tests
  cover drawing; no viewport raster timing with an overlay was taken.
- **File save**: the M1 evidence already records `FileSession` save above the 1,000 ms target
  (resource hashing and compression dominate). The 10,000 values add about 110 ms of serialization
  on top, so the target stays missed and M5 does not change the M1 disposition (accepted known
  ceiling, profile before alpha). The run 2 p95 values of 2.2 s and 1.4 s come from a few slow
  samples of the disk commit while other builds ran; the minima (1.0 s and 0.7 s) are the more
  informative numbers. The in-memory save is stable between runs (385 and 390 ms).
- The table cache question of solution design section 22 (measure before adding any cache) is
  answered for this workload: ten attribute columns cost about 1 ms more than none, so no cache is
  added.
- Not measured: memory, cold open, GUI frame time, behaviour near the limits. One machine, two runs.

### Items recorded elsewhere (not duplicated)

- Supersede table (`SUPERSEDED_BUILTINS`): M5.2, "One result for all surfaces".
- Known misses of the verb-list heuristic (227 English verbs): M5.2, "Limits and what is not
  established". The M5.5 `review-conventions` prompt tells the agent to report instead of reword.
- Transcript provenance of the prompt pack (same-author runs, not independent): M5.5, "Transcript
  provenance". The independent runs are recorded separately and are not part of this section.
- Equal-width heatmap buckets and an outlier: M5.4, "Known limits". No M5.6 fixture was built to
  show the effect, so quantile buckets stay an upgrade, not a finding.

### Not done (needs a human)

- The procurement workflow with attributes, conventions, RACI and overlay **in the GUI**, by hand,
  including save, reopen and content identity (the CLI half above is done).
- The same workflow through **attached MCP**: it needs the desktop app to enable attachment and
  authorize a folder.
- Opening the exported BPMN in an **external tool** (bpmn.io or Camunda Modeler), saving it
  unchanged and re-importing, to record whether `pc:attributes` survived. Nothing was observed and
  no claim is made.
- Independent prompt-pack runs were recorded after this qualification run and are described in the
  M5.5 section (transcripts, provenance, harness note, and the gaps they exposed); the README link
  was added with them, and the GitHub Pages site (`site/index.html`) links the pack's README. A
  second round of independent runs followed; the documents were adjusted once more after it and
  have not been re-run by a fresh agent since (see M5.5).

### Release

M5 shipped in ProcessCraft 0.2.0 on 2026-11-13: tag `v0.2.0` (commit `a069838`), Windows release run
43493991318 and CI run 43493964667 passed, published unsigned at
https://github.com/eliobenigni7/ProcessCraft/releases/tag/v0.2.0 with the MSI (56.5 MB) and the
portable ZIP (66.5 MB). The release notes repeat the open manual checks above; M5 is not closed by
the release.
