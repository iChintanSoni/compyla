//! The docx and pdf profiles (markdown-spec.md §6, §7): flow documents.

use super::{DirectiveKind, Format, Input, Slugger, at, fragment_links, options, title};
use crate::diagnostic::{Diagnostic, Sink};
use crate::ir::{Block, Directive, Run};

pub(super) fn validate(input: &Input<'_>, format: Format, out: &mut Sink) {
    headings(&input.document.body, 0, out);
    markers_in_containers(&input.document.body, false, out);
    super::image_directives(&input.document.body, &image_options, out);
    page_geometry(input, out);
    anchors(input, format, out);
}

/// §6.3 `heading_skip`: compares headings within one heading tree. A directive body, list item or
/// quote starts a tree of its own (§4.2), where the first heading has no parent.
fn headings(blocks: &[Block], parent: u8, out: &mut Sink) {
    for block in blocks {
        match block {
            Block::Section(section) => {
                if parent > 0 && section.level > parent + 1 {
                    out.push(at(
                        Diagnostic::new(
                            "heading_skip",
                            format!("Heading level jumps from H{parent} to H{}.", section.level),
                        )
                        .hint(format!(
                            "Insert an H{} before this heading, or promote it to H{}.",
                            parent + 1,
                            parent + 1
                        )),
                        section.position.map(|p| p.line),
                    ));
                }
                headings(&section.children, section.level, out);
            }
            Block::Quote(quote) => headings(&quote.children, 0, out),
            Block::Directive(directive) => headings(&directive.children, 0, out),
            Block::List(list) => {
                for item in &list.items {
                    headings(&item.children, 0, out);
                }
            }
            _ => {}
        }
    }
}

/// §1.5, §6.1 (C66): `toc` and `pagebreak` inside a list item or a quote, at any depth, are
/// `directive_misplaced`: neither a field nor a page break can sit there in the flow. The walk enters
/// sections and the bodies of annotations and unknown directives, which render in place, but not
/// containers, which docx and pdf omit with their children.
fn markers_in_containers(blocks: &[Block], inside: bool, out: &mut Sink) {
    for block in blocks {
        match block {
            Block::Section(section) => markers_in_containers(&section.children, inside, out),
            Block::Quote(quote) => markers_in_containers(&quote.children, true, out),
            Block::List(list) => {
                for item in &list.items {
                    markers_in_containers(&item.children, true, out);
                }
            }
            Block::Directive(d) => match super::directive(&d.name) {
                Some((DirectiveKind::Container, _)) => {}
                Some((DirectiveKind::Marker, _))
                    if inside && ["toc", "pagebreak"].contains(&d.name.as_str()) =>
                {
                    let what = if d.name == "toc" {
                        "A table of contents"
                    } else {
                        "A page break"
                    };
                    out.push(at(
                        Diagnostic::new(
                            "directive_misplaced",
                            format!("{what} can't be placed inside a list item or a quote; it is ignored."),
                        )
                        .hint("Move the marker out of the list or quote, to the top level or a section."),
                        d.position.map(|p| p.line),
                    ));
                }
                _ => markers_in_containers(&d.children, inside, out),
            },
            _ => {}
        }
    }
}

fn image_options(d: &Directive, out: &mut Sink) {
    let line = d.position.map(|p| p.line);
    let parsed = options(&d.args);
    if let Some(key) = parsed.repeated {
        out.push(at(
            Diagnostic::new(
                "invalid_directive_args",
                format!("`::: image` repeats `{key}`."),
            ),
            line,
        ));
        return;
    }
    for (key, value) in parsed.entries {
        match key.as_str() {
            "width" => {
                let number = value.as_deref().map(|v| v.strip_suffix('%').unwrap_or(v));
                let valid = number.is_some_and(|n| {
                    !n.starts_with('0')
                        && n.bytes().all(|b| b.is_ascii_digit())
                        && n.parse::<u32>().is_ok_and(|w| (1..=100).contains(&w))
                });
                if !valid {
                    out.push(at(
                        Diagnostic::new(
                            "invalid_directive_args",
                            format!(
                                "`width={}` must be an integer from 1 to 100 (a percentage).",
                                value.unwrap_or_default()
                            ),
                        )
                        .hint("For example `::: image width=50%`."),
                        line,
                    ));
                }
            }
            "fit" => {} // a pptx option, ignored quietly in docx and pdf (§1.6)
            other => out.push(at(
                Diagnostic::new(
                    "unknown_directive_option",
                    format!("`::: image` has no option `{other}`; it is ignored."),
                ),
                line,
            )),
        }
    }
}

