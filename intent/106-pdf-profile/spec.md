# Spec: A pdf profile complete enough to implement

Issue: #106 · Intent: [intent.md](intent.md)

The requirements below become `docs/markdown-spec.md` text, mostly §7. Each says what a conforming
pdf renderer draws, so that #17 can be built from §7 alone. The principle: **a pdf looks like the
docx the house template would give, in the template's theme.** Its sizes, spacing and indents are
the house `.dotx`'s (§6.4), converted to points (1 pt = 20 twips = 12,700 EMU); its fonts and
colours come from the template's theme. That is what §10.4 already says a pdf takes from a template
("page setup and theme tokens"), and it keeps docx and pdf output from one input recognisably the
same document.

Facts about Typst below were read from the 0.15.1 sources (`typst-pdf`, `typst-library`, `krilla`
0.8.2), the version the spike checked (D13).

## Requirements

### Theme

- **R1. Theme tokens.** A pdf takes from its template's theme, read as §9.2 reads it: the twelve
  colours and the major and minor fonts (Latin, East Asian, complex script). A colour slot the theme
  leaves out or that can't be read takes Office's default, and a font whose Latin typeface is blank
  Office's (Calibri Light, Calibri); §9.2's 31-character cap is a workbook's, not a pdf's. Nothing else of a docx or pptx template is read for a
  pdf except a docx template's page setup (R14) and language (R17): not its styles, numbering,
  headers, footers or masters.
- **R2. No template.** Without a template, or with one without a theme (`no_theme`), the theme is
  the house theme, the one the house pptx template and the house `.dotx` carry: Calibri Light and
  Calibri; dark 1 and dark 2 `1F2A44`, light 1 `FFFFFF`, light 2 `E8ECF3`, accents `2F5BEA`,
  `00A88F`, `F2A900`, `D64545`, `7A4FD1`, `4A5568`, hyperlink `0563C1`, followed hyperlink
  `954F72`.
- **R3. Derived colours.** A *shade* *s* of a colour multiplies each RGB channel by *s*/255,
  rounding down, as Word's `w:themeShade` does (the house `.dotx`'s `2344AF` is `2F5BEA` shaded
  `BF`). Text is black (`000000`), as Word's automatic colour on white; the page is white.

### Blocks and runs

- **R4. Body text.** Paragraphs are in the minor font at 11 pt, black, left-aligned, not justified
  and not hyphenated, with 8 pt after. Lines are spaced at 259/240 of single spacing, where single
  spacing is the paragraph's Latin face's ascent plus descent (§3's `usWinAscent` and
  `usWinDescent`) at its size, as Word spaces lines; the first line's top is the face's ascent above
  its baseline.
- **R5. Headings** (§5) are in the major font, regular weight unless their runs are bold: 16, 13,
  12, 11, 11 and 11 pt for levels 1–6; accent 1 shaded `BF` for 1–5 and `80` for 6; italic at
  level 4; 12 pt before at level 1 and 2 pt at 2–6, 0 after; kept with the next block and not split
  across pages. A section inside a list item or a quote (§5) is a paragraph of its context, its runs
  bold.
- **R6. Runs.** Bold, italic and strikethrough are drawn as such. Inline code is in the code face
  (R11) at the run's size, with no background. A link is in the theme's hyperlink colour,
  underlined; a link that is also code keeps the code face. A `"\n"` is a line break. A tab outside
  a code block is 36 pt of horizontal space (Word's default tab interval; Typst has no tab stops).
- **R7. Code blocks** are in the code face at 10 pt, single-spaced (the code face's ascent plus
  descent), on a `F2F2F2` background spanning the block's available width, 0 before and 8 pt
  after. Each line is kept, indentation and empty lines included, with no syntax highlighting. A tab
  advances to the next multiple of 4 columns.
- **R8. Quotes.** Paragraphs in a quote are italic, centred, in `404040`, indented 43.2 pt on each
  side, 10 pt before and 8 pt after. Every other block in a quote is indented by 43.2 pt, added to
  its context's; nested quotes add up.
- **R9. Breaks.** `break` (§5) is a ½ pt black rule across the available width, drawn at the bottom
  of an empty body-text line, followed by 8 pt. `::: pagebreak` and `<!-- pagebreak -->` start a new
  page. The misplaced cases are §6.1's.
- **R10. Lists.** Level *d* is the number of lists enclosing the list, capped at 8. Its marker sits
  at 36 × *d* pt from the context's left edge and its text at 36 × (*d* + 1) pt (§6.4's 720-twip
  steps and 360-twip hanging indent, the marker hanging 18 pt before the text). Bullets cycle •, ◦
  and ▪ by level; ordered lists cycle decimal, lower letter and lower roman, followed by a period,
  starting at `start` (else 1). A number a scheme can't write (0 in letters or roman) is written in
  decimal. Paragraphs of one list have no space between them; the list's last paragraph keeps 8 pt
  after. An item's later blocks are indented to its text. A task item begins with ☑ or ☐ and a
  space after its marker (C67), the box drawn in the code face's stand-in (R11).
