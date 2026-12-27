mod common;
use common::{Temp, command};
use processcraft_core::{
    commands::{Envelope, Request, Session},
    model::ProjectData,
};
use processcraft_io::{Access, FileGrant, FileSession, native};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

impl Temp {
    fn path(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }
}
fn cli(args: &[&std::ffi::OsStr], profile: &Path) -> Output {
    command(profile).args(args).output().unwrap()
}
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/fixtures/commands/procurement.json")
}
fn run_new(t: &Temp, out: &Path) -> Output {
    cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "Procurement".as_ref(),
            "--batch".as_ref(),
            fixture().as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    )
}
#[test]
fn cli_matches_engine_content() {
    let t = Temp::new();
    let out = t.path("output.processcraft");
    let result = run_new(&t, &out);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let loaded = native::load_bytes(&fs::read(out).unwrap()).unwrap();
    let mut expected = ProjectData::new("Procurement".into());
    expected.id = loaded.project.id;
    let mut session = Session::new(expected).unwrap();
    let request: Request = serde_json::from_slice(&fs::read(fixture()).unwrap()).unwrap();
    session
        .apply(
            Envelope {
                request_id: "test".into(),
                session_id: session.id(),
                expected_generation: Some(0),
            },
            request,
        )
        .unwrap();
    assert_eq!(
        loaded.project.content_identity().unwrap(),
        session.snapshot().content_id
    );
}
#[test]
fn batch_failure_writes_nothing() {
    let t = Temp::new();
    let batch = t.path("bad.json");
    fs::write(&batch,r#"{"type":"batch","mutations":[{"type":"deleteDocument","document_id":"11111111-1111-4111-8111-111111111111"}]}"#).unwrap();
    let out = t.path("out.pc");
    let r = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            batch.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(r.status.code(), Some(3));
    assert!(!out.exists());
}
#[test]
fn gui_owned_file_refuses_headless_writer() {
    let t = Temp::new();
    let source = t.path("source.pc");
    assert!(run_new(&t, &source).status.success());
    let (_owner, _) =
        FileSession::open("gui", FileGrant::new(&source, Access::Write).unwrap()).unwrap();
    let out = t.path("out.pc");
    let r = cli(
        &[
            "run".as_ref(),
            "--in".as_ref(),
            source.as_os_str(),
            "--batch".as_ref(),
            fixture().as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(r.status.code(), Some(4));
    assert!(!out.exists());
}
#[test]
fn paths_are_explicit_grants() {
    let t = Temp::new();
    let source = t.path("source.pc");
    assert!(run_new(&t, &source).status.success());
    let before = fs::read(&source).unwrap();
    let batch = t.path("batch.json");
    fs::write(
        &batch,
        r#"{"type":"batch","mutations":[{"type":"renameProject","name":"Changed"}]}"#,
    )
    .unwrap();
    let out = t.path("other.pc");
    let r = cli(
        &[
            "run".as_ref(),
            "--in".as_ref(),
            source.as_os_str(),
            "--batch".as_ref(),
            batch.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(before, fs::read(source).unwrap());
    assert!(out.exists());
}
#[test]
fn headless_run_creates_no_recovery_or_preferences() {
    let t = Temp::new();
    let profile = t.path("profile");
    fs::create_dir(&profile).unwrap();
    let out = t.path("out.pc");
    let r = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            fixture().as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &profile,
    );
    assert!(r.status.success());
    assert_eq!(fs::read_dir(profile).unwrap().count(), 0);
}
#[test]
fn schema_and_validation_exit_codes() {
    let t = Temp::new();
    let b = t.path("bad.json");
    fs::write(&b, r#"{"type":"batch","mutations":[],"unexpected":1}"#).unwrap();
    let out = t.path("out.pc");
    let r = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            b.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(r.status.code(), Some(2));
    fs::write(&out, b"invalid").unwrap();
    let r = cli(
        &["validate".as_ref(), out.as_os_str(), "--json".as_ref()],
        &t.0,
    );
    assert_eq!(r.status.code(), Some(3));
}

#[test]
fn exit_codes_and_nested_schema_are_explicit() {
    let t = Temp::new();
    let missing = t.path("missing.pc");
    let result = cli(
        &["info".as_ref(), missing.as_os_str(), "--json".as_ref()],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(1));
    let batch = t.path("unknown.json");
    fs::write(
        &batch,
        r#"{"type":"batch","mutations":[{"type":"renameProject","name":"x","unknown":true}]}"#,
    )
    .unwrap();
    let out = t.path("out.pc");
    let result = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            batch.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(!out.exists());
    let result = cli(&["commands".as_ref(), "--json".as_ref()], &t.0);
    assert_eq!(result.status.code(), Some(0));
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(
        data["commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["serde_tag"] == "setFlowCondition")
    );
}

#[test]
fn bpmn_limitations_are_reported_without_validation_failure() {
    let t = Temp::new();
    let source = t.path("minimal.bpmn");
    fs::write(&source, r#"<?xml version="1.0" encoding="UTF-8"?><definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="urn:test"/>"#).unwrap();
    let result = cli(
        &["validate".as_ref(), source.as_os_str(), "--json".as_ref()],
        &t.0,
    );
    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    // The real prepared-import outcome is reported, not a fixed preserved-source claim.
    assert_eq!(data["capability"], "editable");
    assert_eq!(data["semanticEditsAllowed"], true);
    assert!(!data["limitations"].as_array().unwrap().is_empty());
    // Format is sniffed from content: BPMN XML under a native name is still BPMN.
    let misnamed = t.path("misnamed.processcraft");
    fs::copy(&source, &misnamed).unwrap();
    let result = cli(&["info".as_ref(), misnamed.as_os_str()], &t.0);
    let data: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["format"], "bpmn");
    // import-bpmn writes a ZIP package, so a .bpmn output name is refused.
    let result = cli(
        &[
            "import-bpmn".as_ref(),
            source.as_os_str(),
            "--out".as_ref(),
            t.path("out.bpmn").as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(!t.path("out.bpmn").exists());
}

#[test]
fn info_lists_document_and_diagram_ids_with_hex_content_id() {
    let t = Temp::new();
    let source = t.path("source.bpmn");
    fs::write(&source, r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" id="defs" targetNamespace="urn:test"><process id="p" isExecutable="false"><task id="task" name="Review"/></process><bpmndi:BPMNDiagram id="d"><bpmndi:BPMNPlane id="plane" bpmnElement="p"><bpmndi:BPMNShape id="s" bpmnElement="task"><dc:Bounds x="0" y="0" width="100" height="80"/></bpmndi:BPMNShape></bpmndi:BPMNPlane></bpmndi:BPMNDiagram></definitions>"#).unwrap();
    let project = t.path("p.processcraft");
    let imported = cli(
        &[
            "import-bpmn".as_ref(),
            source.as_os_str(),
            "--out".as_ref(),
            project.as_os_str(),
        ],
        &t.0,
    );
    let imported: serde_json::Value = serde_json::from_slice(&imported.stdout).unwrap();
    // Unprefixed bpmnElement values name local IDs even without a default namespace.
    assert_eq!(imported["editable"], true, "{imported}");
    let info = cli(&["info".as_ref(), project.as_os_str()], &t.0);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(info["documents"][0]["id"], imported["documentId"]);
    assert_eq!(info["documents"][0]["diagrams"][0], "d");
    let content = info["contentId"].as_str().unwrap();
    assert!(content.len() == 64 && content.bytes().all(|b| b.is_ascii_hexdigit()));
    // The scale range is checked before render diagnostics.
    let result = cli(
        &[
            "export-image".as_ref(),
            project.as_os_str(),
            "--document-id".as_ref(),
            imported["documentId"].as_str().unwrap().as_ref(),
            "--diagram-id".as_ref(),
            "d".as_ref(),
            "--format".as_ref(),
            "svg".as_ref(),
            "--out".as_ref(),
            t.path("x.svg").as_os_str(),
            "--scale".as_ref(),
            "0".as_ref(),
        ],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("--scale"));
    // Missing inputs name the path.
    let missing = t.path("nope.processcraft");
    let result = cli(&["info".as_ref(), missing.as_os_str()], &t.0);
    assert!(String::from_utf8_lossy(&result.stderr).contains("nope.processcraft"));
}

#[test]
fn oversized_batch_is_rejected_before_output() {
    let t = Temp::new();
    let batch = t.path("large.json");
    fs::write(&batch, vec![b' '; 4 * 1024 * 1024 + 1]).unwrap();
    let out = t.path("out.pc");
    let result = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            batch.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(!out.exists());
}

#[cfg(all(debug_assertions, feature = "test-fault"))]
#[test]
fn indeterminate_save_subprocess_emits_reconciliation_and_exit_one() {
    let t = Temp::new();
    let out = t.path("out.pc");
    let output = command(&t.0)
        .args([
            "run".as_ref(),
            "--new".as_ref(),
            "x".as_ref(),
            "--batch".as_ref(),
            fixture().as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ])
        .env("PROCESSCRAFT_TEST_INDETERMINATE", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("injected indeterminate save"));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["status"], "indeterminate");
    assert!(uuid::Uuid::parse_str(json["operationId"].as_str().unwrap()).is_ok());
    assert!(uuid::Uuid::parse_str(json["sessionId"].as_str().unwrap()).is_ok());
    assert_eq!(json["target"], out.to_string_lossy().as_ref());
    assert_eq!(json["reconciliationRequired"], true);
    assert!(!out.exists());
}

#[test]
fn query_library_and_dictionary_return_json_without_side_effects() {
    let t = Temp::new();
    let out = t.path("project.processcraft");
    assert!(run_new(&t, &out).status.success());
    let library = cli(
        &["query".as_ref(), out.as_os_str(), "library".as_ref()],
        &t.0,
    );
    assert!(
        library.status.success(),
        "{}",
        String::from_utf8_lossy(&library.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&library.stdout).unwrap();
    assert!(value["documents"].is_array());
    let dictionary = cli(
        &["query".as_ref(), out.as_os_str(), "dictionary".as_ref()],
        &t.0,
    );
    assert!(dictionary.status.success());
    let value: serde_json::Value = serde_json::from_slice(&dictionary.stdout).unwrap();
    assert!(value["entries"].is_array());
}

#[test]
fn mcp_stdio_uses_real_handshake_and_shared_schema() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let t = Temp::new();
    let target = t.path("result.processcraft");
    let mut child = command(&t.0)
        .args(["mcp", "--new", "MCP project"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |value: serde_json::Value| {
        writeln!(input, "{value}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    let initialized = call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    assert_eq!(initialized["id"], 1);
    assert_eq!(initialized["result"]["serverInfo"]["name"], "processcraft");
    let listed =
        call(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    // MCP requires every inputSchema to be an object schema.
    assert!(tools.iter().all(|v| v["inputSchema"]["type"] == "object"));
    let apply = tools.iter().find(|v| v["name"] == "apply").unwrap();
    assert!(apply["inputSchema"]["$defs"].is_object());
    let reconcile = tools.iter().find(|v| v["name"] == "reconcile").unwrap();
    assert!(
        reconcile["inputSchema"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "operationId")
    );
    let inspected = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    );
    assert_eq!(
        inspected["result"]["structuredContent"]["name"],
        "MCP project"
    );
    let session = inspected["result"]["structuredContent"]["sessionId"]
        .as_str()
        .unwrap();
    let arguments = serde_json::json!({"sessionId":session,"requestId":"rename-1","expectedGeneration":0,"request":{"type":"batch","mutations":[{"type":"renameProject","name":"Renamed"}]}});
    let request = |id| serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"apply","arguments":arguments}});
    let applied = call(request(4));
    assert_eq!(applied["result"]["structuredContent"]["ok"], true);
    let retried = call(request(5));
    assert_eq!(
        retried["result"]["structuredContent"],
        applied["result"]["structuredContent"]
    );
    let conflict = call(
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"apply","arguments":{"sessionId":session,"requestId":"rename-1","expectedGeneration":0,"request":{"type":"undo"}}}}),
    );
    assert_eq!(
        conflict["result"]["structuredContent"]["status"],
        "Conflict"
    );
    let stale = call(
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"stale","expectedGeneration":0,"path":target,"overwrite":false}}}),
    );
    assert_eq!(
        stale["result"]["structuredContent"]["status"],
        "generationConflict"
    );
    let outside =
        t.0.parent()
            .unwrap()
            .join(format!("outside-{}.processcraft", uuid::Uuid::new_v4()));
    let denied = call(
        serde_json::json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"outside","expectedGeneration":1,"path":outside,"overwrite":false}}}),
    );
    assert_eq!(
        denied["result"]["structuredContent"]["status"],
        "pathNotAuthorized"
    );
    assert!(!outside.exists());
    // An existing file outside the roots must not be distinguishable from a missing one.
    let other = Temp::new();
    let existing = other.path("existing.processcraft");
    fs::write(&existing, b"x").unwrap();
    let hidden = call(
        serde_json::json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"existing-outside","expectedGeneration":1,"path":existing,"overwrite":false}}}),
    );
    assert_eq!(
        hidden["result"]["structuredContent"]["status"],
        "pathNotAuthorized"
    );
    let saved = call(
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"save-1","expectedGeneration":1,"path":target,"overwrite":false}}}),
    );
    assert_eq!(saved["result"]["structuredContent"]["status"], "committed");
    let unknown = call(
        serde_json::json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"reconcile","arguments":{"sessionId":session,"requestId":"reconcile-unknown","expectedGeneration":1,"operationId":uuid::Uuid::new_v4().to_string()}}}),
    );
    assert_eq!(
        unknown["result"]["structuredContent"]["status"],
        "unknownOperation"
    );
    assert_eq!(
        native::load_bytes(&fs::read(&target).unwrap())
            .unwrap()
            .project
            .name,
        "Renamed"
    );
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[test]
fn cli_import_and_export_bpmn_svg_png() {
    let t = Temp::new();
    let source = t.path("source.bpmn");
    fs::write(&source, r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:tns="urn:test" id="defs" targetNamespace="urn:test"><process id="p" isExecutable="false"><task id="task" name="Review"/></process><bpmndi:BPMNDiagram id="d"><bpmndi:BPMNPlane id="plane" bpmnElement="tns:p"><bpmndi:BPMNShape id="s" bpmnElement="tns:task"><dc:Bounds x="0" y="0" width="100" height="80"/></bpmndi:BPMNShape></bpmndi:BPMNPlane></bpmndi:BPMNDiagram></definitions>"#).unwrap();
    let project = t.path("imported.processcraft");
    let imported = cli(
        &[
            "import-bpmn".as_ref(),
            source.as_os_str(),
            "--out".as_ref(),
            project.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&imported.stdout).unwrap();
    assert_eq!(result["editable"], true);
    let id = result["documentId"].as_str().unwrap();
    let alias = t.path("alias.processcraft");
    fs::hard_link(&project, &alias).unwrap();
    let before = fs::read(&project).unwrap();
    let rejected = cli(
        &[
            "export-bpmn".as_ref(),
            project.as_os_str(),
            "--document-id".as_ref(),
            id.as_ref(),
            "--out".as_ref(),
            alias.as_os_str(),
            "--overwrite".as_ref(),
        ],
        &t.0,
    );
    assert!(!rejected.status.success());
    assert_eq!(fs::read(&project).unwrap(), before);
    fs::remove_file(&alias).unwrap();
    let output = t.path("export.bpmn");
    let exported = cli(
        &[
            "export-bpmn".as_ref(),
            project.as_os_str(),
            "--document-id".as_ref(),
            id.as_ref(),
            "--out".as_ref(),
            output.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        exported.status.success(),
        "{}",
        String::from_utf8_lossy(&exported.stderr)
    );
    assert!(processcraft_io::bpmn::import_bpmn(&fs::read(output).unwrap()).is_ok());
    for (format, extension) in [("svg", "svg"), ("png", "png")] {
        let output = t.path(&format!("image.{extension}"));
        let exported = cli(
            &[
                "export-image".as_ref(),
                project.as_os_str(),
                "--document-id".as_ref(),
                id.as_ref(),
                "--diagram-id".as_ref(),
                "d".as_ref(),
                "--format".as_ref(),
                format.as_ref(),
                "--out".as_ref(),
                output.as_os_str(),
                "--acknowledge-diagnostics".as_ref(),
            ],
            &t.0,
        );
        assert!(
            exported.status.success(),
            "{}",
            String::from_utf8_lossy(&exported.stderr)
        );
        let bytes = fs::read(output).unwrap();
        assert!(if format == "png" {
            bytes.starts_with(b"\x89PNG")
        } else {
            String::from_utf8_lossy(&bytes).contains("<svg")
        });
    }
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut child = command(&t.0)
        .arg("mcp")
        .arg("--in")
        .arg(&project)
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut call = |v: serde_json::Value| {
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    let inspected = call(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    );
    let session = inspected["result"]["structuredContent"]["sessionId"]
        .as_str()
        .unwrap();
    let rejected = call(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"export","arguments":{"sessionId":session,"requestId":"same-target","expectedGeneration":0,"path":project,"documentId":id,"overwrite":true,"acknowledgeNativeFields":false}}}),
    );
    assert_eq!(
        rejected["result"]["structuredContent"]["status"],
        "exportTargetsActiveNativeFile"
    );
    assert_eq!(fs::read(&project).unwrap(), before);
    let target = t.path("mcp.svg");
    let exported = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"export","arguments":{"sessionId":session,"requestId":"export-1","expectedGeneration":0,"path":target,"documentId":id,"overwrite":false,"acknowledgeNativeFields":false,"format":"svg","diagramId":"d","acknowledgeDiagnostics":true}}}),
    );
    assert_eq!(
        exported["result"]["structuredContent"]["status"], "committed",
        "{exported}"
    );
    assert!(String::from_utf8_lossy(&fs::read(target).unwrap()).contains("<svg"));
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn mcp_discards_oversized_input_before_parsing() {
    let t = Temp::new();
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut child = command(&t.0)
        .args(["mcp", "--new", "bounded"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    writeln!(input, "{}", "x".repeat(4 * 1024 * 1024 + 1)).unwrap();
    input.flush().unwrap();
    writeln!(input, "{}", serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}})).unwrap();
    input.flush().unwrap();
    // The oversized line is answered (never parsed) before the next request.
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    let rejected: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(rejected["error"]["code"], -32600);
    assert_eq!(rejected["id"], serde_json::Value::Null);
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    let result: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(result["id"], 1);
    assert!(result.get("result").is_some());
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[cfg(windows)]
#[test]
fn mcp_attach_forwards_to_owner_session() {
    let t = Temp::new();
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut session = Session::new(ProjectData::new("Visible".into())).unwrap();
    let id = session.id();
    let (sender, owner) = processcraft_io::local_ipc::owner_queue(id.clone(), 4);
    let pipe = processcraft_io::windows_pipe::Server::start(sender).unwrap();
    let mut child = command(&t.0)
        .args([
            "mcp",
            "--attach",
            pipe.endpoint(),
            "--token",
            pipe.token(),
            "--session",
            &id,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let owner_thread = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut count = 0;
        while count < 3 && std::time::Instant::now() < deadline {
            if let Some(pending) = owner.try_recv() {
                let req = &pending.request;
                let result = if req.method == "roots" {
                    serde_json::json!({"readRoots":1,"writeRoots":1})
                } else if req.method == "inspect" {
                    serde_json::json!({"sessionId":session.id(),"generation":session.snapshot().generation,"name":session.snapshot().project.name})
                } else {
                    let request: Request =
                        serde_json::from_value(req.params["request"].clone()).unwrap();
                    let result = session
                        .apply(
                            Envelope {
                                session_id: req.session_id.clone(),
                                request_id: req.request_id.clone(),
                                expected_generation: Some(req.expected_generation),
                            },
                            request,
                        )
                        .unwrap();
                    serde_json::json!({"ok":true,"generation":result.generation})
                };
                assert!(pending.reply(result));
                count += 1;
            } else {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        (count, session.snapshot().project.name.clone())
    });
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut call = |v: serde_json::Value| {
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    let inspect = call(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    );
    assert_eq!(inspect["result"]["structuredContent"]["name"], "Visible");
    let renamed = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply","arguments":{"sessionId":id,"requestId":"rename","expectedGeneration":0,"request":{"type":"batch","mutations":[{"type":"renameProject","name":"Remote rename"}]}}}}),
    );
    assert_eq!(
        renamed["result"]["structuredContent"]["ok"], true,
        "{renamed}"
    );
    drop(stdin);
    assert!(child.wait().unwrap().success());
    assert_eq!(owner_thread.join().unwrap(), (3, "Remote rename".into()));
}

#[test]
fn mcp_discards_duplicate_keys_before_sdk_parsing() {
    let t = Temp::new();
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut child = command(&t.0)
        .args(["mcp", "--new", "strict"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    writeln!(input, "{}", serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}})).unwrap();
    writeln!(input, "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"inspect\",\"arguments\":{{\"x\":1,\"x\":2}}}}}}").unwrap();
    writeln!(input, "{}", serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"inspect","arguments":{}}})).unwrap();
    input.flush().unwrap();
    // The duplicate-key request never reaches the SDK; it is answered with
    // -32600 (id null), which may arrive before or after the reply to id 1.
    let mut replies: Vec<serde_json::Value> = (0..3)
        .map(|_| {
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            serde_json::from_str(&line).unwrap()
        })
        .collect();
    let rejected = replies.iter().position(|r| r["id"].is_null()).unwrap();
    assert_eq!(replies.remove(rejected)["error"]["code"], -32600);
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[1]["id"], 3);
    drop(input);
    assert!(child.wait().unwrap().success());
}

