# Spec: Sanitise supplied docx templates

Issue: #107 · Intent: [intent.md](intent.md)

The requirements below become `docs/markdown-spec.md` §10.4 text and the C70 row. They extend C58's
model to WordprocessingML rather than replacing it: what refers to a removed relationship goes with
it, what only removed content used goes too, each removal is reported once, and every kept XML part
is read by namespace, Transitional and Strict alike. The principle for docx: **a kept part keeps
what it shows and loses what Word would fetch, run, import or prompt for when it opens or updates
the document.**

`W` below means WordprocessingML, Transitional
(`http://schemas.openxmlformats.org/wordprocessingml/2006/main`) or Strict
(`http://purl.oclc.org/ooxml/wordprocessingml/main`); `v:` and `o:` are VML's
(`urn:schemas-microsoft-com:vml`, `urn:schemas-microsoft-com:office:office`).

## Requirements

### What a docx output keeps

- **R1. Kept parts.** Of a docx template's main document, the output keeps the final body
  `w:sectPr` (§6.8) and these relationships, with the parts they reach: styles (and
  `stylesWithEffects`), numbering, settings, web settings, the font table (its embedded fonts
  included), the theme, custom XML, footnotes and endnotes, and the headers and footers the kept
  `w:sectPr` refers to. Everything else the main document relates to goes, unreported, with the
  body: comments (with their extended, ID and extensible parts, and the people part), the glossary
  document (building blocks), and whatever only the body used (its images, hyperlinks, charts,
  objects, and headers and footers only its section breaks referred to).
- **R2. Notes.** A kept footnotes or endnotes part keeps only its separators (`w:type` `separator`,
  `continuationSeparator`, `continuationNotice`), which the settings' note properties refer to; its
  notes are body content and go, unreported.
- **R3. What the body used goes unreported.** A relationship of the main document that only the
  removed body referred to goes with it, unreported, whatever its type: the body is the template's
  sample content, as a deck's slides are (C60). A relationship nothing referred to is treated as in
  any kept part (C58): reported if §10.4 removes it by its type or target.

### Objects, controls and imported content

- **R4. OLE objects.** Each `w:object` is removed whole: an embedded or linked object (with its
  preview shape, `o:OLEObject`, `w:objectEmbed` or `w:objectLink`), or an ActiveX control if it
  holds a `w:control`. So is each `w:pict` holding an `o:OLEObject` or a `w:control`. An
  `o:OLEObject`, `w:objectEmbed`, `w:objectLink` or `w:control` anywhere else is removed itself.
  The run around it stays. One `template_content_removed` each, as an OLE object or an ActiveX
  control.
- **R5. Imported content.** Each `w:altChunk` (HTML, RTF, MHT or another document that Word imports
  on open) and each `w:subDoc` (a sub-document) is removed, with its relationship (`aFChunk`,
  `subDocument`, removed whatever its target) and the part only it reached. One
  `template_content_removed` each.
- **R6. Graphic frames.** In a docx part, the graphic frame of §10.4's rule ("the graphic frame
  whose payload it is") is the `w:drawing` holding the `a:graphicData`.

### Fields

- **R7. Which fields stay.** A field (`w:fldSimple`, or a complex field from its `w:fldChar`
  `begin` to its `end`) stays only if its type is one of: `=`, `ADVANCE`, `AUTHOR`, `AUTONUM`,
  `AUTONUMLGL`, `AUTONUMOUT`, `BARCODE`, `BIDIOUTLINE`, `COMMENTS`, `COMPARE`, `CREATEDATE`,
  `DATE`, `DISPLAYBARCODE`, `DOCPROPERTY`, `DOCVARIABLE`, `EDITTIME`, `EQ`, `FILENAME`, `FILESIZE`,
  `FORMCHECKBOX`, `FORMDROPDOWN`, `FORMTEXT`, `GOTOBUTTON`, `HYPERLINK`, `IF`, `INDEX`, `INFO`,
  `KEYWORDS`, `LASTSAVEDBY`, `LISTNUM`, `NOTEREF`, `NUMCHARS`, `NUMPAGES`, `NUMWORDS`, `PAGE`,
  `PAGEREF`, `PRINTDATE`, `QUOTE`, `REF`, `REVNUM`, `SAVEDATE`, `SECTION`, `SECTIONPAGES`, `SEQ`,
  `SET`, `STYLEREF`, `SUBJECT`, `SYMBOL`, `TA`, `TC`, `TEMPLATE`, `TIME`, `TITLE`, `TOA`, `TOC`,
  `USERADDRESS`, `USERINITIALS`, `USERNAME`, `XE`. These only read the document, its properties,
  the clock or the user's name, number things or format their result. Every other type is refused,
  among them `DDE`, `DDEAUTO`, `INCLUDETEXT`, `INCLUDEPICTURE`, `IMPORT`, `LINK`, `EMBED`,
  `DATABASE`, `RD`, `MACROBUTTON`, `PRINT`, `ADDIN`, `AUTOTEXT`, `AUTOTEXTLIST`, `GLOSSARY`, `ASK`,
  `FILLIN` and the mail-merge fields, and so is an unknown or empty one. A `HYPERLINK` field stays
  only if its destination is one §4.5 allows, or it has only a `\l` location.
