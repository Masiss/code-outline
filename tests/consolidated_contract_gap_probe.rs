#![cfg(feature = "grammar-dev")]

//! Manual diagnostic probe for observed expanded-coverage projection/session
//! contract gaps. This records behavior only; it does not change implementation.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode};

const JS_EXPANDED: &str = concat!(
    "let total = 0;\nfor (let i = 0; i < 10; i++) { total += i; if (total > 20) { break; } else { continue; } }\n",
    "let i = 0;\ndo { i++; } while (i < 3);\n",
    "switch (x) { case 1: y = 2; break; case 2: y = 3; default: y = 0; }\n",
    "function risky(x) { if (x < 0) { throw new Error(x); } return x; }\ntry { risky(1); } catch (err) { y = err; } finally { done = true; }\n",
    "const f = x => x + 1;\nconst g = x => { return x * 2; };\nconst h = () => 42;\nlet z = typeof f(1);\nlet w = void 0;\n",
    "let a = 1;\nlet b = a > 0 ? a + 1 : a - 1;\na += 2; a -= 1; a *= 3; a /= 2; a %= 2;\na++; --a;\n",
    "let empty = [];\nlet nested = [[1, 2], [3]];\nlet arrowCall = [1, 2].length;\nobj.call(a, b, obj.x[0]);\n",
);
const PY_EXPANDED: &str = concat!(
    "import os, sys as system\nimport pkg.sub.mod\nfrom pkg.sub import a, b as c\nfrom pkg import (x, y as z)\nfrom pkg import *\n",
    "x = 1\ny = 2\nx += y * 2 - 1\nz = ~x & 3 | y ^ 1 << 2\nw = -x ** 2 // 3\n",
    "def defaults(a, b = 2):\n    return a + b\nr = defaults(1, b = 3)\n",
    "d = {\"a\": 1, \"b\": x}\nempty = {}\n",
    "for item in items:\n    if item is None:\n        continue\n    if item not in items or item is not None:\n        break\n",
    "def checked(x):\n    assert x > 0, \"positive\"\n    if x == 0:\n        raise ValueError\n    raise\n",
    "with open() as handle, lock:\n    x = handle\n",
    "try:\n    risky()\nexcept ValueError as err:\n    x = err\nexcept:\n    pass\nelse:\n    x = 1\nfinally:\n    cleanup()\n",
    "vals = [x * 2 for x in items if x]\npairs = [x + y for y in items for x in vals]\n",
);

fn green_trees_equal(left: &GreenNode, right: &GreenNode) -> bool {
    let mut pending = vec![(left, right)];
    while let Some((left, right)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left.children.iter().zip(right.children.iter()) {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) if left_field == right_field => pending.push((left_node, right_node)),
                _ => return false,
            }
        }
    }
    true
}

fn check_projection(
    label: &str,
    generated_id: &str,
    procedural_id: &str,
    source: &str,
    plan: ParsePlan,
) {
    let generated = find(generated_id).expect("generated frontend");
    let procedural = find(procedural_id).expect("procedural frontend");
    let generated_result = parse(generated, source, plan, ParseLimits::default()).unwrap();
    let procedural_result = parse(procedural, source, plan, ParseLimits::default()).unwrap();
    eprintln!(
        "gap.{label} source_bytes={} generated_status={:?} generated_diagnostics={} generated_opaque={} procedural_status={:?} procedural_diagnostics={} lossless={}",
        source.len(),
        generated_result.status,
        generated_result.diagnostics.len(),
        generated_result.opaque_regions.len(),
        procedural_result.status,
        procedural_result.diagnostics.len(),
        generated_result.tree.validate_lossless(source).is_ok(),
    );
}

fn check_session(
    label: &str,
    frontend_id: &str,
    source: &str,
    edit_start: usize,
    replacement: &str,
) {
    let frontend = find(frontend_id).expect("frontend");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let fresh = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let initial_status = session.status();
    let initial_equal = green_trees_equal(&session.tree().root, &fresh.tree.root);
    let edit = Edit::new(
        edit_start as u32,
        edit_start as u32 + replacement.len() as u32,
        replacement,
    );
    let updated = session.apply_edit(edit).unwrap();
    let new_source = session.source();
    let fresh_new = parse(
        frontend,
        new_source.as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    eprintln!(
        "gap.{label} source_bytes={} initial_tree_equal={} initial_session_status={:?} fresh_status={:?} updated_status={:?} updated_diagnostics={} fresh_new_status={:?} updated_tree_equal={} fallback={:?} bytes_lexed={}",
        source.len(),
        initial_equal,
        initial_status,
        fresh.status,
        updated.status,
        updated.diagnostics.len(),
        fresh_new.status,
        green_trees_equal(&updated.tree.root, &fresh_new.tree.root),
        session.last_fallback_reason(),
        updated.work.bytes_lexed,
    );
}

#[test]
#[ignore = "manual reproducible diagnostic for expanded projection/session contract gaps"]
fn measure_consolidated_contract_gaps() {
    for plan in [ParsePlan::Outline, ParsePlan::Surface] {
        let name = if plan == ParsePlan::Outline {
            "outline"
        } else {
            "surface"
        };
        check_projection(
            &format!("expanded_js_{name}"),
            "javascript-generated",
            "javascript",
            JS_EXPANDED,
            plan,
        );
        check_projection(
            &format!("expanded_python_{name}"),
            "python-generated",
            "python",
            PY_EXPANDED,
            plan,
        );
    }
    let js_edit = JS_EXPANDED.find("() => 42").unwrap() + "() => 4".len();
    check_session(
        "expanded_js_session",
        "javascript-generated",
        JS_EXPANDED,
        js_edit,
        "3",
    );
    let py_edit = PY_EXPANDED.find("x = 1").unwrap() + "x = ".len();
    check_session(
        "expanded_python_session",
        "python-generated",
        PY_EXPANDED,
        py_edit,
        "2",
    );
}
