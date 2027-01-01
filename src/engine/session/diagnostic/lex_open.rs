//! Pre-tokenized diagnostic summary opening shared with another capability.

use super::*;

impl<'frontend> DiagnosticSession<'frontend> {
    /// Open a shared-source diagnostic session that also captures
    /// frontend-owned declaration facts during clean item parsing (consumable
    /// once via `take_declaration_facts`).
    pub fn open_shared_collecting_declarations(
        frontend: &'frontend dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, true, None)
    }

    /// Borrow captured frontend-owned declaration facts without consuming or
    /// cloning the summary state.
    #[must_use]
    pub fn declaration_facts_ref(&self) -> Option<&[DeclarationFact]> {
        let State::Summary(summary) = &self.state else {
            return None;
        };
        summary.declaration_facts.as_deref()
    }

    /// Lower declaration facts from a clean full session, or clone retained
    /// summary facts, without consuming session state.
    #[must_use]
    pub fn declaration_facts(&self) -> Option<Vec<DeclarationFact>> {
        match &self.state {
            State::Summary(summary) => summary.declaration_facts.clone(),
            State::Full(session) => session.declaration_facts(),
        }
    }

    /// Clone captured frontend-owned declaration facts without consuming the
    /// summary state, so later edits keep updating facts incrementally and can
    /// lower them again into an outline artifact cache.
    #[must_use]
    pub fn declaration_facts_snapshot(&self) -> Option<Vec<DeclarationFact>> {
        let State::Summary(summary) = &self.state else {
            return None;
        };
        summary.declaration_facts.clone()
    }

    /// Open a shared-source collecting diagnostic session using a precomputed
    /// lossless token document so another capability can borrow the same tokens.
    pub fn open_shared_collecting_declarations_with_lex(
        frontend: &'frontend dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
        lex: Arc<LexDocument>,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, true, Some(lex))
    }
}
