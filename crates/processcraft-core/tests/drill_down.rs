//! M6.2 navigation: what an element opens, what opens a model, and what is reported when a target
//! goes missing. The fixture is `tests/fixtures/commands/landscape.json`.
use processcraft_core::{
    bpmn_model::{NodeDetails, QNameRef},
    commands::{ChangeSet, CommandError, Envelope, Mutation, Request, Session},
    ids::{DocumentId, ElementKey},
    model::*,
    queries::{self, DrillTarget, InboundKind},
};

const ORDER: &str = "21111111-1111-4111-8111-111111111111";
const CREDIT: &str = "22222222-2222-4222-8222-222222222222";
const INVOICE: &str = "23333333-3333-4333-8333-333333333333";
const MAP: &str = "24444444-4444-4444-8444-444444444444";

fn doc(id: &str) -> DocumentId {
    id.parse().unwrap()
}
fn key(document: &str, element: &str) -> ElementKey {
    ElementKey {
        document_id: doc(document),
        xml_id: element.parse().unwrap(),
    }
}
fn request(s: &mut Session, request: Request) -> Result<ChangeSet, CommandError> {
    s.apply(
        Envelope {
            request_id: "test".into(),
            session_id: s.id(),
            expected_generation: None,
        },
        request,
    )
}
fn apply(s: &mut Session, mutations: Vec<Mutation>) -> Result<ChangeSet, CommandError> {
    request(s, Request::Batch { mutations })
}
fn landscape() -> Session {
    let mut s = Session::new(ProjectData::new("Landscape".into())).unwrap();
    let batch = include_str!("../../../tests/fixtures/commands/landscape.json");
    request(&mut s, serde_json::from_str(batch).unwrap()).unwrap();
    s
}
fn drill(s: &Session, document: &str, element: &str) -> Option<DrillTarget> {
    queries::drill_target(&s.snapshot().project, &key(document, element))
}
fn call(s: &mut Session, element: &str, namespace: &str, local: &str) {
    apply(
        s,
        vec![Mutation::SetNodeDetails {
            document_id: doc(ORDER),
            element_id: element.parse().unwrap(),
            details: Some(NodeDetails::CallActivity {
                called_element: Some(QNameRef {
                    namespace: namespace.into(),
                    local: local.parse().unwrap(),
                }),
            }),
        }],
    )
    .unwrap();
}
fn problems(s: &Session, code: &str) -> Vec<(DocumentId, String)> {
    s.snapshot()
        .project
        .diagnostics()
        .into_iter()
        .filter(|d| d.code == code)
        .map(|d| (d.document_id, d.element_id.unwrap().to_string()))
        .collect()
}
fn link(element: &str, target: Option<&str>) -> Mutation {
    Mutation::SetNavigationLink {
        source: key(ORDER, element),
        target: target.map(doc),
        label: String::new(),
    }
}

#[test]
fn each_kind_of_element_resolves_to_its_target() {
    let mut s = landscape();
    assert_eq!(
        drill(&s, ORDER, "credit"),
        Some(DrillTarget::Process {
            document_id: doc(CREDIT),
            process_id: "credit_check".parse().unwrap(),
        })
    );
    assert_eq!(
        drill(&s, ORDER, "invoice"),
        Some(DrillTarget::Document {
            document_id: doc(INVOICE)
        })
    );
    assert_eq!(
        drill(&s, ORDER, "pack"),
        Some(DrillTarget::Diagram {
            diagram_id: "pack_diagram".parse().unwrap()
        })
    );
    assert_eq!(
        drill(&s, MAP, "fulfil"),
        Some(DrillTarget::Document {
            document_id: doc(ORDER)
        })
    );
    // An external namespace, a plain event and an item without a target lead nowhere.
    for (document, element) in [
        (ORDER, "carrier"),
        (ORDER, "order_start"),
        (MAP, "sell"),
        (ORDER, "absent"),
    ] {
        assert_eq!(drill(&s, document, element), None, "{element}");
    }
    assert!(problems(&s, "unresolvedCalledElement").is_empty());
    assert!(problems(&s, "brokenMapTarget").is_empty());

    // The link wins over the called element.
    apply(&mut s, vec![link("credit", Some(INVOICE))]).unwrap();
    assert_eq!(
        drill(&s, ORDER, "credit"),
        Some(DrillTarget::Document {
            document_id: doc(INVOICE)
        })
    );
    let rows = queries::drill_targets(&s.snapshot().project, doc(ORDER)).unwrap();
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Check credit", "Pack goods", "Send invoice"]);
}