- **R11. The code face.** Code is set in the family `Consolas`, resolved through §3's chain. Where
  only its stand-in resolves it, a pdf draws it with **DejaVu Sans Mono** (Book, Bold, Oblique, Bold
  Oblique), the monospace font Typst bundles (`typst-assets`, Bitstream Vera licence), and measures
  it by its fixed advance, 1,233/2,048 em, in pdf only; docx and pptx keep Consolas's 1,126/2,048.
  Task boxes are always drawn in DejaVu Sans Mono Book, which has ☐ and ☑ (Carlito has neither).
  A code run's latin face is the code face, and its East Asian and complex faces are the body's
  (the theme's minor), as Word's `Inline Code` sets only the Latin fonts.
- **R12. Tables.** As §6.6's `Table Grid`: ½ pt black borders inside and out, 5.4 pt cell margins
  left and right and 0 top and bottom, each cell one body-text paragraph (8 pt after) aligned to
  its column, the header row bold and repeated at the top of each page it spans. Column widths are
  §6.6's algorithm with *W* the available width, the pdf's faces and 5.4 pt margins, in compose
  (D15). The table is indented by its context's left indent.
- **R13. Images.** Sized as §6.7, in compose: the available width is the text column (R14) less the
  context's indents, or a cell's column less its margins; never scaled up unless `::: image
  width=N%`; capped at the text area's height; aspect kept. EXIF orientation is applied. A GIF is
  drawn as its first frame. A `media.link` makes the image a link. Each image is its own block, 8 pt
  after.

### Pages

- **R14. Page geometry** is §7's precedence: frontmatter, then a docx template's final section read
  as §6.8 reads it, then A4 with 72 pt margins, size and margins each on its own. A pdf takes the
  size, the four margins as magnitudes (a negative docx margin only stops Word moving text for a
  header) and the gutter, added to the left margin, or the top where `w:gutterAtTop` is set. It
  takes nothing else of the section: one column, no borders, no line numbers. A pptx template gives
  no page geometry.
- **R15. No page furniture.** A pdf has no headers, footers or page numbers, as the house `.dotx`
  has none; a docx template's headers and footers are Word content a pdf doesn't draw. §10.4 states
  this beside "page setup and theme tokens".
- **R16. Table of contents.** `::: toc` lists §6.1's entries (every heading of level 1–3 with a
  title, in document order) in body text, indented 0, 11 and 22 pt by level, 5 pt after, each a
  link to its heading, followed by a dot leader and the heading's page number, which Typst knows.
  It has no title of its own; with no entries it is one empty body-text line.

### Document

- **R17. Language.** The pdf's language (its `/Lang`, Typst's `text.lang` and `region`) is §2's:
  `meta.lang`, else the template's (a docx template's `w:rPrDefault` `w:lang w:val`; a pptx
  template's `p:defaultTextStyle` first-level `a:defRPr` `lang`), else `en`. A tag maps to its
  language subtag and its two-letter region subtag where it has one; a script or other subtag isn't
  carried, since a pdf's locale holds only those two. Every pdf writes a language: tagged PDF needs
  one, so §5's "not written when `meta` lacks them" doesn't apply to pdf's language.
