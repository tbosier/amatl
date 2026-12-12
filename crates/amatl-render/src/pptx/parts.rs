//! The fixed parts of a PowerPoint package: theme, master, layouts, notes
//! master, properties and content types. Colors and fonts come from the
//! document's palette so that slides added by hand in PowerPoint match.

use amatl_core::esc::{attr, text};
use amatl_core::theme::{Palette, Rgb};

pub const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
pub const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

/// Font names as PowerPoint matches them (the legacy family name).
#[derive(Clone, Copy)]
pub struct Faces {
    pub display: &'static str,
    pub sans: &'static str,
    pub sans_semi: &'static str,
    pub serif: &'static str,
    pub mono: &'static str,
    /// The safe set has no semibold or display cut, so those become bold.
    pub safe: bool,
}

pub const THEME_FACES: Faces = Faces {
    display: "Archivo SemiExpanded SemiBold",
    sans: "Archivo",
    sans_semi: "Archivo SemiBold",
    serif: "XCharter",
    mono: "Chivo Mono",
    safe: false,
};

pub const SAFE_FACES: Faces = Faces { display: "Arial", sans: "Arial", sans_semi: "Arial", serif: "Georgia", mono: "Courier New", safe: true };

pub fn hex(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

fn clr(c: Rgb) -> String {
    format!("<a:srgbClr val=\"{}\"/>", hex(c))
}

pub fn rels(items: &[(String, String, String, bool)]) -> String {
    let mut s = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (id, kind, target, external) in items {
        let ty = if kind.starts_with("http") { kind.clone() } else { format!("{REL}{kind}") };
        let mode = if *external { " TargetMode=\"External\"" } else { "" };
        s += &format!("<Relationship Id=\"{id}\" Type=\"{ty}\" Target=\"{}\"{mode}/>", attr(target));
    }
    s += "</Relationships>";
    s
}

pub fn theme(p: &Palette, f: &Faces, body_serif: bool) -> String {
    let minor = if body_serif { f.serif } else { f.sans };
    let solid = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let ln = "<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>";
    let eff = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(
        "{HEAD}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Amatl\"><a:themeElements>\
<a:clrScheme name=\"Amatl\"><a:dk1>{}</a:dk1><a:lt1>{}</a:lt1><a:dk2>{}</a:dk2><a:lt2>{}</a:lt2>\
<a:accent1>{}</a:accent1><a:accent2>{}</a:accent2><a:accent3>{}</a:accent3><a:accent4>{}</a:accent4><a:accent5>{}</a:accent5><a:accent6>{}</a:accent6>\
<a:hlink>{}</a:hlink><a:folHlink>{}</a:folHlink></a:clrScheme>\
<a:fontScheme name=\"Amatl\"><a:majorFont><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont>\
<a:minorFont><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme>\
<a:fmtScheme name=\"Amatl\"><a:fillStyleLst>{solid}{solid}{solid}</a:fillStyleLst><a:lnStyleLst>{ln}{ln}{ln}</a:lnStyleLst>\
<a:effectStyleLst>{eff}{eff}{eff}</a:effectStyleLst><a:bgFillStyleLst>{solid}{solid}{solid}</a:bgFillStyleLst></a:fmtScheme>\
</a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>",
        clr(p.ink),
        clr(p.paper),
        clr(p.muted),
        clr(p.wash),
        clr(p.series[0]),
        clr(p.series[1]),
        clr(p.series[2]),
        clr(p.series[3]),
        clr(p.series[4]),
        clr(p.fill),
        clr(p.accent),
        clr(p.accent),
        attr(f.display),
        attr(minor),
    )
}

const CLRMAP: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";

fn tree_head() -> &'static str {
    "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>"
}

pub fn bg(c: Rgb) -> String {
    format!("<p:bg><p:bgPr><a:solidFill>{}</a:solidFill><a:effectLst/></p:bgPr></p:bg>", clr(c))
}

