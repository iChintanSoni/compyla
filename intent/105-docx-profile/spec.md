# Spec: A docx profile complete enough to implement

Issue: #105 · Intent: [intent.md](intent.md)

The requirements below become `docs/markdown-spec.md` text. Each says what output a conforming docx
renderer writes, so that #16 can be built from §6 alone. Units: twips (1/20 pt) for page and
paragraph geometry, EMU for drawings (1 twip = 635 EMU); every conversion rounds down in integer
arithmetic.

## Requirements

### Styles and the house template

- **R1. Style lookup.** Every style the output uses is found by name, as now. A style of the
  needed type wins. A same-named style of another type counts as a match only through its `w:link`
  to a style of the needed type; otherwise the style is missing. `basedOn` chains in the template
  are followed for at most 32 steps; a cycle or a longer chain ends there, as if the chain had
  reached the document defaults.
- **R2. Adding a missing style.** A missing style is copied from the house template, and so is every
  style its `w:basedOn` and `w:next` name, in turn, resolved by the same lookup. References are
  rewritten to the IDs the styles end up with. An added style keeps its house ID unless the
  template uses that ID (compared without ASCII case); then it takes the ID followed by `-2`, `-3`,
  …, the first unused. An added style keeps its house name unless that name is taken by a style of
  another type; then it is named `<name> (Compyla)`, then with ` 2`, ` 3`, … after that. Added
  styles never carry `w:default`. A template without a styles part takes the house styles part
  whole (`no_styles_xml`, unchanged).
- **R3. The house template** is a bundled `.dotx` with A4 portrait pages, 1,440-twip margins and
  708-twip header and footer distances, no headers or footers and no body content. Its theme is
  the house pptx template's (Calibri Light and Calibri, the Office colours). Its document defaults
  are the minor theme font at 11 pt, 160 twips after a paragraph and a line pitch of 259/240. Its
  styles, each named as Word stores it:

  | Name | Type | Properties |
  |------|------|------------|
  | `Normal` | paragraph, default | Document defaults only |
  | `heading 1`–`heading 6` | paragraph | Major theme font, accent 1 (`2F5496` shade for 1–5, `1F3763` for 6); 16, 13, 12, 11, 11, 11 pt; italic at 4; 240 twips before 1, 40 before 2–6, 0 after; keep with next and keep lines; outline levels 0–5; next `Normal` |
  | `Quote` | paragraph | Italic, centred, colour `404040`, 864 twips indent on each side, 200 before, 160 after |
  | `Code` | paragraph | Consolas 10 pt, shading `F2F2F2`, single line pitch, 0 before, 160 after, next `Normal` |
  | `List Paragraph` | paragraph | 720 twips left indent, contextual spacing |
  | `toc 1`–`toc 3` | paragraph | 100 after; 0, 220 and 440 twips left indent |
  | `Default Paragraph Font` | character, default | Empty |
  | `Inline Code` | character | Consolas |
  | `Hyperlink` | character | Theme colour `hyperlink`, single underline |
  | `Normal Table` | table, default | 108 twips left and right cell margins |
  | `Table Grid` | table | Based on `Normal Table`; single ½ pt borders, inside and out, colour auto |
  | `No List` | numbering, default | Empty |

  Its numbering part holds two abstract numberings, both `multilevel`, each level with a 720-twip
  left indent per level and a 360-twip hanging indent: `Compyla Bullet` (levels cycling • U+2022,
  ◦ U+25E6, ▪ U+25AA) and `Compyla Number` (levels cycling `%n.` in decimal, lower letter, lower
  roman). Its settings: default tab stop 720, compatibility mode 15, no `w:updateFields`, no
  `w:rsids`. The spec text is enough to write its generating script (that script is #16's).

### Blocks

- **R4. Paragraphs and headings.** `paragraph` → `Normal`. A §5 heading → `heading n`. A section
  inside a list item or a quote (§5) is a paragraph of its context's style with bold runs. `"\n"` →
  `w:br`; a tab → `w:tab`.
- **R5. Code blocks** are one paragraph in `Code`, each line ending a `w:br`, indentation and empty
  lines kept, no highlighting.
- **R6. Breaks.** `break` (§5) is an empty `Normal` paragraph with a single ½ pt bottom border.
  `pagebreak` is a paragraph holding only `w:br w:type="page"`.
- **R7. Quotes.** Paragraphs in a quote use `Quote`. Every other block in it is indented by the
  `Quote` style's resolved left indent (else 720 twips), added to its context's; nested quotes add
  up.
- **R8. Lists: numbering.** A bullet list uses the abstract numbering of the template's
  `List Bullet` paragraph style, and an ordered list `List Number`'s, reached through the style's
  `w:numPr/w:numId` and, where that abstract numbering names a numbering style, one more hop
  through it. Where the style, its numbering or the hop is missing, the house `Compyla Bullet` or
  `Compyla Number` is added (with the numbering part, its relationship and content type if the
  template has none). Added abstract numbering and instance IDs follow the template's highest, in
  document order.
- **R9. Lists: instances and levels.** Every IR list is its own `w:num`, at level *d* (the number of
  lists enclosing it, capped at 8, so nesting beyond 9 levels renders at the 9th). An ordered
  list's instance overrides the start of its level with `start` (else 1). Nesting mixes freely: a
  bullet list inside an ordered one uses the bullet numbering at its own level. An ordered list
  whose `start` is outside 0–32,767 (Word's range) is written as text: each item's first paragraph
  begins with its number, a period and a tab, at the level's indentation, with no numbering.
- **R10. List items.** An item's first paragraph is `List Paragraph` with `w:numPr` (the item keeps
  its bullet or number even when empty). Its later blocks have no number: paragraphs are
  `List Paragraph`, and every block takes the level's left indent (from the numbering level's
  `w:ind`). A task item's first paragraph begins with ☑ (checked) or ☐ (unchecked) and a space, after
  its bullet or number.
