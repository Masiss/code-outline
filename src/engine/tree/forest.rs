use super::{CoreTree, GreenChild, GreenNode};
use crate::engine::schema::LanguageSpec;
use crate::engine::schema::NodeFlags;
use crate::span::Span;
use std::sync::Arc;

/// Ambiguous parse alternatives for one source range. The forest is a sidecar
/// to the lossless primary tree so alternatives do not duplicate source yield.
#[derive(Clone, Debug)]
pub struct AmbiguityForest {
    pub span: Span,
    pub alternatives: Arc<[Arc<GreenNode>]>,
    pub selected: Option<usize>,
}

impl AmbiguityForest {
    pub fn new(span: Span, alternatives: Vec<Arc<GreenNode>>) -> Result<Self, &'static str> {
        if span.end < span.start {
            return Err("ambiguity_forest_invalid_span");
        }
        if alternatives.len() < 2 {
            return Err("ambiguity_forest_requires_multiple_alternatives");
        }
        let expected_width = span.end - span.start;
        if alternatives
            .iter()
            .any(|alternative| alternative.width != expected_width)
        {
            return Err("ambiguity_forest_alternative_width_mismatch");
        }
        Ok(Self {
            span,
            alternatives: alternatives.into(),
            selected: None,
        })
    }

    pub fn select(&mut self, alternative: usize) -> Result<Arc<GreenNode>, &'static str> {
        let selected = self
            .alternatives
            .get(alternative)
            .cloned()
            .ok_or("ambiguity_forest_selection_out_of_range")?;
        self.selected = Some(alternative);
        Ok(selected)
    }

    #[must_use]
    pub fn selected_node(&self) -> Option<&Arc<GreenNode>> {
        self.selected.and_then(|index| self.alternatives.get(index))
    }

    pub fn validate(&self, source: &str, spec: &LanguageSpec) -> Result<(), String> {
        if self.span.end < self.span.start || self.alternatives.len() < 2 {
            return Err("invalid ambiguity forest bounds/cardinality".to_owned());
        }
        if self
            .selected
            .is_some_and(|index| index >= self.alternatives.len())
        {
            return Err("ambiguity forest selection is out of range".to_owned());
        }
        let text = source
            .get(self.span.start as usize..self.span.end as usize)
            .ok_or_else(|| "ambiguity forest span is outside source/UTF-8 boundaries".to_owned())?;
        for (index, alternative) in self.alternatives.iter().enumerate() {
            if alternative.width != text.len() as u32 {
                return Err(format!("ambiguity alternative {index} has wrong width"));
            }
            let tree = CoreTree::new(Arc::clone(alternative));
            tree.validate_lossless(text)
                .map_err(|error| format!("ambiguity alternative {index}: {error}"))?;
            let schema_root = Arc::new(GreenNode::new(
                spec.root_kind,
                alternative.width,
                NodeFlags::NONE,
                vec![GreenChild::Node {
                    field: 0,
                    node: Arc::clone(alternative),
                }]
                .into_boxed_slice(),
            ));
            CoreTree::new(schema_root)
                .validate_schema(spec)
                .map_err(|error| format!("ambiguity alternative {index}: {error}"))?;
        }
        Ok(())
    }
}
