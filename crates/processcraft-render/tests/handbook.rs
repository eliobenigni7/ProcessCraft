use processcraft_core::{
    attributes::{
        AttributeAssignment, AttributeDefinition, AttributeTarget, AttributeType, AttributeValue,
    },
    commands::{Envelope, Session},
    ids::{AttributeDefinitionId, CommentId, ElementKey},
    model::{BpmnDocument, Capability, Comment, ProjectData},
};
use processcraft_render::export_handbook;
use std::{collections::HashSet, sync::Arc};

fn procurement() -> ProjectData {
    let mut session = Session::new(ProjectData::new("Expenses".into())).unwrap();
    let batch =
        serde_json::from_str(include_str!("../../../tests/fixtures/commands/raci.json")).unwrap();
    session
        .apply(
            Envelope {
                request_id: "fixture".into(),
                session_id: session.id(),
                expected_generation: None,
            },
            batch,
        )
        .unwrap();
    (*session.snapshot().project).clone()
}

#[test]
fn handbook_links_tasks_and_projects_roles_attributes_and_comments() {
    let mut project = procurement();
    let source = ElementKey {
        document_id: project.documents[0].id,
        xml_id: "review".parse().unwrap(),
    };
    let definition = AttributeDefinitionId::new();
    project.attribute_definitions.push(AttributeDefinition {
        id: definition,
        name: "Cost".into(),
        description: String::new(),
        value_type: AttributeType::Currency,
        unit: Some("EUR".into()),
        options: vec![],
        dictionary_kind: None,
        applies_to: vec![AttributeTarget::Activity],
        required: false,
    });
    project.attribute_values.push(AttributeAssignment {
        source: source.clone(),
        definition,
        value: AttributeValue::Currency("42.5".into()),
    });
    project.comments.push(Comment {
        id: CommentId::new(),
        target: source,
        author: "Sam".into(),
        text: "Check <limits> & review".into(),
    });
    // XML IDs repeat across documents. Every internal URL must be unique and local.
    let mut copy = (*project.documents[0]).clone();
    copy.id = processcraft_core::DocumentId::new();
    project.documents.push(Arc::new(copy));
    let out = export_handbook(&project).unwrap();
    assert!(out.diagnostics[0].contains("author names"));
    let html = String::from_utf8(out.bytes).unwrap();
    for needle in [
        "<svg ",
        r##"href="#activity-0-0""##,
        r##"href="#activity-1-0""##,
        "Review request",
        "Procurement (R,A)",
        "Finance manager (C)",
        "42.5 EUR",
        "<b>Sam</b> Check &lt;limits&gt; &amp; review",
        "@media print",
    ] {
        assert!(html.contains(needle), "{needle}");
    }
    assert_eq!(html.matches("42.5 EUR").count(), 1);
    let mut anchors = HashSet::new();
    for attr in html.split(" id=\"").skip(1) {
        assert!(anchors.insert(attr.split('"').next().unwrap()));
    }
    for attr in html.split(" href=\"").skip(1) {
        let href = attr.split('"').next().unwrap();
        assert!(anchors.contains(href.strip_prefix('#').unwrap()), "{href}");
    }
}

#[test]
fn handbook_treats_imported_content_as_text_and_skips_preserved_source() {
    let mut project = procurement();
    project.name = "</title><script>alert(1)</script>".into();
    let doc = Arc::make_mut(&mut project.documents[0]);
    doc.processes[0].nodes[1].documentation = "<img src=x onerror=alert(1)>".into();
    doc.processes[0].nodes[1].name = Some("</svg><script>".into());
    let mut preserved = BpmnDocument::new("Original".into(), "defs".parse().unwrap());
    preserved.capability = Capability::PreservedSource {
        source_resource_id: "raw".parse().unwrap(),
    };
    project.documents.push(Arc::new(preserved));
    let out = export_handbook(&project).unwrap();
    assert!(
        out.diagnostics
            .iter()
            .any(|d| d.contains("Original") && d.contains("omitted"))
    );
    let html = String::from_utf8(out.bytes).unwrap();
    assert!(!html.contains("<script"));
    assert!(!html.contains("<img"));
    assert!(html.contains("&lt;/title&gt;&lt;script&gt;"));
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(html.contains("default-src 'none'"));
    assert_eq!(html.matches("<svg ").count(), 1);
}
