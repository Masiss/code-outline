//! Pre-tokenized diagnostic summary opening shared with another capability.

use super::*;

impl DiagnosticSession {
    /// Open a shared-source diagnostic session that also captures
    /// frontend-owned declaration facts during clean item parsing (consumable
    /// once via `take_declaration_facts`).
    pub fn open_shared_collecting_declarations(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, true, None)
    }

    /// Open a shared-source collecting diagnostic session using a precomputed
    /// lossless token document so another capability can borrow the same tokens.
    pub fn open_shared_collecting_declarations_with_lex(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
        lex: Arc<LexDocument>,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, true, Some(lex))
    }
}
