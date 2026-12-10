# Plan: A pdf profile complete enough to implement

Issue: #106 · Spec: [spec.md](spec.md)

## Context

`docs/markdown-spec.md` §7 is too thin to build the pdf renderer (#17) from the spec alone (D16).
The accepted `spec.md` (R1–R26) states every rule: a pdf looks like the house docx in the template's
theme, code is drawn in DejaVu Sans Mono (Typst's bundled monospace face), `glyph_missing` moves to
validate so `lint --strict` agrees with `convert --strict` (C40), the families a pdf checks are the
theme's and Consolas, a missing bold or italic is reported in pdf, and `fsType` is honoured. The
user accepted each area of concern. Most of the change is spec text. The lint-visible rules (R21–R25)
are built now, since lint fixtures encode them. Render fixtures are #108's; the flow model and its
compose fixtures are #109's.

Three details the plan settles, written back into `spec.md` in the plan's commit:
- R25: the unresolved-image fallback text isn't checked for glyphs. Its image is already reported
  (`image_unresolved`, `image_unsupported`), and checking it would mean resolving every asset twice.
- R1: a theme font is "without a Latin typeface" when blank. The 31-character cap is xlsx's (§9.2).
- R11, R24: a code run's latin face is the code face, and its East Asian and complex faces are the
  body's (the theme's minor), as Word's `Inline Code` sets only the Latin fonts.

## Files that change

- `intent/106-pdf-profile/plan.md` (this plan) and `spec.md` (the three details above).
- `docs/markdown-spec.md`:
  - §7 rewritten in subsections: 7.1 Theme (R1–R3), 7.2 Blocks and runs (R4–R13), 7.3 Pages
    (R14–R16), 7.4 Document (R17–R21), 7.5 Fonts and glyphs (R22–R25), 7.6 Validation (the code
    table, `glyph_missing` now validate-stage). It keeps the `page_size`/`margins` block and the
    `invalid_page_size`/`invalid_margins` rows that §6.3 cites. Each subsection cites *(C68)*, and
    `glyph_missing` *(C69)*.
  - §3: the families checked for a pdf (R22); a pdf draws an unresolved family with Carlito and a
    missing style with the regular face, reporting it (R23); DejaVu Sans Mono for Consolas in pdf,
    its advance and its coverage (R11); `fsType` (R21); the chain is also how a pdf draws (R24).
  - §5 (R17's language exception), §10.4 (R1, R15), §11.2 (`glyph_missing` validate-stage), §12.2
    (R26: data only), §15 (PDF/UA, docx styles in pdf, page numbers and headers/footers).
  - §0.2: rows C68 and C69, one line each (check.mjs's row regex).
- `docs/architecture.md`: dated amendments to D13 (fixed data-only source, the Typst version is the
  implementation's, tagged output) and D14 (DejaVu Sans Mono for Consolas in pdf; `fsType`); the
  "Embedding" paragraph in "Fonts (D14)".
- `spec/diagnostics.json`: `glyph_missing` gets `stage: validate` and `position: node`;
  `font_unresolved`'s summary mentions a missing style.
- `crates/compyla-fonts`:
  - `unicode/make_coverage.py` (new, standard library only, SHA-256-pinned inputs like
    `make_tables.py`) reads the four DejaVu Sans Mono files of `typst-assets` 0.15.1 (cmap formats
    4 and 12, OS/2 win ascent and descent) and writes `src/coverage.rs`: merged code-point ranges
    per style, plus the metrics.
  - `src/measure.rs`: `Font::Mono(Style)`, DejaVu Sans Mono without its file. It maps what
    `coverage.rs` lists and advances 1,233/2,048 em; Wide/Fullwidth and zero-advance characters
    are treated as `consolas()` treats them (§3), and `ascent_descent` comes from the table.
    `Shapers::maps` and `pick` handle it. `Measurer::unmapped(&mut self, text, fonts, style) ->
    Vec<char>` returns, in order, the characters `pick` finds no font for, skipping
    `chars::advances_nothing` and `\n`/`\t`. It reuses `chars::classes` and `pick`, which now takes
    a run's fonts and style rather than the run, so the text needn't share the fonts' lifetime.
  - `src/chars.rs`: `classes_in(text)`, which classes a text holds, so a missing style is reported
    only for a font that draws (R23).
  - `src/mono.rs`: the lookup into `coverage.rs`, and the tests against `typst-assets`' files: the
    character maps, the metrics, and that every mapped character advances 1,233 units or nothing.
  - `src/face.rs`: `Face::embeddable()`, false when ttf-parser's OS/2 permissions say restricted or
    subsetting isn't allowed (R21).
  - `src/lib.rs`: export `Font::Mono` and the coverage version note; doc comment cites C68.
  - `Cargo.toml`: dev-dependency `typst-assets = { version = "=0.15.1", features = ["fonts"] }`,
    added to the workspace's `[workspace.dependencies]` so #17 shares the pin.
- `crates/compyla-ooxml/src/fonts.rs`: `Embedded` reads `embedBold`, `embedItalic` and
  `embedBoldItalic` too (§3 already names them); `style(family, bold, italic)` beside `regular`.
  `ThemeFonts::of` reads a theme's six typefaces as named, a blank Latin one taking Office's, since
  `theme::Theme` applies a workbook's 31-character cap (§9.2). lint/145's generated template embeds
  Brand Sans in bold too, which the unit test reads.
- `crates/compyla-core/src/validate/flow.rs`: `pub fn drawn(document, visit)`. It walks what a pdf
  draws, in document order: `Drawn { text, role: Body | Heading | Code, bold, italic, line }`, for
  section titles (Heading; italic at level 4; a section in a list item or quote is Body and bold),
  paragraphs, cells (header bold), list items, quotes (italic), inline code runs (Code) and code
  blocks (Code), and at a `toc` marker outside list items and quotes its entries (level 1–3
  headings with a title, as plain Body text). It enters sections, quotes, lists and the bodies of
  annotations and unknown directives, but not containers (`notes`), which pdf omits. This is compose deciding what is
  drawn in which role (D15); #109's model will subsume it.
- `crates/compyla/src/pdf.rs` (new): pdf's validate-stage font checks (§7.5, C68, C69).
  - The theme's fonts from `ThemeFonts::of`, else `ThemeFonts::house()`. The families: major and
    minor latin (blank → Calibri Light / Calibri), ea and cs where not empty, then `Consolas`.
  - Resolution per family and style: the resolver, then a docx template's embedded font, each loaded
    by `Face::load` and refused unless `embeddable()`; then the stand-ins (Carlito for Calibri and
    Calibri Light, `Font::Mono` for Consolas).
  - Diagnostics: `font_unresolved` once per family whose regular doesn't resolve (pdf message: drawn
    with Carlito); and, for each style other than regular that `drawn` uses with a family whose
    regular resolves but which doesn't resolve itself, `font_unresolved` naming the style.
  - Then `glyph_missing`: for each `Drawn`, a `compyla_fonts::Run` with the role's fonts (a missing
    style takes the regular face; an unresolved family takes Carlito in the run's style) and
    `Measurer::unmapped`, given each character once per role and style, and never ASCII, which
    Carlito maps in every style (a unit test pins it). The first time each character is unmapped,
    it is reported at that block's line, naming it and its `U+XXXX`.
- `crates/compyla/src/lib.rs`: `check()` calls `pdf::check` for pdf, with or without a template,
  unless a template was asked for and can't be used; `unresolved_fonts` stays for docx and pptx.
  Comments cite §3, §7.5.
- `crates/CLAUDE.md`: what compyla-fonts and the facade now own.
- Fixtures (all `oracle: "none"`), fonts and templates generated by `spec/tools/make_templates.py`
  (`tiny_font` gains optional mapped characters and an OS/2 `fsType`):
  - lint/146-pdf-potx-fonts: two `font_unresolved` (Source Serif 4 no longer checked); description
    and spec list updated (§3, §7.5, C68).
  - lint/151-pdf-glyph-missing: `東` twice, `😀` in a code block and `☐` in a paragraph give three
    `glyph_missing`; a task item, `☐` in inline code and `é` written with a combining mark give none.
  - lint/152-pdf-glyph-missing-strict: the same under `strict`, three errors.
  - lint/153-docx-no-glyph-missing: the same input for docx, no diagnostics.
  - lint/154-pdf-font-style-unresolved: brand.potx with both theme fonts pinned in regular only,
    bold body text: one `font_unresolved` (Brand Sans bold).
  - lint/155-docx-font-style-unresolved: the same for docx: none.
  - lint/156-pdf-font-restricted: Brand Sans pinned to a font with `fsType` 2, Brand Display pinned
    normally: one `font_unresolved`.
  - lint/157-pdf-theme-font-resolved: lint/144's template, its four theme families pinned (none of
    its other typefaces reported), the heading's East Asian font mapping `東京`: the heading has no
    missing glyph, and the body paragraph, in Brand Sans and Carlito, gives two `glyph_missing`.
  - From the review: lint/158-pdf-code-east-asian (a code run's East Asian face is the body's, and
    U+2028 is a line break: none) and lint/159-pdf-toc-entries (TOC entries checked in body text,
    at the marker's line: two `glyph_missing`).
- `crates/compyla/tests/hostile.rs`: a pdf lint of a large number of distinct unmapped characters
  finishes in linear time, with the cap.
- After merge: a comment on #109 noting `flow::drawn` and `Font::Mono` (the measurement it inherits),
  and on #17 noting the fixed-source, data-only design and the DejaVu faces from `typst-assets`.

## Order of work

1. Commit `plan.md` and the `spec.md` details.
2. Spec text (spec-change skill order): markdown-spec.md (§7, §3, §5, §10.4, §11.2, §12.2, §15) in
   one commit; architecture.md amendments in another.
3. Registry: `glyph_missing` stage and position, and the `font_unresolved` summary. One commit.
4. Fixtures: the generator changes, the regenerated binaries (`python3 -I
   spec/tools/make_templates.py`, then `check_templates.py`), lint/146 changed and 151–157. One
   commit.
5. C68 and C69 rows citing the fixtures (and "render fixtures in #108"). One commit.
6. Code: compyla-fonts (coverage generator and table, `Font::Mono`, `unmapped`, `embeddable`, test),
   compyla-ooxml (`Embedded` styles), core (`flow::drawn`), facade (`pdf.rs`, `check`), hostile
   test. One or two commits, with unit tests beside the code.
7. `make verify`; open the pull request closing #106 (template filled; output change: none, since
   no pdf renderer exists; lint changes listed); review against `REVIEW.md`; fix findings as new
   commits; CI green; rebase merge. Then tick #106 in #119, move it to Done on board #9, and post
   the #109 and #17 comments.

## Risks

- **The coverage table drifts from the bytes #17 will draw.** The dev-dependency pins
  `typst-assets` =0.15.1 in the workspace, and `mono.rs`' tests fail when they disagree, so a
  Typst bump in #17 regenerates it.
- **`glyph_missing` work on hostile input.** `unmapped` is one cmap lookup per character, through
  faces each parsed once (`Shapers`). Reports are bounded by distinct characters and the cap. The
  hostile test pins it.
- **lint/146's expectation changes.** That is R22 as accepted; its description says why.
- **`flow::drawn` and #109.** It is a walk, not the model. #109 replaces it with the model, and the
  lint fixtures keep the behaviour.
- **deny.** `typst-assets` is Apache-2.0, already allowed, and only a dev-dependency here.
- Not taken: computing `glyph_missing` at render (breaks C40); carrying DejaVu Sans Mono's files in
  every build for lint (1.2 MB).

## Proof

- `cargo test --workspace`: the lint suite passes with lint/146 and 151–157; `compyla-fonts`'
  coverage tests and unit tests pass, natively and on wasm32-wasip1; the hostile test passes.
- `node spec/tools/check.mjs --schemas` and `spec/tools/check_templates.py`: C68 and C69, and the
  regenerated fixture binaries, match.
- `node spec/tools/oracle.mjs`: no mismatches.
- `make verify` ends with `verify: ok`, pasted in the pull request.
- `cargo run -p compyla-cli -- lint` on a scratch file outside the repo with `東` and `☐`, `--format
  pdf`, then `--strict`, then `--format docx`: three warnings, three errors, none.
- Nothing to open in a viewer: no output file changes.