- **R11. Tables.** A table uses the template's default table style, unless that style is named
  `Normal Table` (Word's built-in, borderless) or there is none; then `Table Grid`, added from the
  house template if missing (R2). The first row is the header: `w:tblHeader` (it repeats across
  pages), its runs bold. `w:tblLook` turns on first row and banded rows only. Each cell is one
  `Normal` paragraph whose `w:jc` is its column's alignment (`left`, `center`, `right`; none for
  `null`); an empty cell has an empty paragraph. The table is indented by its context's left indent.
- **R12. Table column widths (compose).** Layout is fixed (`w:tblLayout w:type="fixed"`), and the
  table's width is its context's available width *W* (R14), written in twips on `w:tblW`, each
  `w:gridCol` and each `w:tcW`. A column's *natural* width is the widest of its cells' lines (a cell
  breaks only at `"\n"`), and its *minimum* the widest unbreakable segment (UAX #14) of any cell,
  each measured per §3 in the cell's resolved run fonts (bold in the header), plus the cell's left
  and right margins (the table style's `w:tblCellMar`, else 108 twips each). Then:
  - if the naturals sum to at most *W*, each column gets its natural width scaled up in proportion
    to fill *W*;
  - else, if the minimums sum to at most *W*, each column gets its minimum plus a share of what
    remains, in proportion to its natural minus its minimum;
  - else each column gets *W* in proportion to its minimum.

  Each width rounds down and the last column takes the remainder. A column whose cells are all
  empty has natural and minimum widths of its margins.
- **R13. Images** are inline pictures (`wp:inline`), numbered in document order (`wp:docPr` and
  `pic:cNvPr` IDs from 1, named `Picture n`), with `descr` set to the alt text (empty when it is).
  A `media.link` is a click link on `wp:docPr`, allowed or fragment as for runs (R17). A JPEG's EXIF
  orientation is applied as in pptx (§8.8).
- **R14. Image size (compose).** The *available width* is the text column of the output's section
  (R19): page width minus left and right margins and gutter; with equal-width columns, one column's
  width; with unequal ones, the first column's. Inside a list item or a quote it is less the
  context's left indent (and a quote's right indent); inside a table cell it is the column's width
  (R12) less the cell's margins. An image is sized as §5 says, or by `::: image width=N%` to N% of
  the available width (which may scale it up). Then, if it is taller than the text area (page
  height minus top and bottom margins, as magnitudes), it is scaled down to that height. The aspect
  ratio is kept, and sizes are in EMU at 9,525 EMU per pixel at 96 DPI, rounded down.

### Runs, links and bookmarks

- **R15. Runs.** Bold, italic and strike are direct formatting. A code run takes `Inline Code`; a
  link run takes `Hyperlink`. A run that is both takes `Hyperlink` plus the fonts `Inline Code`
  resolves to, written directly (`w:rFonts`).
- **R16. Bookmarks.** Every §5 heading gets a bookmark around its paragraph's content, named
  `_cmp` followed by its ordinal among headings in document order (from 1). Word accepts these names
  (a letter or underscore first, at most 40 characters, letters, digits and underscores only), and
  the leading underscore hides them from Word's bookmark list, as Word's own `_Toc` bookmarks are.
  Where a kept part (a header, a footer) already has a bookmark of that name (compared without
  case), it is followed by `_2`, `_3`, …, the first unused. Bookmark IDs count from 0 in document
  order, skipping IDs kept parts use.
- **R17. Links.** An external destination is `w:hyperlink` with an external relationship. A fragment
  matching a heading's slug (§4.5) is `w:hyperlink w:anchor` naming that heading's bookmark. One
  matching no slug is `link_anchor_unresolved`, unchanged (§6.2).

### Directives

- **R18. Table of contents.** `::: toc` is a `w:sdt` with a `w:docPartObj` (gallery
  `Table of Contents`, unique) holding the field `TOC \o "1-3" \h \z \u`. Its cached result is one
  paragraph per heading of level 1–3 (§5, anywhere in the document, before or after the TOC, an
  empty title excepted), in document order, in style `toc n`, holding the heading's plain text as an
  internal hyperlink to its bookmark (R16), with no page number. The file doesn't ask Word to update
  fields (no `w:updateFields`, no `w:dirty`), so it opens with no prompt; updating the field (F9)
  adds page numbers. With no entries, the result is one empty paragraph. The TOC has no title of its
  own.
- **R19. Sections and page geometry.** The output has one section: the template's final body
  `w:sectPr`, kept whole (header and footer references, columns, title page, page numbering, …);
  section breaks inside the template's body go with the body, and headers and footers only they
  referenced go with them (§10.4). `page_size` replaces `w:pgSz`'s width and height (A4 11,906 ×
  16,838, Letter 12,240 × 15,840), swapped where the template's page is landscape (`w:orient`
  `landscape`, or wider than tall). `margins` replaces `w:pgMar`'s top, right, bottom and left
  (1,440 normal, 720 narrow), keeping header, footer and gutter. Size and margins each fall back
  separately: frontmatter, then the template's element (with both its width and height, or all four
  margins; else as absent), then A4 and 1,440. A template with no final `w:sectPr` gets one with
  those defaults and 708-twip header and footer distances.
