//! Deterministic synthetic corpus generators for core performance receipts.

pub fn language_id(language: &str) -> Result<&'static str, String> {
    match language {
        "js" | "javascript" => Ok("javascript"),
        "js-generated" | "javascript-generated" => Ok("javascript-generated"),
        "js-subset-procedural" => Ok("javascript"),
        "js-subset-generated" => Ok("javascript-generated"),
        "py" | "python" => Ok("python"),
        other => Err(format!("unsupported probe language '{other}'")),
    }
}

pub fn generate(language: &str, units: usize) -> Result<String, String> {
    let units = units.max(1);
    if matches!(language, "js-subset-procedural" | "js-subset-generated") {
        return Ok(js_subset_source(units));
    }
    match language_id(language)? {
        "javascript" | "javascript-generated" => Ok(js_source(units)),
        "python" => Ok(py_source(units)),
        other => Err(format!("unsupported probe language '{other}'")),
    }
}

fn js_source(units: usize) -> String {
    let mut source = String::new();
    for index in 0..units {
        source.push_str(&format!(
            "// unit {index}\nfunction fn{index}(a, b) {{\n  let total = a + b + {index};\n  if (total > 10) {{\n    total = total - 1;\n  }} else {{\n    total = total + 1;\n  }}\n  for (let j = 0; j < 3; j++) {{\n    total = total + j;\n  }}\n  const arr = [a, b, total];\n  return arr[0] + arr[1] + arr[2];\n}}\nclass K{index} extends Base {{\n  method(x) {{\n    return this.value + x;\n  }}\n}}\nconst v{index} = fn{index}({index}, {index} + 1);\n"
        ));
    }
    source
}

fn py_source(units: usize) -> String {
    let mut source = String::new();
    for index in 0..units {
        source.push_str(&format!(
            "# unit {index}\nclass K{index}(Base):\n    def method(self, x):\n        if x > 0:\n            return x + 1\n        else:\n            return x - 1\n\ndef fn{index}(a, b):\n    total = a + b + {index}\n    if total > 10:\n        total = total - 1\n    else:\n        total = total + 1\n    for j in [0, 1, 2]:\n        total = total + j\n    arr = [a, b, total]\n    return arr[0] + arr[1] + arr[2]\n\nv{index} = fn{index}({index}, {index} + 1)\n"
        ));
    }
    source
}

fn js_subset_source(units: usize) -> String {
    const UNIT: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    UNIT.repeat(units)
}
