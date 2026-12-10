# Plan: Sanitise supplied docx templates

Issue: #107 · Spec: [spec.md](spec.md)

## Context

§10.4's active-content rules (C58) and `compyla-ooxml`'s sanitiser cover PresentationML only. A
Word template's OLE objects, controls, imported content, fields and settings have no rule, and the
docx renderer (#16) will keep a supplied template's headers, footers and settings. The accepted
`spec.md` (R1–R18) extends C58 to WordprocessingML and VML; the user accepted every area of
concern (field allowlist keeping a refused field's result, unbalanced fields failing the render,
glossary dropped and custom XML kept, attached templates reported, VML `src`/`o:href` removed). The
docx render fixture is #108's. Choosing which parts a docx output keeps (R1, R2) is #16's code;
this change gives it the sanitiser and the `released` hook (R3) it needs.

Two details the plan settles, written back into `spec.md` in the plan's commit:
- The hostile templates are two generated packages with one part per concern (a failure still names
  its concern), not one package per concern, so #108 can reuse the first as its fixture's template:
  `docx-active-content.dotx` (everything that sanitises) and `docx-unbalanced-fields.dotx` (parts
  that fail, R10). They live in a new `spec/conformance/templates/` directory, which no suite reads
  (`check.mjs` scans only the five suites) and `check_templates.py` already covers (it scans the
  whole conformance tree).
- R9's "every run wholly between" is the runs whose whole span lies strictly between the field's
  `begin` and its `separate` (or `end`), plus every `w:instrText`, `w:delInstrText` and nested
  `w:fldChar` from the `begin` up to the `separate`, wherever its run starts.
- Found while implementing: a text box written in both branches of an `mc:AlternateContent`
  reported its field twice. Fields and VML attributes are now reported for the alternate's branch
  with the most of them (the first on a tie), as an object in one is reported once (§10.4, R9).

Review fixes (spec.md, "Review changes"): the field pass also tracks, per open field, whether its
instruction has a word (no re-scan per nested field), nests a field (a nested `HYPERLINK` is
refused), and has anything Word may read otherwise (a `seen` flag per element up to its story);
`once_per_alternate` counts subtrees so every level of nesting chooses one branch; objects stop at
text boxes; unwrapping a root fails; `Removed` gains `Macro`, `Transform` and `Frames`; the
generated template gains those cases; `hostile.rs` gains a long-whitespace instruction.

## Files that change

- `intent/107-docx-template-sanitising/plan.md` (this plan) and `spec.md` (the two details).
- `docs/markdown-spec.md`:
  - §10.4: a "docx template" paragraph for the kept parts and notes (R1–R3); the active-content list
    gains `w:object`/`w:pict` objects and controls (R4), `w:altChunk` and `w:subDoc` (R5), fields
    (R7–R10, the allowlist as a sorted inline list), `w:hyperlink` and VML links (R11, R12), the
    settings' attached template, mail merge and `w:updateFields` (R13–R15); "in a deck" wording
    made format-neutral (R16); `w:drawing` named as docx's graphic frame (R6); the reporting
    paragraph names the new kinds. Each new rule cites *(C70)*.
  - §6.8: one sentence pointing at §10.4 for the parts a docx output keeps.
  - §0.2: row C70, one line (check.mjs's row regex), fixture column "render fixture in #108".
- `spec/diagnostics.json`: no change (`template_content_removed` is profile `*` already).
- `spec/tools/make_templates.py`: a `docx_active_content(entries)` patch for `docx()` adding
  headers 1–4 and footers 1–2 to a final `w:sectPr`, `settings.xml`, `webSettings.xml`,
  `footnotes.xml`, the altChunk HTML part, an embedded OLE `.bin`, an ActiveX part, and their
  relationships and content types:
  - `header1.xml` objects and imported content: `w:object` with an embedded `o:OLEObject`, one
    linked, one holding a `w:control`; a `w:pict` with a `w:control`; an object in
    `mc:AlternateContent`; `w:altChunk`; `w:subDoc` to an external target (R4, R5, R16);
  - `header2.xml` fields: allowed `PAGE`, `NUMPAGES`, `STYLEREF`, `DATE`, `HYPERLINK "https://…"`,
    `HYPERLINK \l "top"`; refused `DDEAUTO`, `INCLUDETEXT`, `INCLUDEPICTURE`, `HYPERLINK "file:…"`,
    `ddeauto` in lower case, a type computed by a nested field, an `IF` holding a `DDE`; simple and
    complex, with and without `separate`, with `w:dirty`, an instruction split across runs and
    written with character references (R7–R10);
  - `header3.xml` a text box (`w:txbxContent` in `mc:AlternateContent`) whose story holds a refused
    field (R10's per-story matching, R16);
  - `header4.xml` in the Strict namespaces: a `w:object` and a refused field (R16);
  - `footer1.xml` links: `w:hyperlink` to `https:` and to `file:`, `v:imagedata` with an external
    `r:href` beside an embedded `r:id`, a VML shape with `href="file:…"` and one with `https:`, a
    `v:imagedata src="http://…"` and an `o:href` (R11, R12);
  - `footer2.xml` only allowed fields and plain text (the byte-for-byte rule);
  - `settings.xml`: `w:attachedTemplate` to a remote `.dotm`, `w:linkStyles`, `w:mailMerge` with an
    external data source, connection string and query, `w:updateFields` (R13–R15);
  - `webSettings.xml`: a `w:frameset` frame with an external source (R16).
  - `docx-unbalanced-fields.dotx`: `header1.xml` with a stray `end`, `header2.xml` with an unclosed
    `begin`, `header3.xml` with two `separate`s (R10).
  - `main()` writes both under `root / "templates"`.
- `spec/conformance/templates/docx-active-content.dotx`, `docx-unbalanced-fields.dotx` (generated).
- `spec/conformance/README.md`: one line on `templates/`, generated packages no suite reads yet.
- `crates/compyla-ooxml/src/dom.rs`: factor the entity and character-reference decoding at
  `Event::GeneralRef` (line ~288) into a `pub(crate) fn reference` the sanitiser reuses.
- `crates/compyla-ooxml/src/sanitize.rs`:
  - constants for WordprocessingML (Transitional, Strict) and VML; `Node::is_w`, `is_v`, `is_o`.
  - `Node` gains `close: usize` (where its end tag starts, for unwrapping), the text of
    `w:instrText`/`w:delInstrText` (Text, CData and references, decoded), `w:instr`, the field
    character's kind, the qualified name of `w:dirty`, and VML `href`, `src`, `o:href`.
  - `Removed` gains `Field { kind }`, `Imported`, `SubDocument`, `AttachedTemplate { target }`,
    `MailMerge`, `LinkedImage { target }`.
  - `removable()` adds `aFChunk`, `subDocument`, `attachedTemplate`; the relationship report maps
    them to `Imported`, `SubDocument`, `AttachedTemplate`.
  - `Node::is_hyperlink` adds `w:hyperlink` (R11); the strip rule (blip's) adds `w:hyperlink`,
    `v:imagedata`, `v:fill` (R11, R12).
  - `Extents`: `w:drawing` is a graphic frame (R6); a new `object` extent (nearest `w:object` or
    `w:pict`) and a pass marking objects that hold a `w:control` or `o:OLEObject` (R4).
  - The found loop adds R4's objects and controls, R5's `w:altChunk`/`w:subDoc`, R13's
    `w:attachedTemplate`, R14's `w:mailMerge`, and the VML attributes (R12) as document-order
    reports.
  - A `fields()` pass (R7–R10): one walk in document order with a stack per story (nearest
    `w:txbxContent`, else the part); classifies each field from its instruction; refuses a computed
    type or a refused nested field; returns the refused fields' fldChar/instruction roots (swept
    once over the disjoint outermost instruction intervals, so it stays linear), the `w:fldSimple`s
    to unwrap, and one report per outermost refused field; `Err(Invalid)` on unbalanced characters.
  - `allowed_field(instruction)`: the R7 list as a sorted `const`, binary-searched; `HYPERLINK`'s
    destination parsed past `\l`, `\o`, `\t` and their arguments and checked with
    `destination_allowed`.
  - Unreported removals: `w:dirty` (stripped), `w:linkStyles`, `w:updateFields` (roots), which
    count as changes, so the part is rewritten.
  - Unwrap edits: a refused `w:fldSimple`'s start tag and end tag are spliced out (skipped inside a
    removed root).
  - `part()` takes `released: &dyn Fn(&Relationship) -> bool` (R3): a released relationship goes
    unreported whatever its type, with what refers to it. The tests' helper and both
    `compyla-pptx` call sites pass `&|_| false`.
  - Unit tests: one per requirement on inline parts (as the existing ones are), plus a test that
    reads `docx-active-content.dotx` (`include_bytes!`, as `fonts.rs` does) and sanitises each part,
    checking the kept elements and attributes (re-read), the kept relationships and the `Removed`
    list; `footer2.xml` stays byte for byte; and each part of `docx-unbalanced-fields.dotx` is
    `Invalid`.
- `crates/compyla-pptx/src/lib.rs`: pass `released` (none) at the two `sanitize::part` calls.
- `crates/compyla/src/lib.rs`: `content_removed` gives messages for the new kinds (shortened,
  escaped values, §10.4); unit tests for each message.
- `crates/compyla/tests/hostile.rs`: a header with every element a field character (deeply nested
  fields, then many sibling fields), and one with many refused fields, each sanitised within
  `BOUND`.

## Order of work

1. `plan.md` and the `spec.md` details. Commit.
2. §10.4 and §6.8 text (spec-change skill). Commit "Specify sanitising docx templates in §10.4".
3. `make_templates.py`, the generated packages, the README line; `make spec` passes. Commit.
4. Row C70. Commit "Record C70 for sanitising docx templates".
5. Code: `dom::reference`, the sanitiser (vocabulary, objects, imported content, links, settings,
   then fields, then the `released` hook), the pptx call sites, the facade messages, the tests and
   hostile regressions. One or two commits ("Sanitise a docx template's objects, links and
   settings", "Sanitise a docx template's fields").
6. `make verify`; then PR closing #107, review against `REVIEW.md`, fixes as "Fix the review of …"
   commits, CI green, rebase merge. Comment on #16 that it selects the kept parts and notes'
   separators (R1, R2) and passes the body's relationships as `released` (R3), and on #108 that
   `templates/docx-active-content.dotx` is its fixture's template. Tick #107 in #119.

## Risks

- **pptx regressions.** The sanitiser is shared; render/121 and 122 and the existing 40-odd unit
  tests pin pptx behaviour (R17). Every new rule is namespace-gated to W, VML or settings elements.
- **Linearity of the field pass** is the riskiest step: nested fields and instruction intervals
  must be swept once, not per field. The hostile regressions cover deep nesting and many siblings.
- **Text decoding.** Instructions written with character references or split over runs must read
  as Word reads them; a mismatch would let a refused type through. Fail-closed: anything not on
  the allowlist after decoding goes.
- **Not taken:** a separate docx sanitiser (two codebases for one model), and one package per
  concern (many near-identical binaries for #108 to choose from).

## Proof

- `cargo test -p compyla-ooxml sanitize` — the new and existing sanitiser tests pass.
- `cargo test -p compyla --test hostile` — the field regressions finish within the bound.
- `make verify` ending with `verify: ok`, pasted into the PR. render/121 and 122 unchanged.
- No output a viewer opens changes in this PR (no docx renderer yet; pptx output unchanged), so the
  real-viewer checklist item is N/A here and moves to #108/#16.
