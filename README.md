<p align="center">
  <img src="assets/app-icon/processcraft-256.png" width="128" height="128" alt="ProcessCraft icon: a sheet of paper with a small BPMN process — start event, task, gateway with a rework loop and end event — on an amber tile">
</p>

<h1 align="center">ProcessCraft</h1>

<p align="center">
  <b>BPMN process modeling: offline, native and open source, built in pure Rust.</b>
</p>

<p align="center">
  Draw, analyse and exchange BPMN 2.0 processes in a desktop workbench that opens instantly and
  never needs an account. A modeling canvas in the spirit of bpmn-js, an analyst workbench with
  library, dictionary and activity table, and the same engine available to scripts and AI agents
  through a CLI and an MCP server. Your processes stay in files you own.
</p>

<p align="center">
  <a href="https://github.com/eliobenigni7/ProcessCraft/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/eliobenigni7/ProcessCraft/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <a href="https://eliobenigni7.github.io/ProcessCraft/docs/"><img alt="Documentation" src="https://img.shields.io/badge/docs-read-9a6400?style=flat-square&logo=mdbook&logoColor=white"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-9a6400?style=flat-square&logo=rust&logoColor=white">
  <img alt="Runs on Windows" src="https://img.shields.io/badge/runs%20on-Windows-f2a516?style=flat-square&logo=windows&logoColor=white">
  <img alt="Linux x86_64 experimental" src="https://img.shields.io/badge/Linux%20x86__64-experimental-f2a516?style=flat-square&logo=linux">
  <img alt="BPMN 2.0" src="https://img.shields.io/badge/BPMN-2.0-9a6400?style=flat-square">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-9a6400?style=flat-square">
  <img alt="Agent-drivable over MCP and CLI" src="https://img.shields.io/badge/agents-MCP%20%C2%B7%20CLI-f2a516?style=flat-square">
  <img alt="Status: pre-alpha" src="https://img.shields.io/badge/status-pre--alpha-3a3a3a?style=flat-square">
</p>

<p align="center">
  <a href="https://eliobenigni7.github.io/ProcessCraft/">Website</a> ·
  <a href="https://eliobenigni7.github.io/ProcessCraft/docs/">Documentation</a> ·
  <a href="#a-look-around">A look around</a> ·
  <a href="#why-processcraft">Why ProcessCraft</a> ·
  <a href="#what-works-today">What works today</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#for-agents-cli-and-mcp">For agents</a> ·
  <a href="#bpmn-interchange">BPMN interchange</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#license-and-credits">License and credits</a>
</p>

## [Download ProcessCraft 0.3.1](https://github.com/eliobenigni7/ProcessCraft/releases/tag/v0.3.1)

**Windows x64** · Choose the MSI installer or the portable ZIP. [Installation guide](docs/book/src/analysts/install.md)

**Linux x86_64 (experimental)** · Download the tarball and its SHA-256 file. The desktop build requires glibc 2.39 or newer. [Linux guide](docs/book/src/analysts/linux.md)

Packages are unsigned. This is pre-alpha software. Keep backups of your local project files.
Projects that use the new RACI checks require a reader supporting `raci-conventions-v1`.

### What's new in 0.3

- Draw a [process map](docs/book/src/analysts/process-map.md) of your organisation and open the models behind it (0.3.1).
- Press **Ctrl+K** to find commands or create an editable process from one of [four templates](docs/book/src/analysts/templates.md).
- Pan across a large diagram with the [minimap](docs/book/src/analysts/minimap.md).
- Find undocumented activities on the [project dashboard](docs/book/src/analysts/dashboard.md) and check [RACI responsibilities](docs/book/src/analysts/conventions.md).
- Publish a [self-contained HTML handbook](docs/book/src/analysts/handbook.md) with clickable diagrams from the desktop app or CLI.

![Employee onboarding template and minimap in ProcessCraft on Linux](docs/images/linux-minimap.png)

## A look around

