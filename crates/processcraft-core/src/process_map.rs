//! Process maps: the landscape above the models. A map is structured data (bands of items that
//! point at models or at other maps) with no stored geometry; `processcraft-render` lays it out.
//! Stored in `ProjectData::maps`; changed only through the process map mutations in `commands`.
use crate::{
    commands::CommandError,
    ids::{DocumentId, XmlId},
    model::ProjectData,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// Most items one map may hold, counting nested items.
pub const MAX_ITEMS: usize = 200;
/// Deepest nesting of items; an item directly in a band has depth 1.
pub const MAX_DEPTH: usize = 4;
/// Most maps one project may hold.
pub const MAX_MAPS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessMap {
    /// Shares the ID space of the models: a map and a model never have the same ID.
    pub id: DocumentId,
    pub name: String,
    #[serde(default)]
    pub folder: Option<XmlId>,
    /// At most one band per kind.
    pub bands: Vec<MapBand>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapBand {
    pub kind: BandKind,
    pub items: Vec<MapItem>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum BandKind {
    Management,
    Core,
    Support,
}
impl BandKind {
    /// Top to bottom, as a map is drawn.
    pub const ALL: [Self; 3] = [Self::Management, Self::Core, Self::Support];
    pub fn label(self) -> &'static str {
        match self {
            Self::Management => "Management processes",
            Self::Core => "Core processes",
            Self::Support => "Support processes",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapItem {
    /// Unique within its map.
    pub id: XmlId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// What the item opens. A target deleted later stays here and is reported as a problem.
    #[serde(default)]
    pub target: Option<MapTarget>,
    #[serde(default)]
    pub children: Vec<MapItem>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum MapTarget {
    Document(DocumentId),
    Map(DocumentId),
}

impl ProcessMap {
    /// A map with the three empty bands.
    pub fn new(name: String) -> Self {
        Self {
            id: DocumentId::new(),
            name,
            folder: None,
            bands: BandKind::ALL
                .map(|kind| MapBand {
                    kind,
                    items: vec![],
                })
                .into(),
        }
    }
    /// Every item in reading order.
    pub fn items(&self) -> Vec<&MapItem> {
        fn visit<'a>(items: &'a [MapItem], out: &mut Vec<&'a MapItem>) {
            for item in items {
                out.push(item);
                visit(&item.children, out);
            }
        }
        let mut out = Vec::new();
        for band in &self.bands {
            visit(&band.items, &mut out);
        }
        out
    }
    fn validate(&self) -> Result<(), String> {
        fn visit(items: &[MapItem], depth: usize, ids: &mut HashSet<XmlId>) -> Result<(), String> {
            if depth > MAX_DEPTH && !items.is_empty() {
                return Err(format!(
                    "process map items nest deeper than {MAX_DEPTH} levels"
                ));
            }
            for item in items {
                text(&item.name)?;
                text(&item.description)?;
                if !ids.insert(item.id.clone()) {
                    return Err("duplicate process map item ID".into());
                }
                if ids.len() > MAX_ITEMS {
                    return Err(format!("process map exceeds {MAX_ITEMS} items"));
                }
                visit(&item.children, depth + 1, ids)?;
            }
            Ok(())
        }
        text(&self.name)?;
        let (mut kinds, mut ids) = (HashSet::new(), HashSet::new());
        for band in &self.bands {
            if !kinds.insert(band.kind) {
                return Err("process map repeats a band".into());
            }
            visit(&band.items, 1, &mut ids)?;
        }
        Ok(())
    }
}
fn text(value: &str) -> Result<(), String> {
    if value.len() > crate::attributes::MAX_TEXT {
        return Err("process map text exceeds 16 KiB".into());
    }
    Ok(())
}

/// Structure, unique IDs across models and maps, existing folders and no map-to-map cycle.
/// Targets that no longer exist are allowed; `ProjectData::diagnostics` reports them.
pub(crate) fn validate_project(project: &ProjectData) -> Result<(), String> {
    if project.maps.len() > MAX_MAPS {
        return Err(format!("project exceeds {MAX_MAPS} process maps"));
    }
    let mut ids: HashSet<DocumentId> = project.documents.iter().map(|d| d.id).collect();
    for map in &project.maps {
        map.validate()?;
        if !ids.insert(map.id) {
            return Err("process map ID is already in use".into());
        }
        if let Some(folder) = &map.folder
            && !project.folders.iter().any(|f| f.id == *folder)
        {
            return Err("missing process map folder".into());
        }
    }
    // Remove maps that point at no remaining map until nothing changes; what is left is a cycle.
    let mut open: HashMap<DocumentId, HashSet<DocumentId>> = project
        .maps
        .iter()
        .map(|map| {
            let targets = map
                .items()
                .into_iter()
                .filter_map(|item| match item.target {
                    Some(MapTarget::Map(id)) => Some(id),
                    _ => None,
                });
            (map.id, targets.collect())
        })
        .collect();
    loop {
        let before = open.len();
        let remaining: HashSet<_> = open.keys().copied().collect();
        open.retain(|_, targets| targets.iter().any(|id| remaining.contains(id)));
        if open.is_empty() {
            return Ok(());
        }
        if open.len() == before {
            return Err("process maps point at each other in a cycle".into());
        }
    }
}

pub(crate) fn apply_set(p: &mut ProjectData, map: ProcessMap) -> Result<(), CommandError> {
    let current = find(p, map.id)?;
    *current = Arc::new(map);
    Ok(())
}
pub(crate) fn apply_delete(p: &mut ProjectData, id: DocumentId) -> Result<(), CommandError> {
    find(p, id)?;
    p.maps.retain(|map| map.id != id);
    Ok(())
}
fn find(p: &mut ProjectData, id: DocumentId) -> Result<&mut Arc<ProcessMap>, CommandError> {
    p.maps
        .iter_mut()
        .find(|map| map.id == id)
        .ok_or_else(|| CommandError::InvalidParams("process map not found".into()))
}