fn emu(v: f64) -> i64 {
    (v * 12700.0).round() as i64
}

fn xfrm(x: f64, y: f64, w: f64, h: f64) -> String {
    format!("<a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>", emu(x), emu(y), emu(w), emu(h))
}

fn ph(id: u32, name: &str, ty: &str, idx: Option<u32>, geo: Option<(f64, f64, f64, f64)>, prompt: &str, lst: &str) -> String {
    let idx = idx.map(|i| format!(" idx=\"{i}\"")).unwrap_or_default();
    let sp = match geo {
        Some((x, y, w, h)) => format!("<p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>", xfrm(x, y, w, h)),
        None => "<p:spPr/>".into(),
    };
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{ty}\"{idx}/></p:nvPr></p:nvSpPr>{sp}\
<p:txBody><a:bodyPr lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle>{lst}</a:lstStyle><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{prompt}</a:t></a:r></a:p></p:txBody></p:sp>"
    )
}

fn rpr(sz: f64, c: Rgb, face: &str, b: bool) -> String {
    format!(
        "<a:defRPr sz=\"{}\" b=\"{}\" kern=\"0\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"{}\"/></a:defRPr>",
        (sz * 100.0).round() as i64,
        u8::from(b),
        clr(c),
        attr(face)
    )
}

/// The master carries the grid every layout and slide inherits: 64 units of
/// side margin, the title at the top, the body below it.
pub fn master(p: &Palette, f: &Faces, body_serif: bool, sw: f64, layouts: usize) -> String {
    let body_face = if body_serif { f.serif } else { f.sans };
    let w = sw - 128.0;
    let mut ids = String::new();
    for k in 0..layouts {
        ids += &format!("<p:sldLayoutId id=\"{}\" r:id=\"rId{}\"/>", 2147483649u64 + k as u64, k + 1);
    }
    let bullet = |lvl: usize, sz: f64| {
        let mar = 30.0 + 28.0 * lvl as f64;
        format!(
            "<a:lvl{}pPr marL=\"{}\" indent=\"{}\"><a:lnSpc><a:spcPct val=\"100000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"{}\"/></a:spcBef><a:buClr>{}</a:buClr><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>{}</a:lvl{}pPr>",
            lvl + 1,
            emu(mar),
            -emu(26.0),
            (sz * 40.0).round() as i64,
            clr(p.muted),
            rpr(sz, p.ink, body_face, false),
            lvl + 1
        )
    };
    format!(
        "{HEAD}<p:sldMaster {NS}><p:cSld>{}<p:spTree>{}{}{}</p:spTree></p:cSld>{CLRMAP}<p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst>\
<p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:lnSpc><a:spcPct val=\"95000\"/></a:lnSpc><a:spcBef><a:spcPts val=\"0\"/></a:spcBef><a:buNone/>{}</a:lvl1pPr></p:titleStyle>\
<p:bodyStyle>{}{}{}</p:bodyStyle>\
<p:otherStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr><a:lvl1pPr>{}</a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>",
        bg(p.paper),
        tree_head(),
        ph(2, "Title Placeholder 1", "title", None, Some((64.0, 46.0, w, 52.0)), "Title", ""),
        ph(3, "Text Placeholder 2", "body", Some(1), Some((64.0, 126.0, w, 356.0)), "Text", ""),
        rpr(40.0, p.ink, f.display, f.safe),
        bullet(0, 26.0),
        bullet(1, 22.0),
        bullet(2, 20.0),
        rpr(18.0, p.ink, body_face, false),
    )
}

/// (file name, type, display name, filled background)
pub const LAYOUTS: &[(&str, &str, &str, bool)] = &[
    ("slideLayout1.xml", "title", "Title Slide", true),
    ("slideLayout2.xml", "secHead", "Section Header", true),
    ("slideLayout3.xml", "titleOnly", "Title Only", false),
    ("slideLayout4.xml", "obj", "Title and Content", false),
    ("slideLayout5.xml", "blank", "Blank", false),
];

