//! Bounded syntactic declaration facts derived from a validated green tree.
//! These are syntax-level facts, not a semantic binding/type/CFG engine.

use crate::engine::budget::{ParseBudget, ParseLimits, WorkCounters};
use crate::engine::frontend::{CoreParseResult, Frontend, ParsePlan};
use crate::engine::mixed::EmbeddedParse;
use crate::engine::schema::{LanguageSpec, NodeFlags};
use crate::engine::tree::{CoreTree, GreenChild, WalkItem};
use crate::span::Span;

/// Language-neutral declaration fact emitted by a frontend-owned lowering.
/// Applications adapt this to compatibility declaration views without copying
/// language knowledge into application code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeclarationFactKind {
    Function,
    Class,
    Interface,
    Enum,
    Module,
    Value,
    Alias,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclarationFact {
    pub kind: DeclarationFactKind,
    pub name: Span,
    pub range: Span,
    pub signature: Span,
    pub parent: Option<u32>,
    pub opens_scope: bool,
    pub documentation: Option<Span>,
}

/// Declaration facts plus cumulative work counters for the parse/fact budget.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclarationFacts {
    pub facts: Vec<DeclarationFact>,
    pub work: WorkCounters,
}

/// Same-request embedded parses available to language-owned lowering.
///
/// The context borrows region results already owned by a caller (for example a
/// [`crate::engine::mixed::MixedDocument`]); it performs no caching across
/// requests and only matches the exact content span, language and parse plan.
#[derive(Clone, Copy)]
pub struct DeclarationContext<'a> {
    embedded_regions: &'a [EmbeddedParse],
}

impl<'a> DeclarationContext<'a> {
    pub(crate) const fn from_embedded_regions(regions: &'a [EmbeddedParse]) -> Self {
        Self {
            embedded_regions: regions,
        }
    }

    /// Return an owned embedded parse matching the exact source span, language
    /// and parse plan with a lossless tree whose width covers that span.
    #[must_use]
    pub fn reusable_parse(
        &self,
        source_span: Span,
        language_id: &str,
        plan: ParsePlan,
    ) -> Option<&'a CoreParseResult> {
        let width = source_span.end.checked_sub(source_span.start)?;
        self.embedded_regions.iter().find_map(|embedded| {
            let region = &embedded.region;
            if region.content_span != source_span
                || !region.language_id.is_some_and(|id| id == language_id)
            {
                return None;
            }
            let result = embedded.result.as_ref()?;
            let selected = Span::new(0, width);
            (result.language_id == language_id
                && result.plan == plan
                && result.tree.root.width == width
                && result.source_map.iter().any(|segment| {
                    segment.document_span == selected && segment.original_span == source_span
                }))
            .then_some(result)
        })
    }
}