#[test]
fn layout_file_preview_apply_and_stale_guard() {
    let t = Temp::new();
    let input = t.path("input.processcraft");
    let mut p = ProjectData::new("Layout".into());
    let mut doc =
        processcraft_core::model::BpmnDocument::new("Model".into(), "defs".parse().unwrap());
    let document_id = doc.id.to_string();
    doc.processes.push(processcraft_core::model::Process {
        activity_metadata: None,
        base_extras: None,
        is_executable: Some(false),
        io_specification: None,
        lane_set_id: None,
        lane_set_base: None,
        lane_set_name: None,
        groups: vec![],
        data_objects: vec![],
        data_associations: vec![],
        id: "process".parse().unwrap(),
        name: Some(String::new()),
        documentation: String::new().into(),
        nodes: vec![processcraft_core::model::Node {
            flow_metadata: None,
            base_extras: None,
            item_aware: None,
            activity: None,
            io_specification: None,
            loop_characteristics: None,
            id: "task".parse().unwrap(),
            name: Some("Task".into()),
            documentation: String::new().into(),
            kind: processcraft_core::model::NodeKind::Task,
            details: None,
            owner: String::new(),
            contact: String::new(),
        }],
        lanes: vec![],
        flows: vec![],
    });
    doc.diagrams.push(processcraft_core::model::Diagram {
        plane_metadata: None,
        plane_order: None,
        documentation: None,
        resolution: None,
        label_styles: vec![],
        name: None,
        id: "diagram".parse().unwrap(),
        plane_id: "plane".parse().unwrap(),
        plane: "process".parse().unwrap(),
        shapes: vec![processcraft_core::model::Shape {
            di_metadata: None,
            is_message_visible: None,
            participant_band_kind: None,
            choreography_activity_shape: None,
            label_visibility: None,
            is_horizontal: None,
            is_marker_visible: None,
            is_expanded: None,
            id: "shape".parse().unwrap(),
            element: "task".parse().unwrap(),
            bounds: processcraft_core::model::Bounds {
                x: 200.0,
                y: 100.0,
                width: 100.0,
                height: 60.0,
            },
            label: None,
            style: None,
        }],
        edges: vec![],
    });
    p.documents.push(std::sync::Arc::new(doc));
    fs::write(&input, native::write_bytes(&p).unwrap()).unwrap();
    let proposal = t.path("layout.json");
    let result = cli(
        &[
            "layout-preview".as_ref(),
            input.as_os_str(),
            "--document-id".as_ref(),
            document_id.as_ref(),
            "--diagram-id".as_ref(),
            "diagram".as_ref(),
            "--out".as_ref(),
            proposal.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = t.path("layout.processcraft");
    let args = [
        "layout-apply".as_ref(),
        input.as_os_str(),
        "--proposal".as_ref(),
        proposal.as_os_str(),
        "--out".as_ref(),
        output.as_os_str(),
    ];
    let result = cli(&args, &t.0);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(native::load_bytes(&fs::read(&output).unwrap()).is_ok());
    assert!(!cli(&args, &t.0).status.success());
    let mut changed = native::load_bytes(&fs::read(&input).unwrap())
        .unwrap()
        .project;
    changed.name = "Changed after preview".into();
    fs::write(&input, native::write_bytes(&changed).unwrap()).unwrap();
    let stale_out = t.path("stale.processcraft");
    let result = cli(
        &[
            "layout-apply".as_ref(),
            input.as_os_str(),
            "--proposal".as_ref(),
            proposal.as_os_str(),
            "--out".as_ref(),
            stale_out.as_os_str(),
        ],
        &t.0,
    );
    assert!(!result.status.success());
    assert!(!stale_out.exists());
}

#[test]
fn cli_queries_persisted_comments_and_checkpoint_reference() {
    use processcraft_core::{
        ids::{CheckpointId, CommentId, DocumentId, ElementKey},
        model::{Checkpoint, Comment, FrozenProject},
    };
    let t = Temp::new();
    let input = t.path("m3.processcraft");
    let mut p = ProjectData::new("M3".into());
    let comment_id = CommentId::new();
    p.comments.push(Comment {
        id: comment_id,
        target: ElementKey {
            document_id: DocumentId::new(),
            xml_id: "deleted".parse().unwrap(),
        },
        author: "Analyst".into(),
        text: "Retained".into(),
    });
    let id = CheckpointId::new();
    p.checkpoints.push(Checkpoint {
        id,
        name: "Baseline".into(),
        created_unix_ms: 5,
        content: FrozenProject::capture(&p),
    });
    p.reference_checkpoint = Some(id);
    fs::write(&input, native::write_bytes(&p).unwrap()).unwrap();
    let comments = cli(
        &["query".as_ref(), input.as_os_str(), "comments".as_ref()],
        &t.0,
    );
    assert!(comments.status.success());
    let value: serde_json::Value = serde_json::from_slice(&comments.stdout).unwrap();
    assert_eq!(value["items"][0]["comment"]["id"], comment_id.to_string());
    assert_eq!(value["items"][0]["orphan"], true);
    let checkpoints = cli(
        &["query".as_ref(), input.as_os_str(), "checkpoints".as_ref()],
        &t.0,
    );
    assert!(checkpoints.status.success());
    let value: serde_json::Value = serde_json::from_slice(&checkpoints.stdout).unwrap();
    assert_eq!(value["items"][0]["id"], id.to_string());
    assert_eq!(value["items"][0]["reference"], true);
}

#[test]
fn cli_discovery_matches_all_typed_mutations() {
    let t = Temp::new();
    let result = cli(&["commands".as_ref(), "--json".as_ref()], &t.0);
    assert!(result.status.success());
    let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let mut schema_tags: Vec<_> = value["requestSchema"]["$defs"]["Mutation"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variant| {
            variant["properties"]["type"]["const"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let mut descriptor_tags: Vec<_> = value["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["serde_tag"].as_str().unwrap().to_owned())
        .filter(|tag| !matches!(tag.as_str(), "batch" | "undo" | "redo"))
        .collect();
    schema_tags.sort();
    descriptor_tags.sort();
    assert_eq!(descriptor_tags, schema_tags);
}

fn attributes_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/fixtures/commands/attributes.json")
}

#[test]
fn attributes_batch_saves_queries_and_round_trips() {
    let t = Temp::new();
    let out = t.path("attributes.processcraft");
    let result = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "Procurement".as_ref(),
            "--batch".as_ref(),
            attributes_fixture().as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let document_id = "22222222-2222-4222-8222-222222222222";
    let process_id = "attributes-process";
    let attributes = cli(
        &[
            "query".as_ref(),
            out.as_os_str(),
            "attributes".as_ref(),
            document_id.as_ref(),
        ],
        &t.0,
    );
    assert!(
        attributes.status.success(),
        "{}",
        String::from_utf8_lossy(&attributes.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&attributes.stdout).unwrap();
    let definitions = value["definitions"].as_array().unwrap();
    assert_eq!(definitions.len(), 8);
    for value_type in [
        "Text",
        "Number",
        "Duration",
        "Currency",
        "Enum",
        "Date",
        "DictionaryRef",
        "Url",
    ] {
        assert!(
            definitions
                .iter()
                .any(|d| d["definition"]["value_type"] == value_type),
            "missing {value_type}"
        );
    }
    let rows = value["rows"].as_array().unwrap();
    let review = rows
        .iter()
        .find(|row| row["name"] == "Review request")
        .unwrap();
    let values: Vec<_> = review["values"].as_array().unwrap().to_vec();
    assert_eq!(values.len(), 8);
    let loaded = native::load_bytes(&fs::read(&out).unwrap()).unwrap();
    assert_eq!(
        loaded.project.content_identity().unwrap(),
        loaded.source_content_identity
    );
    let review_value = values
        .iter()
        .find(|v| v["name"] == "Cost")
        .and_then(|v| v["value"]["Currency"].as_str())
        .unwrap();
    assert_eq!(review_value, "12.5");

    // The table view carries the same values as additive cells.
    let table = cli(
        &[
            "query".as_ref(),
            out.as_os_str(),
            "table".as_ref(),
            document_id.as_ref(),
            process_id.as_ref(),
        ],
        &t.0,
    );
    assert!(table.status.success());
    let value: serde_json::Value = serde_json::from_slice(&table.stdout).unwrap();
    let row = value["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Review request")
        .unwrap();
    assert_eq!(row["attributes"].as_array().unwrap().len(), 8);
}

#[test]
fn import_bpmn_lifts_attributes_and_export_writes_them_back() {
    let t = Temp::new();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/fixtures/bpmn/attributes/foreign-and-processcraft.bpmn");
    let project = t.path("imported.processcraft");
    let imported = cli(
        &[
            "import-bpmn".as_ref(),
            fixture.as_os_str(),
            "--out".as_ref(),
            project.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&imported.stdout).unwrap();
    assert_eq!(result["editable"], true);
    assert!(
        result["limitations"].as_array().unwrap().iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Imported 4 attribute value(s)")),
        "{result}"
    );
    let id = result["documentId"].as_str().unwrap();
    let queried = cli(
        &[
            "query".as_ref(),
            project.as_os_str(),
            "attributes".as_ref(),
            id.as_ref(),
        ],
        &t.0,
    );
    assert!(
        queried.status.success(),
        "{}",
        String::from_utf8_lossy(&queried.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&queried.stdout).unwrap();
    assert_eq!(value["definitions"].as_array().unwrap().len(), 4);
    let row = value["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Review invoice")
        .unwrap();
    let values = row["values"].as_array().unwrap();
    assert_eq!(values.len(), 4);
    let cell = |name: &str| values.iter().find(|v| v["name"] == name).unwrap()["value"].clone();
    assert_eq!(cell("Cost")["Currency"], "12.5");
    assert_eq!(cell("Effort")["Duration"], "PT1H30M");
    assert_eq!(cell("Risk")["Enum"], "High");
    // The unknown dictionary entry became literals, not merged by spelling.
    assert_eq!(
        cell("Consulted")["DictionaryRefs"],
        serde_json::json!([{"Literal": "Finance lead"}, {"Literal": "External auditor"}])
    );
    let loaded = native::load_bytes(&fs::read(&project).unwrap()).unwrap();
    assert_eq!(
        loaded.project.content_identity().unwrap(),
        loaded.source_content_identity
    );

    let exported = t.path("out.bpmn");
    let export = cli(
        &[
            "export-bpmn".as_ref(),
            project.as_os_str(),
            "--document-id".as_ref(),
            id.as_ref(),
            "--out".as_ref(),
            exported.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let xml = fs::read_to_string(&exported).unwrap();
    assert_eq!(xml.matches("<pc:attribute ").count(), 4);
    assert!(xml.find("camunda:taskListener").unwrap() < xml.find("<pc:attributes").unwrap());
}

#[test]
fn mcp_attributes_query_matches_cli_values() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let t = Temp::new();
    let saved = t.path("attributes.processcraft");
    let mut child = command(&t.0)
        .args(["mcp", "--new", "MCP attributes"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |value: serde_json::Value| {
        writeln!(input, "{value}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    let inspected = call(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    );
    let session = inspected["result"]["structuredContent"]["sessionId"]
        .as_str()
        .unwrap();
    let request: serde_json::Value =
        serde_json::from_slice(&fs::read(attributes_fixture()).unwrap()).unwrap();
    let applied = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply","arguments":{"sessionId":session,"requestId":"attributes-1","expectedGeneration":0,"request":request}}}),
    );
    assert_eq!(
        applied["result"]["structuredContent"]["ok"], true,
        "{}",
        applied
    );
    let document_id = "22222222-2222-4222-8222-222222222222";
    let queried = call(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"query","arguments":{"kind":"attributes","document_id":document_id,"offset":0,"limit":50}}}),
    );
    let content = &queried["result"]["structuredContent"];
    let definitions = content["definitions"].as_array().unwrap();
    assert_eq!(definitions.len(), 8);
    let rows = content["items"].as_array().unwrap();
    let review = rows
        .iter()
        .find(|row| row["name"] == "Review request")
        .unwrap();
    let cost = review["values"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "Cost")
        .and_then(|v| v["value"]["Currency"].as_str())
        .unwrap();
    assert_eq!(cost, "12.5");
    // Save through MCP and compare the values with a CLI query of the file.
    let saved_call = call(
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"attributes-save","expectedGeneration":1,"path":saved,"overwrite":false}}}),
    );
    assert_eq!(
        saved_call["result"]["structuredContent"]["ok"], true,
        "{}",
        saved_call
    );
    child.kill().unwrap();
    child.wait().unwrap();
    let cli_query = cli(
        &[
            "query".as_ref(),
            saved.as_os_str(),
            "attributes".as_ref(),
            document_id.as_ref(),
        ],
        &t.0,
    );
    assert!(
        cli_query.status.success(),
        "{}",
        String::from_utf8_lossy(&cli_query.stderr)
    );
    let cli_value: serde_json::Value = serde_json::from_slice(&cli_query.stdout).unwrap();
    // Every row and every definition (with its usage count), serialized to the
    // same bytes through both transports.
    assert_eq!(
        serde_json::to_vec(&cli_value["rows"]).unwrap(),
        serde_json::to_vec(&content["items"]).unwrap()
    );
    assert_eq!(
        serde_json::to_vec(&cli_value["definitions"]).unwrap(),
        serde_json::to_vec(&content["definitions"]).unwrap()
    );
}

#[test]
fn mcp_documents_and_conventions_queries_expose_ids_and_profile() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let t = Temp::new();
    let saved = t.path("documents.processcraft");
    let mut child = command(&t.0)
        .args(["mcp", "--new", "MCP documents"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |value: serde_json::Value| {
        writeln!(input, "{value}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    let session = call(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    )["result"]["structuredContent"]["sessionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let request: serde_json::Value =
        serde_json::from_slice(&fs::read(attributes_fixture()).unwrap()).unwrap();
    let applied = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply","arguments":{"sessionId":session,"requestId":"docs-1","expectedGeneration":0,"request":request}}}),
    );
    assert_eq!(
        applied["result"]["structuredContent"]["ok"], true,
        "{applied}"
    );
    let docs = call(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"query","arguments":{"kind":"documents","offset":0,"limit":10}}}),
    );
    let content = &docs["result"]["structuredContent"];
    assert_eq!(content["total"], 1, "{docs}");
    let doc = &content["items"][0];
    assert_eq!(doc["id"], "22222222-2222-4222-8222-222222222222");
    assert_eq!(doc["capability"], "editable");
    assert_eq!(doc["editable"], true);
    let process = &doc["processes"][0];
    assert_eq!(process["kind"], "process");
    assert!(process["id"].is_string() || process["id"].is_object());
    // The listed process id is accepted by the table query.
    let table = call(
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"query","arguments":{"kind":"table","document_id":doc["id"],"process_id":process["id"],"offset":0,"limit":10}}}),
    );
    assert!(
        table["result"]["structuredContent"]["total"]
            .as_u64()
            .unwrap()
            > 0,
        "{table}"
    );
    let conventions = call(
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"query","arguments":{"kind":"conventions"}}}),
    );
    assert!(
        conventions["result"]["structuredContent"]["conventions"].is_null(),
        "{conventions}"
    );
    let saved_call = call(
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"save","arguments":{"sessionId":session,"requestId":"docs-save","expectedGeneration":1,"path":saved,"overwrite":false}}}),
    );
    assert_eq!(
        saved_call["result"]["structuredContent"]["ok"], true,
        "{saved_call}"
    );
    child.kill().unwrap();
    child.wait().unwrap();
    // The CLI kinds return the same values, unpaged.
    let query = |kind: &str| {
        let out = cli(&["query".as_ref(), saved.as_os_str(), kind.as_ref()], &t.0);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    assert_eq!(
        serde_json::to_vec(&query("documents")["documents"]).unwrap(),
        serde_json::to_vec(&content["items"]).unwrap()
    );
    assert_eq!(
        query("conventions")["conventions"],
        conventions["result"]["structuredContent"]["conventions"]
    );
}