<p align="center"><img src="docs/images/workbench-light.png" alt="The ProcessCraft workbench: a three-place rail and project sidebar on the left, a procurement process with two lanes on a dotted full-bleed canvas with a floating element palette and zoom controls, and a properties inspector with a header card and collapsible General, Data and collaboration, Advanced BPMN and Connections and lanes sections" width="100%"></p>
<p align="center"><sub><b>The workbench.</b> A full-bleed canvas with a floating palette and zoom, the document's actions beside its title, and an inspector of collapsible sections.</sub></p>

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/workbench-dark.png" alt="The same workbench in the dark theme" width="100%"><p align="center"><sub><b>Dark theme.</b> Every surface, the canvas dots and the BPMN shapes follow the same tokens.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/workbench-empty.png" alt="A new, empty process: Build your process, a hint about the palette and the 1 key, and an Add start event button" width="100%"><p align="center"><sub><b>A clear first step.</b> Empty views say what to do next; single keys (<code>1</code> <code>T</code> <code>X</code>…) add or append elements.</sub></p></td>
</tr>
</table>

The diagrams below were drawn by ProcessCraft's own renderer — the same scene the canvas shows —
from processes built through the CLI or imported from Camunda Modeler.

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/onboarding.png" alt="An employee onboarding process in an HR pool with two lanes: start event, Prepare contract, a Documents complete? gateway with a rework loop through Request missing documents, then Create accounts, Welcome meeting and an end event" width="100%"><p align="center"><sub><b>Modeling.</b> Built with append, connect and replace: auto-placed elements, Manhattan routing, a rework loop and a pool that wraps its content.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/order-fulfilment.png" alt="An order fulfilment process with a parallel split and join, a business rule task, a timer intermediate event, a data object written by Send invoice and a text annotation" width="100%"><p align="center"><sub><b>Rules that pick the connection.</b> Sequence flows, data associations and annotation links are chosen by the BPMN rules, not by hand.</sub></p></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/images/claims-camunda.png" alt="A claim handling collaboration imported from Camunda Modeler: Customer and Insurance company pools with message flows, Intake and Assessment lanes, a timer boundary event, a data store and an exclusive gateway" width="100%"><p align="center"><sub><b>Interchange.</b> A Camunda Modeler file opens as an editable model; vendor attributes are kept byte-for-byte.</sub></p></td>
<td width="50%" valign="top"><img src="docs/images/claims-camunda-dark.png" alt="The same claim handling collaboration rendered in the dark appearance" width="100%"><p align="center"><sub><b>Light and dark.</b> Exports to SVG, PNG and PDF in either appearance; SVG text stays searchable.</sub></p></td>
</tr>
</table>

## Why ProcessCraft

- **Familiar modeling.** A context pad next to the selection, drag-to-connect with live
  allowed/forbidden feedback, change-type with `R`, inline labels with `E`, snapping guides,
  bendpoints, lanes and pools, a space tool — the interaction model of bpmn-js, re-implemented
  natively.
- **Correct by construction.** BPMN rules decide what may connect to what and which kind of
  connection to create; an operation that would break the model is refused with a reason instead
  of silently producing an invalid diagram.
- **Honest interchange.** Content outside the supported BPMN profile is preserved byte-for-byte or
  refused — never silently dropped or reinterpreted. Exports validate against the OMG schemas.
- **Built for analysts.** A model library, a project dictionary of roles, systems and documents
  linked to elements, an editable activity table, a problems panel, comments, named checkpoints and
  comparison.
- **Agent-native.** Every change is a typed command. The GUI, the CLI and the MCP server run the
  same commands through the same engine, so a script or an AI agent can do anything the canvas can.
- **Yours.** Native, offline, no account, no telemetry. One portable `.processcraft` file per
  project, with atomic saves, crash recovery and undo for every change.

## What works today