/// Language-owned lowering contract from clean Core item trees to neutral
/// declaration facts.
pub trait DeclarationLowering: Send + Sync {
    /// Lower one clean item. `leading_documentation` is the neutral pending
    /// documentation span accumulated from preceding trivia tokens (if the
    /// frontend's item-driver lowering consumes it); frontend-owned scanners
    /// may compute richer language-specific documentation instead.
    fn item_declaration_facts(
        &self,
        spec: &crate::engine::schema::LanguageSpec,
        source: &str,
        node: &crate::engine::tree::GreenNode,
        base: u32,
        leading_documentation: Option<Span>,
        budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>>;

    /// Optional context-aware variant used when the same request already owns
    /// embedded-region parse results. Default ignores the context.
    #[allow(clippy::too_many_arguments)]
    fn item_declaration_facts_with_context(
        &self,
        spec: &crate::engine::schema::LanguageSpec,
        source: &str,
        node: &crate::engine::tree::GreenNode,
        base: u32,
        leading_documentation: Option<Span>,
        budget: &mut ParseBudget,
        context: Option<&DeclarationContext<'_>>,
    ) -> Option<Vec<DeclarationFact>> {
        let _ = context;
        self.item_declaration_facts(spec, source, node, base, leading_documentation, budget)
    }

    /// Optional language-owned cross-item finalization over the complete
    /// flattened fact list (for example linking Go receiver methods to their
    /// declared receiver type or attaching C# file-scoped namespace members).
    /// Default is a no-op; language lowering keeps this knowledge instead of
    /// forcing application/relationship layers to re-recognize it.
    fn finalize_facts(
        &self,
        _spec: &crate::engine::schema::LanguageSpec,
        _source: &str,
        _facts: &mut [DeclarationFact],
    ) {
    }
}

/// Lower declaration facts from an already-materialized validated Core tree
/// without re-lexing or invoking the legacy outline parser. Returns `None` for
/// dirty/opaque trees or any top-level item whose frontend lowering requires
/// fallback.
pub fn declaration_facts_from_tree(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
) -> Option<Vec<DeclarationFact>> {
    declaration_facts_from_tree_with_work(frontend, source, tree).map(|result| result.facts)
}

/// Lower declaration facts while reporting cumulative work counters for the
/// stage budget, including nested embedded-region parses performed by lowering.
#[must_use]
pub fn declaration_facts_from_tree_with_work(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
) -> Option<DeclarationFacts> {
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let facts = declaration_facts_from_tree_with_budget(frontend, source, tree, &mut budget)?;
    Some(DeclarationFacts {
        facts,
        work: budget.counters(),
    })
}

pub(crate) fn declaration_facts_from_tree_with_budget(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
    budget: &mut ParseBudget,
) -> Option<Vec<DeclarationFact>> {
    declaration_facts_from_tree_with_budget_and_context(frontend, source, tree, budget, None)
}

pub(crate) fn declaration_facts_from_tree_with_budget_and_context(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
    budget: &mut ParseBudget,
    context: Option<&DeclarationContext<'_>>,
) -> Option<Vec<DeclarationFact>> {
    const DIRTY: NodeFlags = NodeFlags::ERROR
        .union(NodeFlags::RECOVERED)
        .union(NodeFlags::OPAQUE)
        .union(NodeFlags::PARTIAL)
        .union(NodeFlags::CONTEXT_SENSITIVE);
    let spec = frontend.spec();
    let lowering = frontend.declaration_lowering()?;
    if budget.is_halted() || tree.root.flags.intersects(DIRTY) {
        return None;
    }
    let mut out = Vec::new();
    let mut offset = 0u32;
    let mut pending_doc: Option<Span> = None;
    for child in tree.root.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.checked_add(token.width)?);
                offset = span.end;
                if token.flags.intersects(
                    crate::engine::schema::TokenFlags::ERROR
                        | crate::engine::schema::TokenFlags::OPAQUE
                        | crate::engine::schema::TokenFlags::MISSING,
                ) {
                    return None;
                }
                if !token.is_trivia() && token.width > 0 {
                    return None;
                }
                match spec.token_name(token.kind) {
                    Some("doc_comment") => {
                        let start = pending_doc.map_or(span.start, |current| current.start);
                        pending_doc = Some(Span::new(start, span.end));
                    }
                    Some("comment") => pending_doc = None,
                    _ => {}
                }
            }
            GreenChild::Node { node, .. } => {
                if node.flags.intersects(DIRTY) {
                    return None;
                }
                let facts = lowering.item_declaration_facts_with_context(
                    spec,
                    source,
                    node,
                    offset,
                    pending_doc,
                    budget,
                    context,
                )?;
                if budget.is_halted() {
                    return None;
                }
                let emitted = !facts.is_empty();
                let base = u32::try_from(out.len()).ok()?;
                for mut fact in facts {
                    if let Some(parent) = fact.parent {
                        fact.parent = Some(base.checked_add(parent)?);
                    }
                    out.push(fact);
                }
                if emitted {
                    pending_doc = None;
                }
                offset = offset.checked_add(node.width)?;
            }
        }
    }
    lowering.finalize_facts(spec, source, &mut out);
    Some(out)
}

/// Lower declarations from top-level items of a recovered tree.
///
/// Error tokens are skipped deterministically and top-level items still use the
/// frontend's normal declaration lowering (including intact declarations found
/// inside a recovered container). This is intended for recovery/diagnostic
/// evidence and never fabricates spans.
#[must_use]
pub fn declaration_facts_from_recovered_tree(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
) -> Vec<DeclarationFact> {
    declaration_facts_from_recovered_tree_with_work(frontend, source, tree).facts
}