pub const L_TITLE: usize = 1;
pub const L_SECTION: usize = 2;
pub const L_TITLE_ONLY: usize = 3;

pub fn layout(k: usize, p: &Palette, f: &Faces, sw: f64, sh: f64) -> String {
    let (_, ty, name, filled) = LAYOUTS[k];
    let w = sw - 128.0;
    let on = rpr(54.0, p.on_fill, f.display, f.safe);
    let shapes = match ty {
        "title" => {
            ph(2, "Title 1", "ctrTitle", None, Some((64.0, sh - 300.0, w * 0.88, 140.0)), "Title", &format!("<a:lvl1pPr>{on}</a:lvl1pPr>"))
                + &ph(3, "Subtitle 2", "subTitle", Some(1), Some((64.0, sh - 150.0, w, 40.0)), "Subtitle", &format!("<a:lvl1pPr marL=\"0\" indent=\"0\"><a:buNone/>{}</a:lvl1pPr>", rpr(25.0, p.on_fill, f.sans, false)))
        }
        "secHead" => ph(2, "Title 1", "title", None, Some((64.0, sh - 200.0, w * 0.88, 120.0)), "Section", &format!("<a:lvl1pPr>{on}</a:lvl1pPr>")),
        "titleOnly" => ph(2, "Title 1", "title", None, None, "Title", ""),
        "obj" => ph(2, "Title 1", "title", None, None, "Title", "") + &ph(3, "Content 2", "body", Some(1), None, "Text", ""),
        _ => String::new(),
    };
    let bgx = if filled { bg(p.fill) } else { String::new() };
    format!(
        "{HEAD}<p:sldLayout {NS} type=\"{ty}\" preserve=\"1\"><p:cSld name=\"{name}\">{bgx}<p:spTree>{}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
        tree_head()
    )
}

pub fn notes_master(p: &Palette, f: &Faces) -> String {
    format!(
        "{HEAD}<p:notesMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{}\
<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Slide Image Placeholder 1\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\" idx=\"2\"/></p:nvPr></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"685800\" y=\"1143000\"/><a:ext cx=\"5486400\" cy=\"3086100\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/><a:ln w=\"12700\"><a:solidFill>{}</a:solidFill></a:ln></p:spPr></p:sp>\
<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Notes Placeholder 2\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" sz=\"quarter\" idx=\"3\"/></p:nvPr></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"685800\" y=\"4400550\"/><a:ext cx=\"5486400\" cy=\"3600450\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\
<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Notes</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld>{CLRMAP}\
<p:notesStyle><a:lvl1pPr marL=\"0\" algn=\"l\"><a:spcAft><a:spcPts val=\"600\"/></a:spcAft>{}</a:lvl1pPr></p:notesStyle></p:notesMaster>",
        tree_head(),
        clr(p.line),
        rpr(12.0, Rgb(0x1A, 0x1F, 0x21), f.sans, false),
    )
}

/// A notes page. Speaker notes are plain paragraphs.
pub fn notes_slide(paras: &[String]) -> String {
    let mut body = String::new();
    for t in paras {
        body += &format!("<a:p><a:r><a:rPr lang=\"en-US\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>", text(t));
    }
    if body.is_empty() {
        body = "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>".into();
    }
    format!(
        "{HEAD}<p:notes {NS}><p:cSld><p:spTree>{}\
<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Slide Image Placeholder 1\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\" idx=\"2\"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>\
<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Notes Placeholder 2\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" sz=\"quarter\" idx=\"3\"/></p:nvPr></p:nvSpPr><p:spPr/>\
<p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>",
        tree_head()
    )
}

