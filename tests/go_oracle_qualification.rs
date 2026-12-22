#![cfg(feature = "grammar-dev")]

//! Independent Go reference-parser qualification oracle (manual; requires the
//! `go` toolchain). Compares our Go subset frontend's parsed top-level
//! declaration names and byte offsets against Go's standard `go/parser`.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::frontends::go;
use code_outline::engine::tree::{GreenChild, GreenNode};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;

const GO_ORACLE: &str = r#"package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"strings"
)

func main() {
	path := os.Getenv("CODE_OUTLINE_GO_FIXTURE")
	source, err := os.ReadFile(path)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, path, source, 0)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	off := func(pos token.Pos) int { return fset.Position(pos).Offset }
	fmt.Printf("package\t%s\t%d\n", file.Name.Name, off(file.Package))
	for _, spec := range file.Imports {
		fmt.Printf("import\t%s\t%d\n", strings.Trim(spec.Path.Value, "\""), off(spec.Path.Pos()))
	}
	for _, decl := range file.Decls {
		switch node := decl.(type) {
		case *ast.FuncDecl:
			kind := "function"
			if node.Recv != nil {
				kind = "method"
			}
			fmt.Printf("%s\t%s\t%d\n", kind, node.Name.Name, off(node.Name.Pos()))
		case *ast.GenDecl:
			for _, spec := range node.Specs {
				switch item := spec.(type) {
				case *ast.TypeSpec:
					fmt.Printf("type\t%s\t%d\n", item.Name.Name, off(item.Name.Pos()))
				case *ast.ValueSpec:
					kind := "var"
					if node.Tok == token.CONST {
						kind = "const"
					}
					for _, name := range item.Names {
						fmt.Printf("%s\t%s\t%d\n", kind, name.Name, off(name.Pos()))
					}
				}
			}
		}
	}
}
"#;

fn collect_nodes(node: &Arc<GreenNode>, base: u32, out: &mut Vec<(u16, u32, u32)>) {
    out.push((node.kind, base, node.width));
    let mut offset = base;
    for child in node.children.as_slice() {
        if let GreenChild::Node { node, .. } = child {
            collect_nodes(node, offset, out);
        }
        offset += child.width();
    }
}

fn collect_go_declarations(source: &str, root: &Arc<GreenNode>) -> Vec<(String, String, usize)> {
    let tokens = go::frontend().tokenize(source).tokens;
    let mut nodes = Vec::new();
    collect_nodes(root, 0, &mut nodes);
    let mut records = Vec::new();
    for (kind, start, width) in nodes {
        let end = start + width;
        let syntax: Vec<_> = tokens
            .iter()
            .filter(|token| {
                !token.is_trivia() && token.span.start >= start && token.span.end <= end
            })
            .collect();
        match kind {
            go::PACKAGE_CLAUSE => {
                if syntax.len() >= 2 {
                    records.push((
                        "package".to_owned(),
                        syntax[1].text(source).to_owned(),
                        start as usize,
                    ));
                }
            }
            go::IMPORT_SPEC => {
                if let Some(path) = syntax.iter().find(|token| token.kind == go::TOK_STRING) {
                    records.push((
                        "import".to_owned(),
                        path.text(source).trim_matches('"').to_owned(),
                        path.span.start as usize,
                    ));
                }
            }
            go::FUNCTION_DECLARATION | go::METHOD_DECLARATION => {
                let mut index = 1usize;
                if matches!(syntax.get(index), Some(token) if token.text(source) == "(") {
                    let mut depth = 0i32;
                    while index < syntax.len() {
                        match syntax[index].text(source) {
                            "(" => depth += 1,
                            ")" => {
                                depth -= 1;
                                if depth == 0 {
                                    index += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        index += 1;
                    }
                }
                if let Some(name) = syntax.get(index) {
                    records.push((
                        if kind == go::FUNCTION_DECLARATION {
                            "function".to_owned()
                        } else {
                            "method".to_owned()
                        },
                        name.text(source).to_owned(),
                        name.span.start as usize,
                    ));
                }
            }
            go::TYPE_SPEC => {
                if let Some(name) = syntax.first() {
                    records.push((
                        "type".to_owned(),
                        name.text(source).to_owned(),
                        name.span.start as usize,
                    ));
                }
            }
            go::VAR_SPEC => {
                if let Some(name) = syntax.first() {
                    records.push((
                        "var".to_owned(),
                        name.text(source).to_owned(),
                        name.span.start as usize,
                    ));
                }
            }
            go::CONST_SPEC => {
                if let Some(name) = syntax.first() {
                    records.push((
                        "const".to_owned(),
                        name.text(source).to_owned(),
                        name.span.start as usize,
                    ));
                }
            }
            _ => {}
        }
    }
    records.sort_by(|left, right| (left.2, &left.0, &left.1).cmp(&(right.2, &right.0, &right.1)));
    records
}

#[test]
#[ignore = "requires go toolchain reference parser"]
fn go_reference_parser_declaration_oracle() {
    for fixture in [
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/real_world/go_supported.go"
        ),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/real_world/go_function_types.go"
        ),
    ] {
        let source = std::fs::read_to_string(fixture).expect("Go fixture");
        let temp_script = std::env::temp_dir().join(format!(
            "code_outline_go_oracle_{}_{}.go",
            std::process::id(),
            std::path::Path::new(fixture)
                .file_stem()
                .unwrap()
                .to_string_lossy()
        ));
        std::fs::write(&temp_script, GO_ORACLE).expect("write Go oracle script");
        let output = match Command::new("go")
            .args(["run", temp_script.to_str().unwrap()])
            .env("CODE_OUTLINE_GO_FIXTURE", fixture)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut child) => {
                child.stdin.take().expect("stdin").write_all(&[]).unwrap();
                let output = child.wait_with_output().expect("go oracle output");
                let _ = std::fs::remove_file(&temp_script);
                output
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temp_script);
                panic!("failed to launch go oracle: {error}");
            }
        };
        assert!(
            output.status.success(),
            "go oracle failed for {fixture}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let expected: Vec<(String, String, usize)> = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| {
                let mut parts = line.split('\t');
                (
                    parts.next().unwrap().to_owned(),
                    parts.next().unwrap().to_owned(),
                    parts.next().unwrap().parse().unwrap(),
                )
            })
            .collect();
        let mut expected = expected;
        expected
            .sort_by(|left, right| (left.2, &left.0, &left.1).cmp(&(right.2, &right.0, &right.1)));

        let result = parse(
            go::frontend(),
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            result.status,
            code_outline::engine::diagnostics::ParseStatus::Complete,
            "{fixture}"
        );
        result.tree.validate_lossless(&source).unwrap();
        result.tree.validate_schema(go::frontend().spec()).unwrap();
        let actual = collect_go_declarations(&source, &result.tree.root);
        assert_eq!(
            actual, expected,
            "Go declarations differ from go/parser oracle for {fixture}"
        );
    }
}