#[test]
fn unprefixed_called_elements_lead_to_the_only_process_with_that_id() {
    let mut s = landscape();
    call(&mut s, "carrier", "", "invoicing");
    assert_eq!(
        drill(&s, ORDER, "carrier"),
        Some(DrillTarget::Process {
            document_id: doc(INVOICE),
            process_id: "invoicing".parse().unwrap(),
        })
    );
    // An engine key that no model defines is not a problem.
    call(&mut s, "carrier", "", "carrier-service");
    assert_eq!(drill(&s, ORDER, "carrier"), None);
    assert!(problems(&s, "unresolvedCalledElement").is_empty());
}

#[test]
fn a_called_process_missing_from_a_project_namespace_is_one_problem() {
    let mut s = landscape();
    call(&mut s, "carrier", GENERATED_TARGET_NAMESPACE, "gone");
    assert!(matches!(
        drill(&s, ORDER, "carrier"),
        Some(DrillTarget::Broken { .. })
    ));
    assert_eq!(
        problems(&s, "unresolvedCalledElement"),
        [(doc(ORDER), "carrier".to_owned())]
    );
    // A name that is another element of the same model is already reported by the
    // reference check, so it is not reported twice (only an imported file can hold one).
    let mut project = (*s.snapshot().project).clone();
    let order = std::sync::Arc::make_mut(&mut project.documents[0]);
    for node in &mut order.processes[0].nodes {
        if let Some(NodeDetails::CallActivity {
            called_element: Some(name),
        }) = &mut node.details
            && name.local.to_string() == "gone"
        {
            name.local = "order_start".parse().unwrap();
        }
    }
    let all: Vec<_> = project
        .diagnostics()
        .into_iter()
        .filter(|d| d.element_id == Some("carrier".parse().unwrap()))
        .map(|d| d.code)
        .collect();
    assert_eq!(all, ["unresolvedActivityFamilyReference"]);
}

#[test]
fn links_are_limited_to_callers_replaced_not_added_and_pruned_with_their_source() {
    let mut s = landscape();
    for (element, target) in [
        ("order_start", INVOICE),
        ("absent", INVOICE),
        ("pack", MAP), // a map is not a model
    ] {
        assert!(
            apply(&mut s, vec![link(element, Some(target))]).is_err(),
            "{element}"
        );
    }
    apply(
        &mut s,
        vec![link("pack", Some(CREDIT)), link("pack", Some(INVOICE))],
    )
    .unwrap();
    let from_pack = |s: &Session| {
        s.snapshot()
            .project
            .links
            .iter()
            .filter(|l| l.source == key(ORDER, "pack"))
            .count()
    };
    assert_eq!(from_pack(&s), 1);
    apply(
        &mut s,
        vec![Mutation::Delete {
            document_id: doc(ORDER),
            element_id: "pack".parse().unwrap(),
        }],
    )
    .unwrap();
    assert_eq!(from_pack(&s), 0);
    // Its own diagram goes with it.
    assert_eq!(s.snapshot().project.documents[0].diagrams.len(), 1);
    request(&mut s, Request::Undo).unwrap();
    assert_eq!(from_pack(&s), 1);
    apply(&mut s, vec![link("pack", None)]).unwrap();
    assert_eq!(from_pack(&s), 0);
}

#[test]
fn deleting_a_model_names_its_links_and_leaves_the_rest_as_problems() {
    let mut s = landscape();
    let inbound = |s: &Session, id| {
        queries::inbound_links(&s.snapshot().project, doc(id))
            .into_iter()
            .map(|l| (l.kind, l.name, l.owner))
            .collect::<Vec<_>>()
    };
    let row = |kind, name: &str, owner: &str| (kind, name.to_owned(), owner.to_owned());
    assert_eq!(
        inbound(&s, CREDIT),
        [
            row(InboundKind::CalledElement, "Check credit", "Order to cash"),
            row(InboundKind::MapItem, "Credit check", "Company landscape"),
        ]
    );
    assert_eq!(
        inbound(&s, INVOICE),
        [
            row(InboundKind::NavigationLink, "Send invoice", "Order to cash"),
            row(InboundKind::MapItem, "Invoicing", "Company landscape"),
        ]
    );
    let delete = |id| Mutation::DeleteDocument {
        document_id: doc(id),
    };
    let changes = apply(&mut s, vec![delete(CREDIT), delete(INVOICE)]).unwrap();
    assert_eq!(
        changes.warnings,
        ["Removed the link from \"Send invoice\" in \"Order to cash\""]
    );
    assert_eq!(
        problems(&s, "unresolvedCalledElement"),
        [(doc(ORDER), "credit".to_owned())]
    );
    assert_eq!(
        problems(&s, "brokenMapTarget"),
        [
            (doc(MAP), "credit_item".to_owned()),
            (doc(MAP), "invoice_item".to_owned())
        ]
    );
    assert_eq!(drill(&s, ORDER, "invoice"), None);
}
