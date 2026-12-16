use super::parse;
use crate::{ParseResult, ScopeId, SymbolKind};

fn invariants(source: &str, parsed: &ParseResult) {
    for (index, item) in parsed.declarations.iter().enumerate() {
        for range in [item.name, item.range, item.signature] {
            assert!(range.start() <= range.end());
            assert!(range.end() as usize <= source.len());
            assert!(source.is_char_boundary(range.start() as usize));
            assert!(source.is_char_boundary(range.end() as usize));
        }
        assert!(item.range.start() <= item.name.start());
        assert!(item.name.end() <= item.range.end());
        assert!(item.range.start() <= item.signature.start());
        assert!(item.signature.end() <= item.range.end());
        assert_eq!(
            item.own_scope.map(ScopeId::index),
            item.own_scope.map(|_| index as u32)
        );
        assert!(item.parent_scope.is_none_or(|scope| {
            parsed
                .declarations
                .get(scope.index() as usize)
                .is_some_and(|p| p.own_scope == Some(scope))
        }));
    }
}

#[test]
fn vue_script_blocks_remap_ranges_and_scopes() {
    let source = r#"<template><div>function Fake() {}</div></template>
<script setup lang="ts">
/** component docs */
export interface Props { title: string }
export const label = "script";
function helper(x: number): number { return x; }
</script>
<style>.x { color: red; }</style>
<script>
class Extra { run() {} }
</script>"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Interface, "Props"),
        (SymbolKind::Value, "title"),
        (SymbolKind::Value, "label"),
        (SymbolKind::Function, "helper"),
        (SymbolKind::Class, "Extra"),
        (SymbolKind::Function, "run"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
    assert!(!names.iter().any(|(_, name)| *name == "Fake"));
    let props = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Props"))
        .unwrap();
    assert_eq!(props.name.text(source), Some("Props"));
    assert!(
        props
            .documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("component docs")
    );
    assert!(
        source[props.range.start() as usize..props.range.end() as usize]
            .starts_with("export interface Props")
    );
    let extra = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Extra"))
        .unwrap();
    let run = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("run"))
        .unwrap();
    assert_eq!(run.parent_scope, extra.own_scope);
}

#[test]
fn svelte_module_and_instance_scripts() {
    let source = r#"<script context="module" lang="ts">
export type Item = { id: string };
</script>
<script>
  let count = 0;
  export function increment() { count += 1; }
</script>
<h1>{count}</h1>"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    assert!(names.contains(&(SymbolKind::Alias, "Item")), "{names:?}");
    assert!(
        names.contains(&(SymbolKind::Function, "increment")),
        "{names:?}"
    );
    let increment = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("increment"))
        .unwrap();
    assert!(
        source[increment.range.start() as usize..increment.range.end() as usize]
            .starts_with("export function increment")
    );
}

#[test]
fn component_diagnostics_map_to_original_ranges_and_tsx_lang_parses() {
    let source = r#"<template><div>{fake}</div></template>
<script setup lang="tsx">
export const View = (x: number) => <div>{x}</div>;
function broken() {
</script>
<style>.x {}</style>"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let view = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("View"))
        .unwrap();
    assert!(
        source[view.range.start() as usize..view.range.end() as usize]
            .starts_with("export const View")
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.range.start() >= source.find("<script").unwrap() as u32)
    );
}

#[test]
fn component_unclosed_script_tag_is_ignored_without_partial_template_parse() {
    let source = "<script>\nexport function Hidden() {}\n<template><div>after</div></template>";
    let parsed = parse(source);
    assert!(parsed.declarations.is_empty());
    assert!(parsed.diagnostics.is_empty());

    let source = "<template><div>function Fake() {}</div></template><script>\nexport function Visible() {}\n</script>";
    let parsed = parse(source);
    invariants(source, &parsed);
    let names = parsed
        .declarations
        .iter()
        .filter_map(|d| d.name.text(source))
        .collect::<Vec<_>>();
    assert_eq!(names, ["Visible"]);
}
