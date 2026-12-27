//! Namespace-safe reference resolution; never match a foreign QName by local part.
use crate::{
    bpmn_activity::ModelReference,
    ids::{ElementSelector, XmlId},
    model::{BpmnDocument, GENERATED_TARGET_NAMESPACE},
};
use std::collections::{HashMap, HashSet};
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReferenceResolution {
    Resolved(ElementSelector),
    MissingLocal,
    External,
    NamespaceUnknown,
}
/// Declared target namespace, or the one ProcessCraft writes for a model it created itself.
pub fn target_namespace(document: &BpmnDocument) -> Option<&str> {
    match &document.definitions {
        Some(definitions) => Some(&definitions.target_namespace),
        None => document
            .provenance
            .is_none()
            .then_some(GENERATED_TARGET_NAMESPACE),
    }
}
/// Build once for multiple lookups; caller checks the resolved element's kind and scope.
pub struct ReferenceIndex {
    selectors: HashSet<ElementSelector>,
    xml_ids: HashMap<XmlId, ElementSelector>,
    namespace: Option<String>,
}
impl ReferenceIndex {
    pub fn new(document: &BpmnDocument) -> Self {
        let identities = document.element_identities();
        Self {
            selectors: identities.iter().map(|id| id.selector()).collect(),
            xml_ids: identities
                .iter()
                .filter_map(|id| id.xml_id().map(|xml| (xml.clone(), id.selector())))
                .collect(),
            namespace: target_namespace(document).map(str::to_owned),
        }
    }
    pub fn resolve(&self, reference: &ModelReference) -> ReferenceResolution {
        match reference {
            ModelReference::Local(id) => {
                if self.selectors.contains(id) {
                    ReferenceResolution::Resolved(id.clone())
                } else {
                    ReferenceResolution::MissingLocal
                }
            }
            // An unprefixed QName with no default namespace in scope (`attachedToRef="Task_1"` in
            // bpmn.io/Camunda files) names a local element when one has that ID, as every BPMN
            // tool reads it; an unknown one stays external and is preserved verbatim.
            ModelReference::Qualified(name)
                if name.namespace.is_empty() && self.xml_ids.contains_key(&name.local) =>
            {
                ReferenceResolution::Resolved(self.xml_ids[&name.local].clone())
            }
            ModelReference::Qualified(name) => match &self.namespace {
                None => ReferenceResolution::NamespaceUnknown,
                Some(namespace) if namespace != &name.namespace => ReferenceResolution::External,
                Some(_) => self.xml_ids.get(&name.local).cloned().map_or(
                    ReferenceResolution::MissingLocal,
                    ReferenceResolution::Resolved,
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bpmn_model::QNameRef, model::DefinitionsMetadata};
    #[test]
    fn qualified_reference_never_aliases_external_or_missing_namespace() {
        let mut doc = BpmnDocument::new("d".into(), "defs".parse().unwrap());
        doc.definitions = Some(DefinitionsMetadata {
            target_namespace: "urn:local".into(),
            name: None,
            expression_language: None,
            type_language: None,
            exporter: None,
            exporter_version: None,
            imports: vec![],
            namespaces: vec![],
            foreign_attributes: vec![],
        });
        let index = ReferenceIndex::new(&doc);
        let local = ModelReference::Qualified(QNameRef {
            namespace: "urn:local".into(),
            local: "defs".parse().unwrap(),
        });
        let external = ModelReference::Qualified(QNameRef {
            namespace: "urn:external".into(),
            local: "defs".parse().unwrap(),
        });
        assert!(matches!(
            index.resolve(&local),
            ReferenceResolution::Resolved(_)
        ));
        assert_eq!(index.resolve(&external), ReferenceResolution::External);
        let unprefixed = |local: &str| {
            ModelReference::Qualified(QNameRef {
                namespace: String::new(),
                local: local.parse().unwrap(),
            })
        };
        assert!(matches!(
            index.resolve(&unprefixed("defs")),
            ReferenceResolution::Resolved(_)
        ));
        // An unknown unprefixed name is not aliased to a local element.
        assert_eq!(
            index.resolve(&unprefixed("missing")),
            ReferenceResolution::External
        );
        doc.definitions = None;
        doc.provenance = Some(crate::model::Provenance {
            source_resource_id: "source".parse().unwrap(),
            source_name: "p".into(),
        });
        assert_eq!(
            ReferenceIndex::new(&doc).resolve(&local),
            ReferenceResolution::NamespaceUnknown
        );
    }
}
