//! Report boundary behavior without baking the observed limitations into the suite.
use code_outline::engine::{
    budget::{ParseBudget, ParseLimits},
    events::EventBuffer,
    frontend::{Frontend, ItemParse, ParsePlan, finish_single_node, parse},
    lex::{LexedSource, LosslessToken},
    parser_support::TokenCursor,
    schema::LanguageSpec,
    session::IncrementalSession,
};
use sprig_frontend::{
    SPRIG,
    spec::{ERROR, SPEC},
};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Probe(AtomicUsize);
static PROBE: Probe = Probe(AtomicUsize::new(0));

impl Frontend for Probe {
    fn spec(&self) -> &'static LanguageSpec {
        &SPEC
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.0.fetch_add(1, Relaxed);
        SPRIG.tokenize(source)
    }

    // Use the cursor's stock error path instead of Sprig's diagnostic path.
    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let mut cursor = TokenCursor::new(source, tokens, start);
        let mut events = EventBuffer::new();
        if !cursor.consume_error_token(&mut events, budget, ERROR) {
            return Err("expected_error_token");
        }
        Ok(ItemParse {
            node: finish_single_node(&events).map_err(|_| "invalid_events")?,
            next_token: cursor.source_pos(),
            diagnostics: events.diagnostics().to_vec(),
            status: budget.status(),
        })
    }
}

fn main() {
    let plan = ParsePlan::FullSyntax;
    let limits = ParseLimits {
        max_source_bytes: 1,
        ..Default::default()
    };
    let error = parse(&PROBE, "λ", plan, limits).unwrap_err();
    println!(
        "one-shot: {error:?}, lexer calls={}",
        PROBE.0.swap(0, Relaxed)
    );
    let error = IncrementalSession::open(&PROBE, plan, "λ", limits)
        .err()
        .unwrap();
    println!(
        "session: {error:?}, lexer calls={}",
        PROBE.0.swap(0, Relaxed)
    );

    let error = parse(&PROBE, "λ", ParsePlan::Surface, ParseLimits::default()).unwrap_err();
    println!(
        "unsupported plan: {error:?}, lexer calls={}",
        PROBE.0.swap(0, Relaxed)
    );

    let tree = parse(
        &SPRIG,
        "let x = 1;",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap()
    .tree;
    println!(
        "find_field_nodes(DECLARED_NAME)={:?}",
        code_outline::engine::query::find_field_nodes(&tree, sprig_frontend::spec::DECLARED_NAME)
            .len()
    );

    let limits = ParseLimits {
        max_diagnostics: 1,
        ..Default::default()
    };
    for (name, frontend) in [("cursor", &PROBE as &dyn Frontend), ("Sprig", &SPRIG)] {
        let result = parse(frontend, "return", plan, limits).unwrap();
        println!(
            "{name}: {:?}, returned={}, stored={}, suppressed={}",
            result.status,
            result.diagnostics.len(),
            result.work.diagnostics_stored,
            result.work.diagnostics_suppressed
        );
    }
}
