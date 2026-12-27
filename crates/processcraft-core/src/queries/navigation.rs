//! Navigation between models: what an element opens (`drill_target`) and what opens a model
//! (`inbound_links`). The single resolution used by the GUI, CLI, MCP and the diagnostics.
use super::{find_node, scopes};
use crate::{
    bpmn_model::{NodeDetails, QNameRef},
    ids::{DocumentId, ElementKey, ElementSelector, XmlId},
    model::{BpmnDocument, Node, NodeKind, ProjectData},
    process_map::MapTarget,
    reference_resolution::target_namespace,
};
use serde::{Deserialize, Serialize};

/// Where an element leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DrillTarget {
    /// A model, from a navigation link or a map item.
    Document { document_id: DocumentId },
    /// The process a call activity calls.
    Process {
        document_id: DocumentId,
        process_id: ElementSelector,
    },
    /// The subprocess's own diagram in the same model.
    Diagram { diagram_id: ElementSelector },
    /// Another process map, from a map item.
    Map { map_id: DocumentId },
    /// The element names a target that the project should contain and does not.
    Broken { reason: String },
}
/// One element with somewhere to go.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrillRow {
    pub key: ElementKey,
    pub name: String,
    pub target: DrillTarget,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InboundKind {
    NavigationLink,
    CalledElement,
    MapItem,
}
/// One element outside a model that leads to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InboundLink {
    pub kind: InboundKind,
    pub key: ElementKey,
    /// Element name, or its ID when it has none.
    pub name: String,
    /// Name of the model or map that holds the element.
    pub owner: String,
}

enum Called {
    Process(DocumentId, ElementSelector),
    /// A global task, or a callable defined outside the project.
    Opaque,
    Missing(String),
}
fn called_process(project: &ProjectData, home: &BpmnDocument, name: &QNameRef) -> Called {
    let processes = |d: &BpmnDocument| {
        d.processes
            .iter()
            .filter(|p| p.id.xml_id() == Some(&name.local))
            .map(|p| Called::Process(d.id, p.id.selector()))
            .next()
    };
    let is_task = |d: &BpmnDocument| {
        d.global_tasks
            .iter()
            .any(|t| t.id.as_ref().and_then(|id| id.xml_id()) == Some(&name.local))
    };
    // An unprefixed name (bpmn.io and Camunda files) belongs to no namespace: it can lead to the
    // one process with that ID, but a missing one is an engine key and never a problem.
    let unprefixed = name.namespace.is_empty();
    let in_scope =
        |d: &BpmnDocument| unprefixed || target_namespace(d) == Some(name.namespace.as_str());
    if in_scope(home) {
        if let Some(found) = processes(home) {
            return found;
        }
        if is_task(home) {
            return Called::Opaque;
        }
    }
    let scope: Vec<&BpmnDocument> = project
        .documents
        .iter()
        .map(|d| &**d)
        .filter(|d| in_scope(d))
        .collect();
    let mut found: Vec<_> = scope.iter().filter_map(|d| processes(d)).collect();
    match found.len() {
        1 => found.remove(0),
        _ if unprefixed || scope.is_empty() || scope.iter().any(|d| is_task(d)) => Called::Opaque,
        0 => Called::Missing(format!(
            "The called process \"{}\" is not in the project; link the call activity to a model or change its called element.",
            name.local
        )),
        n => Called::Missing(format!(
            "{n} models define the called process \"{}\"; link the call activity to the one it means.",
            name.local
        )),
    }
}
fn called_element(node: &Node) -> Option<&QNameRef> {
    match &node.details {
        Some(NodeDetails::CallActivity { called_element }) => called_element.as_ref(),
        _ => None,
    }
}

/// Why the called element of `node` leads nowhere, when it names a process this project should
/// contain. A name that belongs to another element of the same model is reported by
/// `callActivity.calledElement` instead.
pub(crate) fn unresolved_call(
    project: &ProjectData,
    document: &BpmnDocument,
    node: &Node,
) -> Option<String> {
    let name = called_element(node)?;
    match called_process(project, document, name) {
        Called::Missing(reason)
            if target_namespace(document) != Some(name.namespace.as_str())
                || super::element_identity(document, &name.local.clone().into()).is_none() =>
        {
            Some(reason)
        }
        _ => None,
    }
}

/// Whether a navigation link may start at `node`: a call activity, or a subprocess that no
/// diagram shows expanded.
pub fn can_link(document: &BpmnDocument, node: &Node) -> bool {
    node.kind == NodeKind::CallActivity
        || matches!(node.details, Some(NodeDetails::SubProcess { .. }))
            && !document
                .diagrams
                .iter()
                .flat_map(|d| &d.shapes)
                .any(|s| node.id == s.element && s.is_expanded == Some(true))
}

