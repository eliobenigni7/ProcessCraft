use processcraft_core::{
    commands::{Envelope, Session},
    model::ProjectData,
    process_map::{BandKind, MapItem, ProcessMap},
};
use processcraft_render::{
    Appearance, ExportFormat, ExportOptions, HitGeometry, TextEngine, build_map, export_handbook,
    export_map,
};

fn landscape() -> ProjectData {
    let mut session = Session::new(ProjectData::new("Landscape".into())).unwrap();
    let batch = serde_json::from_str(include_str!(
        "../../../tests/fixtures/commands/landscape.json"
    ))
    .unwrap();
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
fn item(id: &str, name: &str, children: Vec<MapItem>) -> MapItem {
    MapItem {
        id: id.parse().unwrap(),
        name: name.into(),
        description: String::new(),
        target: None,
        children,
    }
}

#[test]
fn the_scene_is_deterministic_and_every_item_and_its_text_stay_inside() {
    let mut map = ProcessMap::new("Company".into());
    let long = "Reconcile intercompany invoices before the monthly close ".repeat(8);
    for band in &mut map.bands {
        // Two rows of items, one of them with a long name and nested items.
        band.items = (0..8)
            .map(|i| {
                let id = format!("{:?}{i}", band.kind);
                let nested = item(&format!("{id}b"), &long, vec![]);
                item(
                    &id,
                    &long,
                    vec![item(&format!("{id}a"), "Sub", vec![nested])],
                )
            })
            .collect();
    }
    let mut fonts = TextEngine::new();
    let first = build_map(&map, Appearance::Light, &mut fonts, "Noto Sans").unwrap();
    let again = build_map(&map, Appearance::Light, &mut TextEngine::new(), "Noto Sans").unwrap();
    assert_eq!(first.scene.to_svg(), again.scene.to_svg());

    let bounds: Vec<_> = first
        .hits
        .iter()
        .map(|hit| match &hit.geometry {
            HitGeometry::Shape(b) => b.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(bounds.len(), map.items().len());
    let (width, height) = (first.scene.width() as f64, first.scene.height() as f64);
    for (i, a) in bounds.iter().enumerate() {
        assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.width <= width && a.y + a.height <= height);
        for b in &bounds[..i] {
            let apart = a.x >= b.x + b.width
                || b.x >= a.x + a.width
                || a.y >= b.y + b.height
                || b.y >= a.y + a.height;
            assert!(apart, "{a:?} overlaps {b:?}");
        }
    }
    // The title and three band labels come with one label per item; each fits its item.
    let labels = first.scene.labels();
    assert_eq!(labels.len(), bounds.len() + 1 + BandKind::ALL.len());
    assert!(labels.iter().any(|l| l.layout.line_count() > 2));
    for b in &bounds {
        let inside = labels.iter().filter(|l| {
            let (x, y) = (f64::from(l.x), f64::from(l.y));
            x >= b.x
                && y >= b.y
                && x < b.x + b.width
                && y + f64::from(l.layout.height()) <= b.y + b.height
        });
        assert_eq!(inside.count(), 1, "{b:?}");
    }
}

#[test]
fn a_map_exports_in_every_format_and_an_empty_one_still_draws_its_bands() {
    let project = landscape();
    let mut fonts = TextEngine::new();
    for (format, magic) in [
        (ExportFormat::Svg, &b"<svg"[..]),
        (ExportFormat::Png, b"\x89PNG"),
        (ExportFormat::Pdf, b"%PDF"),
    ] {
        let options = ExportOptions {
            format,
            appearance: Appearance::Light,
            scale: 1.0,
            acknowledge_diagnostics: true,
        };
        let out = export_map(&project.maps[0], options, &mut fonts, "Noto Sans").unwrap();
        assert!(out.bytes.starts_with(magic), "{format:?}");
    }
    let empty = ProcessMap::new("New map".into());
    let built = build_map(&empty, Appearance::CanvasDark, &mut fonts, "Noto Sans").unwrap();
    assert_eq!(built.scene.labels().len(), 4);
    assert!(built.hits.is_empty());
}

#[test]
fn the_handbook_opens_with_the_map_and_its_items_link_to_the_models() {
    let mut project = landscape();
    let html = String::from_utf8(export_handbook(&project).unwrap().bytes).unwrap();
    let map = html.find(r#"<section id="map-0">"#).unwrap();
    assert!(map < html.find(r#"<section id="doc-0">"#).unwrap());
    assert!(html.contains(r##"<li><a href="#map-0">Company landscape</a></li>"##));
    assert!(html.contains(r##"<title>Open "##));
    // Every local link has exactly one destination.
    for link in html.split("href=\"#").skip(1) {
        let id = link.split('"').next().unwrap();
        assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
    }
    project.maps.clear();
    let html = String::from_utf8(export_handbook(&project).unwrap().bytes).unwrap();
    assert!(!html.contains("map-0"));
}
