//! `diff`: compare two project states, native or BPMN, as text or JSON. The comparison itself is
//! `processcraft_core::queries::compare_projects`; this file only loads both sides and prints.

use crate::run::{Error, error, exit, import_project, is_xml, read};
use processcraft_core::{
    ids::{DocumentId, ElementKey, ElementSelector},
    model::{Capability, ProjectData},
    queries::{
        CheckpointComparison, DiagramElementChange, ElementChange, PropertyDifference,
        compare_projects, element_name, with_positional_ids,
    },
};
use processcraft_io::{interchange, native};
use serde_json::Value;
use std::{collections::HashSet, fmt::Write, path::Path, sync::Arc};

pub fn diff(a: &Path, b: &Path, json: bool, exit_code: bool) -> Result<(), Error> {
    let (old_bytes, new_bytes) = (read(a)?, read(b)?);
    let (old, new) = if is_xml(&old_bytes) || is_xml(&new_bytes) {
        // Every import creates a new document ID, so both sides share one to be paired.
        let id = DocumentId::new();
        let name = b.file_stem().and_then(|n| n.to_str()).unwrap_or("BPMN");
        (
            bpmn_side(a, &old_bytes, name, id)?,
            bpmn_side(b, &new_bytes, name, id)?,
        )
    } else {
        (native_side(a, &old_bytes)?, native_side(b, &new_bytes)?)
    };
    let comparison = compare_projects(&old, &new)
        .ok_or_else(|| error(exit::DATA, "the projects could not be compared"))?;
    if json {
        println!("{}", serde_json::json!(comparison));
    } else {
        print!("{}", summary(&old, &new, &comparison));
    }
    if exit_code && !comparison.is_empty() {
        return Err(error(exit::DATA, "the inputs differ"));
    }
    Ok(())
}

fn native_side(path: &Path, bytes: &[u8]) -> Result<ProjectData, Error> {
    let project = native::load_bytes(bytes)
        .map_err(|e| {
            error(
                exit::DATA,
                format!("{}: invalid native project: {e}", path.display()),
            )
        })?
        .project;
    project
        .validate()
        .map_err(|e| error(exit::DATA, format!("{}: {e}", path.display())))?;
    Ok(project)
}

/// One side of a comparison that involves BPMN. A native project is exported first, so content
/// BPMN cannot carry is absent from both sides instead of reading as removed. Both sides get the
/// same document `name` and `id`, which a BPMN file does not have.
fn bpmn_side(path: &Path, bytes: &[u8], name: &str, id: DocumentId) -> Result<ProjectData, Error> {
    let exported;
    let bytes = if is_xml(bytes) {
        bytes
    } else {
        let project = native_side(path, bytes)?;
        let [document] = project.documents.as_slice() else {
            return Err(error(
                exit::USAGE,
                format!(
                    "{}: has {} documents; comparing with BPMN needs a project with exactly one",
                    path.display(),
                    project.documents.len()
                ),
            ));
        };
        exported = interchange::export_bpmn(&project, document.id, true)
            .map_err(|e| {
                error(
                    exit::DATA,
                    format!(
                        "{}: cannot be exported as BPMN: {}",
                        path.display(),
                        e.report.blocked.join("; ")
                    ),
                )
            })?
            .bytes;
        &exported
    };
    let imported = import_project(bytes, name, Some(id))
        .map_err(|e| error(e.code, format!("{}: {}", path.display(), e.message)))?;
    let mut project = (*imported.session.snapshot().project).clone();
    // The source copy kept by the import has a random ID, and reformatting it is not a change.
    let document = Arc::make_mut(&mut project.documents[0]);
    document.provenance = None;
    if let Capability::PreservedSource { source_resource_id } = &mut document.capability {
        *source_resource_id = "source".parse().expect("constant");
        project.resources[0].id = source_resource_id.clone();
    } else {
        project.resources.clear();
    }
    with_positional_ids(project).map_err(|e| error(exit::DATA, e))
}

