use code_outline::Language;
use code_outline::unified::{Profile, UnifiedResult, analyze};

const SAMPLE: &str = r#"
export interface Service { call(input: string): number; }
export class Client implements Service {
  count = 0;
  call(input: string): number { return this.count + input.length; }
}
export function run(client: Client) { return client.call("x"); }
"#;

#[test]
fn outline_profile_preserves_rich_outline_contract() {
    let result = analyze(SAMPLE, Language::TypeScript, Profile::Outline).expect("outline");
    let UnifiedResult::Outline(parsed) = result else {
        panic!("outline result")
    };
    let expected = code_outline::parse_outline(SAMPLE, Language::TypeScript).expect("outline");
    assert_eq!(parsed, expected);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(SAMPLE) == Some("Service"))
    );
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(SAMPLE) == Some("Client"))
    );
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(SAMPLE) == Some("run"))
    );
}

#[test]
fn deep_profiles_match_fact_engine_contracts() {
    for (profile, facts_profile) in [
        (
            Profile::References,
            code_outline::analysis::Profile::References,
        ),
        (
            Profile::Operations,
            code_outline::analysis::Profile::Operations,
        ),
        (
            Profile::ControlFlow,
            code_outline::analysis::Profile::ControlFlow,
        ),
        (Profile::Full, code_outline::analysis::Profile::Full),
    ] {
        let options = code_outline::analysis::AnalysisOptions {
            profile: facts_profile,
            representation: code_outline::analysis::Representation::Direct,
        };
        let expected = code_outline::analysis::analyze(SAMPLE, options);
        let result = analyze(SAMPLE, Language::TypeScript, profile).expect("facts");
        let UnifiedResult::Facts(facts) = result else {
            panic!("facts result")
        };
        assert_eq!(facts.as_ref(), &expected);
    }
}

#[test]
fn profile_lowering_is_selective() {
    assert_eq!(Profile::Outline.lower(), None);
    assert_eq!(
        Profile::References.lower(),
        Some(code_outline::analysis::Profile::References)
    );
    assert_eq!(
        Profile::Operations.lower(),
        Some(code_outline::analysis::Profile::Operations)
    );
    assert_eq!(
        Profile::ControlFlow.lower(),
        Some(code_outline::analysis::Profile::ControlFlow)
    );
    assert_eq!(
        Profile::Full.lower(),
        Some(code_outline::analysis::Profile::Full)
    );
}