/// §7: `page_size` and `margins`, reported at their frontmatter key's line.
fn page_geometry(input: &Input<'_>, out: &mut Sink) {
    let meta = &input.document.meta;
    let line = |key: &str| input.sidecar.meta_lines.get(key).copied();
    if let Some(value) = meta.get("page_size").and_then(|v| v.as_str())
        && !["a4", "letter"].contains(&value.to_ascii_lowercase().as_str())
    {
        out.push(at(
            Diagnostic::new(
                "invalid_page_size",
                format!("Unknown page_size `{value}`; the template's page size or A4 is used."),
            )
            .hint("Use A4 or Letter."),
            line("page_size"),
        ));
    }
    if let Some(value) = meta.get("margins").and_then(|v| v.as_str())
        && !["normal", "narrow"].contains(&value.to_ascii_lowercase().as_str())
    {
        out.push(at(
            Diagnostic::new(
                "invalid_margins",
                format!("Unknown margins `{value}`; the template's margins or normal is used."),
            )
            .hint("Use normal or narrow."),
            line("margins"),
        ));
    }
}

/// §6.2: fragment links resolve to heading slugs. Slugs are assigned to every section in document
/// order; sections inside list items and quotes take a slug but aren't targets (§5), nor do sections
/// inside a container the profile omits (§6.2, C66).
fn anchors(input: &Input<'_>, format: Format, out: &mut Sink) {
    let mut slugger = Slugger::new();
    let mut targets = Vec::new();
    collect(&input.document.body, true, &mut slugger, &mut targets);
    let what = if format == Format::Pdf {
        "heading in the PDF"
    } else {
        "heading in the document"
    };
    fragment_links(input, &targets, what, out);
}

fn collect(blocks: &[Block], targetable: bool, slugger: &mut Slugger, targets: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Section(section) => {
                let slug = slugger.slug(&title(&section.title));
                if targetable {
                    targets.push(slug);
                }
                collect(&section.children, targetable, slugger, targets);
            }
            // A container docx and pdf omit (`notes`) isn't in the output: its sections take slugs
            // (§4.5 assigns them over the whole IR) but aren't targets (§6.2, C66).
            Block::Directive(d) => {
                let omitted = matches!(
                    super::directive(&d.name),
                    Some((DirectiveKind::Container, _))
                );
                collect(&d.children, targetable && !omitted, slugger, targets)
            }
            Block::Quote(q) => collect(&q.children, false, slugger, targets),
            Block::List(l) => {
                for item in &l.items {
                    collect(&item.children, false, slugger, targets);
                }
            }
            _ => {}
        }
    }
}

/// Which font a piece of text a pdf draws is in (§7.2, §7.5, C68): the theme's minor (body) or
/// major (heading) font, or the code face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Body,
    Heading,
    Code,
}

/// A piece of text a pdf draws, with its role and style, and the line of the block drawing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn<'a> {
    pub text: &'a str,
    pub role: Role,
    pub bold: bool,
    pub italic: bool,
    /// The block's renumbered line (see `locate`), where it has a position.
    pub line: Option<usize>,
}

/// Visits, in document order, the text a pdf draws whose glyphs §7.5 checks: section titles, run
/// text, cells, code blocks and, at a `toc` marker, its entries (§7.3: every heading of level 1–3
/// with a title, as plain body text), each with the role and style §7.2 gives it. A heading is in the
/// heading font, italic at level 4; a section inside a list item or a quote is a bold paragraph of
/// its context; a quote's own paragraphs are italic; a table's header row is bold; inline code and
/// code blocks are in the code face. It enters sections, quotes, lists, and the bodies of
/// annotations and unknown directives, but not containers, which a pdf omits with their children
/// (§1.5). Alt text, task boxes and list markers aren't visited (§7.5). Compose's view of what a
/// pdf draws, until the flow model (#109) carries it.
pub fn drawn<'a>(blocks: &'a [Block], visit: &mut impl FnMut(Drawn<'a>)) {
    let mut entries = Vec::new();
    toc_entries(blocks, &mut entries);
    walk(blocks, false, false, &entries, visit);
}

/// The titles of a TOC's entries (§6.1, §7.3): headings of level 1–3 with a title, outside list
/// items, quotes and the containers a pdf omits, in document order.
fn toc_entries<'a>(blocks: &'a [Block], entries: &mut Vec<&'a [Run]>) {
    for block in blocks {
        match block {
            Block::Section(section) => {
                if section.level <= 3 && !title(&section.title).is_empty() {
                    entries.push(&section.title);
                }
                toc_entries(&section.children, entries);
            }
            Block::Directive(d)
                if !matches!(
                    super::directive(&d.name),
                    Some((DirectiveKind::Container, _))
                ) =>
            {
                toc_entries(&d.children, entries)
            }
            _ => {}
        }
    }
}

