//! Documentation coverage counts semantic activities once, independent of how
//! many diagrams display them. Preserved XML is never projected as an empty model.
use crate::{
    bpmn_metadata::DocumentationSet,
    bpmn_xml::{MixedXml, XmlNode},
    model::{Capability, ProjectData},
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub activities: usize,
    pub documented: usize,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub total: Coverage,
    /// Same order as project.documents. None means preserved source.
    pub models: Vec<Option<Coverage>>,
}

pub fn summary(project: &ProjectData) -> Summary {
    let mut total = Coverage::default();
    let models = project
        .documents
        .iter()
        .map(|document| {
            if matches!(document.capability, Capability::PreservedSource { .. }) {
                return None;
            }
            let mut coverage = Coverage::default();
            for scope in super::scopes(document) {
                for node in scope.nodes.iter().filter(|n| n.kind.is_activity()) {
                    coverage.activities += 1;
                    if has_documentation(&node.documentation) {
                        coverage.documented += 1;
                    }
                }
            }
            total.activities += coverage.activities;
            total.documented += coverage.documented;
            Some(coverage)
        })
        .collect();
    Summary { total, models }
}

fn has_documentation(set: &DocumentationSet) -> bool {
    fn has_text(nodes: &[XmlNode]) -> bool {
        nodes.iter().any(|node| match node {
            XmlNode::Text { text } => !text.trim().is_empty(),
            XmlNode::Element { element } => has_text(&element.children),
            XmlNode::Comment { .. } | XmlNode::ProcessingInstruction { .. } => false,
        })
    }
    match set {
        DocumentationSet::Legacy(text) => !text.trim().is_empty(),
        DocumentationSet::Structured(entries) => entries.iter().any(|entry| match &entry.content {
            MixedXml::Text(text) => !text.trim().is_empty(),
            MixedXml::Structured(xml) => has_text(&xml.nodes),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bpmn_metadata::Documentation, bpmn_xml::XmlContent};

    #[test]
    fn coverage_requires_text_in_plain_and_structured_documentation() {
        let structured = |nodes| {
            DocumentationSet::Structured(vec![Documentation {
                id: None,
                text_format: None,
                content: MixedXml::Structured(XmlContent {
                    namespaces: vec![],
                    nodes,
                }),
            }])
        };
        assert!(!has_documentation(&" \n".into()));
        assert!(has_documentation(&"Sign order".into()));
        assert!(!has_documentation(&structured(vec![
            XmlNode::Comment {
                text: "hidden".into()
            },
            XmlNode::Text { text: " ".into() },
        ])));
        assert!(has_documentation(&structured(vec![XmlNode::Text {
            text: "Review order".into()
        },])));
    }
}
