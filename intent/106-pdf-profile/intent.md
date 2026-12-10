# Intent: A pdf profile complete enough to implement

Issue: #106

## Problem

The pdf renderer (#17) must be written from the spec alone (D16), and `docs/markdown-spec.md` §7
doesn't hold enough to write it. §7 is about 25 lines: the same mapping as docx at the level of
blocks and runs, rendered via Typst, "fonts and colors from the template's theme tokens". §6's
OOXML specifics (styles, numbering, bookmarks, fields, the house template) are docx's own (C66), so
for pdf they leave a gap rather than an answer. Someone writing `compyla-pdf` today would have to
invent, and so the renderer and the next reviewer would disagree, on:

- **The theme derivation.** Which token drives which element: heading and body fonts, heading
  sizes and colours, code, links, the table header, quotes, the rule. Whether a docx template's
  style properties (heading sizes, `Quote`, `Code`, `Normal`'s spacing) are used, or only its theme.
  A pptx template has no paragraph styles at all. xlsx already takes theme tokens from either kind
  of template (§9.2, C57); pdf says only "theme tokens".
- **No template.** §10.2 falls back to "the house template", but §7 says the house `.dotx` is
  docx's own, so a pdf without a template has no stated fonts, sizes, colours or spacing.
- **The code font.** Consolas is measured by its fixed advance with no font file (§3), and Carlito
  draws only Calibri and Calibri Light. Nothing is specified to draw code in a pdf.
- **An unresolved family.** §3's "the viewer substitutes a font" can't happen in a pdf: the
  renderer has to draw something, and what it draws isn't stated. The same goes for the Office
  fonts a template names that have no stand-in (Cambria, Aptos).
- **Accessibility.** §5 makes `media.alt` the image's alternative text, which in a pdf exists only
  in a tagged structure. Tagged PDF is an open question (§15). Whether 0.2 output is tagged, and
  what PDF/UA or PDF/A conformance, if any, it claims, isn't decided.
- **Page furniture and typesetting.** Headers, footers and page numbers (a docx template's headers
  are XML that Typst can't use); the TOC (`::: toc`: entries, depth, page numbers, title);
  hyphenation and justification; the language Typst is given; GIF images and the image formats
  §4.7 accepts; the break rule; task-list glyphs that need a font that has ☑ and ☐.
- **Fixed values.** The PDF version, the `Producer` and `Creator` values, the document ID, and
  whether the Typst version is normative (only architecture.md and the spike name 0.15).
- **Placement in compose.** §6's sizes (table column widths, image sizes, the available width,
  quote and list indents) are in twips and EMU and in Word's terms; D15 puts placement in compose
  for pdf too, but nothing says what pdf's compose decides and what Typst lays out on its own.
- **`glyph_missing`.** It is registered render-stage and strict-promotable, so `lint --strict` can
  pass a document that `convert --strict` blocks, against C40. It has to move to validate (detected
  from measurement), or become advisory, or C40 has to name it as an exception.
- **§12.2.** "Text reaches Typst only as data (Typst inputs) or through an escape function proven
  by fixtures with hostile content": there is no pdf fixture with hostile content, and which of the
  two routes the renderer takes isn't stated.

The render suite's two pdf fixtures (render/004, 102) pin page count and size, text, links,
metadata and the outline only, so none of the above is checked by a fixture either.

## Proposed outcome

- §7 states a rule for every item above, each with a C row, and `make spec` accepts them.
- A pdf without a template has fully specified fonts, sizes, colours and spacing, written so that
  the renderer's theme can be generated from the text alone.
- `glyph_missing`'s stage and strictness agree with C40, in §7, §11.2 and `spec/diagnostics.json`.
- Every pdf diagnostic the new rules produce is registered in `spec/diagnostics.json`.
- Lint and compose fixtures encode the rules those suites can express, with `oracle: "none"` where
  the prototype can't produce the output.
- `make verify` passes.

## Affected users and systems

- Whoever implements #17 (`compyla-pdf`, not yet created) and #109 (the flow composed model, which
  docx and pdf share).
- Authors converting to pdf, with or without a docx or pptx template: what their headings, code,
  tables, images, TOC and pages look like, and whether screen readers can read the result.
- `docs/markdown-spec.md` §3 (fonts drawn in pdf), §5, §7, §10.4 and §10.5 (templates for pdf),
  §11.2, §12.2, §15, the changes table; `docs/architecture.md` D13 and D14 (the code font, the
  Typst version); `spec/diagnostics.json`; the lint suite, and the compose suite where #109's model
  allows.
- No renderer code: there is no pdf renderer yet. If `glyph_missing` moves to validate, lint gains
  it, and that validate code is part of this change.

## Constraints

- D13: pdf is rendered by Typst, compiled in-process, sandboxed (§12.2): no filesystem, no package
  downloads, a fixed date. Document text reaches Typst only as data or through a proven escape
  function, never spliced into markup.
- D14 and C62: fonts come only through the resolver chain and the bundled stand-ins, never from
  installed fonts; Carlito draws pdf text for Calibri and Calibri Light. Any font the engine
  bundles for pdf is open-licence, identical in every build, and its licence ships with it. A
  bundled font adds to every build that carries it (Carlito alone is 2.77 MB, in the WASM build
  too, for `lint`).
- C40: `lint --strict` and `convert --strict` agree; a diagnostic that `lint` can't produce isn't
  strict-promotable unless C40 says why.
- D15 and C62/C63: placement, fit and sizing decisions are the compose stage's, made in validate,
  so `lint` and `convert` agree; Typst still breaks lines and pages, so measurement and the pdf's
  line breaks may differ (D14 already says so).
- §13: the same input, template and fonts give the same bytes. The spike (check 2) found Typst
  0.15.1 byte-identical across processes and operating systems, with no dates written.
- §11.1: nothing is dropped silently. Content a pdf can't represent gets a registered diagnostic
  and a defined fallback.
- §7 keeps "same authoring surface and validation as docx": a document lints the same for docx and
  pdf except where a rule says why not.
- Out of scope, each its own issue: the render projection keys and pdf render fixtures (#108), the
  flow composed model's shape (#109), the font stack (#132), sanitising docx templates (#107), the
  renderer itself (#17).
- The spec-change order: spec text, registry and schemas, fixtures, C row, then code.
- The user's decision (2026-12-10): **this change settles the text; #108 follows**, as for docx
  (#105). This change writes §7, the C rows, the registry and the lint fixtures. #108 then adds the
  pdf projection keys and the pdf render fixtures that encode §7, §12.2's hostile-content fixture
  among them, designed against the finished text.

## Open questions

- **Each rule's content** (theme mapping, the no-template theme, the code font, unresolved
  families, tagging, page furniture, TOC, fixed values, the `glyph_missing` stage): settled in
  `spec.md`, the user accepting each.
