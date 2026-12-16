//! Unified profile facade over the shared frontend and deep analysis layer.

use crate::analysis::{
    AnalysisOptions, AnalysisResult, Profile as FactsProfile, Representation,
    analyze as analyze_facts,
};
use crate::{Language, ParseError, ParseResult, parse_outline};

/// Analysis level requested by a consumer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    Outline,
    References,
    Operations,
    ControlFlow,
    Full,
}

impl Profile {
    #[must_use]
    pub const fn lower(self) -> Option<FactsProfile> {
        match self {
            Self::Outline => None,
            Self::References => Some(FactsProfile::References),
            Self::Operations => Some(FactsProfile::Operations),
            Self::ControlFlow => Some(FactsProfile::ControlFlow),
            Self::Full => Some(FactsProfile::Full),
        }
    }
}

/// Profile-specific output preserving each contract without lossy projection.
#[derive(Clone, Debug, PartialEq)]
pub enum UnifiedResult {
    Outline(ParseResult),
    Facts(Box<AnalysisResult>),
}

/// Analyse a source unit under the requested profile.
///
/// Outline mode uses the streaming outline execution path and never enters the
/// deep analysis pipeline. Deep profiles are currently implemented for
/// JavaScript/TypeScript only.
pub fn analyze(
    source: &str,
    language: Language,
    profile: Profile,
) -> Result<UnifiedResult, ParseError> {
    match profile.lower() {
        None => Ok(UnifiedResult::Outline(parse_outline(source, language)?)),
        Some(facts_profile) => match language {
            Language::JavaScript | Language::TypeScript => {
                let options = AnalysisOptions {
                    profile: facts_profile,
                    representation: Representation::Direct,
                };
                Ok(UnifiedResult::Facts(Box::new(analyze_facts(
                    source, options,
                ))))
            }
            _ => Err(ParseError::UnsupportedLanguage(language)),
        },
    }
}
