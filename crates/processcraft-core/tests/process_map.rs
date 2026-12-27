//! M6.2 process maps: structure limits, targets, undo and checkpoints.
use processcraft_core::{
    commands::{CommandError, Envelope, Mutation, Request, Session},
    ids::CheckpointId,
    model::*,
    process_map::*,
    queries,
};

fn request(s: &mut Session, request: Request) -> Result<(), CommandError> {
    s.apply(
        Envelope {
            request_id: "test".into(),
            session_id: s.id(),
            expected_generation: None,
        },
        request,
    )
    .map(|_| ())
}
fn apply(s: &mut Session, mutations: Vec<Mutation>) -> Result<(), CommandError> {
    request(s, Request::Batch { mutations })
}
fn session() -> Session {
    Session::new(ProjectData::new("Maps".into())).unwrap()
}
fn item(id: &str, target: Option<MapTarget>) -> MapItem {
    MapItem {
        id: id.parse().unwrap(),
        name: id.into(),
        description: String::new(),
        target,
        children: vec![],
    }
}
/// A map whose core band holds `items`.
fn map(name: &str, items: Vec<MapItem>) -> ProcessMap {
    let mut map = ProcessMap::new(name.into());
    map.bands[1].items = items;
    map
}
fn create(s: &mut Session, map: ProcessMap) -> Result<(), CommandError> {
    apply(s, vec![Mutation::CreateProcessMap { map }])
}

#[test]
fn limits_and_unique_ids_are_enforced() {
    let mut s = session();
    let many = |n: usize| (0..n).map(|i| item(&format!("i{i}"), None)).collect();
    create(&mut s, map("Full", many(MAX_ITEMS))).unwrap();
    assert!(create(&mut s, map("Too many", many(MAX_ITEMS + 1))).is_err());

    let nested = |levels: usize| {
        let mut inner = item("leaf", None);
        for level in 1..levels {
            let mut outer = item(&format!("l{level}"), None);
            outer.children = vec![inner];
            inner = outer;
        }
        vec![inner]
    };
    create(&mut s, map("Deep", nested(MAX_DEPTH))).unwrap();
    assert!(create(&mut s, map("Too deep", nested(MAX_DEPTH + 1))).is_err());
    assert!(create(&mut s, map("Twice", vec![item("a", None), item("a", None)])).is_err());

    let mut repeated = map("Bands", vec![]);
    repeated.bands[0].kind = BandKind::Core;
    assert!(create(&mut s, repeated).is_err());
    let mut lost = map("Folder", vec![]);
    lost.folder = Some("nowhere".parse().unwrap());
    assert!(create(&mut s, lost).is_err());

    // A map cannot take the ID of a model or of another map.
    let document = BpmnDocument::new("Model".into(), "defs".parse().unwrap());
    let mut clash = map("Clash", vec![]);
    clash.id = document.id;
    apply(&mut s, vec![Mutation::CreateDocument { document }]).unwrap();
    assert!(create(&mut s, clash).is_err());
    let first = (*s.snapshot().project.maps[0]).clone();
    assert!(create(&mut s, first).is_err());

    let room = MAX_MAPS - s.snapshot().project.maps.len();
    let fill = |n: usize| {
        (0..n)
            .map(|i| Mutation::CreateProcessMap {
                map: map(&format!("m{i}"), vec![]),
            })
            .collect()
    };
    assert!(apply(&mut s, fill(room + 1)).is_err());
    apply(&mut s, fill(room)).unwrap();
}

#[test]
fn map_cycles_are_refused_and_missing_targets_are_reported() {
    let mut s = session();
    let c = map("C", vec![]);
    let b = map("B", vec![item("to_c", Some(MapTarget::Map(c.id)))]);
    // Two routes to the same map are fine; only a way back is not.
    let a = map(
        "A",
        vec![
            item("to_b", Some(MapTarget::Map(b.id))),
            item("also_c", Some(MapTarget::Map(c.id))),
        ],
    );
    for m in [&c, &b, &a] {
        create(&mut s, m.clone()).unwrap();
    }
    let mut back = c.clone();
    back.bands[2].items = vec![item("to_a", Some(MapTarget::Map(a.id)))];
    assert!(apply(&mut s, vec![Mutation::SetProcessMap { map: back }]).is_err());
    let mut own = c.clone();
    own.bands[0].items = vec![item("self", Some(MapTarget::Map(c.id)))];
    assert!(apply(&mut s, vec![Mutation::SetProcessMap { map: own }]).is_err());

    apply(&mut s, vec![Mutation::DeleteProcessMap { map_id: c.id }]).unwrap();
    let broken: Vec<_> = s
        .snapshot()
        .project
        .diagnostics()
        .into_iter()
        .map(|d| (d.code, d.document_id, d.element_id.unwrap().to_string()))
        .collect();
    assert_eq!(
        broken,
        [
            ("brokenMapTarget", b.id, "to_c".to_owned()),
            ("brokenMapTarget", a.id, "also_c".to_owned())
        ]
    );
    for mutation in [
        Mutation::DeleteProcessMap { map_id: c.id },
        Mutation::SetProcessMap { map: c },
    ] {
        assert!(apply(&mut s, vec![mutation]).is_err());
    }
}

#[test]
fn edits_undo_exactly_and_checkpoints_capture_and_restore_maps() {
    let mut s = session();
    let original = map("Landscape", vec![item("sell", None)]);
    create(&mut s, original.clone()).unwrap();
    let created = s.snapshot().content_id;
    let checkpoint = CheckpointId::new();
    apply(
        &mut s,
        vec![Mutation::CreateCheckpoint {
            id: checkpoint,
            name: "Before".into(),
            created_unix_ms: 1,
        }],
    )
    .unwrap();
    let mut edited = original.clone();
    edited.name = "Company landscape".into();
    edited.bands[1].items[0].name = "Win customers".into();
    apply(
        &mut s,
        vec![Mutation::SetProcessMap {
            map: edited.clone(),
        }],
    )
    .unwrap();
    assert_eq!(*s.snapshot().project.maps[0], edited);
    assert!(
        queries::compare_checkpoint(&s.snapshot().project, checkpoint)
            .unwrap()
            .maps_changed
    );
    let found = queries::process_maps(&s.snapshot().project, "COMPANY").len();
    assert_eq!(found, 1);

    apply(&mut s, vec![Mutation::RestoreCheckpoint { id: checkpoint }]).unwrap();
    assert_eq!(*s.snapshot().project.maps[0], original);
    for _ in 0..3 {
        request(&mut s, Request::Undo).unwrap();
    }
    assert_eq!(s.snapshot().content_id, created);
}

#[test]
fn a_folder_that_holds_a_map_is_not_empty() {
    let mut s = session();
    let folder = Folder {
        id: "areas".parse().unwrap(),
        name: "Areas".into(),
        parent: None,
    };
    let mut filed = map("Filed", vec![]);
    filed.folder = Some(folder.id.clone());
    let folder_id = folder.id.clone();
    apply(&mut s, vec![Mutation::CreateFolder { folder }]).unwrap();
    create(&mut s, filed).unwrap();
    assert!(apply(&mut s, vec![Mutation::DeleteFolder { folder_id }]).is_err());
}
