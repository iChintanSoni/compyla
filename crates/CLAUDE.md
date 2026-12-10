# crates/

What each crate owns. The pipeline, the layering and the rules that apply everywhere are in the
root `CLAUDE.md`.

- **`compyla-core`** holds the parser, the IR, validation and the per-format composed models. It does
  no I/O (D11): no filesystem, no network. Image bytes come through the host's
  asset resolver (`Fn(&str) -> Asset`). Of a template, core sees only its layouts
  (`validate::pptx::layout::TemplateLayouts`). That is what lets one core build for native, WASM,
  napi-rs and PyO3.
  - `prepass.rs` handles directive fences and markers, then comrak parses each segment. Directive
    bodies are segments, so no block crosses a directive.
  - `locate.rs` gives diagnostics IR paths.
  - `ir_input.rs` validates IR JSON submitted in place of markdown (§10.7).
  - `diagnostic.rs` compiles in `spec/diagnostics.json` with `include_str!`. Emitting a code that
    isn't in the registry panics, so register a new code before using it.
  - **Compose lives in `validate/`** (D15). `validate::pptx::model` builds the `Deck` and
    `validate::xlsx` builds the `Workbook`. `lint` and `convert` share this one composed model, so
    they can't disagree. Put placement, inference and fit decisions in compose, not in a renderer.
    Renderers turn those decisions into geometry, which core can't see. `compyla-pptx` does four
    things:
    - assigns slots to the template's placeholders;
    - puts free shapes over the master's areas;
    - orders shapes for reading;
    - fits images.

    It also binds layouts itself for the house template. `compyla-xlsx` sizes columns.
- **`compyla-fonts`** reads font faces safely from bytes and measures text (§3, C62, D14). It does
  no I/O either: font bytes come from the font resolver or a template. It bundles Carlito, the
  stand-in for Calibri, unmodified under the OFL (`fonts/README.md`), and its Unicode tables come
  from `unicode/make_tables.py`. In a pdf, Consolas's stand-in is DejaVu Sans Mono (`Font::Mono`),
  known only by the characters it maps (`unicode/make_coverage.py`, from `typst-assets`' files,
  which `mono.rs` tests it against) and its fixed advance. Line breaks and grapheme clusters come
  from `icu_segmenter`, the crate Typst uses. A `Measurer` keeps the faces it parses across a document's runs. Its committed
  widths (`tests/golden.rs`) must hold natively and on wasm32 alike.
- **`compyla-ooxml`** provides:
  - the deterministic zip writer (fixed timestamps and order, pure-Rust DEFLATE);
  - an XML writer that text can't escape from;
  - the package model;
  - the hostile-input template reader, which enforces §12.1 limits on the bytes and refuses macros,
    encryption, DTDs and unsafe paths;
  - theme extraction and `inspect_template`;
  - each layout's placeholders (`layouts::read`), and the text model compose measures with
    (`text::Model`, core's `TemplateText`): boxes, insets, autofit and the styles their paragraph
    levels inherit (§8.6, C63), read only for the boxes a deck uses, each part and theme once.
- **`compyla-pptx`** renders template-first (D12). The output *is* the template package with its
  sample slides replaced, and placeholders inherit layout geometry. With no template supplied, it
  uses the bundled `house/house.potx` (via `include_bytes!`), which comes from
  `house/make_house.py`.
- **`compyla-xlsx`** writes SpreadsheetML from the composed `Workbook`. It takes theme tokens from a
  supplied docx or pptx template (§9.2).
- **`compyla`** (the facade) provides `parse`, `lint`, `convert` and `inspect_template`. It also
  handles:
  - template resolution, reading and acceptance (§10.2–§10.4);
  - fonts at the validate stage: `font_unresolved` for docx and pptx, and in `pdf.rs` a pdf's
    fonts and `glyph_missing` (§7.5), over the text `validate::flow::drawn` says a pdf draws;
  - format resolution;
  - strict escalation, diagnostic ordering and the cap (§11);
  - blocking decisions.

  Renderers are Cargo features (`pptx` and `xlsx`). They're on by default in the crate, but the
  workspace dependency turns default features off, so each host enables the ones it needs, as
  `hosts/cli` does. `convert` to a format the build can't render fails with the operation error
  `renderer_unavailable`; `lint` works for every format. docx (#16) and pdf via Typst (#17) aren't
  built yet, so `render_suite` reports their fixtures as pending rather than failing.

## Narrower test runs

```bash
cargo test -p compyla --test hostile                  # resource/limit regressions
cargo test -p compyla-xlsx --test render
cargo test -p compyla-core <test_name>                # unit tests live next to the code
# measurement and the exports' smoke tests on wasm32, under Node's WASI
CARGO_TARGET_WASM32_WASIP1_RUNNER="node $PWD/.github/scripts/wasi-run.mjs" \
  cargo test -p compyla-fonts -p compyla-wasm --target wasm32-wasip1
# the MSRV check, on Cargo.toml's rust-version (rustup toolchain install it first)
cargo +"$(sed -nE 's/^rust-version = "(.*)"$/\1/p' Cargo.toml)" check --workspace --all-targets
cargo build --release -p compyla-wasm --target wasm32-unknown-unknown   # core-only WASM build
```