| Area | Highlights |
|---|---|
| **Canvas** | Context pad (append task, gateway, intermediate/end event, annotation; connect; change type; delete), drag or click-to-connect with green/red rule feedback, auto-place, Manhattan routing with BPMN preferred layouts, pan/zoom, box select |
| **Editing** | Change type (`R`) across tasks, events, gateways, sub-processes and data, inline labels and annotation text (`E`), resize where BPMN allows it, snapping guides and 10 px grid, bendpoints and segment drag, reconnect flow ends |
| **Structure** | Boundary events that follow their activity, attach/detach by dropping on an activity border, drop an element on a flow to insert it, lanes (add, split, resize, delete), auto-growing pools and sub-processes, collapse/expand, space tool (`S`) |
| **Productivity** | Copy, cut, paste and duplicate with fresh IDs, select all, align and distribute, canvas search (`Ctrl+F`), auto-layout of a whole diagram with preview, undo/redo for everything |
| **Analyst workbench** | Model library with folders and search, project dictionary with usages, activity table, problems panel, comments, checkpoints, reference comparison and restore |
| **Analyst workflow (0.3)** | Start with one of four editable templates, navigate with the minimap or Ctrl+K, review documentation gaps on the project dashboard, validate RACI assignments and publish a self-contained HTML handbook from the app or CLI |
| **Process maps (0.3.1)** | Draw the [landscape of an organisation](docs/book/src/analysts/process-map.md) and open the models behind it; follow call activities and collapsed sub-processes from model to model and return with `Alt+Left` |
| **Analyst foundations (0.2)** | Typed custom attributes (duration, cost, risk, dates, roles…) edited in the inspector and the table, modeling conventions with configurable rules, a RACI matrix with CSV export, and an attribute heatmap or badges on the canvas and in exports |
| **Interchange** | BPMN 2.0 XML import/export with DI; typical Camunda Modeler and bpmn.io files open editable; SVG, PNG and PDF export |
| **Automation** | `processcraft-cli` (batches, queries, validation with `--profile`/`--fail-on`, import/export, images, RACI, layout) and a local MCP server, standalone or attached to the open desktop session, with a [prompt pack](docs/prompts/README.md) for agents |