- **R18. Metadata.** Title and author from `meta`, not written when absent (§5). `/Creator` is
  `Compyla`; no `/Producer`, creation or modification date is written; the document ID is derived
  from the title and author only (Typst's own rule). PDF 1.7.
- **R19. Outline.** Every heading (§5) with a title is a PDF outline entry, nested by level, the
  six levels included. Fragment links (§4.5) are internal links to their heading; an unresolved one
  is §6.2's `link_anchor_unresolved`, its text kept without a link.
- **R20. Tagging.** The pdf is tagged: headings, paragraphs, lists, tables with the header row as
  header cells, links and figures are in its structure tree, in reading order. An image's alt text
  is its alternative text; an image with empty alt text is an artifact (decorative), as in docx
  (§6.7). The pdf claims no PDF/UA or PDF/A conformance (§15 keeps PDF/UA as a question).
- **R21. Fonts embedded.** Every face a pdf draws is embedded as a subset. A face whose OS/2
  `fsType` forbids it (restricted-licence embedding, the low four bits equal to 2, or the
  no-subsetting bit 0x0100) counts as *not found* for a pdf, so the chain goes on (§3).

### Fonts and glyphs

- **R22. Families checked for a pdf** are the theme's major and minor fonts (Latin, and East Asian
  and complex script where not empty) and `Consolas`: the families a pdf draws. A pptx template's
  other typefaces and a docx template's document-default fonts aren't checked for a pdf (they are
  for pptx and docx output, §3).
- **R23. Drawing an unresolved family.** A family whose regular style doesn't resolve is drawn, not
  only measured, with Carlito (`font_unresolved`, as now; its message says it is drawn with
  Carlito). A style the output draws that doesn't resolve while the family's regular does is drawn
  with the regular face: no viewer synthesizes bold or italic in a pdf, so in pdf it produces
  `font_unresolved` once per family and style.
- **R24. Faces per character.** A character is drawn with its class's face (§3: latin, East Asian,
  complex), else the first of the run's latin, East Asian and complex faces that maps it, else
  Carlito in the run's style if it maps it, as §3 measures. No other font is ever used: no font
  installed on the machine and none Typst bundles, apart from R11's.
- **R25. `glyph_missing` moves to validate.** A character drawn (R24) that no face in its chain
  maps produces `glyph_missing` (warning, strict-promotable, validate stage, position `node`), once
  per distinct character, at the first block that draws it, naming the character and its code
  point. Characters that advance nothing (§3: default-ignorables, controls) are exempt; a line break
  and a tab are layout. What is checked: run text, code, cell text and TOC entries (heading text);
  not alt text, link destinations or metadata. List markers can't be missing: Carlito, which ends
  every chain, maps them all. The unresolved-image fallback (§5) isn't checked: its image is already reported, and
  checking it would resolve every asset twice. The
  character is drawn as its class face's `.notdef`. Being validate-stage, `lint --strict` and
  `convert --strict` agree (C40); the renderer doesn't report it again.
- **R26. Typst is data-only.** Document text, slugs and alt text reach Typst only as data: the
  Typst source the renderer compiles is fixed for an implementation version, and reads the
  composed document as data. §12.2's other route, an escape function, is withdrawn. The Typst
  version is part of the implementation (§13), not of the spec.

## Design

- **Spec text.** §7 grows to the size of §6: subsections for the theme (R1–R3), blocks and runs
  (R4–R13), pages (R14–R16), the document (R17–R21) and fonts and glyphs (R22–R25), each with
  *(C68)*. §3 gains R11's pdf stand-in, R21's `fsType` rule and R22–R24 where it lists the families
  checked and the chain. §5 gains R17's exception, §10.4 R15's sentence, §11.2 R25's stage,
  §12.2 R26, §15 the open questions listed under concerns. architecture.md D13 says the source is
  fixed and data-only and the version isn't normative; D14 names DejaVu Sans Mono as the pdf's
  Consolas stand-in.
- **Compose, not the renderer (D15).** Column widths (R12), image sizes (R13), list levels and
  numbers (R10) and TOC entries (R16) are compose decisions in `compyla-core`'s `validate/`, so lint
  and convert share them. The flow model that carries them is #109's; this change states the
  rules, and #109 builds the model.