/// `contained`: inside a list item or a quote; `quoted`: a quote's own paragraphs; `entries`: the
/// TOC's entries, drawn at each `toc` marker where one can be (§6.1).
fn walk<'a>(
    blocks: &'a [Block],
    contained: bool,
    quoted: bool,
    entries: &[&'a [Run]],
    visit: &mut impl FnMut(Drawn<'a>),
) {
    for block in blocks {
        let line = block.position().map(|p| p.line);
        match block {
            Block::Section(section) => {
                let (role, bold, italic) = match contained {
                    true => (Role::Body, true, quoted),
                    false => (Role::Heading, false, section.level == 4),
                };
                runs(&section.title, role, bold, italic, line, visit);
                walk(&section.children, contained, quoted, entries, visit);
            }
            Block::Paragraph(paragraph) => {
                runs(&paragraph.runs, Role::Body, false, quoted, line, visit)
            }
            Block::Table(table) => {
                for cell in &table.header {
                    runs(&cell.runs, Role::Body, true, false, line, visit);
                }
                for cell in table.rows.iter().flatten() {
                    runs(&cell.runs, Role::Body, false, false, line, visit);
                }
            }
            Block::List(list) => {
                for item in &list.items {
                    walk(&item.children, true, false, entries, visit);
                }
            }
            Block::Code(code) => visit(Drawn {
                text: &code.value,
                role: Role::Code,
                bold: false,
                italic: false,
                line,
            }),
            Block::Quote(quote) => walk(&quote.children, true, true, entries, visit),
            // A misplaced `toc`, inside a list item or a quote, isn't drawn (§6.1).
            Block::Directive(d) if d.name == "toc" && !contained => {
                for run in entries.iter().flat_map(|entry| entry.iter()) {
                    visit(Drawn {
                        text: &run.text,
                        role: Role::Body,
                        bold: false,
                        italic: false,
                        line,
                    });
                }
            }
            Block::Directive(d) => {
                if !matches!(
                    super::directive(&d.name),
                    Some((DirectiveKind::Container, _))
                ) {
                    walk(&d.children, contained, quoted, entries, visit);
                }
            }
            Block::Media(_) | Block::Break(_) => {}
        }
    }
}

/// Each run's text, in the code face if it is code, bold or italic if it or its context is.
fn runs<'a>(
    runs: &'a [Run],
    role: Role,
    bold: bool,
    italic: bool,
    line: Option<usize>,
    visit: &mut impl FnMut(Drawn<'a>),
) {
    for run in runs {
        visit(Drawn {
            text: &run.text,
            role: if run.code { Role::Code } else { role },
            bold: bold || run.bold,
            italic: italic || run.italic,
            line,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn_in(source: &str) -> Vec<(String, Role, bool, bool, Option<usize>)> {
        let document = crate::parse(source).document;
        let mut out = Vec::new();
        drawn(&document.body, &mut |d| {
            out.push((d.text.to_string(), d.role, d.bold, d.italic, d.line))
        });
        out
    }

    #[test]
    fn drawn_text_takes_its_role_and_style() {
        let source = "# Top\n\n#### Four\n\nSome **bold** and `code`.\n\n\
                      > Quoted\n>\n> - Listed\n\n| H |\n|---|\n| c |\n\n```\nx\n```\n\n\
                      ::: notes\nHidden\n:::\n\n- ## Inside\n";
        let line = |n| Some(n);
        assert_eq!(
            drawn_in(source),
            [
                ("Top".into(), Role::Heading, false, false, line(1)),
                ("Four".into(), Role::Heading, false, true, line(3)),
                ("Some ".into(), Role::Body, false, false, line(5)),
                ("bold".into(), Role::Body, true, false, line(5)),
                (" and ".into(), Role::Body, false, false, line(5)),
                ("code".into(), Role::Code, false, false, line(5)),
                (".".into(), Role::Body, false, false, line(5)),
                ("Quoted".into(), Role::Body, false, true, line(7)),
                ("Listed".into(), Role::Body, false, false, line(9)),
                ("H".into(), Role::Body, true, false, line(11)),
                ("c".into(), Role::Body, false, false, line(11)),
                ("x".into(), Role::Code, false, false, line(15)),
                ("Inside".into(), Role::Body, true, false, line(23)),
            ]
        );
    }

    #[test]
    fn a_toc_draws_its_entries_as_plain_body_text() {
        // Levels 1–3 with a title, before and after the marker, in body text; not level 4, not a
        // section in a list item, not one in omitted notes. A misplaced marker draws nothing.
        let source = "# One `x`\n\n::: toc\n:::\n\n#### Four\n\n### Three\n\n- # Listed\n\n\
                      ::: notes\n## Hidden\n:::\n\n> <!-- toc -->\n";
        let all = drawn_in(source);
        let at = |line| -> Vec<_> { all.iter().filter(|d| d.4 == Some(line)).cloned().collect() };
        assert_eq!(
            at(3),
            [
                ("One ".into(), Role::Body, false, false, Some(3)),
                ("x".into(), Role::Body, false, false, Some(3)),
                ("Three".into(), Role::Body, false, false, Some(3)),
            ]
        );
        assert!(at(16).is_empty());
    }
}