#[test]
fn export_raci_writes_the_pinned_csv_and_refuses_to_overwrite() {
    let commands = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/fixtures/commands");
    let t = Temp::new();
    let project = t.path("raci.processcraft");
    let result = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "Procurement".as_ref(),
            "--batch".as_ref(),
            commands.join("raci.json").as_os_str(),
            "--out".as_ref(),
            project.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let document_id = "11111111-1111-4111-8111-111111111111";
    let expected = fs::read(commands.join("raci.expected.csv")).unwrap();
    let csv = t.path("raci.csv");
    let args = |overwrite: bool| {
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "export-raci".as_ref(),
            project.as_os_str(),
            document_id.as_ref(),
            "procurement".as_ref(),
            "--out".as_ref(),
            csv.as_os_str(),
        ];
        if overwrite {
            args.push("--overwrite".as_ref());
        }
        args
    };
    let first = cli(&args(false), &t.0);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(fs::read(&csv).unwrap(), expected);
    // A second export without the flag keeps the existing bytes.
    fs::write(&csv, b"keep").unwrap();
    let refused = cli(&args(false), &t.0);
    assert!(!refused.status.success());
    assert_eq!(fs::read(&csv).unwrap(), b"keep");
    let replaced = cli(&args(true), &t.0);
    assert!(replaced.status.success());
    assert_eq!(fs::read(&csv).unwrap(), expected);

    // `query raci` agrees with the CSV: same columns and the same cells.
    let query = cli(
        &[
            "query".as_ref(),
            project.as_os_str(),
            "raci".as_ref(),
            document_id.as_ref(),
            "procurement".as_ref(),
        ],
        &t.0,
    );
    assert!(query.status.success());
    let value: serde_json::Value = serde_json::from_slice(&query.stdout).unwrap();
    let columns: Vec<_> = value["raci"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        columns,
        ["Finance manager", "Procurement", "Requester", "Legal"]
    );
    let place = value["raci"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Place order")
        .unwrap();
    let procurement = place["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["name"] == "Procurement")
        .unwrap();
    assert_eq!(procurement["responsible"], true);
    assert_eq!(procurement["accountable"], true);
    assert_eq!(procurement["consulted"], false);
}

fn conventions_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(format!("tests/fixtures/conventions/{name}.json"))
}
fn conventions_project(t: &Temp, name: &str) -> PathBuf {
    let out = t.path(&format!("{name}.processcraft"));
    let result = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "Conventions".as_ref(),
            "--batch".as_ref(),
            conventions_fixture(name).as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    out
}
fn validate(t: &Temp, project: &Path, extra: &[&std::ffi::OsStr]) -> (i32, serde_json::Value) {
    let mut args: Vec<&std::ffi::OsStr> =
        vec!["validate".as_ref(), project.as_os_str(), "--json".as_ref()];
    args.extend_from_slice(extra);
    let output = cli(&args, &t.0);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = stdout
        .lines()
        .next()
        .map(|line| serde_json::from_str(line).unwrap_or(serde_json::Value::Null))
        .unwrap_or(serde_json::Value::Null);
    (output.status.code().unwrap(), value)
}