- **R8. A field's type** is the first word of its instruction (for `w:fldSimple`, its `w:instr`;
  for a complex field, the text of its `w:instrText` and `w:delInstrText` between its `begin` and
  its `separate`, or its `end` without one, outside any field nested there), after leading
  whitespace, up to whitespace, a `\` or a `"`, compared without ASCII case; an instruction that
  starts with `=` is of type `=`. A complex field whose instruction starts with a nested field (the
  type is computed) is refused. A field whose instruction holds a refused field is refused with it.
- **R9. A refused field keeps its result.** Its field characters, and its instruction (every
  `w:instrText`, `w:delInstrText` and nested `w:fldChar` from its `begin` up to its `separate`,
  wherever its run starts, and every run whose whole span lies between them), are removed; the runs of its result stay as plain text. A complex field
  without a `separate` has no result and goes from `begin` to `end`. A refused `w:fldSimple` is
  replaced by its content. One `template_content_removed` per refused field, naming its type; a
  refused field inside another refused field's instruction is part of that one. Fields (and R12's
  VML attributes) in the branches of an `mc:AlternateContent` are reported for the branch with the
  most of them, the first on a tie, as an object in one is reported once.
- **R10. Field structure.** Complex fields are matched within each story: the part, and each
  `w:txbxContent` (a text box), on its own. A `separate` or `end` with no open field, a second
  `separate`, or a `begin` left open at the end of its story makes the render fail
  (`render_failed`), as a malformed part does. Each `w:dirty` attribute on a field character or a
  simple field is removed, unreported, so the output opens with no prompt (§6.1).

### Links

- **R11. Hyperlinks in docx.** `w:hyperlink` is a hyperlink element for §10.4's rules, beside
  `a:hlinkClick`, `a:hlinkHover` and `a:hlinkMouseOver`: a relationship of the hyperlink type it
  refers to stays a hyperlink. A `w:hyperlink` whose relationship is removed (its destination
  refused) loses the attribute naming it and keeps its runs, as a picture's `a:blip` keeps its
  image; reported once, as today.
