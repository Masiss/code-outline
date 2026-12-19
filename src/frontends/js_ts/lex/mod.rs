//! Canonical JS/TS lexical engine and execution-mode adapters.

pub mod adapters;
#[cfg(feature = "analysis")]
pub mod diagnostic;
pub mod engine;
#[cfg(feature = "analysis")]
pub mod token;

#[cfg(all(test, feature = "analysis"))]
mod legacy_deep;

#[cfg(feature = "analysis")]
pub use adapters::tokenize_deep;
pub use engine::{LexDiagnostic, LexDiagnosticKind, Lexeme, LexemeKind, Scanner};
#[cfg(feature = "analysis")]
pub use token::{LexOutput, Token, TokenKind, template_interpolations};

#[cfg(all(test, feature = "analysis"))]
mod tests {
    use super::adapters::OutlineTokenSource;
    use super::legacy_deep::tokenize as legacy_deep_tokenize;
    use super::legacy_outline::Lexer as LegacyOutlineLexer;
    use super::token::TokenKind as DeepKind;
    use super::{LexemeKind, Scanner, tokenize_deep};
    use crate::lexer::TokenSource;

    fn canonical_outline_tokens(source: &str) -> Vec<(u8, usize, usize)> {
        let mut src = OutlineTokenSource::new(source);
        let mut out = Vec::new();
        loop {
            let t = src.next_token();
            let tag = match t.kind {
                crate::lexer::TokenKind::Identifier => 0,
                crate::lexer::TokenKind::Literal => 1,
                crate::lexer::TokenKind::Comment => 2,
                crate::lexer::TokenKind::DocComment => 3,
                crate::lexer::TokenKind::Punct(b) => b,
                crate::lexer::TokenKind::Compound => 4,
                crate::lexer::TokenKind::Eof => break,
            };
            out.push((tag, t.start, t.end));
        }
        out
    }

    fn legacy_outline_tokens(source: &str) -> Vec<(u8, usize, usize)> {
        let mut src = LegacyOutlineLexer::new(source);
        let mut out = Vec::new();
        loop {
            let t = src.next_token();
            let tag = match t.kind {
                crate::lexer::TokenKind::Identifier => 0,
                crate::lexer::TokenKind::Literal => 1,
                crate::lexer::TokenKind::Comment => 2,
                crate::lexer::TokenKind::DocComment => 3,
                crate::lexer::TokenKind::Punct(b) => b,
                crate::lexer::TokenKind::Compound => 4,
                crate::lexer::TokenKind::Eof => break,
            };
            out.push((tag, t.start, t.end));
        }
        out
    }