- **R20. Misplaced directives** (docx and pdf, §1.5): `::: image` with no image to apply to (empty
  and not followed by a `media` block, or wrapping none), and `::: toc` or `::: pagebreak` inside a
  list item or a quote, where neither a field nor a page break can sit in the flow. Each is
  `directive_misplaced` and ignored.

### Document level

- **R21. Language.** With `meta.lang`, the output's document defaults (`w:rPrDefault`) take
  `w:lang w:val` (its other attributes kept) and the core properties `dc:language`; without it,
  the template's stand.
- **R22. Fonts.** A docx output embeds no fonts of its own. A template's embedded fonts (their parts,
  `w:fontTable` entries and the `w:embedTrueTypeFonts` and `w:saveSubsetFonts` settings) are kept as
  they are. Pinned fonts (§3) serve measurement only; the viewer substitutes for a family it lacks.
- **R23. Task glyphs** are ☑ (checked) and ☐ (unchecked) in every format: §6 changes from ☐/☒ to
  match §8.8, and §7's `glyph_missing` example follows.
- **R24. Default page in `inspect_template`.** Where a docx template's final section gives no page
  size or margins, the report gives A4 (595.3 × 841.9 pt) and 72 pt margins, the values the output
  uses (§7, R19), not Word's Letter. Size and margins fall back separately, as in R19.
- **R25.** `make verify` ends with `verify: ok`.

## Design

**Where each rule lives (D15).** Decisions about placement and size are compose's, made in
`compyla-core`'s `validate/` so `lint` and `convert` share them: the available width and its
context indents (R14), table column widths (R12), image sizes (R14), numbering instances and levels
(R9, including the text fallback), bookmark names (R16), TOC entries (R18), misplacement (R20) and
the section's page geometry (R19). The shape of the flow composed model that carries them is #109's;
this change states the rules it must carry. Everything else (style lookup and adding, XML) is the
docx renderer's (#16), on `compyla-ooxml`.

**Code in this change.** No renderer exists, so most requirements change text only. Two change
behavior that exists:
- R20's new cases (`toc`, `pagebreak` inside a list item or quote) go in the docx and pdf validate
  walk beside `image_directives` (`validate/mod.rs`), reported at the directive's line.