const CONVENTION_FAILURES: [&str; 8] = [
    "fail-label-required",
    "fail-activity-verb-object",
    "fail-gateway-flow-label",
    "fail-no-implicit-split-join",
    "fail-single-start-end",
    "fail-max-elements",
    "fail-required-attributes",
    "fail-dictionary-terms",
];

#[test]
fn validate_reports_diagnostics_and_follows_exit_code_policy() {
    let t = Temp::new();
    // A clean project: exit 0, empty diagnostics.
    let pass = conventions_project(&t, "pass");
    let (code, value) = validate(&t, &pass, &[]);
    assert_eq!(code, 0);
    assert_eq!(value["diagnostics"], serde_json::json!([]));
    assert_eq!(
        (value["errorCount"].as_u64(), value["warningCount"].as_u64()),
        (Some(0), Some(0))
    );
    // Error severity: exit 3 and the JSON is still printed.
    let error = conventions_project(&t, "fail-label-required");
    let (code, value) = validate(&t, &error, &[]);
    assert_eq!(code, 3);
    assert_eq!(
        (value["errorCount"].as_u64(), value["warningCount"].as_u64()),
        (Some(1), Some(0))
    );
    assert_eq!(value["diagnostics"][0]["code"], "conventionLabelRequired");
    assert_eq!(value["diagnostics"][0]["severity"], "error");
    // Warnings alone do not fail, unless --fail-on warning is given.
    let warning = conventions_project(&t, "fail-gateway-flow-label");
    let (code, value) = validate(&t, &warning, &[]);
    assert_eq!(code, 0);
    assert_eq!(
        (value["errorCount"].as_u64(), value["warningCount"].as_u64()),
        (Some(0), Some(1))
    );
    let (code, _) = validate(&t, &warning, &["--fail-on".as_ref(), "warning".as_ref()]);
    assert_eq!(code, 3);
    let (code, _) = validate(&t, &warning, &["--fail-on".as_ref(), "error".as_ref()]);
    assert_eq!(code, 0);
}

