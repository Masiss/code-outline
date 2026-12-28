//! E1 model grammars, token-to-terminal mapping, deterministic corpora and
//! fault injection for the generated-vs-procedural recognition comparison.

use super::lr::{ParseTable, TableAlgorithm, build_table};
use super::runtime_token::RuntimeToken;
use super::{
    Grammar, GrammarDiagnostic, ProductionAnnotation, TerminalId, parse_grammar,
    parse_grammar_annotated,
};
use std::collections::BTreeSet;

pub const JS_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/js_subset.gr");
pub const PYTHON_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/python_subset.gr");
pub const LR1_NOT_LALR1_SOURCE: &str = include_str!("../../../grammars/lr1_not_lalr1.gr");
pub const GLR_DANGLING_ELSE_SOURCE: &str = include_str!("../../../grammars/glr_dangling_else.gr");
pub const GLR_AMBIGUOUS_EXPR_SOURCE: &str = include_str!("../../../grammars/glr_ambiguous_expr.gr");
pub const NULLABLE_DELAYED_SOURCE: &str = include_str!("../../../grammars/nullable_delayed.gr");
pub const JS_PACKAGE_SOURCE: &str = include_str!("../../../grammars/js_subset.pkg");
pub const PYTHON_PACKAGE_SOURCE: &str = include_str!("../../../grammars/python_subset.pkg");
pub const GO_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/go_subset.gr");
pub const GO_PACKAGE_SOURCE: &str = include_str!("../../../grammars/go_subset.pkg");
pub const RUST_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/rust_subset.gr");
pub const RUST_PACKAGE_SOURCE: &str = include_str!("../../../grammars/rust_subset.pkg");
pub const CSHARP_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/csharp_subset.gr");
pub const CSHARP_PACKAGE_SOURCE: &str = include_str!("../../../grammars/csharp_subset.pkg");
pub const C_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/c_subset.gr");
pub const C_PACKAGE_SOURCE: &str = include_str!("../../../grammars/c_subset.pkg");
pub const CPP_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/cpp_subset.gr");
pub const CPP_PACKAGE_SOURCE: &str = include_str!("../../../grammars/cpp_subset.pkg");
pub const JAVA_GRAMMAR_SOURCE: &str = include_str!("../../../grammars/java_subset.gr");
pub const JAVA_PACKAGE_SOURCE: &str = include_str!("../../../grammars/java_subset.pkg");

pub const INVALID_TERMINAL: TerminalId = u16::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum E1Language {
    JsSubset,
    PythonSubset,
}

