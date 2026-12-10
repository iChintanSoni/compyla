# Intent: A docx profile complete enough to implement

Issue: #105

## Problem

The docx renderer (#16) must be written from the spec alone (D16), and `docs/markdown-spec.md` §6
doesn't hold enough to write it. §6 is about 55 lines; the pptx profile (§8) is about 300 and the
xlsx profile (§9) about 340. Someone writing `compyla-docx` today would have to invent, and so two
implementations (or the renderer and the next reviewer) would disagree, on:

- **The house `.dotx`.** D12 says a style the template lacks "is added from the house template",
  but nothing says which styles and numbering definitions that file holds, or how an added style
  meets the template: a styleId already taken, `basedOn` and linked-style chains, a same-named
  style of the wrong type (a character style called `Quote`).
- **Tables.** "The template's default table style" is, in a stock Word template, the borderless
  `Table Normal`, so tables render without borders. Column widths, cell alignment (§4.6 carries
  it) and header-row marking aren't stated.
- **Lists.** Which abstract numbering a bullet or ordered list uses, what happens when the template
  has no `numbering.xml`, list items holding several blocks, and bullet lists nested in ordered
  ones and back.
- **Code blocks.** One paragraph per line, or one paragraph with line breaks.
- **Images.** What "the available width" (§5) is inside a list, a quote or a table cell, and
  whether a tall image is capped in height.
- **Table of contents.** The field instruction, and what the field shows before Word updates it
  ("updated when the file is opened" isn't a rule).
- **Bookmarks.** Slugs (§4.5) may start with a digit, run past 40 characters or hold characters
  Word rejects in a bookmark name, so §6.2's "a bookmark named after its slug" can produce a file
  Word repairs.
- **Sections.** Which `w:sectPr` of the template survives, and how `page_size` and `margins` rewrite
  it.
- **Misplaced directives.** §1.5 says each profile lists its misplaced cases; §6 lists only an
  `image` with nothing to apply to.
- **Font embedding.** `docs/architecture.md` says "docx embeds fonts the way Word does"; §3 and §6
  say nothing.
- **Contradictions.** Task-list glyphs are ☐/☒ in §6 and ☑/☐ in §8.8. The default page is A4 in §7,
  and Letter with 1-inch margins in `inspect_template`'s report of a docx template without page
  setup (§10.5).

The render suite's docx fixtures (render/001, 101) pin paragraphs, tables, hyperlinks, page breaks
and properties only, so none of the above is checked by a fixture either.

## Proposed outcome

- §6 states a rule for every item above, each with a C row, and `make spec` accepts them.
- The house `.dotx` is specified in the spec well enough that its generating script (in
  `spec/tools/`, as for the other template packages) can be written from the text alone.
- The contradictions have one answer each, written in every place that states them.
- Every misplaced-directive case for docx is listed in §6, and every docx diagnostic the new rules
  produce is registered in `spec/diagnostics.json`.
- Lint and compose fixtures encode the rules those suites can express, with `oracle: "none"` where
  the prototype can't produce the output. Render fixtures for §6 follow in #108.
- `make verify` passes.

## Affected users and systems

- Whoever implements #16 (`crates/compyla-docx`), and #17 (pdf), which shares docx's mapping and
  validation (§7).
- Authors converting to docx: what their tables, lists, code, images and TOC look like in Word.
- `docs/markdown-spec.md` §1.5, §4.5, §5, §6, §7, §8.8 (glyphs), §10.5, the changes table;
  `docs/architecture.md` D12 (house template, embedding); `spec/diagnostics.json`; the parse, lint
  and render suites.
- No Rust code changes: there is no docx renderer yet. Lint may gain docx diagnostics, which then
  need validate code; if so, that is part of this change.

## Constraints

- D12: template-first. The template's styles, numbering, theme, settings, headers, footers and final
  section properties are kept and only the body is replaced; the house `.dotx` is a real bundled
  file run through the same path, not styles defined in code.
- D15 and C62/C63: placement, fit and sizing decisions (image width in a cell, column widths) are
  the compose stage's, made in validate so `lint` and `convert` agree; the renderer turns them into
  XML. The shape of the flow composed model is #109's.
- §13: the same input, template and fonts give the same bytes: numbering instance IDs, bookmark IDs
  and added style IDs are assigned in document order, with no dependence on hash order.
- §11.1: nothing is dropped silently. Content Word can't represent gets a registered diagnostic and a
  defined fallback.
- §12: a template's styles and numbering are hostile input; resolving `basedOn` and numbering links
  must be bounded (cycles, depth).
- Out of scope, each its own issue: sanitising supplied docx templates (#107), the render projection
  keys (#108), the flow composed model (#109), the pdf profile (#106), the font stack (#132).
- The output must open in Word with no repair prompt and a clean accessibility check (CLAUDE.md);
  rules are chosen so that it can.
- The spec-change order: spec text, registry and schemas, fixtures, C row, then code.

- The user's decisions (2026-12-10):
  - **This change settles the text; #108 follows.** This change writes §6, the C rows, the registry
    and the lint and compose fixtures. #108 then adds the projection keys and the docx render
    fixtures that encode §6, designed against the finished text.
  - **The house `.dotx` is specified here and built in #16.** Its generating script and the package
    land with the renderer that reads them.

## Open questions

- **Each rule's content** (glyphs, default page, bookmark mapping, list fallback, table borders,
  code paragraphs, TOC placeholder, embedding): settled in `spec.md`, the user accepting each.
