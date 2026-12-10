# Intent: Sanitise supplied docx templates

Issue: #107

## Problem

§10.4 removes active and external content from a supplied template's kept parts (C58), but its
rules are written for PresentationML, and so is the code that applies them. The docx renderer (#16)
will accept a supplied `.docx` or `.dotx` and keep its styles, numbering, theme, settings, headers
and footers (D12, §6.8). Nothing says what happens to the active and external content a Word
template can carry, and the sanitiser would miss most of it:

- **What the text covers.** §10.4 names `p:oleObj`, `p:control`, `p:controls`, `p:timing`,
  `p:transition`, `a:graphicData` and `a:blip`, and says legacy VML "in a deck" only draws OLE
  objects and controls. None of it names a WordprocessingML element, so a docx template's OLE
  object, control or VML shape has no rule for what goes with it.
- **What the code covers.** `crates/compyla-ooxml/src/sanitize.rs` removes relationships of type
  `oleObject`, `control`, `vmlDrawing` and `webextension` and every external target whatever the
  format, but finds objects and controls only as PresentationML (`is_p("oleObj")`,
  `is_p("control")`, `STRICT_P`). In a docx part, an element that refers to a removed relationship
  is removed on its own, so a `w:object` loses its `o:OLEObject` or `w:control` and keeps an empty
  shell, and a `w:control` outside any relationship isn't seen at all. Today only `compyla-pptx`
  calls the sanitiser.
- **What a Word template can carry that a deck can't** (candidates, to confirm):
  - OLE objects (`w:object` with `o:OLEObject`, `w:objectEmbed`, `w:objectLink`) and ActiveX
    controls (`w:control`), in headers and footers as well as the body;
  - imported content (`w:altChunk`: HTML, RTF or MHT that Word converts on open) and
    sub-documents (`w:subDoc`);
  - fields that fetch, run or import something when Word updates them: `DDE`, `DDEAUTO`,
    `INCLUDETEXT`, `INCLUDEPICTURE`, `IMPORT`, `LINK`, `DATABASE`, `MACROBUTTON`, `PRINT`, and
    `HYPERLINK` to a destination §4.5 refuses; in simple (`w:fldSimple`) and complex
    (`w:fldChar`/`w:instrText`) form, nested, in a header or footer the output keeps;
  - in the settings part: an attached template (`w:attachedTemplate`, the template-injection
    route) with `w:linkStyles`, a mail-merge data source with its connection string and query
    (`w:mailMerge`), `w:updateFields`, which makes Word update every field on open, and an XSLT
    transform (`w:saveThroughXslt`);
  - frames (`w:frameset`, in web settings) that load other documents;
  - a glossary document (building blocks, `AUTOTEXT` and `GLOSSARY` fields' source), which can
    hold any of the above;
  - VML shapes with a hyperlink attribute (`href`, `o:href`) rather than a relationship.
- **What is kept.** §6 and §10.4 say a docx output keeps the template's styles, numbering, theme,
  settings, headers and footers, but not what happens to its other parts: the glossary document,
  footnotes and endnotes (their separators), comments, custom XML, web settings, the font table and
  its embedded fonts. What can't be kept can't need sanitising, so the list of kept parts decides
  the scope.

A pdf or xlsx output takes only page setup, theme tokens, embedded fonts and the language from a
docx template (§10.4), and copies no part, so this concerns docx output only.

## Proposed outcome

- §10.4 says which parts of a docx template the output keeps, and for each kind of active and
  external content above, whether it is removed, what goes with it, and that it is reported as
  `template_content_removed` (or why it isn't).
- The rules read by namespace for Transitional and Strict WordprocessingML alike, as they already do
  for PresentationML and DrawingML.
- The sanitiser applies them to a docx template's kept parts, and a part with nothing to remove is
  still kept byte for byte. The pptx behaviour and render/121's output don't change.
- `spec/tools/make_templates.py` generates hostile docx templates covering each case, checked by
  `check_templates.py`, with tests that run the sanitiser on them. The render fixture is #108's.
- A C row records the change, and `make verify` passes.
- It lands before #16 accepts a supplied template.

## Affected users and systems

- Authors and organisations converting to docx with a supplied template, which may come from
  anywhere (§12): what the output keeps of their template, and what Word does when it opens it.
- `docs/markdown-spec.md` §10.4 (and §6 where it names kept parts), §12, the changes table;
  `spec/diagnostics.json` if `template_content_removed`'s message or details change.
- `crates/compyla-ooxml/src/sanitize.rs` and its tests; `crates/compyla` where it reports removals.
- `spec/tools/make_templates.py`, `spec/tools/check_templates.py` and the generated hostile
  `.dotx` files, and the sanitiser's tests over them.
- Whoever implements #16, who calls the sanitiser on the parts the docx output keeps.

## Constraints

- C58's model stays: what refers to a removed relationship goes with it, what only removed content
  used goes too, embedded data nothing kept refers to goes, one `template_content_removed` per
  object, control, add-in, action or other removed relationship, at most the cap (§11.2).
- §12 and §12.1: the template is hostile input. Every pass stays linear in the part's size, and
  every kept XML part is read, so content is found however it is written (character references,
  Strict namespaces, `mc:AlternateContent` branches).
- §13: the same template gives the same bytes; parts and removals are handled in a fixed order.
- §11.1: nothing is dropped silently. Content removed is reported, unless §10.4 says it goes
  unreported (as for relationships the output drops for its own reasons, C60).
- D12: template-first. The template's styles, numbering, theme, headers and footers stay, except
  what §10.4 removes; a header that loses a field keeps the rest of its content.
- D11 and D8: the sanitiser stays in `compyla-ooxml`, doing no I/O; hosts aren't touched.
- §10.4's refusals (`template_invalid`) don't change: macro-enabled, encrypted, DTD-bearing and
  over-limit packages are still refused before sanitising.
- The spec-change order: spec text, registry and schemas, fixtures, C row, then code.
- Out of scope: the docx renderer itself (#16) and lifting package assembly into `compyla-ooxml`
  (#110).
- The user's decision (2026-12-10): **this change tests the sanitiser over the generated hostile
  templates; the docx render fixture that encodes these rules is #108's**, designed with the docx
  projection keys, as for #105 and #106.

## Open questions

- **Which docx template parts the output keeps** (glossary, footnotes and endnotes, comments,
  custom XML, web settings, people, the font table): settled in `spec.md`, the user accepting it.
- **Fields:** whether field types are allowed by a list of safe ones (`PAGE`, `NUMPAGES`,
  `STYLEREF`, …) or refused by a list of dangerous ones, and whether a removed field keeps its
  cached result as plain text: settled in `spec.md`, the user accepting it.
- **Settings:** which elements go (`w:attachedTemplate`, `w:linkStyles`, `w:mailMerge`,
  `w:updateFields`, `w:saveThroughXslt`, …) and which of those are reported: settled in `spec.md`,
  the user accepting it.