fn node_target(project: &ProjectData, document: &BpmnDocument, node: &Node) -> Option<DrillTarget> {
    let id = node.id.selector();
    if let Some(link) = project
        .links
        .iter()
        .find(|l| l.source.document_id == document.id && l.source.xml_id == id)
    {
        return Some(DrillTarget::Document {
            document_id: link.target,
        });
    }
    if let Some(name) = called_element(node) {
        return match called_process(project, document, name) {
            Called::Process(document_id, process_id) => Some(DrillTarget::Process {
                document_id,
                process_id,
            }),
            Called::Missing(reason) => Some(DrillTarget::Broken { reason }),
            Called::Opaque => None,
        };
    }
    matches!(node.details, Some(NodeDetails::SubProcess { .. }))
        .then(|| document.diagrams.iter().find(|d| d.plane == id))
        .flatten()
        .map(|d| DrillTarget::Diagram {
            diagram_id: d.id.selector(),
        })
}
fn map_target(project: &ProjectData, target: MapTarget) -> DrillTarget {
    match target {
        MapTarget::Document(id) if project.documents.iter().any(|d| d.id == id) => {
            DrillTarget::Document { document_id: id }
        }
        MapTarget::Map(id) if project.maps.iter().any(|m| m.id == id) => {
            DrillTarget::Map { map_id: id }
        }
        _ => DrillTarget::Broken {
            reason: "The model this item opens is no longer in the project.".into(),
        },
    }
}

/// Where the element, or the process map item, leads; `None` when it leads nowhere.
pub fn drill_target(project: &ProjectData, key: &ElementKey) -> Option<DrillTarget> {
    if let Some(document) = project.documents.iter().find(|d| d.id == key.document_id) {
        return node_target(project, document, find_node(document, &key.xml_id)?);
    }
    let map = project.maps.iter().find(|m| m.id == key.document_id)?;
    let item = map.items().into_iter().find(|i| key.xml_id == i.id)?;
    Some(map_target(project, item.target?))
}

/// Every element of a model, or item of a process map, that leads somewhere.
pub fn drill_targets(project: &ProjectData, id: DocumentId) -> Option<Vec<DrillRow>> {
    let key = |xml_id| ElementKey {
        document_id: id,
        xml_id,
    };
    if let Some(map) = project.maps.iter().find(|m| m.id == id) {
        return Some(
            map.items()
                .into_iter()
                .filter_map(|item| {
                    Some(DrillRow {
                        key: key(item.id.clone().into()),
                        name: item.name.clone(),
                        target: map_target(project, item.target?),
                    })
                })
                .collect(),
        );
    }
    let document = project.documents.iter().find(|d| d.id == id)?;
    Some(
        scopes(document)
            .into_iter()
            .flat_map(|scope| scope.nodes)
            .filter_map(|node| {
                Some(DrillRow {
                    key: key(node.id.selector()),
                    name: node.name.clone().unwrap_or_default(),
                    target: node_target(project, document, node)?,
                })
            })
            .collect(),
    )
}

/// Everything outside the model `id` that leads to it, in project order: navigation links, call
/// activities that call one of its processes, and process map items.
pub fn inbound_links(project: &ProjectData, id: DocumentId) -> Vec<InboundLink> {
    let label = |name: Option<&str>, xml_id: &ElementSelector| match name {
        Some(name) if !name.trim().is_empty() => name.to_owned(),
        _ => xml_id.to_string(),
    };
    let mut result = Vec::new();
    for document in project.documents.iter().filter(|d| d.id != id) {
        for node in scopes(document).into_iter().flat_map(|scope| scope.nodes) {
            let xml_id = node.id.selector();
            let linked = project.links.iter().any(|l| {
                l.target == id && l.source.document_id == document.id && l.source.xml_id == xml_id
            });
            let called = called_element(node).is_some_and(|name| {
                matches!(called_process(project, document, name), Called::Process(d, _) if d == id)
            });
            for kind in [
                linked.then_some(InboundKind::NavigationLink),
                called.then_some(InboundKind::CalledElement),
            ]
            .into_iter()
            .flatten()
            {
                result.push(InboundLink {
                    kind,
                    name: label(node.name.as_deref(), &xml_id),
                    owner: document.name.clone(),
                    key: ElementKey {
                        document_id: document.id,
                        xml_id: xml_id.clone(),
                    },
                });
            }
        }
    }
    for map in &project.maps {
        for item in map.items() {
            if matches!(item.target, Some(MapTarget::Document(t) | MapTarget::Map(t)) if t == id) {
                let xml_id: ElementSelector = XmlId::clone(&item.id).into();
                result.push(InboundLink {
                    kind: InboundKind::MapItem,
                    name: label(Some(&item.name), &xml_id),
                    owner: map.name.clone(),
                    key: ElementKey {
                        document_id: map.id,
                        xml_id,
                    },
                });
            }
        }
    }
    result
}