    #[test]
    fn canonical_scanner_handles_core_js_ts_lexemes() {
        let source = r#"
            // line
            /** doc */
            export const rx = /a[b/]+/gi;
            const t = `x ${a + 1} y`;
            const el = <div title="}">{value}</div>;
            class A { #p = 1; m() { return this.#p; } }
            x++ / 2;
        "#;
        let mut scanner = Scanner::new(source);
        let mut kinds = Vec::new();
        while let Some(lexeme) = scanner.next_lexeme() {
            kinds.push(lexeme.kind);
        }
        assert!(kinds.contains(&LexemeKind::Regex));
        assert!(kinds.contains(&LexemeKind::Template));
        assert!(kinds.contains(&LexemeKind::Jsx));
        assert!(kinds.contains(&LexemeKind::DocComment));
        assert!(kinds.contains(&LexemeKind::Comment));
        // x++ / 2 must tokenize as punctuation division, not regex.
        let sliced = &source[source.find("x++ / 2").unwrap()..];
        let mut div_scanner = Scanner::new(sliced);
        let mut flags = Vec::new();
        while let Some(l) = div_scanner.next_lexeme() {
            flags.push((l.kind, &sliced[l.span.start as usize..l.span.end as usize]));
        }
        assert!(flags.contains(&(LexemeKind::Punct, "/")));
        assert!(!flags.iter().any(|(k, _)| *k == LexemeKind::Regex));
    }

    #[test]
    fn lexical_aware_skip_balanced_respects_strings_comments_templates_jsx() {
        let source =
            r#"prefix { a = "}"; /* } */ b = `x ${ {y: 1} }`; c = <div>{'}'}</div>; } tail"#;
        let open = source.find('{').unwrap();
        let scanner = Scanner::new(source);
        let end = scanner.skip_balanced(open).expect("balanced");
        assert_eq!(&source[end..], " tail");
        let unclosed = Scanner::new("header { a = '}'; ");
        assert_eq!(unclosed.skip_balanced(6), None);
    }

    #[test]
    fn deep_adapter_tokenizes_clean_fixtures() {
        let source = "import { x } from \"y\";\nconst rx = /a+/g;\nconst t = `a ${x}`;\n";
        let out = tokenize_deep(source);
        let kinds: Vec<_> = out
            .tokens
            .iter()
            .filter(|t| t.kind != DeepKind::Eof)
            .map(|t| t.kind)
            .collect();
        assert!(kinds.contains(&DeepKind::Regex));
        assert!(kinds.contains(&DeepKind::Template));
    }

    #[test]
    fn optional_lex_conformance_sweep() {
        let Ok(specs) = std::env::var("PILOT_LEX_CORPUS") else {
            return;
        };
        for spec in specs.split(';').filter(|s| !s.is_empty()) {
            let (tsv, root) = spec.split_once('=').expect("tsv=root");
            let content = std::fs::read_to_string(tsv).expect("tsv");
            let mut files = 0usize;
            let mut deep_diff_files = 0usize;
            let mut deep_diff_tokens = 0usize;
            let mut deep_first = Vec::new();
            let mut outline_diff_files = 0usize;
            let mut outline_diff_tokens = 0usize;
            let mut outline_first = Vec::new();
            for line in content.lines().take_while(|l| !l.is_empty()) {
                let rel = line.split('\t').next().unwrap();
                let path = format!("{root}/{rel}");
                let Ok(src) = std::fs::read_to_string(&path) else {
                    continue;
                };
                files += 1;
                let old = legacy_deep_tokenize(&src);
                let new = tokenize_deep(&src);
                let old_seq: Vec<_> = old
                    .tokens
                    .iter()
                    .map(|t| (format!("{:?}", t.kind), t.span, t.line_break_before))
                    .collect();
                let new_seq: Vec<_> = new
                    .tokens
                    .iter()
                    .map(|t| (format!("{:?}", t.kind), t.span, t.line_break_before))
                    .collect();
                if old_seq != new_seq {
                    deep_diff_files += 1;
                    deep_diff_tokens += old_seq
                        .iter()
                        .zip(new_seq.iter())
                        .filter(|(a, b)| a != b)
                        .count()
                        + old_seq.len().abs_diff(new_seq.len());
                    if deep_first.len() < 5 {
                        let first = old_seq
                            .iter()
                            .zip(new_seq.iter())
                            .find(|(a, b)| a != b)
                            .map(|(a, b)| format!("{rel}: old={a:?} new={b:?}"));
                        deep_first.push(first.unwrap_or_else(|| format!("{rel}: length")));
                    }
                }
                let old_o = legacy_outline_tokens(&src);
                let new_o = canonical_outline_tokens(&src);
                if old_o != new_o {
                    outline_diff_files += 1;
                    outline_diff_tokens += old_o
                        .iter()
                        .zip(new_o.iter())
                        .filter(|(a, b)| a != b)
                        .count()
                        + old_o.len().abs_diff(new_o.len());
                    if outline_first.len() < 5 {
                        let first = old_o
                            .iter()
                            .zip(new_o.iter())
                            .find(|(a, b)| a != b)
                            .map(|(a, b)| format!("{rel}: old={a:?} new={b:?}"));
                        outline_first.push(first.unwrap_or_else(|| format!("{rel}: length")));
                    }
                }
            }
            println!(
                "CORPUS {tsv} files={files} deep_diff_files={deep_diff_files} deep_diff_tokens={deep_diff_tokens} outline_diff_files={outline_diff_files} outline_diff_tokens={outline_diff_tokens}"
            );
            for d in deep_first {
                println!("DEEP_DIFF {d}");
            }
            for d in outline_first {
                println!("OUTLINE_DIFF {d}");
            }
        }
    }
}

#[cfg(all(test, feature = "outline"))]
mod legacy_outline;