- **The lint-visible changes are built now**, since lint fixtures encode them:
  - R22: `compyla_ooxml::fonts::families` gains a pdf case returning the theme's fonts and
    `Consolas`; the facade's `unresolved_fonts` uses it for pdf.
  - R21 and R23: the facade checks `fsType` on each face it resolves for a pdf, and, for pdf, each
    style the document draws for each checked family. The styles drawn come from an IR walk: bold
    and italic runs, the header row (bold), quotes (italic), level-4 headings (italic), sections in
    containers (bold).
  - R25: `glyph_missing` is computed in the facade beside `font_unresolved`, from the IR's drawn
    text and each run's chain of faces (resolved bytes, Carlito, DejaVu Sans Mono's coverage). Lint
    in the core-only WASM build must know DejaVu Sans Mono's character map without carrying its 1.2
    MB of files, so `compyla-fonts` gains a generated table of the four faces' coverage (code point
    ranges), made by `unicode/make_tables.py` from `typst-assets` 0.15.1's files and checked against
    them by a test. The faces themselves come in with #17.
- **Determinism (§13).** Typst 0.15.1 gave identical bytes across processes and operating systems
  in the spike, with no dates written. The renderer's World serves only the fixed source, the
  composed data, the resolved assets and the faces R24 allows; `text.fallback` is off, so Typst
  can't reach a font outside the chain.
- **Hostile input (§12).** The coverage walk is linear in the text; each distinct missing character
  is reported once, so the count is bounded by the distinct characters and the cap (§11.2).
  `fsType` is read through `compyla-fonts`' bounded reader.

## Contract changes

- `docs/markdown-spec.md`:
  - §7 rewritten as above (R1–R26), with *(C68)*.
  - §3: the families checked for a pdf (R22); a pdf draws an unresolved family with Carlito and a
    missing style with the regular face, reported (R23); DejaVu Sans Mono for Consolas in pdf and
    its advance (R11); the `fsType` rule (R21); the chain is also how a pdf draws (R24).
  - §5: pdf always writes a language (R17).
  - §10.4: what a pdf takes from a docx or pptx template, and that it draws no headers or footers
    (R1, R15).
  - §11.2: `glyph_missing` is validate-stage (R25), beside `font_unresolved`.
  - §12.2: text reaches Typst only as data (R26).
  - §15: PDF/UA conformance; a docx template's styles, headers and footers in pdf; page numbers.
  - The changes table: **C68** (the pdf profile, R1–R24, R26) and **C69** (`glyph_missing` is
    validate-stage, so `lint --strict` and `convert --strict` agree; R25), each citing its fixtures.
- `spec/diagnostics.json`: `glyph_missing` → `"stage": "validate"`, `"position": "node"`, still
  warning and strict-promotable, `"spec": "§7"`; its summary unchanged. `font_unresolved`'s summary
  mentions styles (R23). No new code.
- `docs/architecture.md`: D13 (fixed, data-only source; the Typst version is the implementation's;
  tagged output) and D14 (DejaVu Sans Mono for Consolas in pdf, measured by its own advance; the
  `fsType` rule), each as a dated amendment.
- Schemas: none. (The pdf projection is #108's; the flow model's compose summary is #109's.)

## Fixtures and tests

Lint fixtures (`oracle: "none"`: the prototype has no such rules):

| Fixture | Pins |
|---------|------|
| lint/146-pdf-potx-fonts (changed) | R22: Source Serif 4, a master body typeface, is no longer checked for a pdf: two `font_unresolved`, not three |
| lint/151-pdf-glyph-missing | R24, R25: `東` twice and `😀` in a code block give one `glyph_missing` each, at their first block; ☐ in a paragraph gives one; a task item, ☐ in inline code and a combining mark after a Latin letter give none |
| lint/152-pdf-glyph-missing-strict | R25: the same under `strict`, as errors, so lint agrees with convert |
| lint/153-docx-no-glyph-missing | R25: the same input for docx: none (the viewer substitutes) |
| lint/154-pdf-font-style-unresolved | R23: a theme font pinned in regular only, with bold body text: one `font_unresolved` for bold; italic not drawn, not reported |
| lint/155-docx-font-style-unresolved | R23: the same for docx: none |
| lint/156-pdf-font-restricted | R21: a pinned face with `fsType` 2: `font_unresolved` for pdf |
| lint/157-pdf-theme-font-resolved | R24: a CJK character the pinned East Asian theme font maps gives no `glyph_missing` |

New fixture fonts come from `spec/tools/make_templates.py` (`tiny_font` gains an OS/2 table and a
chosen character map), as every fixture binary does.

Tests: `compyla-fonts` checks its DejaVu Sans Mono coverage table against `typst-assets`' files (a
dev-dependency); `crates/compyla/tests/hostile.rs` gains a document of many distinct unmapped
characters, which stops at the cap, linearly.