impl E1Language {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::JsSubset => "js_subset",
            Self::PythonSubset => "python_subset",
        }
    }

    #[must_use]
    pub const fn grammar_source(self) -> &'static str {
        match self {
            Self::JsSubset => JS_GRAMMAR_SOURCE,
            Self::PythonSubset => PYTHON_GRAMMAR_SOURCE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GrammarBuildReport {
    pub name: &'static str,
    pub source: &'static str,
    pub grammar: Result<Grammar, Vec<GrammarDiagnostic>>,
    pub canonical: Result<ParseTable, Vec<GrammarDiagnostic>>,
    pub lalr: Result<ParseTable, Vec<GrammarDiagnostic>>,
}

pub fn build_all_grammars() -> Vec<GrammarBuildReport> {
    let sources: [(&'static str, &'static str); 6] = [
        ("js_subset", JS_GRAMMAR_SOURCE),
        ("python_subset", PYTHON_GRAMMAR_SOURCE),
        ("lr1_not_lalr1", LR1_NOT_LALR1_SOURCE),
        ("glr_dangling_else", GLR_DANGLING_ELSE_SOURCE),
        ("glr_ambiguous_expr", GLR_AMBIGUOUS_EXPR_SOURCE),
        ("nullable_delayed", NULLABLE_DELAYED_SOURCE),
    ];
    sources
        .into_iter()
        .map(|(name, source)| {
            let grammar = parse_grammar(source);
            let (canonical, lalr) = match &grammar {
                Ok(grammar) => (
                    build_table(grammar, TableAlgorithm::CanonicalLr1),
                    build_table(grammar, TableAlgorithm::Lalr1),
                ),
                Err(error) => (Err(error.clone()), Err(error.clone())),
            };
            GrammarBuildReport {
                name,
                source,
                grammar,
                canonical,
                lalr,
            }
        })
        .collect()
}

#[must_use]
pub fn grammar_sources() -> Vec<(&'static str, &'static str)> {
    vec![
        ("js_subset", JS_GRAMMAR_SOURCE),
        ("python_subset", PYTHON_GRAMMAR_SOURCE),
        ("lr1_not_lalr1", LR1_NOT_LALR1_SOURCE),
        ("glr_dangling_else", GLR_DANGLING_ELSE_SOURCE),
        ("glr_ambiguous_expr", GLR_AMBIGUOUS_EXPR_SOURCE),
        ("nullable_delayed", NULLABLE_DELAYED_SOURCE),
    ]
}

#[must_use]
pub fn model_grammar(language: E1Language) -> Grammar {
    parse_grammar(language.grammar_source()).expect("model grammar must be valid")
}

/// Parse a model grammar together with its inline production annotations.
pub fn model_grammar_annotated(
    language: E1Language,
) -> (Grammar, Vec<Option<ProductionAnnotation>>) {
    parse_grammar_annotated(language.grammar_source()).expect("model grammar must be valid")
}

/// Parse any annotated grammar source that must be valid.
pub fn parse_annotated_grammar(source: &str) -> (Grammar, Vec<Option<ProductionAnnotation>>) {
    parse_grammar_annotated(source).expect("annotated grammar must be valid")
}

#[must_use]
pub fn terminal_coverage(tokens: &[RuntimeToken]) -> BTreeSet<TerminalId> {
    tokens
        .iter()
        .filter(|token| token.terminal != INVALID_TERMINAL)
        .map(|token| token.terminal)
        .collect()
}

/// Valid JavaScript subset corpus with deterministic parameters. Covers every
/// production and scanner terminal used by the grammar.
#[must_use]
pub fn js_valid_corpus(units: usize) -> String {
    let mut source = String::new();
    let units = units.max(1);
    for index in 0..units {
        source.push_str(&format!(
            "let p{index};\nlet v{index} = {index} + 2 * 3, q{index} = 1;\nconst c{index} = true && false != null;\nvar r{index} = this;\nr{index} = (v{index} - 1) % 4 / 2;\nif (v{index} >= 0 && v{index} < 100) {{ v{index} = -v{index}; }} else {{ v{index} = !v{index}; }}\nif (c{index}) if (r{index}) v{index} = 1; else v{index} = 2;\nif (v{index} == 0 || v{index} <= 1) {{ v{index} = 3; }}\nwhile (v{index} > 0) {{ v{index} = v{index} - 1; }}\nfor (let i = 0; i < 2; i++) {{ if (i == 1) {{ break; }} else {{ continue; }} }}\nfor (var j = 0; j < 1; ) {{ v{index} = j; }}\nfor (const k = 0; ; k += 1) {{ v{index} = k; break; }}\nfor (;;) {{ break; }}\nfor (v{index} = 0; v{index} < 1; v{index} = v{index} + 1) {{ v{index} = 1; }}\ndo {{ v{index}++; }} while (v{index} < 0);\nswitch (v{index}) {{ case 0: v{index} = 1; break; case 1: v{index} = 2; break; default: v{index} = 3; }}\nfunction f{index}(a, b) {{ let arr = [a, b, \"s\"]; let empty = []; let obj = new Thing(); return arr[0] + obj.x; }}\nfunction g{index}() {{ return; }}\nfunction h{index}() {{ throw new Error(v{index}); }}\ntry {{ h{index}(); }} catch (err) {{ v{index} = err; }}\ntry {{ v{index} = 1; }} finally {{ v{index} = 2; }}\nclass K{index} extends Base {{ m(x) {{ return x || 1; }} field; }}\nclass Plain{index} {{ field; }}\nclass Empty{index} {{}}\nobj.call(v{index}, new Foo(1), arr[0], obj.y);\nconst template{index} = `value {index}`;
const interpolated = `head ${{v0}} mid ${{v0}} tail`;
const nestedTemplate = `outer ${{`inner ${{v0}}`}}`;\nconst regex{index} = /ab+c/gi;\nconst arrow{index} = x => x + 1;\nconst blockArrow{index} = x => {{ return x * 2; }};\nconst zeroArrow{index} = () => 7;\nconst zeroBlock{index} = () => {{ return 0; }};\nlet kind{index} = typeof v{index};\nlet gone{index} = void 0;\nv{index} = v{index} > 0 ? v{index} + 1 : v{index} - 1;\nv{index} += 2; v{index} -= 1; v{index} *= 3; v{index} /= 2; v{index} %= 2;\n++v{index}; --v{index}; v{index}++; v{index}--;\nimport \"side\";\nimport def{index} from \"pkg\";\nimport {{ one, two as alias }} from \"pkg\";\nimport {{}} from \"pkg\";\nimport def2{index}, {{ three }} from \"pkg\";\nimport * as ns{index} from \"pkg\";\nimport def3{index}, * as ns2{index} from \"pkg\";\nexport const ec{index} = 1;\nexport let el{index};\nexport var ev{index} = 2;\nexport function ef{index}() {{ return 1; }}\nexport async function eaf{index}() {{ return 1; }}\nexport class EK{index} {{ m() {{ return 1; }} }}\nexport default ec{index} + 1;\nexport {{ ec{index}, el{index} as out{index} }};\nexport {{}};\nexport * from \"pkg\";\nasync function af{index}() {{ return await p{index}; }}\nfor (const item{index} of items{index}) {{ v{index} = item{index}; }}\nconst obj{index} = {{}};\nconst objFull{index} = {{a: 1, \"b\": 2, 3: c{index}, d{index}, ...e{index},}};\nconst arrFull{index} = [a{index}, ...b{index},];\nconst fnExpr{index} = function (a) {{ return a; }};\nconst asyncFnExpr{index} = async function () {{ return 1; }};\nconst classExpr{index} = class extends Base {{ m() {{ return 1; }} }};\nconst classEmpty{index} = class {{}};\nconst arrowList{index} = (a, b) => a + b;\nconst arrowListBlock{index} = (a, b) => {{ return a; }};\nconst asyncArrow{index} = async (p) => await p;\nconst asyncArrowBlock{index} = async (p) => {{ return p; }};\nconst asyncIdent{index} = async x => x + 1;\nconst asyncIdentBlock{index} = async x => {{ return x; }};\nx{index} => x{index};\nx{index} => {{ return x{index}; }};\nasync x => x;\nasync x => {{ return x; }};\na{index} = b{index}; a{index} += 1; a{index} -= 1; a{index} *= 2; a{index} /= 2; a{index} %= 2;\na{index} + b{index}; a{index} - b{index}; a{index} * b{index}; a{index} / b{index}; a{index} % b{index};\na{index} && b{index} || c{index}; a{index} == b{index}; a{index} != b{index};\na{index} < b{index}; a{index} > b{index}; a{index} <= b{index}; a{index} >= b{index};\na{index} ? b{index} : c{index};\ntypeof a{index}; void a{index}; await a{index}; ++a{index}; --a{index}; -a{index}; !a{index}; a{index};\na{index}(b{index}); a{index}.b; a{index}[b{index}]; a{index}++; a{index}--;\nx{index}; 1; \"s\"; `plain`; /ab/; true; false; null; this; (a{index}); new Thing(); [a{index}, ...b{index}];\nconst objOne{index} = {{a: 1}};\nconst assigns{index} = (a{index} -= 1, b{index} *= 2, c{index} /= 2, d{index} %= 2);\nconst preInc{index} = ++a{index};\nconst preDec{index} = --a{index};\nconst callExpr{index} = a{index}(1, 2);\nconst postInc{index} = a{index}++;\nconst postDec{index} = a{index}--;\n;\n"
        ));
    }
    source
}

/// Valid Python subset corpus with deterministic parameters.
#[must_use]
pub fn python_valid_corpus(units: usize) -> String {
    let mut source = String::new();
    let units = units.max(1);
    for index in 0..units {
        source.push_str(&format!(
            "import os, sys as system\nimport pkg.sub.mod\nfrom pkg.sub import thing, other as alias\nfrom pkg import (a, b as c)\nfrom pkg import *\ntype Alias{index} = list[int]\nasync def fetch{index}(url: str, tries: int = 1) -> str:\n    async with open(url) as handle:\n        steps = 0\n        async for item in handle:\n            steps = steps + 1\n        return await handle.read(url)\nclass K{index}(Base):\n    def m(self, a, b = 2):\n        return a + b * 2\n    field = 1\nclass Plain:\n    pass\ndef h{index}():\n    return\ndef f{index}(a, b = 1):\n    x = (a - b) ** 2 % 4 // 2\n    y = ~x & 3 | 4 ^ 1 << 2\n    z = a + b @ x\n    div = x / 2\n    shift_r = x >> 1\n    attr = x.foo\n    arr = [a, b, \"s\"]\n    empty = []\n    d = {{\"a\": a, \"b\": b}}\n    empty_dict = {{}}\n    x += 1\n    x -= 1\n    x *= 2\n    x /= 2\n    x %= 3\n    x //= 2\n    x **= 2\n    x &= 3\n    x |= 1\n    x ^= 1\n    x <<= 1\n    x >>= 1\n    x @= 2\n    if x >= 0 and x < 100:\n        x = -x\n    elif x == 1 or not x:\n        pass\n    else:\n        x = arr[0]\n    if x != 1 and x <= 2:\n        pass\n    if x is None or x in arr:\n        x = arr[0]\n    if x not in arr or x is not None:\n        x = arr[0]\n    while x > 0:\n        x = x - 1\n    for item in arr:\n        if item is None:\n            continue\n        if item in arr:\n            break\n        item = item + 1\n    vals = [item * 2 for item in arr if item]\n    pairs = [item + other for other in arr for item in vals]\n    with open() as handle, lock:\n        used = handle\n    try:\n        risky()\n    except ValueError as err:\n        x = err\n    except ValueError:\n        x = 0\n    except:\n        pass\n    else:\n        x = 1\n    finally:\n        cleanup()\n    try:\n        risky()\n    except:\n        pass\n    assert x > 0\n    assert x > 0, \"positive\"\n    if x == 0:\n        raise ValueError\n    if x == 9:\n        raise\n    global g{index}, h{index}\n    nonlocal n{index}\n    yield\n    yield x\n    yield x, a\n    yield from arr\n    type = 1\n    typed = obj.type\n    typed_call = type(x)\n    sub = arr[x, a]\n    one = (x,)\n    xy = (x, a)\n    merged = {{**d, \"c\": 1}}\n    gen = (v for v in arr)\n    message = f\"head {{x}} mid {{a}} tail\"\n    nested = f\"outer {{f'inner {{x}}'}} end\"\n    formatted = f\"{{x:04d}}\"\n    total, best = 0, None\n    wait = await fetch{index}()\n    def local{index}(p: int, q: int = 2, r: int = 3) -> tuple[int, int]:\n        global g{index}\n        return p, q\n    return x\n\n@first\ndef decorated{index}():\n    return 1\n\n@first\n@second\ndef pair{index}():\n    return 1, 2\n\n@first\n@second\nclass Decorated{index}:\n    pass\n\nlam{index} = lambda a, b = 1: a + b\nempty_lam{index} = lambda: 1\n\nr{index} = f{index}(True, False)\ny = None\nz = f{index}(1, b = 2, c = 3)\nf{index}()\n"
        ));
    }
    source
}

#[must_use]
pub fn valid_corpus(language: E1Language, units: usize) -> String {
    match language {
        E1Language::JsSubset => js_valid_corpus(units),
        E1Language::PythonSubset => python_valid_corpus(units),
    }
}

/// Deterministic malformed variants for recovery comparison.
#[must_use]
pub fn malformed_corpus(language: E1Language) -> Vec<(&'static str, String)> {
    match language {
        E1Language::JsSubset => vec![
            (
                "missing_semicolon",
                "let a = 1;\nlet b = 2\nfunction f(x) { return x + 1; }\nlet c = 3;\n".to_owned(),
            ),
            (
                "broken_if_condition",
                "if (a + ) { b = 1; }\nfunction g(y) { return y; }\nlet ok = 1;\n".to_owned(),
            ),
            (
                "unknown_token",
                "let a = 1;\nlet b = @ 2;\nfunction f(x) { return x; }\n".to_owned(),
            ),
            (
                "unclosed_block",
                "function f(x) { let a = x + 1;\nlet after = 2;\n".to_owned(),
            ),
        ],
        E1Language::PythonSubset => vec![
            (
                "missing_colon",
                "def f(x)\n    return x + 1\ny = f(1)\n".to_owned(),
            ),
            ("broken_expression", "x = 1 +\ny = 2\n".to_owned()),
            ("bad_indent", "def f(x):\n    y = x\n  z = 1\n".to_owned()),
            ("unknown_token", "x = @\ny = 2\n".to_owned()),
        ],
    }
}

const JS_M5_COVERAGE_EXTRA: &str = r#"
for (const {pa} of items0) { v0 = pa; }
for (const [pfirst] of items0) { v0 = pfirst; }
const {aa0,} = obj0;
const {pa, nb: nv, db = 2, outer: {inner}, list: [v], ...prest} = obj0;
const {alias: renamed = 3, ...aliasRest} = obj0;
const {} = obj0;
const [pfirst, psecond = 1, ...ptail,] = arrFull0;
const [] = arrFull0;
function pp(a, b = 2, {c}, {d} = obj0, [e], [f] = arrFull0) { return a; }
function pr(a, ...rest) { return rest; }
const opt0 = obj0?.a?.b?.[0]?.(1);
const nullish0 = a0 ?? b0;
a0 ??= 2;
const assignArrow0 = (x) => x + 1;
let assignAsync0 = async (x) => x;
const funcExpr0 = function (x) { return x; };
const asyncFuncExpr0 = async function (x) { return x; };
const classExpr0 = class {};
class Fielded {
  plain = 1;
  declared;
  static label = 'x';
  static declaredStatic;
  async exec(a) { return a; }
  static async load(a) { return a; }
  plainMethod(a) { return a; }
  static make(a) { return a; }
  get value() { return 1; }
  set value(v) { return v; }
  static get version() { return 1; }
  static set version(v) { return v; }
  #priv = 1;
  #method() { return 1; }
}
const objComputed = { [key0]: 1 };
try { x0(); } catch { y0(); }
try { x0(); } catch (e) { y0(e); } finally { z0(); }
"#;

const PYTHON_M5_COVERAGE_EXTRA: &str = r#"
match arr:
    case []:
        pass
    case [only]:
        pass
    case [first, *rest,]:
        pass
    case {}:
        pass
    case {"k": kv}:
        pass
    case "text":
        pass
    case {"s": sv, 2: nv, key: kv, **extra,}:
        pass
    case 1 | 2:
        pass
    case match:
        pass
    case case:
        pass
    case type:
        pass
    case True | False | None:
        pass
    case (value):
        pass
    case _:
        pass
match point:
    case Point(x, y):
        pass
    case Point(x=x, y=[first, *rest]):
        pass
    case model.Event(name=label, payload={"id": event_id}):
        pass
    case Box(inner=Point(x, y)):
        pass
    case Pair(first, second,):
        pass
    case Result(value=1 | 2):
        pass
    case Point():
        pass
if (n := len(arr)) > 0:
    print(n := 1)
    vals = [(w := 1), w]
    vals2 = [q := 1, q]
if enabled: pass
class Inline: pass
def inline(): return 1
ann0: int
ann1: int = 1
obj0.attr = 1
obj0.sub[0] = 2
obj0.attr += 1
(pfirst, psecond) = pair0
[pfirst, psecond] = pair0
def params0(a, /, b: int = 1, *, c, **kw: int):
    return a
def params1(*args, **kwargs):
    return args
def params2(*args: int, **kwargs: str):
    return args
call0(*args, **kwargs)
call1(a0, b0,)
g0 = call0(v for v in arr)
set0 = {1, 2,}
set1 = {1, 2}
t0 = (1, 2,)
l0 = [1, 2,]
from pkg import (a, b,)
cond0 = a0 if b0 else c0
if cond0 := True: pass
while spin0 := False: pass
try:
    pass
except* ValueError:
    pass
except* TypeError as err0:
    pass
async_vals = [v async for v in arr]
def generic0[T](value: T) -> T:
    return value
def generic1[T: int, *Ts, **P](value: T) -> T:
    return value
def generic2[T = int](value: T) -> T:
    return value
def generic3[T: int = int, *Ts = int, **P = int](value: T) -> T:
    return value
def generic4[T,](value: T) -> T:
    return value
def generic5[T](value: T):
    pass
class Generic0[T]:
    pass
class Generic1[T: int](Generic0[T]):
    pass
class Generic2[T,]:
    pass
type Alias0[T] = list[T]
type Alias1[T: int, *Ts] = T
type Alias2[T] = dict[str, T]
"#;

/// Extended generated-grammar coverage corpus for M5 and bounded follow-on
/// frontend additions. The baseline `valid_corpus` remains the E1
/// procedural-parity corpus.
const PYTHON_20261228_COVERAGE_EXTRA: &str = r#"
@deco
async def decorated_async0():
    return gen0()
for tuple_iter_a, tuple_iter_b in iter_a0, iter_b0:
    pass
match pat_target0:
    case Kind.VALUE:
        pass
    case guarded0 if guarded0:
        pass
"#;

const PYTHON_M7_COVERAGE_EXTRA: &str = r#"
del del_target0
chain_a0 = chain_b0 = chain_c0
for ft0 in iter0: pass
for obj0.attr0 in iter0: pass
for obj0[idx0] in iter0: pass
for (ta0, tb0) in iter0: pass
for [la0, lb0] in iter0: pass
for tc0, td0, te0 in iter0: pass
slice0 = arr0[:]
slice1 = arr0[a0:]
slice2 = arr0[:b0]
slice3 = arr0[a0:b0]
slice4 = arr0[:a0:b0]
slice5 = arr0[a0:b0:c0]
concat_str0 = "a" "b"
concat_fstr0 = f"a{chain_a0}" f"b{chain_b0}"
pass; pass
pass;
def star_ret(): return a0, *b0
def star_ret2(): return *a0
raise e0 from e1
from . import imp0
from .pkg0 import imp1
from .. import imp2
from ... import imp3
from ...pkg0 import imp4
def ptrail(a0,): pass
for ta0, tb0, tc0 in iter0: pass
for td0, in iter0: pass
with w0 as x0: pass
with (w0 as x0, w1 as y0,): pass
if (match := f0()) > 0: pass
if (case := f0()) > 0: pass
l0 = lambda a0=1, *args0, **kw0: a0
l1 = lambda *: 1
l2 = lambda **: 2
s0 = arr0[i0,]
s1 = arr0[i0, j0]
s2 = arr0[i0, j0, k0]
s3 = arr0[i0, j0,]
sl0 = arr0[:]
sl1 = arr0[i0:]
sl2 = arr0[:j0]
sl3 = arr0[i0:j0]
sl4 = arr0[:j0:k0]
sl5 = arr0[i0:j0:k0]
sl6 = arr0[::]
sl7 = arr0[i0::]
sl8 = arr0[::k0]
sl9 = arr0[i0::k0]
sl10 = arr0[:j0:]
sl11 = arr0[i0:j0:]
t0 = (*a0,)
t1 = (*a0, b0)
t2 = (a0,)
t3 = (a0, b0,)
call0(type=1, match=2, case=3)
call1(a0 := 1, *xs0, **kw0)
call2(x0 for x0 in iter0)
e0 = ...
e1 = type
e2 = match
e3 = case
e4 = ()
e5 = (a0 := 1)
e6 = (a0, b0)
e7 = (x0 for x0 in iter0)
e8 = [x0 for x0 in iter0]
e9 = {k0: v0 for k0, v0 in iter0}
e10 = {x0 for x0 in iter0}
e11 = {x0}
e12 = [a0 := 1, *xs0, b0]
d0 = {"k": 1,}
d1 = {**d0,}
"#;

const JS_M7_COVERAGE_EXTRA: &str = "\nfor (var forVar0 in obj0) { v0 = forVar0; }\nfor (let forLet0 in obj0) { v0 = forLet0; }\nfor (const forConst0 in obj0) { v0 = forConst0; }\nconst inOp0 = \"a\" in obj0;\nconst instOp0 = obj0 instanceof Object;\nconst inKey0 = { in: 1 };\nconst methodObj0 = { m0(a) { return a; }, async m1(a) { return a; }, get p0() { return 1; }, set p0(v) { v0 = v; } };\n";

const JS_M32_COVERAGE_EXTRA: &str = r#"
var fe1 = function f1() {};
var fe2 = async function f2() {};
var fe3 = function* f3() {};
var fe4 = async function* f4() {};
var fe5 = function() {};
var fe6 = async function() {};
var fe7 = function*() {};
var fe8 = async function*() {};
var ce1 = class C {};
var ce2 = class {};
var arrow1 = x => x;
var arrow2 = x => { return x; };
var arrow3 = async x => x;
var arrow4 = async x => { return x; };
function* yieldGen() { yield; yield x; yield* xs; }
a = 1; a += 1; a -= 1; a *= 1; a /= 1; a %= 1; a ??= 1; a |= 1; a &= 1; a ^= 1; a <<= 1; a >>= 1; a >>>= 1; a **= 1; a ||= 1; a &&= 1;
x | y; x ^ y; x & y; x << 1; x >> 1; x >>> 1;
typeof x; void x;~x; !x; delete p.k; await x; ++x; --x; -x; +x;
lbl: for (;;) { break lbl; continue lbl; }
while (c) { break; continue; }
async function af() {}
function* gf() {}
async function* agf() {}
class K { if() {} for; while = 1; m() {} async am() {} static sm() {} static async sam() {} get p() {} set p(v) {} static get sp() {} static set sp(v) {} fld = 1; static sfld = 2; f2; static sf2; }
var o = { if() {}, if: 1, if = 1, a = 1, "s": 1, 1: 2, [a]: 1, a, ...o, m() {}, "m2"() {}, 1() {}, async am() {}, get p() {}, set p(v) {}, get if() { return 1; }, set if(v) { x = v; } };
f(); f(...a); f(a,);
function fps(...r) {}
function fpc(a,) {}
new a.b.c(); new a.if();
q?.(); q?.b; q?.if; q?.while; q?.[0]; q?.(1); q.b; q[0]; q(); q++;
tag`x`; tag`a${b}c`; tag`x${1}y${2}z`; import("x");
if (c) { x = 1; } else { x = 2; }
while (c) { x = 1; }
do { x = 1; } while (c);
for (var i = 0; i < 1; i++) { x = i; }
for (var j of xs) { x = j; }
for (var k in obj) { x = k; }
switch (x) { case 1: break; default: break; }
try { throw x; } catch (e) { x = e; } finally { x = 0; }
try { x = 1; } catch { x = 2; }
{ x = 1; }
;;
p.default;
p.delete;
p.return;
p.throw;
p.try;
p.catch;
p.finally;
p.new;
p.typeof;
p.void;
p.await;
p.yield;
p.from;
p.as;
p.of;
p.static;
p.get;
p.set;
p.async;
p.in;
p.instanceof;
p.this;
p.true;
p.false;
p.null;
p.import;
p.export;
p.extends;
p.class;
p.function;
p.var;
p.let;
p.const;
p.if;
p.else;
p.while;
p.do;
p.for;
p.break;
p.continue;
p.switch;
p.case;
"#;

#[must_use]
pub fn coverage_corpus(language: E1Language, units: usize) -> String {
    let mut source = valid_corpus(language, units);
    match language {
        E1Language::JsSubset => {
            source.push_str(JS_M5_COVERAGE_EXTRA);
            source.push_str(JS_M7_COVERAGE_EXTRA);
            source.push_str(JS_M32_COVERAGE_EXTRA);
        }
        E1Language::PythonSubset => {
            source.push_str(PYTHON_M5_COVERAGE_EXTRA);
            source.push_str(PYTHON_M7_COVERAGE_EXTRA);
            source.push_str(PYTHON_20261228_COVERAGE_EXTRA);
        }
    }
    source
}
