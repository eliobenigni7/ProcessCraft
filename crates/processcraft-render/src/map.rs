//! Process map scene: a deterministic layout of a [`ProcessMap`], which stores no geometry.
//! Management processes on top, core processes as a chain of chevrons, support processes below;
//! nested items are stacked under the item that holds them.
use crate::{
    Appearance, DiagramScene, ExportOptions, ExportedDiagram, HitGeometry, HitRegion, RenderError,
    TextEngine, TextLayout, TextRequest,
    bpmn::primitives::{rounded, stroke_polyline},
};
use processcraft_core::{
    ids::ElementKey,
    model::Bounds,
    process_map::{BandKind, MapBand, MapItem, ProcessMap},
};
use tiny_skia::PathBuilder;

const MARGIN: f32 = 24.0;
const PADDING: f32 = 16.0;
const GAP: f32 = 16.0;
/// Width of an item directly in a band.
const CARD: f32 = 176.0;
/// Items beside each other before a band starts another row.
const COLUMNS: usize = 6;
/// Depth of the arrow point of a core process.
const POINT: f32 = 16.0;
const INDENT: f32 = 12.0;
/// Longest name drawn, in characters; the outline and the handbook list show names in full.
const NAME: usize = 160;

#[derive(Debug)]
pub struct MapScene {
    pub scene: DiagramScene,
    /// One region per item, keyed by map ID and item ID.
    pub hits: Vec<HitRegion>,
}

struct Style<'a> {
    fonts: &'a mut TextEngine,
    family: &'a str,
    appearance: Appearance,
}
impl Style<'_> {
    fn text(
        &mut self,
        text: &str,
        size: f32,
        width: f32,
        bold: bool,
    ) -> Result<TextLayout, RenderError> {
        let short: String;
        let text = match text.char_indices().nth(NAME) {
            Some((end, _)) => {
                short = format!("{}…", text[..end].trim_end());
                &short
            }
            None if text.trim().is_empty() => "Unnamed",
            None => text,
        };
        self.fonts.layout(TextRequest {
            family: self.family,
            bold,
            ..TextRequest::new(text, size, width)
        })
    }
    fn band(&self, kind: BandKind) -> [u8; 3] {
        match (self.appearance.is_dark(), kind) {
            (false, BandKind::Management) => [237, 242, 249],
            (false, BandKind::Core) => [255, 246, 225],
            (false, BandKind::Support) => [236, 245, 239],
            (true, BandKind::Management) => [36, 44, 56],
            (true, BandKind::Core) => [54, 47, 32],
            (true, BandKind::Support) => [34, 48, 41],
        }
    }
}

/// An item with its text laid out and its place in the column that starts at y 0.
struct Placed<'a> {
    item: &'a MapItem,
    name: TextLayout,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}
fn column<'a>(
    item: &'a MapItem,
    depth: usize,
    chevron: bool,
    y: &mut f32,
    style: &mut Style<'_>,
    out: &mut Vec<Placed<'a>>,
) -> Result<(), RenderError> {
    let top = depth == 0;
    let x = if top { 0.0 } else { INDENT * depth as f32 };
    let inset = if top && chevron { POINT + 8.0 } else { 10.0 };
    let width = CARD - x;
    // The mark of an item that opens something sits right of the name.
    let mark = if item.target.is_some() { 14.0 } else { 0.0 };
    let name = style.text(
        &item.name,
        if top { 13.0 } else { 12.0 },
        width - 2.0 * inset - mark,
        top,
    )?;
    let height = (name.height() + 12.0).max(if top { 56.0 } else { 28.0 });
    out.push(Placed {
        item,
        name,
        x,
        y: *y,
        width,
        height,
    });
    *y += height + 6.0;
    for child in &item.children {
        column(child, depth + 1, chevron, y, style, out)?;
    }
    Ok(())
}