#[test]
fn validate_profile_file_overrides_the_stored_profile() {
    let t = Temp::new();
    let pass = conventions_project(&t, "pass");
    let profile = t.path("profile.json");
    fs::write(
        &profile,
        r#"{"rules":[{"type":"maxElements","severity":"error","limit":5}]}"#,
    )
    .unwrap();
    let (code, value) = validate(&t, &pass, &["--profile".as_ref(), profile.as_os_str()]);
    assert_eq!(code, 3);
    assert_eq!(value["diagnostics"][0]["code"], "conventionMaxElements");
    assert_eq!(value["errorCount"], 1);
    // The stored profile is not changed by the override.
    assert_eq!(validate(&t, &pass, &[]).0, 0);
    // Strict parsing: unknown fields, duplicate keys, bound violations and oversize all exit 2.
    let refuse = |name: &str, body: Vec<u8>| {
        let file = t.path(name);
        fs::write(&file, body).unwrap();
        let output = cli(
            &[
                "validate".as_ref(),
                pass.as_os_str(),
                "--profile".as_ref(),
                file.as_os_str(),
            ],
            &t.0,
        );
        assert_eq!(output.status.code(), Some(2), "{name}");
    };
    refuse("unknown.json", br#"{"rules":[],"extra":1}"#.to_vec());
    refuse("duplicate.json", br#"{"rules":[],"rules":[]}"#.to_vec());
    refuse(
        "bounds.json",
        br#"{"rules":[{"type":"maxElements","severity":"warning","limit":0}]}"#.to_vec(),
    );
    refuse("huge.json", vec![b' '; 4 * 1024 * 1024 + 1]);
}

fn mcp_diagnostics(t: &Temp, name: &str) -> (serde_json::Value, serde_json::Value) {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mut child = command(&t.0)
        .args(["mcp", "--new", "MCP conventions"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |value: serde_json::Value| {
        writeln!(input, "{value}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };
    call(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
    );
    let inspected = call(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inspect","arguments":{}}}),
    );
    let session = inspected["result"]["structuredContent"]["sessionId"]
        .as_str()
        .unwrap();
    let request: serde_json::Value =
        serde_json::from_slice(&fs::read(conventions_fixture(name)).unwrap()).unwrap();
    let applied = call(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply","arguments":{"sessionId":session,"requestId":"conventions-1","expectedGeneration":0,"request":request}}}),
    );
    assert_eq!(
        applied["result"]["structuredContent"]["ok"], true,
        "{applied}"
    );
    let queried = call(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"query","arguments":{"kind":"diagnostics","offset":0,"limit":100}}}),
    );
    let validated = call(
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"validate","arguments":{}}}),
    );
    drop(input);
    let _ = child.wait();
    (
        queried["result"]["structuredContent"].clone(),
        validated["result"]["structuredContent"].clone(),
    )
}