pub fn presentation(slides: usize, has_notes: bool, layouts: usize, sw: f64, sh: f64) -> (String, Vec<(String, String, String, bool)>) {
    let mut rels = vec![("rId1".to_string(), "slideMaster".to_string(), "slideMasters/slideMaster1.xml".to_string(), false)];
    let _ = layouts;
    let mut ids = String::new();
    for k in 0..slides {
        let rid = format!("rId{}", k + 2);
        ids += &format!("<p:sldId id=\"{}\" r:id=\"{rid}\"/>", 256 + k);
        rels.push((rid, "slide".into(), format!("slides/slide{}.xml", k + 1), false));
    }
    let mut next = slides + 2;
    let mut notes = String::new();
    if has_notes {
        let rid = format!("rId{next}");
        notes = format!("<p:notesMasterIdLst><p:notesMasterId r:id=\"{rid}\"/></p:notesMasterIdLst>");
        rels.push((rid, "notesMaster".into(), "notesMasters/notesMaster1.xml".into(), false));
        next += 1;
    }
    for (kind, target) in [("theme", "theme/theme1.xml"), ("presProps", "presProps.xml"), ("viewProps", "viewProps.xml"), ("tableStyles", "tableStyles.xml")] {
        rels.push((format!("rId{next}"), kind.into(), target.into(), false));
        next += 1;
    }
    let x = format!(
        "{HEAD}<p:presentation {NS} saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>{notes}<p:sldIdLst>{ids}</p:sldIdLst>\
<p:sldSz cx=\"{}\" cy=\"{}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/><p:defaultTextStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr></p:defaultTextStyle></p:presentation>",
        emu(sw),
        emu(sh)
    );
    (x, rels)
}

pub fn core(title: &str, creator: &str, keywords: &str) -> String {
    format!(
        "{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><cp:keywords>{}</cp:keywords></cp:coreProperties>",
        text(title),
        text(creator),
        text(keywords)
    )
}

pub fn app(slides: usize, notes: usize) -> String {
    format!(
        "{HEAD}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Amatl</Application><Slides>{slides}</Slides><Notes>{notes}</Notes></Properties>"
    )
}

pub fn content_types(slides: usize, notes: &[usize], layouts: usize) -> String {
    let pml = "application/vnd.openxmlformats-officedocument.presentationml";
    let mut s = format!(
        "{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default Extension=\"svg\" ContentType=\"image/svg+xml\"/>\
<Override PartName=\"/ppt/presentation.xml\" ContentType=\"{pml}.presentation.main+xml\"/>\
<Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"{pml}.slideMaster+xml\"/>\
<Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>\
<Override PartName=\"/ppt/presProps.xml\" ContentType=\"{pml}.presProps+xml\"/><Override PartName=\"/ppt/viewProps.xml\" ContentType=\"{pml}.viewProps+xml\"/>\
<Override PartName=\"/ppt/tableStyles.xml\" ContentType=\"{pml}.tableStyles+xml\"/>\
<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
<Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>"
    );
    for k in 1..=layouts {
        s += &format!("<Override PartName=\"/ppt/slideLayouts/slideLayout{k}.xml\" ContentType=\"{pml}.slideLayout+xml\"/>");
    }
    for k in 1..=slides {
        s += &format!("<Override PartName=\"/ppt/slides/slide{k}.xml\" ContentType=\"{pml}.slide+xml\"/>");
    }
    if !notes.is_empty() {
        s += &format!("<Override PartName=\"/ppt/notesMasters/notesMaster1.xml\" ContentType=\"{pml}.notesMaster+xml\"/>");
        s += &format!("<Override PartName=\"/ppt/theme/theme2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
    }
    for k in notes {
        s += &format!("<Override PartName=\"/ppt/notesSlides/notesSlide{k}.xml\" ContentType=\"{pml}.notesSlide+xml\"/>");
    }
    s += "</Types>";
    s
}

pub const PRES_PROPS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:presentationPr xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
pub const VIEW_PROPS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:viewPr xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
pub const TABLE_STYLES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<a:tblStyleLst xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" def=\"{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}\"/>";
pub const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>";
