//! The core-only browser build (architecture.md D7): `parse` and `lint`, with no renderers. JSON in
//! and out, so the JavaScript side needs no generated types.

use wasm_bindgen::prelude::*;

/// `parse(source)` → `{ ir, diagnostics }` as JSON (markdown-spec.md §10.1).
#[wasm_bindgen]
pub fn parse(source: &str) -> String {
    serde_json::to_string(&compyla::parse(source)).expect("parse results serialize")
}

/// `lint(source, format, strict)` → `{ diagnostics }` or `{ error: { code, message } }` as JSON.
/// `format` may be empty to use the frontmatter's `format`. Images can't be fetched in the core-only
/// build, so every image counts as existing (§10.3).
#[wasm_bindgen]
pub fn lint(source: &str, format: &str, strict: bool) -> String {
    let format = if format.is_empty() {
        None
    } else {
        match compyla::Format::parse(format) {
            Some(format) => Some(format),
            None => {
                return error(
                    "format_unknown",
                    &format!("`{format}` isn't docx, pdf, pptx or xlsx"),
                );
            }
        }
    };
    let options = compyla::Options {
        format,
        strict,
        ..Default::default()
    };
    match compyla::lint(source, &options, &compyla::no_assets) {
        Ok(diagnostics) => serde_json::json!({ "diagnostics": diagnostics }).to_string(),
        Err(e) => error(e.code, &e.message),
    }
}

/// `lint_ir(json, format, strict)`: `lint` for IR JSON (markdown-spec.md §10.7).
#[wasm_bindgen]
pub fn lint_ir(json: &str, format: &str, strict: bool) -> String {
    let format = match format {
        "" => None,
        name => match compyla::Format::parse(name) {
            Some(format) => Some(format),
            None => {
                return error(
                    "format_unknown",
                    &format!("`{name}` isn't docx, pdf, pptx or xlsx"),
                );
            }
        },
    };
    match compyla::lint_ir(
        json,
        &compyla::Options {
            format,
            strict,
            ..Default::default()
        },
        &compyla::no_assets,
    ) {
        Ok(diagnostics) => serde_json::json!({ "diagnostics": diagnostics }).to_string(),
        Err(e) => error(e.code, &e.message),
    }
}

fn error(code: &str, message: &str) -> String {
    serde_json::json!({ "error": { "code": code, "message": message } }).to_string()
}

/// A smoke call through each export. CI runs these on wasm32-wasip1 under Node's WASI (#114), so a
/// trap in the core compiled to wasm32 fails there. They call the Rust functions directly: the
/// wasm32-unknown-unknown build, its wasm-bindgen glue and that target's std aren't run (#144).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_returns_ir() {
        let out: serde_json::Value = serde_json::from_str(&parse("# Title\n\nText.\n")).unwrap();
        assert!(out["ir"].is_object(), "{out}");
    }

    #[test]
    fn lint_reports_a_heading_skip() {
        let out: serde_json::Value =
            serde_json::from_str(&lint("# Title\n\n### Skipped\n", "docx", false)).unwrap();
        let codes: Vec<&str> = out["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["code"].as_str())
            .collect();
        assert!(codes.contains(&"heading_skip"), "{out}");
    }

    #[test]
    fn lint_refuses_an_unknown_format() {
        let out: serde_json::Value = serde_json::from_str(&lint("x", "odt", false)).unwrap();
        assert_eq!(out["error"]["code"], "format_unknown");
    }

    #[test]
    fn lint_ir_reads_what_parse_writes() {
        let parsed: serde_json::Value = serde_json::from_str(&parse("# Title\n")).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&lint_ir(&parsed["ir"].to_string(), "pptx", false)).unwrap();
        assert!(out["diagnostics"].is_array(), "{out}");
    }
}