- R24 changes the fallback in `compyla-ooxml/src/inspect.rs` from Letter to A4 (11,906 × 16,838
  twips, so 595.3 × 841.9 pt) and 1,440-twip margins.

**Choices made with the user (2026-12-10):** ☑/☐ everywhere (R23); inspect reports A4 (R24); the
TOC opens with linked entries and no prompt (R18); tables use a bordered style and measured widths
(R11, R12). Choices made here, for review:
- **Code as one paragraph with breaks (R5)**, not one per line as in pptx: the shading is one box,
  spacing comes once after the block, and the block splits across pages like any paragraph. pptx
  writes a paragraph per line because a text body needs it for its own reasons (bullets, fit).
- **Numbering from `List Bullet`/`List Number` (R8)**, so a brand's bullets show, with the house
  definitions behind them; a bare abstract numbering can't be found by name reliably.
- **Bookmarks by ordinal (R16)**, not a rewritten slug. Slugs need rewriting anyway (hyphens are
  invalid in bookmark names, and Unicode letters are inconsistently accepted), a rewrite needs
  truncation and a collision rule, and the names are hidden either way.
- **`Table Grid` over a house style of our own (R11)**: it is Word's built-in, so a template likely
  has it, and users recognise it.
- **`toc` and `pagebreak` misplaced inside lists and quotes (R20)**: in pdf, Typst refuses a page
  break inside a container (whether a list item counts is #106's to confirm), and §7 says the two
  profiles share validation, so docx follows the stricter one.
- **No font embedding of our own (R22)**: embedding needs each font's `fsType` permission and
  Word's obfuscation, and pinned fonts are often substitutes under the template's name, which
  shouldn't be shipped under that name.

**Determinism (§13).** Every ID (styles, numbering, bookmarks, drawings) is assigned in document
order from the template's highest, all arithmetic is integer, and nothing iterates an unordered map.
**Hostile input (§12).** The `basedOn` walk is bounded (R1) and the numbering hop is one step (R8),
so a template's cycles can't loop. R2's chain of added styles walks the house template only, which
is fixed.

## Contract changes

- `docs/markdown-spec.md`:
  - §6 rewritten: the mapping table, and new subsections for the house template (R3), styles (R1,
    R2), lists (R8–R10), tables (R11, R12), images (R13, R14), runs and bookmarks (R15–R17), the TOC
    (R18), sections (R19), misplaced directives (R20), language and fonts (R21, R22).
  - §1.5: no change (it defers to each profile's list); §5's break row points at §6.
  - §7: the `glyph_missing` example reads ☑/☐ (R23).
  - §10.5: the docx page fallback is A4 and 72 pt (R24).
  - §12.1: a row for the `basedOn` chain, 32 steps (R1).
  - **C66** (R1–R22): "§6 specifies the docx output: style lookup and adding from the house template,
    the house template, lists, tables with measured columns, images and their available width, code
    blocks, bookmarks, the TOC field, the section and page geometry, misplaced `toc` and `pagebreak`,
    language and fonts" | Before: "§6 left these to the implementation: two renderers could differ
    on every one, and slugs made bookmark names Word repairs" | Fixtures: "lint/1xx (misplacement);
    render fixtures in #108".
  - **C67** (R23, R24): "Task items are ☑/☐ in every format; `inspect_template` reports a docx
    template's missing page setup as A4 with 72 pt margins, as output uses (§6, §10.5)" | Before:
    "§6 said ☐/☒ and §8.8 ☑/☐; inspect reported Letter with 1-inch margins while output used A4" |
    Fixtures: "inspect/104".
- `spec/diagnostics.json`: no change. `directive_misplaced` is already registered for every profile,
  and its summary lists no cases.
- Schemas: none (`template-report.schema.json` already allows any page).
- `docs/architecture.md`: D12's "the default table style" points to §6's rule (R11), and the
  embedding sentence says docx keeps a template's embedded fonts and embeds none of its own (R22),
  both as dated amendments citing C66.

## Fixtures and tests

- **lint/1xx-docx-markers-in-containers** (new, `oracle: "none"`): `::: toc` and `::: pagebreak`
  inside a list item and inside a quote, each `directive_misplaced` at its line; the same markers at
  the top level and inside a section, clean. **lint/1xx-pdf-markers-in-containers**: the same input
  for pdf (R20).
- **lint/1xx-docx-image-wraps-no-image** (new; no fixture covers it yet, though the code does):
  `::: image width=150%` wrapping only a paragraph is misplaced, and its invalid option isn't
  reported (R20).
- **inspect/104-docx-no-theme-no-styles**: the page becomes 595.3 × 841.9 pt with 72 pt margins.
  A new **inspect/1xx-docx-partial-page**: a template with `w:pgSz` and no `w:pgMar` reports its own
  size and the default margins (R24).
- **R1–R19, R21, R22** need the docx render projection, which #108 adds with their render fixtures
  (decided in the intent). Until then they are pinned by text only, and the C66 row says so.
- `make spec` checks C66 and C67; `make verify` covers the rest (R25).

## Areas of concern

- **Most rules land without a fixture.** §14 says every behavior change ships with fixtures. These
  rules describe a renderer that doesn't exist yet, and the render fixtures are #108's by the
  intent's decision, so C66's fixture column names #108. #16 can't be accepted until #108's
  fixtures pin them. Resolved by the user's decision in the intent; noted so the reviewer doesn't
  flag it.
- **Measured columns need fonts at lint time (R12).** Column widths depend on §3 measurement, so a
  docx `lint` measures table text as pptx `lint` measures slides. Unresolved fonts are measured with
  Carlito (§3); widths may then differ from what a viewer with the real font would choose, though
  they still fill the width. Accepted with the table choice; the user can revisit.
- **Typst and page breaks (R20).** The pdf reason rests on Typst refusing `pagebreak()` inside a
  container; #106 (the pdf profile) confirms it against the pinned Typst. If Typst allows it in list
  items, docx and pdf could allow it there too, in a later change. Resolved by #106.
- **The TOC has no page numbers until updated (R18).** A reader who never presses F9 sees a linked
  list without numbers. This is the user's choice over a prompt on every open.
- **Word's acceptance of the house numbering glyphs (R3).** ◦ and ▪ are in Calibri, but a template
  whose minor font lacks them shows a substitute; pdf reports it as `glyph_missing`. Word's own
  defaults use the Symbol and Wingdings fonts instead, which aren't present outside Windows and
  macOS. Accepted; #16's manual Word check confirms the rendering.

## Amended by the review of #152

The independent review found gaps the requirements above left; markdown-spec.md carries the fixed
text, and these amend the requirements:

- **R3.** The house theme is the house pptx template's own palette (accent 1 `2F5BEA`), not Office's,
  so heading colours are theme references: accent 1 shaded `BF` (`2344AF`) for 1–5 and `80`
  (`172D75`) for 6. A number level's text is `%`*n*+1 and a period (`%1.` at level 0).
- **R13.** Picture IDs follow the highest `wp:docPr` ID in the kept parts (a header logo), so they
  can't collide. A picture with empty alt text is marked decorative (`adec:decorative`), as
  `alt=""` means in HTML. A linked picture sits in a `w:hyperlink`, as text runs do (`a:hlinkClick`
  has no anchor).
- **R14.** The gutter is subtracted from the width unless `w:gutterAtTop` puts it at the top, where
  it reduces the height.
- **R16, R18.** A heading inside a container the profile omits (`notes`) isn't in the output: no
  bookmark, no ordinal, no TOC entry, and a fragment matching only its slug is unresolved (lint now
  reports it). TOC entries carry no character style, as in Word's own TOC.
- **R19.** `page_size` removes `w:code`. Top and bottom margins may be negative (Word's
  `ST_SignedTwipsMeasure`); margins count only when they leave room for text (left + right below
  the width, |top| + |bottom| below the height). Where size or margins fall back, the output writes
  the fallback over the template's element, so the output and inspect agree; a written `w:pgMar`
  keeps the template's header, footer and gutter, else 708, 708 and 0.
- **R20.** Only the comment form of a marker can be inside a list item or a quote (§1.3 opens fences
  at column 1 only), so the fixtures use it.
- **R24.** Follows R19; `template-report.schema.json` lets top and bottom be negative.
- **R26 (new).** pdf shares §6's mapping at the level of blocks and runs, the misplaced cases and
  the page geometry; §6's OOXML specifics are docx's own, and pdf's rules are #106's.
- **Fixtures.** lint/147 and 148 also put a marker at the top level and inside an unknown directive's
  quote; lint/150 pins the omitted-container anchor; inspect/115 has an incomplete `w:pgMar` (top
  and bottom only); inspect/116 a negative top margin; inspect/117 margins wider than the page.
- **Not here.** Word's 63-column table limit needs a rule and a check in Word; it is filed as #153, for #16.