#[test]
fn diagnostics_are_identical_across_validate_query_and_mcp() {
    let t = Temp::new();
    for name in CONVENTION_FAILURES {
        let project = conventions_project(&t, name);
        let (_, validated) = validate(&t, &project, &[]);
        let from_validate = serde_json::to_string(&validated["diagnostics"]).unwrap();
        assert!(
            validated["diagnostics"]
                .as_array()
                .is_some_and(|a| !a.is_empty()),
            "{name} has diagnostics"
        );
        let queried = cli(
            &[
                "query".as_ref(),
                project.as_os_str(),
                "diagnostics".as_ref(),
            ],
            &t.0,
        );
        assert!(queried.status.success(), "{name}");
        let queried: serde_json::Value =
            serde_json::from_slice(queried.stdout.split(|b| *b == b'\n').next().unwrap()).unwrap();
        assert_eq!(
            serde_json::to_string(&queried["diagnostics"]).unwrap(),
            from_validate,
            "{name}"
        );
        assert_eq!(queried["errorCount"], validated["errorCount"], "{name}");
        let (page, validate_tool) = mcp_diagnostics(&t, name);
        assert_eq!(
            serde_json::to_string(&page["items"]).unwrap(),
            from_validate,
            "{name} (MCP query)"
        );
        assert_eq!(
            page["total"],
            validated["diagnostics"].as_array().unwrap().len()
        );
        assert_eq!(validate_tool["valid"], true);
        assert_eq!(
            validate_tool["errorCount"], validated["errorCount"],
            "{name}"
        );
        assert_eq!(
            validate_tool["warningCount"], validated["warningCount"],
            "{name}"
        );
    }
}

#[test]
fn validate_on_preserved_source_bpmn_keeps_the_output_shape() {
    let t = Temp::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests/fixtures/bpmn/choreography/bad-references.bpmn");
    let profile = t.path("profile.json");
    fs::write(
        &profile,
        r#"{"rules":[{"type":"singleStartEnd","severity":"error"}]}"#,
    )
    .unwrap();
    let (code, value) = validate(&t, &source, &["--profile".as_ref(), profile.as_os_str()]);
    assert_eq!(value["capability"], "preservedSource");
    // Rules skip non-editable documents; the built-in coverage warning stays.
    let codes: Vec<_> = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["semanticCoverageLimited"]);
    assert_eq!(
        (value["errorCount"].as_u64(), value["warningCount"].as_u64()),
        (Some(0), Some(1))
    );
    assert_eq!(code, 0);
    let (code, _) = validate(&t, &source, &["--fail-on".as_ref(), "warning".as_ref()]);
    assert_eq!(code, 3);
}

#[test]
fn export_image_overlay_flags_draw_legend_and_leave_the_default_untouched() {
    let t = Temp::new();
    let document = "11111111-1111-4111-8111-111111111111";
    let definition = "33333333-3333-4333-8333-0000000000aa";
    // The procurement fixture plus a Cost attribute on its two activities.
    let mut batch: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture()).unwrap()).unwrap();
    let mutations = batch["mutations"].as_array_mut().unwrap();
    mutations.push(serde_json::json!({
        "type": "createAttributeDefinition",
        "definition": {
            "id": definition, "name": "Cost", "description": "", "value_type": "Currency",
            "unit": "EUR", "options": [], "dictionary_kind": null,
            "applies_to": ["Activity"], "required": false
        }
    }));
    for (element, amount) in [("review", "100"), ("order", "900")] {
        mutations.push(serde_json::json!({
            "type": "setAttributeValues",
            "source": {"document_id": document, "xml_id": element},
            "values": [{"definition_id": definition, "value": {"Currency": amount}}]
        }));
    }
    let batch_path = t.path("batch.json");
    fs::write(&batch_path, serde_json::to_vec(&batch).unwrap()).unwrap();
    let project = t.path("cost.processcraft");
    let created = cli(
        &[
            "run".as_ref(),
            "--new".as_ref(),
            "Procurement".as_ref(),
            "--batch".as_ref(),
            batch_path.as_os_str(),
            "--out".as_ref(),
            project.as_os_str(),
        ],
        &t.0,
    );
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let export = |name: &str, extra: &[&str]| {
        let out = t.path(name);
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "export-image".as_ref(),
            project.as_os_str(),
            "--document-id".as_ref(),
            document.as_ref(),
            "--diagram-id".as_ref(),
            "procurement_diagram".as_ref(),
            "--format".as_ref(),
            "svg".as_ref(),
            "--out".as_ref(),
            out.as_os_str(),
            "--acknowledge-diagnostics".as_ref(),
        ];
        args.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
        let result = cli(&args, &t.0);
        (result, fs::read_to_string(&out).unwrap_or_default())
    };
    let (plain, plain_svg) = export("plain.svg", &[]);
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    assert!(!plain_svg.contains("Cost (EUR)"));
    let (heat, heat_svg) = export("heat.svg", &["--overlay-attribute", definition]);
    assert!(
        heat.status.success(),
        "{}",
        String::from_utf8_lossy(&heat.stderr)
    );
    assert!(heat_svg.contains("Cost (EUR)"));
    // Legend items name the stored values of their buckets: 100 and 900 here.
    assert!(heat_svg.contains(">100<") && heat_svg.contains(">900<"));
    assert_ne!(plain_svg, heat_svg);
    let (badge, badge_svg) = export(
        "badge.svg",
        &["--overlay-attribute", definition, "--overlay-mode", "badge"],
    );
    assert!(
        badge.status.success(),
        "{}",
        String::from_utf8_lossy(&badge.stderr)
    );
    assert!(badge_svg.contains("100 EUR") && badge_svg.contains("900 EUR"));
    assert!(!badge_svg.contains("Cost (EUR)"));
    // An unknown definition is refused instead of exporting without colours.
    let (unknown, _) = export(
        "unknown.svg",
        &[
            "--overlay-attribute",
            "33333333-3333-4333-8333-0000000000bb",
        ],
    );
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("not found"));
    // The mode flag without an attribute is a usage error.
    let (mode_only, _) = export("mode.svg", &["--overlay-mode", "badge"]);
    assert!(!mode_only.status.success());
}

