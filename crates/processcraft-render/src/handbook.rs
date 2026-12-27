//! Single-file, script-free project handbook. Only generated fragment identifiers
//! become links. Project text, including XML documentation, stays inert.
use crate::{
    Appearance, BpmnScene, HitGeometry, RenderError, TextEngine, scene::xml_escape as escape,
};
use processcraft_core::{
    attributes::{AttributeValue, RaciAttribute},
    bpmn_metadata::DocumentationSet,
    bpmn_xml::{MixedXml, XmlNode},
    ids::{ElementKey, ElementSelector},
    model::{BpmnDocument, Capability, Comment, Node, ProjectData},
    process_map::{BandKind, MapItem, MapTarget, ProcessMap},
    queries::{self, ActivityRow, RaciRow},
};
use std::{collections::HashMap, fmt::Write};

#[derive(Debug)]
pub struct ExportedHandbook {
    pub bytes: Vec<u8>,
    /// Show these notices before writing the file.
    pub diagnostics: Vec<String>,
}

struct Anchor<'a> {
    id: String,
    node: &'a Node,
}

fn check_size(html: &str) -> Result<(), RenderError> {
    if html.len() > 64 * 1024 * 1024 {
        Err(RenderError("HTML handbook exceeds the 64 MiB limit"))
    } else {
        Ok(())
    }
}

