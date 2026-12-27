//! Unit tests for analyzer parameter extraction helpers.

use super::*;
use crate::application::types::ByteRange;

struct TestDeclaration {
    name_range: ByteRange,
    range: ByteRange,
    signature_range: ByteRange,
    name: String,
}

impl DeclarationRef for TestDeclaration {
    fn name_range(&self) -> ByteRange {
        self.name_range
    }
    fn range(&self) -> ByteRange {
        self.range
    }
    fn signature_range(&self) -> ByteRange {
        self.signature_range
    }
    fn parent(&self) -> Option<u32> {
        None
    }
    fn member(&self) -> bool {
        false
    }
    fn set_parent(&mut self, _parent: Option<u32>) {}
    fn name<'a>(&'a self, _source: &'a str) -> &'a str {
        &self.name
    }
}

fn names_direct(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declaration: &TestDeclaration,
) -> Vec<(u32, u32)> {
    let mut names = Vec::new();
    parameter_names_for_declaration_into(source, language, tokens, declaration, &mut names);
    names
}

fn names_ranged(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declaration: &TestDeclaration,
    start: usize,
    end: usize,
) -> Vec<(u32, u32)> {
    let mut names = Vec::new();
    parameter_names_for_declaration_in_range_into(
        source,
        language,
        tokens,
        declaration,
        start,
        end,
        &mut names,
    );
    names
}

#[test]
fn monotonic_range_parameter_extraction_matches_binary_search() {
    let cases = [
        (
            Language::JavaScript,
            "export function add(a, b = 1) { return a + b; }\nexport function empty() {}\nconst value = add(1, 2);\nclass Box { run(x) { return x; } }\n",
        ),
        (
            Language::TypeScript,
            "export function typed(a: string, b?: number): void {}\nconst f = (x: number) => x;\n",
        ),
        (
            Language::Python,
            "def add(a, b=1):\n    return a + b\nclass Box:\n    def run(self, x):\n        return x\n",
        ),
    ];
    for (language, source) in cases {
        let parsed = crate::parse_outline(source, language).unwrap();
        let declarations: Vec<TestDeclaration> = parsed
            .declarations
            .iter()
            .filter_map(|declaration| {
                let name = declaration.name.text(source)?.to_owned();
                Some(TestDeclaration {
                    name_range: ByteRange {
                        start: declaration.name.start(),
                        end: declaration.name.end(),
                    },
                    range: ByteRange {
                        start: declaration.range.start(),
                        end: declaration.range.end(),
                    },
                    signature_range: ByteRange {
                        start: declaration.signature.start(),
                        end: declaration.signature.end(),
                    },
                    name,
                })
            })
            .collect();
        let stream = tokenize(source, language);
        let tokens = stream.view();
        let mut cursor = 0usize;
        let mut previous_start = 0u32;
        for declaration in &declarations {
            assert!(
                declaration.signature_range.start >= previous_start,
                "{language:?}"
            );
            previous_start = declaration.signature_range.start;
            while cursor < tokens.len()
                && tokens.at(cursor).end <= declaration.signature_range.start
            {
                cursor += 1;
            }
            let start = cursor;
            let mut end = start;
            while end < tokens.len() && tokens.at(end).start < declaration.signature_range.end {
                end += 1;
            }
            assert_eq!(
                names_ranged(source, language, tokens, declaration, start, end),
                names_direct(source, language, tokens, declaration),
                "{language:?} declaration {:?}",
                declaration.name
            );
        }
    }
}