Verified by [more than 1,300 automated tests](docs/implementation/v0.3-linux.md) and three quality gates (format, Clippy with warnings as
errors, the full test suite). Still to qualify are macOS, broader Linux desktop support, screen-reader support for the
canvas, and formal performance targets on large models — see the [roadmap](#roadmap).

## Try the 0.3 workflow

1. Press **Ctrl+K**, type **purchase approval** and press **Enter**.
2. Open **View → Minimap** to navigate the diagram. Add documentation to an activity.
3. Choose **View → Project dashboard** to review coverage. Open a row to continue editing.
4. Choose **Export → Export project handbook (HTML)…**. Review the export notes before sharing.
   The [handbook guide](docs/book/src/analysts/handbook.md) covers printing and the CLI.

## Quick start

You need **Rust 1.98.1** (installed automatically by [rustup](https://rustup.rs) from
`rust-toolchain.toml`) and **Git**. The first build fetches pinned forks of
[egui](https://github.com/storytold/egui), [winit](https://github.com/storytold/winit) and
[craft-libs](https://github.com/storytold/craft-libs); after that everything builds offline.

```sh
cargo run --release -p processcraft                  # desktop app
cargo run --release -p processcraft -- model.bpmn    # open a project or import a BPMN file
cargo run --release -p processcraft-cli -- --help    # command-line tool
```

### Shortcuts

| Action | How |
|---|---|
| Add an element | Click an entry of the floating palette (auto-placed and connected to the selection), or drag it onto the canvas |
| Element keys | `1` `2` `3` start, intermediate and end event · `T` task · `U` user task · `B` subprocess · `X` `P` exclusive and parallel gateway · `N` annotation (appended to a single selected shape) |
| Append, connect, change type, delete | The context pad next to the selection · `C` connect · `R` · `Del` |
| Rename / edit annotation text | Double-click or `E` (`Ctrl+Enter` finishes multi-line text) |
| Change type | `R` |
| Pan / zoom | Drag empty canvas, middle mouse or `Space`+drag · `Ctrl`+wheel · `Ctrl` `+` `−` `0` |
| Select | Click · `Shift`+click to toggle · `Shift`+drag for a box · `Ctrl+A` |
| Move precisely | Arrow keys (1 px), `Shift`+arrows (10 px); hold `Alt` to drag without snapping |
| Clipboard | `Ctrl+C` `Ctrl+X` `Ctrl+V` `Ctrl+D`; pasting BPMN XML from another tool imports it |
| Find · space tool | `Ctrl+F` · `S` |
| Undo / redo · save / open / new | `Ctrl+Z` / `Ctrl+Y` · `Ctrl+S` / `Ctrl+O` / `Ctrl+N` |
| Focus mode · bottom panel | `Ctrl+.` · `Ctrl+J` (Problems, Comments, Revisions) |

Properties of the selected element live in the **Properties** panel and apply when you press Enter
or leave a field; rarely used BPMN and XML details sit under **Advanced BPMN**.

## For agents: CLI and MCP

`processcraft-cli` runs exactly the commands the canvas runs. A batch is a JSON list of typed
mutations, applied atomically as one undo step.

```sh
processcraft-cli commands --json                     # every command + JSON Schema of the protocol
processcraft-cli run --new Procurement --batch tests/fixtures/commands/procurement.json --out procurement.processcraft
processcraft-cli info procurement.processcraft       # documents and diagram IDs
processcraft-cli validate procurement.processcraft --json
processcraft-cli query procurement.processcraft replace-options <document-id> <element-id>
processcraft-cli import-bpmn diagram.bpmn --out diagram.processcraft
processcraft-cli export-bpmn diagram.processcraft --document-id <id> --out diagram.bpmn
processcraft-cli export-image diagram.processcraft --document-id <id> --diagram-id <id> --format svg --out diagram.svg
processcraft-cli export-drawio diagram.processcraft --document-id <id> --diagram-id <id> --out diagram.drawio
processcraft-cli diff before.processcraft after.processcraft   # or .bpmn files; --json, --exit-code
```

To read model changes in Git, use it as a difftool:

```sh
git difftool --no-prompt --extcmd="processcraft-cli diff" -- '*.processcraft' '*.bpmn'
```

The modeling operations — `append`, `connect`, `createAt`, `replaceElement`, `moveElements`,
`resizeShape`, `reconnect`, `addLane`, `splitLane`, `createPool`, `toggleCollapse`, `makeSpace`,
`align`, `distribute`, `duplicate` — are batch commands too.

```sh
# MCP, standalone: the agent works on a file, inside folders you allow
processcraft-cli mcp --in project.processcraft --automation-read-root C:\models --automation-write-root C:\models\out

# MCP, attached: the agent edits the project open in the desktop app (Enable attachment)
processcraft-cli mcp --attach <endpoint> --session <session> --token <token>
```

Nothing listens by default; attachment is switched on from the desktop app, which shows the
endpoint, session and token. File access is limited to folders you authorize, and neither form starts
without one.

Four ready-made agent instructions (text to model, review conventions, explain a process, fill
attributes) live in [docs/prompts](docs/prompts/README.md). Their examples are checked against the
live schemas and their recorded runs are replayed in CI.

## BPMN interchange

| Import mode | Meaning |
|---|---|
| **Editable** | The model fits the supported profile and is fully editable. |
| **Editable with retained extensions** | Vendor extensions are kept verbatim. Vendor *attributes* (e.g. `camunda:assignee`) do not restrict modeling, but an element they reference by ID cannot be deleted; unmodeled vendor *elements* block structural edits that could invalidate them. |
| **Preserved source** | The original XML is kept byte-for-byte and exported unchanged; the import report names what prevented editing. |

Parsing is bounded, rejects DTDs and external entities, and never loads remote resources. Coverage
is tracked element by element in [`docs/research/bpmn-2-coverage.md`](docs/research/bpmn-2-coverage.md);
this is a broad, tested profile, not a claim of complete BPMN 2.0.2 coverage or OMG conformance.

A project is one `.processcraft` file: a ZIP package of versioned JSON and resources holding BPMN
documents and diagrams, the dictionary, folders, comments and checkpoints. Saves are atomic, a
sidecar lock prevents two writers, and recovery snapshots live outside the project.

## Architecture

```text
apps/processcraft      desktop app (egui)  ─┐
apps/processcraft-cli  CLI + MCP server     ─┼─▶ processcraft-io ─────┐
                                             └─▶ processcraft-render ─┴─▶ processcraft-core
```

| Crate | Job |
|---|---|
| `processcraft-core` | Domain model, typed commands with undo/redo, BPMN modeling rules (`rules`, `modeling`, `replace`, `manipulate`, `containers`, `clipboard`, `arrange`), validation, queries, geometry, routing and auto-layout. No file system, UI or network. |
| `processcraft-io` | The `.processcraft` format, BPMN XML import/export, atomic save, recovery, file grants, settings, local IPC. |
| `processcraft-render` | Toolkit-free scene, text layout with bundled fonts, CPU rasterizer, SVG/PNG/PDF export. |
| `processcraft` | Desktop composition: canvas gestures, context pad, panels, menus, background jobs. |
| `processcraft-cli` | CLI parsing, JSON batches, MCP server. |

Every persistent change goes through one command pipeline (`processcraft_core::commands::Session`);
the GUI holds no BPMN semantics of its own. The full design and its rationale are in
[`docs/design/solution-design.md`](docs/design/solution-design.md).

### Developing

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
cargo test --workspace --all-targets --all-features --locked --offline
```

All three must pass. Fixtures in `tests/fixtures/` and fonts in `assets/fonts/` are pinned
byte-for-byte with recorded SHA-256 hashes: never re-save them, and give new fixtures a manifest
entry. `unsafe` code is forbidden except in three reviewed Windows adapters. The Python scripts in
`scripts/` cross-check BPMN output against the pinned OMG schemas (they need `lxml`, `pypdf`,
`Pillow` and Poppler).

## Roadmap

- **M5 — analyst foundations:** shipped in 0.2.0 (attributes, conventions, RACI, overlay, MCP prompt
  pack); still to be checked by hand: the desktop and attached-MCP workflows and a round trip
  through an external BPMN tool.
- **M4 — desktop alpha:** Windows installer and file association, keyboard and screen-reader
  (Narrator) qualification of every view, measured performance on medium and large models, a
  documented capability matrix.
- **Interchange:** independent re-opening of exported files in other BPMN tools, broader coverage
  of vendor extension elements.
- **Platforms:** qualify Linux desktop portals and more distributions, then evaluate macOS.

Plans live in [`docs/plans/`](docs/plans/); what was actually verified, with measured limits, is
recorded in [`docs/implementation/`](docs/implementation/).

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains the setup, the quality gates
and the rules reviews check; open an issue first for larger changes, especially anything touching
the project format or BPMN interchange. Questions go by [SUPPORT.md](SUPPORT.md), security problems
are reported privately as [SECURITY.md](SECURITY.md) explains, and everyone follows the
[Code of Conduct](CODE_OF_CONDUCT.md). Changes per release are in [CHANGELOG.md](CHANGELOG.md).

## License and credits

ProcessCraft is released under the [MIT License](LICENSE). The app icon is original artwork for
this project, under the same license ([details](assets/app-icon/README.md)).

Third-party material keeps its own license:

- **Noto Sans** fonts in [`assets/fonts/`](assets/fonts/): SIL Open Font License 1.1
  ([attribution](assets/fonts/ATTRIBUTION.md)).
- **Lucide** icons in the app and in the design prototype: ISC License
  ([`assets/ui-icons/LICENSE`](assets/ui-icons/LICENSE)).
- **OMG BPMN 2.0.2 schemas** in [`tests/fixtures/bpmn20-schema/`](tests/fixtures/bpmn20-schema/):
  © Object Management Group, included unmodified only to verify import and export.
- Rust dependencies are fetched by Cargo under their own licenses. The packages include the license
  texts of the crates in `licenses/THIRD-PARTY-LICENSES.txt`.

ProcessCraft builds on [craft-libs](https://github.com/storytold/craft-libs) and the egui/winit
forks of the open-source Crafting Apps, and its modeling interactions follow the behavior of
[bpmn-js](https://github.com/bpmn-io/bpmn-js) by bpmn.io. It is an independent project: it contains
no bpmn-js code and is not made, sponsored or endorsed by the ArtCraft team or bpmn.io. BPMN is a
standard of the [Object Management Group](https://www.omg.org/spec/BPMN/2.0.2/).