The render fixtures for R4–R21 and R26 (the hostile-content fixture among them) are #108's, by the
user's decision; the compose fixtures for R10, R12 and R13 are #109's.

## Areas of concern

Each needed the user's decision. **Resolved 2026-12-10: the user accepted each recommendation**, so
the requirements stand as written: theme only, no page numbers, DejaVu Sans Mono with a coverage
table, and 5–9 as recommended. They stay listed for the record.

1. **A docx template's styles aren't used in a pdf (R1).** Its brand reaches the pdf through its
   theme fonts and colours and page setup only, not its heading sizes, `Normal` spacing or custom
   `Quote`. Reading resolved Word styles (basedOn chains, theme references, table style conditions)
   is a large second implementation of Word's style model. Recommended: theme only in 0.2, as §10.4
   already says; styles go to §15.
2. **No page numbers (R15).** Consistent with the house docx, but a pdf report usually has them.
   Alternative: a centred page number in the bottom margin of every page, in body text.
   Recommended: none in 0.2, a §15 question, since docx gets none either.
3. **Code is ~9.5% wider in pdf than in docx (R11).** DejaVu Sans Mono (0.602 em) is the only
   monospace face already in a Typst build, and has the task boxes. Bundling another (Inconsolata,
   0.5 em) adds a font the project would carry and license. Recommended: DejaVu Sans Mono.
4. **`glyph_missing` in lint needs DejaVu Sans Mono's character map (R25).** A generated table keeps
   lint identical in every host; it must be regenerated when Typst's bundled copy changes, which a
   test catches. Alternative: make `glyph_missing` advisory and leave it at render. Recommended: the
   table.
5. **A missing bold or italic is reported in pdf only (R23).** Typst doesn't synthesize styles, so
   bold text in a font pinned without bold prints regular. Recommended: report it for pdf.
6. **`fsType` (R21).** Neither Typst nor krilla checks embedding permissions outside PDF/A.
   Honouring them can turn a pinned font into Carlito. Recommended: honour them; a font the user may
   not embed shouldn't be embedded silently.
7. **A GIF's animation is lost (R13)** without a diagnostic: a pdf is static, as a printout is, so
   the first frame is the defined rendering rather than a fallback. Alternative: an advisory
   diagnostic for animated GIFs. Recommended: no diagnostic.
8. **The language is always written (R17),** against §5's "not written when `meta` lacks it", since
   tagged PDF needs one and Typst always writes one; §2 already gives the fallback chain.
   Recommended: as written.
9. **Tagged without a conformance claim (R20).** Typst's PDF/UA-1 mode refuses documents without a
   title and images without alt text, so claiming it would block plain markdown (D2). Recommended:
   tagged, no claim, PDF/UA in §15.

## Amended by the review

The pull request's review (#154) found these, each now in §7 and the code:
- A code run's East Asian and complex faces are the body's: an empty slot means the body's Latin
  font, not the code face (R11, R24).
- TOC entries are body text, so their glyphs are checked in the body font, at the `toc` marker's
  block (R16, R25).
- A pdf reads a docx template's embedded fonts too (§3's chain), so §7.1 and §10.4 say so (R1).
- U+2028 and U+2029 are line breaks, exempt like `"\n"`; `fsType` bit 9 (bitmaps only) forbids
  embedding a pdf's outlines (R21, R25).
- `glyph_missing` is at the first block drawing the character with no face mapping it (R25); §5
  says a pdf's language is the exception to "never copied from the template" (R17).