/// Lay out and draw a map. The result depends only on the arguments.
pub fn build_map(
    map: &ProcessMap,
    appearance: Appearance,
    fonts: &mut TextEngine,
    family: &str,
) -> Result<MapScene, RenderError> {
    let style = &mut Style {
        fonts,
        family,
        appearance,
    };
    let empty = map.bands.iter().all(|band| band.items.is_empty());
    // An empty band is left out, unless the whole map is empty.
    let bands: Vec<(BandKind, &[MapItem])> = BandKind::ALL
        .into_iter()
        .map(|kind| {
            let band: Option<&MapBand> = map.bands.iter().find(|band| band.kind == kind);
            (kind, band.map_or(&[][..], |band| &band.items))
        })
        .filter(|(_, items)| empty || !items.is_empty())
        .collect();
    let columns = bands
        .iter()
        .map(|(_, items)| items.len())
        .max()
        .unwrap_or(0)
        .clamp(3, COLUMNS) as f32;
    let inner = columns * CARD + (columns - 1.0) * GAP;
    let width = inner + 2.0 * (PADDING + MARGIN);

    let title = style.text(&map.name, 18.0, inner, true)?;
    let mut y = MARGIN + title.height() + 12.0;
    struct Row<'a> {
        y: f32,
        columns: Vec<Vec<Placed<'a>>>,
    }
    struct Band<'a> {
        kind: BandKind,
        label: TextLayout,
        y: f32,
        height: f32,
        rows: Vec<Row<'a>>,
    }
    let mut placed = Vec::new();
    for (kind, items) in bands {
        let label = style.text(kind.label(), 12.0, inner, true)?;
        let top = y;
        y += PADDING / 2.0 + label.height() + 8.0;
        let mut rows = Vec::new();
        for chunk in items.chunks(COLUMNS) {
            let (mut columns, mut tallest) = (Vec::new(), 0.0_f32);
            for item in chunk {
                let (mut bottom, mut out) = (0.0, Vec::new());
                column(
                    item,
                    0,
                    kind == BandKind::Core,
                    &mut bottom,
                    style,
                    &mut out,
                )?;
                tallest = tallest.max(bottom);
                columns.push(out);
            }
            rows.push(Row { y, columns });
            y += tallest + GAP / 2.0;
        }
        if items.is_empty() {
            y += 40.0;
        }
        y += PADDING / 2.0;
        placed.push(Band {
            kind,
            label,
            y: top,
            height: y - top,
            rows,
        });
        y += GAP;
    }
    let height = y - GAP + MARGIN;

    let (paper, ink, fill) = (appearance.paper(), appearance.ink(), appearance.fill());
    // A map with very long names is taller than an artboard, like a large diagram.
    let mut scene = DiagramScene::for_diagram(width, height)?;
    scene.add_background_rect(0.0, 0.0, width, height, paper)?;
    scene.add_colored_label(title, MARGIN + PADDING, MARGIN, ink)?;
    let mut hits = Vec::new();
    for band in placed {
        let mut path = PathBuilder::new();
        rounded(&mut path, MARGIN, band.y, width - 2.0 * MARGIN, band.height);
        scene.add_path(
            path.finish().ok_or(RenderError("Invalid map band"))?,
            style.band(band.kind),
        )?;
        scene.add_colored_label(band.label, MARGIN + PADDING, band.y + PADDING / 2.0, ink)?;
        for row in band.rows {
            for (index, column) in row.columns.into_iter().enumerate() {
                let left = MARGIN + PADDING + index as f32 * (CARD + GAP);
                for (order, placed) in column.into_iter().enumerate() {
                    let chevron = order == 0 && band.kind == BandKind::Core;
                    let (x, y) = (left + placed.x, row.y + placed.y);
                    draw_item(&mut scene, &placed, x, y, chevron, fill, ink)?;
                    let xml_id = placed.item.id.clone().into();
                    hits.push(HitRegion {
                        key: ElementKey {
                            document_id: map.id,
                            xml_id: placed.item.id.clone().into(),
                        },
                        diagram_element_id: xml_id,
                        label_id: None,
                        is_label: false,
                        geometry: HitGeometry::Shape(Bounds {
                            x: x.into(),
                            y: y.into(),
                            width: placed.width.into(),
                            height: placed.height.into(),
                        }),
                    });
                }
            }
        }
    }
    Ok(MapScene { scene, hits })
}

fn draw_item(
    scene: &mut DiagramScene,
    placed: &Placed<'_>,
    x: f32,
    y: f32,
    chevron: bool,
    fill: [u8; 3],
    ink: [u8; 3],
) -> Result<(), RenderError> {
    let (w, h) = (placed.width, placed.height);
    let outline = if chevron {
        let points = [
            (x, y),
            (x + w - POINT, y),
            (x + w, y + h / 2.0),
            (x + w - POINT, y + h),
            (x, y + h),
            (x + POINT, y + h / 2.0),
        ];
        let mut path = PathBuilder::new();
        path.move_to(points[0].0, points[0].1);
        for p in &points[1..] {
            path.line_to(p.0, p.1);
        }
        path.close();
        path.finish()
    } else {
        let mut path = PathBuilder::new();
        rounded(&mut path, x, y, w, h);
        path.finish()
    }
    .ok_or(RenderError("Invalid map item"))?;
    let border = outline
        .stroke(
            &tiny_skia::Stroke {
                width: 1.25,
                line_join: tiny_skia::LineJoin::Round,
                ..Default::default()
            },
            1.0,
        )
        .ok_or(RenderError("Invalid stroke"))?;
    scene.add_path(outline, fill)?;
    scene.add_path(border, ink)?;
    let inset = if chevron { POINT + 8.0 } else { 10.0 };
    scene.add_colored_label(
        placed.name.clone(),
        x + inset,
        y + (h - placed.name.height()) / 2.0,
        ink,
    )?;
    if placed.item.target.is_some() {
        let (cx, cy) = (x + w - inset - 2.0, y + h / 2.0);
        stroke_polyline(
            scene,
            &[(cx - 4.0, cy - 4.0), (cx, cy), (cx - 4.0, cy + 4.0)],
            ink,
            0.0,
            None,
            0.0,
        )?;
    }
    Ok(())
}

/// Export a map as SVG, PNG or PDF, with the limits and notices of a diagram export.
pub fn export_map(
    map: &ProcessMap,
    options: ExportOptions,
    fonts: &mut TextEngine,
    family: &str,
) -> Result<ExportedDiagram, RenderError> {
    let built = build_map(map, options.appearance, fonts, family)?;
    crate::export::encode(built.scene, (0.0, 0.0), vec![], options)
}