/// Lower declarations from returned recovery evidence with cumulative
/// fact-stage work counters.
#[must_use]
pub fn declaration_facts_from_recovered_tree_with_work(
    frontend: &dyn Frontend,
    source: &str,
    tree: &CoreTree,
) -> DeclarationFacts {
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let spec = frontend.spec();
    let Some(lowering) = frontend.declaration_lowering() else {
        return DeclarationFacts {
            facts: Vec::new(),
            work: budget.counters(),
        };
    };
    let mut out = Vec::new();
    let mut offset = 0u32;
    let mut pending_doc: Option<Span> = None;
    for child in tree.root.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                if token.flags.intersects(
                    crate::engine::schema::TokenFlags::ERROR
                        | crate::engine::schema::TokenFlags::OPAQUE
                        | crate::engine::schema::TokenFlags::MISSING,
                ) {
                    pending_doc = None;
                    continue;
                }
                if !token.is_trivia() && token.width > 0 {
                    pending_doc = None;
                    continue;
                }
                match spec.token_name(token.kind) {
                    Some("doc_comment") => {
                        let start = pending_doc.map_or(span.start, |current| current.start);
                        pending_doc = Some(Span::new(start, span.end));
                    }
                    Some("comment") => pending_doc = None,
                    _ => {}
                }
            }
            GreenChild::Node { node, .. } => {
                if let Some(facts) = lowering.item_declaration_facts(
                    spec,
                    source,
                    node,
                    offset,
                    pending_doc,
                    &mut budget,
                ) {
                    let emitted = !facts.is_empty();
                    let base = u32::try_from(out.len()).ok();
                    for mut fact in facts {
                        if let Some(base) = base {
                            if let Some(parent) = fact.parent
                                && let Some(index) = base.checked_add(parent)
                            {
                                fact.parent = Some(index);
                            } else {
                                fact.parent = None;
                            }
                        }
                        out.push(fact);
                    }
                    if emitted {
                        pending_doc = None;
                    }
                }
                if budget.is_halted() {
                    break;
                }
                offset = offset.saturating_add(node.width);
            }
        }
    }
    lowering.finalize_facts(spec, source, &mut out);
    DeclarationFacts {
        facts: out,
        work: budget.counters(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyntaxFact {
    pub role: &'static str,
    pub node_kind: u16,
    pub span: Span,
    pub name: Option<String>,
    pub name_span: Option<Span>,
}

const FACT_ROLES: &[(&str, &str)] = &[
    ("function_declaration", "function"),
    ("function_definition", "function"),
    ("method_definition", "method"),
    ("class_declaration", "class"),
    ("class_definition", "class"),
    ("variable_declaration", "variable"),
    ("interface_declaration", "interface"),
    ("type_alias_declaration", "alias"),
    ("enum_declaration", "enum"),
    ("namespace_declaration", "namespace"),
    ("import_statement", "import"),
    ("import_from_statement", "import"),
    ("export_statement", "export"),
];

fn fact_role(spec: &LanguageSpec, kind: u16) -> Option<&'static str> {
    let name = spec.node_name(kind)?;
    FACT_ROLES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, role)| *role)
}

/// Collect `identifier` nodes explicitly marked with the language's `name`
/// field without descending into nested declaration nodes. This avoids
/// mistaking parameters/body identifiers for a declaration name and preserves
/// every name in multi-declarator statements such as `const a=1, b=2`.
fn name_nodes(
    spec: &LanguageSpec,
    source: &str,
    root: &crate::engine::tree::GreenNode,
    base: u32,
) -> Vec<(String, Span)> {
    let mut names = Vec::new();
    let mut stack: Vec<(&crate::engine::tree::GreenNode, u32)> = vec![(root, base)];
    while let Some((node, node_start)) = stack.pop() {
        let mut offset = node_start;
        for child in node.children.iter() {
            let start = offset;
            offset = offset.saturating_add(child.width());
            let crate::engine::tree::GreenChild::Node {
                field,
                node: child_node,
            } = child
            else {
                continue;
            };
            if spec.node_name(child_node.kind) == Some("identifier")
                && spec.field_name(*field) == Some("name")
            {
                let span = Span::new(start, start.saturating_add(child_node.width));
                if let Some(text) = source.get(span.start as usize..span.end as usize)
                    && !text.is_empty()
                {
                    names.push((text.to_owned(), span));
                }
            } else if spec.node_name(child_node.kind) != Some("identifier")
                && fact_role(spec, child_node.kind).is_none()
            {
                stack.push((child_node, start));
            }
        }
    }
    names.sort_by_key(|(_, span)| span.start);
    names
}

/// Extract deterministic source-ordered declaration facts from `tree`.
/// Names come only from children explicitly marked with the schema `name`
/// field and not from nested declarations; when a declaration has no such name
/// (for example Python imports or anonymous functions) the name stays `None`.
#[must_use]
pub fn extract_syntax_facts(spec: &LanguageSpec, source: &str, tree: &CoreTree) -> Vec<SyntaxFact> {
    let mut facts = Vec::new();
    for item in tree.walk() {
        let WalkItem::Node {
            node, span, kind, ..
        } = item
        else {
            continue;
        };
        let Some(role) = fact_role(spec, kind) else {
            continue;
        };
        let names = name_nodes(spec, source, node, span.start);
        if role == "variable" && !names.is_empty() {
            for (name, name_span) in names {
                facts.push(SyntaxFact {
                    role,
                    node_kind: kind,
                    span,
                    name: Some(name),
                    name_span: Some(name_span),
                });
            }
        } else {
            let (name, name_span) = names
                .into_iter()
                .next()
                .map_or((None, None), |(name, span)| (Some(name), Some(span)));
            facts.push(SyntaxFact {
                role,
                node_kind: kind,
                span,
                name,
                name_span,
            });
        }
    }
    facts
}