/// Render all documents from one immutable snapshot. The browser's Find and
/// Print commands work offline, even with JavaScript disabled.
pub fn export_handbook(project: &ProjectData) -> Result<ExportedHandbook, RenderError> {
    let title = escape(&project.name);
    let mut html = format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Process handbook</title>
<style>{}</style></head>
<body><header id="contents"><small>PROCESSCRAFT / PROJECT HANDBOOK</small>
<h1>{title}</h1><p>{}</p>
<nav aria-label="Contents"><ol>"#,
        include_str!("handbook.css"),
        escape(&project.description)
    );
    let maps = entry_maps(project);
    for (i, map) in maps.iter().enumerate() {
        let _ = write!(
            html,
            r##"<li><a href="#map-{i}">{}</a></li>"##,
            escape(&map.name)
        );
    }
    for (i, doc) in project.documents.iter().enumerate() {
        let _ = write!(
            html,
            r##"<li><a href="#doc-{i}">{}</a></li>"##,
            escape(&doc.name)
        );
    }
    html.push_str(r##"<li><a href="#dictionary">Dictionary</a></li></ol></nav>
<p class="tip">Select an activity in a diagram to read its details. Use your browser’s Find command to search the handbook or Print to save a PDF.</p></header><main>"##);
    let mut fonts = TextEngine::new();
    for (i, map) in maps.iter().enumerate() {
        process_map(&mut html, project, &maps, i, map, &mut fonts)?;
        check_size(&html)?;
    }
    html.push_str(
        "<p><strong>RACI</strong> · R responsible · A accountable · C consulted · I informed</p>",
    );
    let mut diagnostics = vec!["The handbook includes every document, the project dictionary, activity attributes, owner and contact details, and activity comments with author names. Review before sharing.".into()];
    let mut comments = HashMap::<&ElementKey, Vec<&Comment>>::new();
    for comment in &project.comments {
        comments.entry(&comment.target).or_default().push(comment);
    }
    for (i, doc) in project.documents.iter().enumerate() {
        let _ = write!(
            html,
            r##"<section id="doc-{i}"><h2>{}</h2><small><a href="#contents">Contents</a></small>"##,
            escape(&doc.name)
        );
        let anchors: HashMap<_, _> = queries::scopes(doc)
            .iter()
            .flat_map(|s| s.nodes)
            .filter(|n| n.kind.is_activity())
            .enumerate()
            .map(|(j, n)| {
                (
                    n.id.selector(),
                    Anchor {
                        id: format!("activity-{i}-{j}"),
                        node: n,
                    },
                )
            })
            .collect();
        if matches!(doc.capability, Capability::Editable) {
            diagrams(&mut html, doc, &anchors, &mut fonts, &mut diagnostics)?;
        } else {
            let notice = "Diagram omitted because this document contains retained extensions or preserved source. Only modeled activities are listed.";
            diagnostics.push(format!("{} — {notice}", doc.name));
            let _ = write!(html, "<p>{notice}</p>");
        }
        activities(&mut html, project, doc, i, &anchors, &comments)?;
        html.push_str("</section>");
        check_size(&html)?;
    }
    html.push_str(r#"<section id="dictionary"><h2>Dictionary</h2>"#);
    if project.dictionary_entries.is_empty() {
        html.push_str("<p>No dictionary entries.</p>");
    }
    for entry in &project.dictionary_entries {
        let _ = write!(
            html,
            "<aside><small>{:?}</small><h3>{}</h3><p>{}</p></aside>",
            entry.kind,
            escape(&entry.name),
            escape(&entry.description)
        );
        check_size(&html)?;
    }
    html.push_str(r##"</section></main><footer><a href="#contents">Back to contents</a></footer></body></html>"##);
    check_size(&html)?;
    Ok(ExportedHandbook {
        bytes: html.into_bytes(),
        diagnostics,
    })
}

/// The maps in reading order: those no other map opens come first, so the handbook starts at
/// the top of the landscape.
fn entry_maps(project: &ProjectData) -> Vec<&ProcessMap> {
    let nested: std::collections::HashSet<_> = project
        .maps
        .iter()
        .flat_map(|map| map.items())
        .filter_map(|item| match item.target {
            Some(MapTarget::Map(id)) => Some(id),
            _ => None,
        })
        .collect();
    let mut maps: Vec<_> = project.maps.iter().map(|map| &**map).collect();
    maps.sort_by_key(|map| nested.contains(&map.id));
    maps
}

/// The drawn map, whose items link to their section, and the same items as a nested list.
fn process_map(
    html: &mut String,
    project: &ProjectData,
    maps: &[&ProcessMap],
    i: usize,
    map: &ProcessMap,
    fonts: &mut TextEngine,
) -> Result<(), RenderError> {
    let section = |target: Option<MapTarget>| match target? {
        MapTarget::Document(id) => {
            let index = project.documents.iter().position(|d| d.id == id)?;
            Some(format!("doc-{index}"))
        }
        MapTarget::Map(id) => {
            let index = maps.iter().position(|m| m.id == id)?;
            Some(format!("map-{index}"))
        }
    };
    fn list(
        html: &mut String,
        items: &[MapItem],
        section: &impl Fn(Option<MapTarget>) -> Option<String>,
    ) {
        if items.is_empty() {
            return;
        }
        html.push_str("<ul>");
        for item in items {
            let name = escape(&item.name);
            let _ = match section(item.target) {
                Some(id) => write!(html, r##"<li><a href="#{id}">{name}</a>"##),
                None => write!(html, "<li>{name}"),
            };
            if !item.description.trim().is_empty() {
                let _ = write!(html, "<p>{}</p>", escape(&item.description));
            }
            list(html, &item.children, section);
            html.push_str("</li>");
        }
        html.push_str("</ul>");
    }
    let built = crate::build_map(map, Appearance::Light, fonts, "Noto Sans")?;
    let _ = write!(
        html,
        r##"<section id="map-{i}"><h2>{}</h2><small><a href="#contents">Contents</a></small><figure><figcaption>Process map</figcaption>"##,
        escape(&map.name)
    );
    built.scene.append_svg(html, &map.name, |html| {
        let targets: HashMap<ElementSelector, _> = map
            .items()
            .into_iter()
            .filter_map(|item| Some((item.id.clone().into(), (item, section(item.target)?))))
            .collect();
        for hit in &built.hits {
            if let (Some((item, id)), HitGeometry::Shape(b)) =
                (targets.get(&hit.key.xml_id), &hit.geometry)
            {
                let _ = write!(
                    html,
                    r##"<a href="#{id}"><title>Open {}</title><rect x="{}" y="{}" width="{}" height="{}"/></a>"##,
                    escape(&item.name),
                    b.x,
                    b.y,
                    b.width,
                    b.height
                );
            }
        }
    });
    html.push_str("</figure>");
    for kind in BandKind::ALL {
        if let Some(band) = map
            .bands
            .iter()
            .find(|band| band.kind == kind && !band.items.is_empty())
        {
            let _ = write!(html, "<h3>{}</h3>", kind.label());
            list(html, &band.items, &section);
        }
    }
    html.push_str("</section>");
    Ok(())
}

fn activities(
    html: &mut String,
    project: &ProjectData,
    doc: &BpmnDocument,
    i: usize,
    anchors: &HashMap<ElementSelector, Anchor<'_>>,
    comments: &HashMap<&ElementKey, Vec<&Comment>>,
) -> Result<(), RenderError> {
    for scope in queries::scopes(doc) {
        let name = if scope.name.trim().is_empty() {
            scope.id.to_string()
        } else {
            scope.name.to_owned()
        };
        let _ = write!(html, "<h3>{}</h3>", escape(&name));
        if let Some(process) = doc.processes.iter().find(|p| p.id == *scope.id) {
            documentation(html, &process.documentation);
        }
        if !scope.nodes.iter().any(|n| n.kind.is_activity()) {
            html.push_str("<p>No activities in this scope.</p>");
            continue;
        }
        let id = scope.id.selector();
        let table = queries::activity_table(project, doc.id, &id)
            .ok_or(RenderError("Activity table unavailable"))?;
        let matrix = queries::raci_matrix(project, doc.id, &id)
            .ok_or(RenderError("RACI matrix unavailable"))?;
        let roles: HashMap<_, _> = matrix.rows.iter().map(|r| (&r.key, r)).collect();
        for row in table {
            let key = &row.key;
            let Some(Anchor { id: anchor, node }) = anchors.get(&key.xml_id) else {
                return Err(RenderError("Missing activity in handbook"));
            };
            let raci = roles
                .get(key)
                .ok_or(RenderError("Missing activity role information"))?;
            let _ = write!(
                html,
                r##"<article id="{anchor}"><small>{:?} · {} · <a href="#doc-{i}">Back to document</a></small><h4>{}</h4>"##,
                node.kind,
                escape(&node.id.to_string()),
                escape(
                    node.name
                        .as_deref()
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or("Unnamed activity")
                )
            );
            activity(html, project, node, &row, raci);
            if let Some(notes) = comments.get(key) {
                html.push_str("<strong>Comments</strong>");
                for note in notes {
                    let _ = write!(
                        html,
                        "<p><b>{}</b> {}</p>",
                        escape(&note.author),
                        escape(&note.text)
                    );
                }
            }
            html.push_str("</article>");
            check_size(html)?;
        }
    }
    Ok(())
}

fn diagrams(
    html: &mut String,
    doc: &BpmnDocument,
    anchors: &HashMap<ElementSelector, Anchor<'_>>,
    fonts: &mut TextEngine,
    diagnostics: &mut Vec<String>,
) -> Result<(), RenderError> {
    for diagram in &doc.diagrams {
        let built = BpmnScene::build(
            doc,
            &diagram.id.selector(),
            Appearance::Light,
            fonts,
            "Noto Sans",
        )?;
        let title = diagram.name.as_deref().unwrap_or(&doc.name);
        let _ = write!(html, "<figure><figcaption>{}</figcaption>", escape(title));
        built.scene.append_svg(html, title, |html| {
            activity_links(html, &built, anchors);
        });
        html.push_str("</figure>");
        for message in built.diagnostics {
            diagnostics.push(format!("{} — {} — {message}", doc.name, diagram.id));
            let _ = write!(html, "<p>{}</p>", escape(&message));
        }
        check_size(html)?;
    }
    Ok(())
}

fn activity_links(
    html: &mut String,
    built: &BpmnScene,
    anchors: &HashMap<ElementSelector, Anchor<'_>>,
) {
    for hit in &built.hits {
        let (Some(Anchor { id: anchor, node }), HitGeometry::Shape(b)) =
            (anchors.get(&hit.key.xml_id), &hit.geometry)
        else {
            continue;
        };
        if hit.is_label {
            continue;
        }
        let label = node
            .name
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .map(escape)
            .unwrap_or_else(|| escape(&hit.key.xml_id.to_string()));
        let _ = write!(
            html,
            r##"<a href="#{anchor}"><title>Activity details for {label}</title><rect x="{}" y="{}" width="{}" height="{}"/></a>"##,
            b.x - built.origin.0,
            b.y - built.origin.1,
            b.width,
            b.height
        );
    }
}

fn documentation(html: &mut String, docs: &DocumentationSet) {
    fn xml_text(html: &mut String, nodes: &[XmlNode]) {
        for node in nodes {
            match node {
                XmlNode::Text { text } => html.push_str(&escape(text)),
                XmlNode::Element { element } => xml_text(html, &element.children),
                XmlNode::Comment { .. } | XmlNode::ProcessingInstruction { .. } => {}
            }
        }
    }
    match docs {
        DocumentationSet::Legacy(s) if !s.is_empty() => {
            let _ = write!(html, "<p>{}</p>", escape(s));
        }
        DocumentationSet::Legacy(_) => {}
        DocumentationSet::Structured(items) => {
            for item in items {
                html.push_str("<p>");
                match &item.content {
                    MixedXml::Text(s) => html.push_str(&escape(s)),
                    MixedXml::Structured(xml) => xml_text(html, &xml.nodes),
                }
                html.push_str("</p>");
            }
        }
    }
}

fn activity(
    html: &mut String,
    project: &ProjectData,
    node: &Node,
    row: &ActivityRow,
    raci: &RaciRow,
) {
    documentation(html, &node.documentation);
    html.push_str("<dl>");
    let mut field = |name: &str, value: &str| {
        if !value.is_empty() {
            let _ = write!(html, "<dt>{}</dt><dd>{}</dd>", escape(name), escape(value));
        }
    };
    field("Owner", &node.owner);
    field("Contact", &node.contact);
    field("Systems", &row.systems.join(", "));
    field("Documents", &row.documents.join(", "));
    let roles = raci
        .cells
        .iter()
        .map(|c| format!("{} ({})", c.name, c.letters()))
        .collect::<Vec<_>>()
        .join(" · ");
    field(
        "RACI",
        if roles.is_empty() {
            "Unassigned"
        } else {
            &roles
        },
    );
    for cell in &row.attributes {
        if RaciAttribute::from_id(cell.definition_id).is_some() {
            continue;
        }
        let mut value = match &cell.value {
            AttributeValue::Text(v)
            | AttributeValue::Url(v)
            | AttributeValue::Number(v)
            | AttributeValue::Currency(v)
            | AttributeValue::Date(v)
            | AttributeValue::Duration(v)
            | AttributeValue::Enum(v) => v.clone(),
            AttributeValue::DictionaryRefs(targets) => targets
                .iter()
                .filter_map(|t| queries::target_name(project, t))
                .collect::<Vec<_>>()
                .join(", "),
        };
        if let Some(unit) = project
            .attribute_definitions
            .iter()
            .find(|d| d.id == cell.definition_id)
            .and_then(|d| d.unit.as_deref())
        {
            let _ = write!(value, " {unit}");
        }
        field(&cell.name, &value);
    }
    html.push_str("</dl>");
}