- **R12. VML links.** A `v:imagedata` or `v:fill` that refers to a removed relationship loses the
  attribute naming it and keeps an embedded image if it has one, as `a:blip` does. On a VML element,
  an `href` attribute (a shape's hyperlink) whose destination §4.5 refuses is removed and reported
  as a hyperlink; a `src` or `o:href` attribute (an image or fill read from a location rather than
  the package) is removed whatever its value and reported as a linked image.

### Settings

- **R13. Attached template.** `w:attachedTemplate` is removed with its relationship
  (`attachedTemplate`, removed whatever its target), reported once as an attached template; so is
  `w:linkStyles` (which updates the styles from it on open), unreported.
- **R14. Mail merge.** `w:mailMerge` is removed whole, with its data source, header source,
  connection string and query, and the relationships only it used (`mailMergeSource`,
  `mailMergeHeaderSource`, `recipientData`). One `template_content_removed`.
- **R15. Updating on open.** `w:updateFields` is removed, unreported (§6.4: the output doesn't ask
  Word to update fields).

### Unchanged

- **R16. The rest of C58 holds for docx as written**: external relationships other than hyperlinks,
  hyperlinks §4.5 refuses, actions that run something, Office add-ins, `oleObject` and `control`
  relationships, `mc:AlternateContent` and extensions, embedded data nothing kept refers to, a part
  only removed relationships reached, the cap, the byte-for-byte rule, the root rule and shown text.
  `vmlDrawing` relationships still go in any package (Word writes its VML inline, where R4 and R12
  apply).
- **R17. pptx doesn't change.** render/121 and render/122 keep their output and diagnostics; the
  WordprocessingML and VML rules find nothing in a deck's PresentationML parts, and a deck's VML
  drawings are never parsed (they go by relationship).
- **R18. pdf and xlsx don't change.** They copy no template part (§7, §9.2, §10.4), so nothing is
  sanitised for them.

## Design

- **The sanitiser stays one function over one part** (`compyla_ooxml::sanitize::part`), reading
  every kept XML part by namespace, whatever the format: WordprocessingML elements don't occur in
  PresentationML parts, so one rule set serves both (R17) and a Strict or mixed part is read the
  same way. New vocabulary is added to `Node` classification (`is_w`, `is_v`) and to `Extents`
  (`w:drawing` as a graphic frame, `w:object`/`w:pict` as an object's extent).
- **Fields need text.** `Node` gains the text of `w:instrText` and `w:delInstrText` elements (and
  `w:instr`), read with character references decoded, and a field pass matches `w:fldChar`s per
  story in one linear walk with a stack, classifies each field, and marks what goes (R9). Text is
  bounded by the part (§12.1), and each instruction is read once, so the pass stays linear.
- **Removals beyond whole elements.** R9 keeps a refused field's result: its field characters,
  instruction elements and wholly-contained runs become element roots, which `splice` already
  removes; a refused `w:fldSimple` is unwrapped (its start and end tags spliced out). R11 and R12
  strip attributes as the blip rule does (`without_attributes`), extended to unqualified `href` and
  `src` and `o:href`. R10's `w:dirty` and R13's `w:linkStyles` and R15's `w:updateFields` are
  removals that aren't reported.
- **Reporting.** `Removed` gains `Field { kind }`, `Imported`, `SubDocument`, `AttachedTemplate {
  target }`, `MailMerge` and `LinkedImage { target }`; the facade (`content_removed`) gives each a
  message. `template_content_removed`'s registry entry doesn't change (profiles `*`, warning,
  advisory, render stage, no position).
- **R3 needs a hook.** A docx output's main document is rewritten by #16, which removes the body
  and knows which relationships only the body used. Today `dropped` relationships are unreported
  only when §10.4 wouldn't remove them by type (C60). `part` gains a second set, relationships
  `released` by removed content, which go unreported whatever their type. pptx passes none.
- **Which parts are kept (R1, R2) is #16's code**: the docx renderer selects parts and removes the
  body, then calls the sanitiser on each kept part. This change specifies it and implements the
  sanitiser, its hook and its tests; it lands before #16 accepts a supplied template.
- **No I/O, no new dependency** (D11); everything stays in `compyla-ooxml` and the facade (D8).

## Contract changes

- `docs/markdown-spec.md` §10.4: the docx kept parts (R1–R3), and the WordprocessingML and VML
  cases (R4–R15) beside C58's, which become format-neutral where they named "in a deck". §6.8
  refers to R1 for the parts a docx output keeps.
- `docs/markdown-spec.md` changes table: **C70**, "§10.4 sanitises a docx template: the parts a
  docx output keeps; OLE objects, controls, imported content and sub-documents removed; fields
  allowed by type, a refused one keeping its result as text; attached templates, mail merge and
  updating on open removed from the settings; `w:hyperlink`, VML image data and VML links read as
  C58 reads DrawingML's (§10.4)". Previously: "§10.4's rules named PresentationML only; a Word
  template's objects, fields and settings had no rule". Fixture: "render fixture in #108".
- `spec/diagnostics.json`: none. `template_content_removed` already applies to every profile.
- Schemas, `docs/architecture.md`: none.

## Fixtures and tests

- **Generated templates.** `spec/tools/make_templates.py` gains two hostile packages in
  `spec/conformance/templates/` (checked by `check_templates.py`; no suite reads the directory):
  `docx-active-content.dotx`, which sanitises, and `docx-unbalanced-fields.dotx`, whose parts fail
  (R10). Each concern is its own part, so a failure names it, and #108 can reuse the first as its
  fixture's template. They cover:
  - objects: `w:object` with `o:OLEObject` (embedded, linked), with `w:control`; `w:pict` with
    `w:control`; an object in `mc:AlternateContent` (R4, R16);
  - imported content: `w:altChunk` with its HTML part, `w:subDoc` with an external target (R5);
  - fields, in a header and a footer and a text box: allowed (`PAGE`, `NUMPAGES`, `STYLEREF`,
    `DATE`, `HYPERLINK` to `https:` and with `\l`), refused (`DDEAUTO`, `INCLUDETEXT`,
    `INCLUDEPICTURE`, `HYPERLINK` to `file:`, a field type in another case, a type computed by a
    nested field, an allowed `IF` holding a `DDE`), simple and complex, with and without a result,
    with `w:dirty`, and with its instruction split across runs and written with character
    references (R7–R10);
  - unbalanced fields: a stray `end`, an unclosed `begin` (R10, `render_failed`);
  - links: `w:hyperlink` to `https:` and to `file:`, `v:imagedata` with an external `r:href`
    beside an embedded `r:id`, VML `href` and `src` (R11, R12);
  - settings: `w:attachedTemplate` to a remote `.dotm` with `w:linkStyles`, `w:mailMerge` with an
    external data source, connection string and query, `w:updateFields` (R13–R15);
  - Strict: one header in the Strict namespaces (R16).
- **Tests** in `crates/compyla-ooxml` (next to `sanitize.rs` or in `tests/`) run `sanitize::part`
  on each generated template's parts and check the kept bytes (the elements and attributes that
  remain, re-read), the relationships kept, and the `Removed` list, R1–R16 each at least once.
  A part with only allowed content stays byte for byte.
- **Facade tests** check each new `Removed` kind's message (shortened, escaped text, §10.4).
- **Hostile regressions** in `crates/compyla/tests/hostile.rs`: a header with the most elements
  §12.1 allows, all fields nested in one another, and one with every run a field character, stay
  linear (R8, R10).
- **pptx unchanged**: render/121, render/122 and the rest of the render suite pass as they are
  (R17).
- **Render fixture**: #108's, by the user's decision (intent.md), with the docx projection keys.

## Areas of concern

Each was put to the user on 2026-12-10, who accepted the recommendation:

- **The field allowlist (R7) is a judgement on Word's behaviour**, taken from Word's field
  reference, not from testing each field in Word. It is fail-closed: an unknown type goes and its
  result stays. *Accepted: the allowlist, a refused field keeping its result as text.* A type real
  templates need that isn't listed is a later change to R7.
- **Unbalanced fields fail the render (R10)** rather than guessing where a field ends, which could
  keep a `DDEAUTO` instruction. Word writes balanced fields. *Accepted: fail.*
- **Kept parts (R1, R2) are a docx output decision #16 follows.** Dropping the glossary loses a
  corporate template's building blocks in the output; keeping custom XML keeps what metadata the
  template's author stored there, while document properties are never copied. *Accepted: drop the
  glossary, keep custom XML.*
- **An attached template is reported (R13)**, so most supplied templates, which attach
  `Normal.dotm` by a local path, produce one `template_content_removed`. **VML `src` and `o:href`
  (R12)** are removed whether or not Word fetches from them. *Accepted: report it, as C58 reports
  every removed external target; remove the VML locations.*

## Review changes

The review of #155 found four gaps, fixed in §10.4 and the code, and two the user decided
(2026-12-10):
- A field is refused when what Word reads of it depends on what the sanitiser can't see: a field
  character or instruction text in an `mc:AlternateContent` branch, an element of another namespace
  or a revision, or plain text in its instruction (R8).
- A `HYPERLINK` holding any nested field is refused: the nested result can be its destination (R7).
- Unwrapping a refused `w:fldSimple` that is a part's root fails the render, as removing it would.
- Objects and controls are found outside text boxes only, and alternates' reports are chosen at
  every level of nesting.
- *The user's decisions:* form fields' `w:entryMacro` and `w:exitMacro` are removed and reported;
  the settings' `w:saveThroughXslt` (with `w:useXSLTWhenSaving`) and the web settings'
  `w:frameset` are removed whatever they target, each reported once.