#[test]
fn handbook_respects_existing_destination() {
    let t = Temp::new();
    let input = t.path("source.processcraft");
    let out = t.path("handbook.html");
    fs::write(&out, "earlier edition").unwrap();
    let result = cli(
        &[
            "export-handbook".as_ref(),
            input.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
        ],
        &t.0,
    );
    assert_eq!(result.status.code(), Some(4));
    assert_eq!(fs::read_to_string(out).unwrap(), "earlier edition");
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn handbook_exports_a_saved_project() {
    let t = Temp::new();
    let input = t.path("source.processcraft");
    assert!(run_new(&t, &input).status.success());
    let out = t.path("handbook.html");
    let result = cli(
        &[
            "export-handbook".as_ref(),
            input.as_os_str(),
            "--out".as_ref(),
            out.as_os_str(),
            "--acknowledge-diagnostics".as_ref(),
        ],
        &t.0,
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = fs::read_to_string(out).unwrap();
    assert!(html.contains("Procurement") && html.contains("<svg"));
}

#[cfg(not(windows))]
#[test]
fn unsupported_gui_attachment_fails_before_starting_a_server() {
    let t = Temp::new();
    let result = command(&t.0)
        .args([
            "mcp",
            "--attach",
            "endpoint",
            "--token",
            "private-test-value",
            "--session",
            "id",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let message = String::from_utf8_lossy(&result.stderr);
    assert!(message.contains("requires Windows"));
    assert!(!message.contains("private-test-value"));
    assert!(result.stdout.is_empty());
}

#[cfg(any(windows, target_os = "linux"))]
mod diff {
    use super::*;

    const DOCUMENT: &str = "11111111-1111-4111-8111-111111111111";

    fn ok(t: &Temp, args: &[&str]) -> String {
        let result = command(&t.0).current_dir(&t.0).args(args).output().unwrap();
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    }

    /// Writes a.processcraft and the edited b.processcraft, with one edit per change class.
    fn two_versions(t: &Temp) {
        assert!(
            run_new(t, &t.path("a.processcraft")).status.success(),
            "fixture project"
        );
        let edit = |mut mutation: serde_json::Value| {
            mutation["document_id"] = DOCUMENT.into();
            mutation
        };
        let batch = serde_json::json!({"type":"batch","mutations":[
            edit(serde_json::json!({"type":"rename","element_id":"review","name":"Check \u{1b}request"})),
            edit(serde_json::json!({"type":"documentation","element_id":"order","documentation":"By phone"})),
            edit(serde_json::json!({"type":"delete","element_id":"flow_rejected"})),
            edit(serde_json::json!({"type":"moveShape","diagram_id":"procurement_diagram","shape_id":"pc_shape_start",
                "bounds":{"x":90,"y":110,"width":36,"height":36}})),
            edit(serde_json::json!({"type":"append","diagram_id":"procurement_diagram","source_id":"review",
                "kind":"UserTask","name":"Notify","node_id":"notify","shape_id":"notify_shape",
                "flow_id":"notify_flow","edge_id":"notify_edge"})),
        ]});
        // XML cannot carry the escape character, so only the native test uses that name.
        fs::write(t.path("edit.json"), batch.to_string()).unwrap();
        fs::write(
            t.path("edit-bpmn.json"),
            batch.to_string().replace("\\u001b", ""),
        )
        .unwrap();
        for (batch, out) in [
            ("edit.json", "b.processcraft"),
            ("edit-bpmn.json", "c.processcraft"),
        ] {
            ok(
                t,
                &[
                    "run",
                    "--in",
                    "a.processcraft",
                    "--batch",
                    batch,
                    "--out",
                    out,
                ],
            );
        }
        for name in ["a", "c"] {
            ok(
                t,
                &[
                    "export-bpmn",
                    &format!("{name}.processcraft"),
                    "--document-id",
                    DOCUMENT,
                    "--out",
                    &format!("{name}.bpmn"),
                    "--acknowledge-native-fields",
                ],
            );
        }
    }

    fn ids(value: &serde_json::Value, group: &str) -> Vec<String> {
        let mut ids: Vec<_> = value[group]
            .as_array()
            .unwrap()
            .iter()
            .map(|change| change["key"]["xml_id"].as_str().unwrap().to_owned())
            .collect();
        ids.sort();
        ids
    }

    #[test]
    fn lists_the_edits_between_two_projects_and_only_those() {
        let t = Temp::new();
        two_versions(&t);
        let json = ok(&t, &["diff", "a.processcraft", "b.processcraft", "--json"]);
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(ids(&json, "added_elements"), ["notify", "notify_flow"]);
        assert_eq!(ids(&json, "removed_elements"), ["flow_rejected"]);
        assert_eq!(ids(&json, "renamed_elements"), ["review"]);
        assert!(ids(&json, "changed_properties").contains(&"order".to_owned()));
        assert!(
            json["moved_shapes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|shape| shape["element_id"] == "start")
        );

        let text = ok(&t, &["diff", "a.processcraft", "b.processcraft"]);
        assert!(
            text.contains("documentation: \"\" -> \"By phone\""),
            "{text}"
        );
        // Consequences of an added or removed element are not repeated on its process.
        assert!(!text.contains("(procurement)"), "{text}");
        // Names come from the file; control characters must not reach the terminal.
        assert!(
            !text.contains('\u{1b}') && text.contains("\\u{1b}"),
            "{text}"
        );
    }

    #[test]
    fn compares_bpmn_files_and_a_project_with_a_bpmn_file() {
        let t = Temp::new();
        two_versions(&t);
        assert_eq!(
            ok(&t, &["diff", "a.processcraft", "a.bpmn", "--exit-code"]),
            "No differences\n"
        );
        let bpmn = ok(&t, &["diff", "a.bpmn", "c.bpmn"]);
        assert!(bpmn.contains("\"Review request\" -> \"Check request\" (review)"));
        assert!(bpmn.contains("\"Notify\" (notify)") && bpmn.contains("flow_rejected"));
        assert_eq!(ok(&t, &["diff", "a.processcraft", "c.bpmn"]), bpmn);
    }

    #[test]
    fn bpmn_without_xml_ids_equals_itself_and_ignores_the_random_import_ids() {
        let t = Temp::new();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/bpmn");
        for name in ["anonymous-identities", "extensions"] {
            fs::copy(fixtures.join(format!("{name}.bpmn")), t.path("source.bpmn")).unwrap();
            let args = ["diff", "source.bpmn", "source.bpmn", "--exit-code"];
            assert_eq!(ok(&t, &args), "No differences\n", "{name}");
        }
    }

    #[test]
    fn exit_status_changes_only_on_request() {
        let t = Temp::new();
        two_versions(&t);
        ok(&t, &["diff", "a.processcraft", "b.processcraft"]);
        let status = |args: &[&str]| {
            command(&t.0)
                .current_dir(&t.0)
                .args(args)
                .output()
                .unwrap()
                .status
                .code()
        };
        let differ = ["diff", "a.processcraft", "b.processcraft", "--exit-code"];
        assert_eq!(status(&differ), Some(3));
        ok(
            &t,
            &["diff", "a.processcraft", "a.processcraft", "--exit-code"],
        );
    }

    #[test]
    fn a_project_with_several_documents_is_not_paired_with_bpmn() {
        let t = Temp::new();
        two_versions(&t);
        let second = serde_json::json!({"type":"batch","mutations":[{"type":"createDocument","document":{
            "id":"22222222-2222-4222-8222-222222222222","name":"Second","folder":null,
            "definitions_id":"defs2","processes":[],"collaboration":null,"diagrams":[],
            "provenance":null,"capability":"Editable"}}]});
        fs::write(t.path("second.json"), second.to_string()).unwrap();
        ok(
            &t,
            &[
                "run",
                "--in",
                "a.processcraft",
                "--batch",
                "second.json",
                "--out",
                "two.processcraft",
            ],
        );
        let result = cli(
            &[
                "diff".as_ref(),
                t.path("two.processcraft").as_os_str(),
                t.path("a.bpmn").as_os_str(),
            ],
            &t.0,
        );
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("has 2 documents"));
        // Between projects, the new document is simply an addition.
        let text = ok(&t, &["diff", "a.processcraft", "two.processcraft"]);
        assert_eq!(text, "Added document \"Second\"\n");
    }

    #[test]
    fn works_as_a_git_difftool() {
        let t = Temp::new();
        two_versions(&t);
        let repository = t.path("repository");
        fs::create_dir(&repository).unwrap();
        let git = |args: &[&str]| {
            let result = std::process::Command::new("git")
                .current_dir(&repository)
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            String::from_utf8(result.stdout).unwrap()
        };
        git(&["init", "-q"]);
        fs::copy(t.path("a.processcraft"), repository.join("p.processcraft")).unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        fs::copy(t.path("c.processcraft"), repository.join("p.processcraft")).unwrap();
        // Git runs the command through its own shell, which needs forward slashes.
        let tool = env!("CARGO_BIN_EXE_processcraft-cli").replace('\\', "/");
        let text = git(&[
            "difftool",
            "--no-prompt",
            &format!("--extcmd='{tool}' diff"),
        ]);
        assert!(
            text.contains("\"Review request\" -> \"Check request\" (review)"),
            "{text}"
        );
    }
}

#[test]
fn maps_and_drill_targets_are_the_same_from_the_cli_and_mcp_and_a_map_exports_as_an_image() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let order = "21111111-1111-4111-8111-111111111111";
    let map = "24444444-4444-4444-8444-444444444444";
    let batch = fixture().with_file_name("landscape.json");
    let t = Temp::new();
    let project = t.path("landscape.processcraft");
    let ok = |args: &[&std::ffi::OsStr]| {
        let result = cli(args, &t.0);
        let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
        assert!(result.status.success(), "{stderr}");
        result.stdout
    };
    ok(&[
        "run".as_ref(),
        "--new".as_ref(),
        "Landscape".as_ref(),
        "--batch".as_ref(),
        batch.as_os_str(),
        "--out".as_ref(),
        project.as_os_str(),
    ]);
    let query = |args: &[&str]| -> serde_json::Value {
        let mut all: Vec<&std::ffi::OsStr> = vec!["query".as_ref(), project.as_os_str()];
        all.extend(args.iter().map(std::ffi::OsStr::new));
        serde_json::from_slice(&ok(&all)).unwrap()
    };
    let maps = query(&["maps"]);
    let targets = query(&["drill-targets", order]);
    assert_eq!(maps["maps"][0]["name"], "Company landscape");
    assert_eq!(targets["targets"].as_array().unwrap().len(), 3);
    assert!(
        !query(&["drill-targets", map])["targets"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let mut child = command(&t.0)
        .args(["mcp", "--new", "Landscape"])
        .arg("--automation-read-root")
        .arg(&t.0)
        .arg("--automation-write-root")
        .arg(&t.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |id: u32, method: &str, params: serde_json::Value| {
        writeln!(
            input,
            "{}",
            serde_json::json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()["result"].clone()
    };
    call(
        1,
        "initialize",
        serde_json::json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
    );
    let mut tool = |id: u32, name: &str, arguments: serde_json::Value| {
        let params = serde_json::json!({"name": name, "arguments": arguments});
        call(id, "tools/call", params)["structuredContent"].clone()
    };
    let session = tool(2, "inspect", serde_json::json!({}))["sessionId"].clone();
    let request: serde_json::Value = serde_json::from_slice(&fs::read(&batch).unwrap()).unwrap();
    let applied = tool(
        3,
        "apply",
        serde_json::json!({"sessionId":session,"requestId":"landscape","expectedGeneration":0,"request":request}),
    );
    assert_eq!(applied["ok"], true, "{applied}");
    let page = tool(
        4,
        "query",
        serde_json::json!({"kind":"maps","offset":0,"limit":100}),
    );
    assert_eq!(page["items"], maps["maps"], "{page}");
    let page = tool(
        5,
        "query",
        serde_json::json!({"kind":"drillTargets","document_id":order,"offset":0,"limit":100}),
    );
    assert_eq!(page["items"], targets["targets"], "{page}");
    let _ = child.kill();
    let _ = child.wait();

    // A map has no diagrams, so the diagram ID is left out; a model still needs one.
    let out = t.path("map.svg");
    let mut export: Vec<&std::ffi::OsStr> = vec![
        "export-image".as_ref(),
        project.as_os_str(),
        "--document-id".as_ref(),
        map.as_ref(),
        "--format".as_ref(),
        "svg".as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
        "--acknowledge-diagnostics".as_ref(),
    ];
    ok(&export);
    assert!(fs::read_to_string(&out).unwrap().starts_with("<svg"));
    let model = t.path("model.svg");
    export[3] = order.as_ref();
    export[7] = model.as_os_str();
    assert!(!cli(&export, &t.0).status.success());
    assert!(!model.exists());
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;

/// Exit status, stdout and stderr of an MCP server that is sent `initialize` and then closed.
fn mcp_start(t: &Temp, args: &[&std::ffi::OsStr]) -> (bool, String, String) {
    use std::io::Write;
    let mut child = command(&t.0)
        .arg("mcp")
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // A server that refuses to start may close its input first.
    let _ = writeln!(child.stdin.take().unwrap(), "{INITIALIZE}");
    let output = child.wait_with_output().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn mcp_starts_only_with_an_existing_read_root_and_write_root() {
    let t = Temp::new();
    let (dir, missing) = (t.0.as_os_str(), t.path("missing"));
    let missing = missing.as_os_str();
    let read: &std::ffi::OsStr = "--automation-read-root".as_ref();
    let write: &std::ffi::OsStr = "--automation-write-root".as_ref();
    let refused: [&[&std::ffi::OsStr]; 5] = [
        &[],
        &[read, dir],
        &[write, dir],
        &[read, missing, write, dir],
        &[read, dir, write, missing],
    ];
    let new: [&std::ffi::OsStr; 2] = ["--new".as_ref(), "Roots".as_ref()];
    for roots in refused {
        let (ok, stdout, stderr) = mcp_start(&t, &[&new, roots].concat());
        assert!(!ok && stdout.is_empty(), "{roots:?}: {stdout}");
        assert!(!stderr.is_empty(), "{roots:?}");
    }
    // The names used before 0.3.1 still work.
    for (read, write) in [
        (read, write),
        ("--read-root".as_ref(), "--write-root".as_ref()),
    ] {
        let (ok, stdout, stderr) = mcp_start(&t, &[&new[..], &[read, dir, write, dir]].concat());
        assert!(ok, "{stderr}");
        let reply: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert_eq!(reply["id"], 1);
        assert!(reply["result"].is_object());
    }
}

#[cfg(windows)]
#[test]
fn mcp_attach_starts_only_when_the_app_confines_reads_and_writes() {
    let t = Temp::new();
    // No folder, only one of the two, and an app that does not know the question.
    for (reply, starts) in [
        (serde_json::json!({"readRoots":0,"writeRoots":0}), false),
        (serde_json::json!({"readRoots":0,"writeRoots":1}), false),
        (
            serde_json::json!({"ok":false,"status":"invalidRequest"}),
            false,
        ),
        (serde_json::json!({"id":1,"ok":true,"result":{}}), false),
        (serde_json::json!({"readRoots":1,"writeRoots":1}), true),
    ] {
        let (sender, owner) = processcraft_io::local_ipc::owner_queue("session".into(), 4);
        let pipe = processcraft_io::windows_pipe::Server::start(sender).unwrap();
        let answer = reply.clone();
        let app = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while std::time::Instant::now() < deadline {
                if let Some(pending) = owner.try_recv() {
                    assert_eq!(pending.request.method, "roots");
                    return pending.reply(answer);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            false
        });
        let (ok, stdout, stderr) = mcp_start(
            &t,
            &[
                "--attach".as_ref(),
                pipe.endpoint().as_ref(),
                "--token".as_ref(),
                pipe.token().as_ref(),
                "--session".as_ref(),
                "session".as_ref(),
            ],
        );
        assert!(app.join().unwrap(), "{reply}: never asked; {stderr}");
        assert_eq!(ok, starts, "{reply}: {stderr}");
        assert_eq!(stdout.is_empty(), !starts, "{reply}: {stdout}");
        assert!(!stderr.contains(pipe.token()));
    }
    // Nobody listens at the endpoint.
    let gone = format!(r"\\.\pipe\processcraft-{}", uuid::Uuid::new_v4());
    let args = ["--attach", &gone, "--token", "t", "--session", "s"];
    let (ok, stdout, _) = mcp_start(&t, &args.map(std::ffi::OsStr::new));
    assert!(!ok && stdout.is_empty());
}