/// Plain-text form of a comparison. Names are quoted with escapes: they come from the files, and
/// the output usually goes to a terminal.
fn summary(old: &ProjectData, new: &ProjectData, c: &CheckpointComparison) -> String {
    if c.is_empty() {
        return "No differences\n".into();
    }
    let mut out = String::new();
    let project_changes = [
        (c.project_properties_changed, "properties or folders"),
        (c.dictionary_changed, "dictionary"),
        (c.attributes_changed, "attributes"),
        (c.conventions_changed, "conventions profile"),
        (c.resources_changed, "resources"),
        (c.comments_changed, "comments"),
        (c.links_changed, "navigation links"),
        (c.maps_changed, "process maps"),
    ];
    let changed: Vec<_> = project_changes
        .iter()
        .filter_map(|(changed, name)| changed.then_some(*name))
        .collect();
    if !changed.is_empty() {
        let _ = writeln!(out, "Project changes: {}", changed.join(", "));
    }
    let name = |project: &ProjectData, id: DocumentId| {
        project
            .documents
            .iter()
            .find(|d| d.id == id)
            .map_or_else(|| id.to_string(), |d| format!("{:?}", d.name))
    };
    for id in &c.removed_documents {
        let _ = writeln!(out, "Removed document {}", name(old, *id));
    }
    for id in &c.added_documents {
        let _ = writeln!(out, "Added document {}", name(new, *id));
    }
    let changed_properties = without_membership(c);
    for document in &new.documents {
        let id = document.id;
        let mut body = String::new();
        if c.source_bytes_differ.contains(&id) {
            body.push_str("  Source bytes differ; elements of preserved source are not compared\n");
        }
        if c.changed_document_properties.contains(&id) {
            body.push_str("  Document properties changed\n");
        }
        elements(&mut body, "Added", &c.added_elements, id);
        elements(&mut body, "Removed", &c.removed_elements, id);
        elements(&mut body, "Renamed", &c.renamed_elements, id);
        elements(&mut body, "Changed", &changed_properties, id);
        let representation = |body: &mut String, title: &str, list: &[DiagramElementChange]| {
            let list: Vec<_> = list.iter().filter(|x| x.document_id == id).collect();
            if !list.is_empty() {
                let _ = writeln!(body, "  {title}:");
            }
            for item in list {
                let label = label(element_name(document, &item.element_id), &item.element_id);
                let _ = writeln!(body, "    {label}");
            }
        };
        representation(&mut body, "Moved or resized shapes", &c.moved_shapes);
        representation(&mut body, "Rerouted connections", &c.rerouted_edges);
        let diagrams = c.changed_diagrams.iter().filter(|d| d.document_id == id);
        for diagram in diagrams {
            let _ = writeln!(body, "  Changed diagram {}", id_text(&diagram.diagram_id));
        }
        if body.is_empty() && c.changed_documents.contains(&id) {
            body.push_str("  Other document content changed\n");
        }
        if !body.is_empty() {
            let _ = write!(out, "Document {}\n{body}", name(new, id));
        }
    }
    out
}

/// Property changes without the member lists of containers (`nodes`, `flows`, ...) that differ only
/// because an element was added or removed: that element is already listed.
fn without_membership(c: &CheckpointComparison) -> Vec<ElementChange> {
    let listed: HashSet<_> = c
        .added_elements
        .iter()
        .chain(&c.removed_elements)
        .map(|change| &change.key)
        .collect();
    let mut changes = c.changed_properties.clone();
    changes.retain_mut(|change| {
        let document_id = change.key.document_id;
        change.properties.retain(|property| {
            let kept = |value: &Value| -> Option<Vec<ElementSelector>> {
                let mut members = Vec::new();
                // An absent list serializes as null.
                for item in value.as_array().map(Vec::as_slice).unwrap_or_default() {
                    let id = serde_json::from_value(item.get("ref")?.clone()).ok()?;
                    let key = ElementKey {
                        document_id,
                        xml_id: id,
                    };
                    if !listed.contains(&key) {
                        members.push(key.xml_id);
                    }
                }
                Some(members)
            };
            let lists = property.before.is_array() || property.after.is_array();
            match (kept(&property.before), kept(&property.after)) {
                (Some(before), Some(after)) if lists => before != after,
                _ => true,
            }
        });
        !change.properties.is_empty()
    });
    changes
}

fn elements(out: &mut String, title: &str, changes: &[ElementChange], document: DocumentId) {
    let changes: Vec<_> = changes
        .iter()
        .filter(|change| change.key.document_id == document)
        .collect();
    if !changes.is_empty() {
        let _ = writeln!(out, "  {title}:");
    }
    for change in changes {
        let after = change.after_name.as_deref();
        let before = change.before_name.as_deref();
        let _ = if title == "Renamed" {
            writeln!(
                out,
                "    {:?} -> {:?} ({})",
                before.unwrap_or_default(),
                after.unwrap_or_default(),
                id_text(&change.key.xml_id)
            )
        } else {
            writeln!(out, "    {}", label(after.or(before), &change.key.xml_id))
        };
        for property in &change.properties {
            let PropertyDifference {
                property,
                before,
                after,
            } = property;
            let _ = writeln!(
                out,
                "      {property}: {} -> {}",
                short(before),
                short(after)
            );
        }
    }
}

fn label(name: Option<&str>, id: &ElementSelector) -> String {
    match name.filter(|name| !name.trim().is_empty()) {
        Some(name) => format!("{name:?} ({})", id_text(id)),
        None => id_text(id),
    }
}

fn id_text(id: &ElementSelector) -> String {
    if id.is_native() {
        "no XML ID".into()
    } else {
        id.to_string()
    }
}

/// One-line value; `--json` has the complete one.
fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() <= 80 {
        text
    } else {
        text.chars().take(77).chain("...".chars()).collect()
    }
}
