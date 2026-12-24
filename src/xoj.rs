//! Xournal uses 72 points per inch. SXournal and Windows PDF use 96.
use crate::document::*;
use crate::link;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use xml::reader::{ParserConfig, XmlEvent};
pub(super) const PT: f32 = 0.75;
const MAX: u64 = 128 << 20;
pub fn is_xoj(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xoj"))
}
pub fn save(book: &Book, path: &Path) -> Result<()> {
    let mut out = GzEncoder::new(Vec::new(), Compression::fast());
    writeln!(
        out,
        r#"<?xml version="1.0" standalone="no"?>
<xournal version="0.4.8">
<title>SXournal notebook</title>"#
    )?;
    let mut first = true;
    if book.pages.iter().any(|p| p.background.is_some()) {
        writeln!(out, "<!--sxournal-sha256:{}-->", link::hash(&book.bytes))?;
    }
    for page in &book.pages {
        let [w, h] = page.size.map(|v| v * PT);
        writeln!(out, r#"<page width="{w}" height="{h}">"#)?;
        if let Some(index) = page.background {
            let extra = if first {
                let source = book
                    .source
                    .as_ref()
                    .ok_or("Choose the original PDF before saving as Xournal")?;
                let filename = source.to_str().ok_or("Invalid PDF path")?;
                format!(
                    r#" domain="absolute" filename="{}""#,
                    xml::escape::escape_str_attribute(filename)
                )
            } else {
                String::new()
            };
            first = false;
            writeln!(
                out,
                r#"<background type="pdf"{extra} pageno="{}"/>"#,
                index + 1
            )?;
        } else {
            writeln!(
                out,
                r#"<background type="solid" color="white" style="plain"/>"#
            )?;
        }
        writeln!(out, "<layer>")?;
        for m in &page.marks {
            let [r, g, b] = m.color;
            let color = format!("#{r:02x}{g:02x}{b:02x}ff");
            let width = m.width * PT;
            if m.tool == Tool::Text {
                let [x, y] = m.points[0].map(|v| v * PT);
                let text = xml::escape::escape_str_pcdata(&m.text);
                writeln!(
                    out,
                    r#"<text font="Sans" size="{width}" x="{x}" y="{y}" color="{color}">{text}</text>"#
                )?;
            } else {
                let tool = if m.tool == Tool::Highlight {
                    "highlighter"
                } else {
                    "pen"
                };
                writeln!(
                    out,
                    r#"<stroke tool="{tool}" color="{color}" width="{width}">"#
                )?;
                for p in m
                    .points
                    .iter()
                    .chain(m.points.first().filter(|_| m.points.len() == 1))
                {
                    writeln!(out, "{} {}", p[0] * PT, p[1] * PT)?;
                }
                writeln!(out, "</stroke>")?;
            }
        }
        writeln!(out, "</layer>\n</page>")?;
    }
    writeln!(out, "</xournal>")?;
    let bytes = out.finish()?;
    write_file(path, &bytes)
}
fn value(s: &str) -> Result<f32> {
    let v = s.parse::<f32>()? / PT;
    if !v.is_finite() || v.abs() > 100000. {
        return Err("Invalid Xournal coordinate".into());
    }
    Ok(v)
}
pub fn open(path: &Path) -> Result<Book> {
    let mut xml = String::new();
    GzDecoder::new(fs::File::open(path)?)
        .take(MAX + 1)
        .read_to_string(&mut xml)?;
    if xml.len() as u64 > MAX || xml.contains("<!DOCTYPE") {
        return Err("Unsupported Xournal document".into());
    }
    let mut pages = Vec::<Page>::new();
    let mut data = String::new();
    let mut source: Option<PathBuf> = None;
    let mut digest = None;
    let mut layer = false;
    let unsupported = "Unsupported Xournal feature. Open a .xoj saved by SXournal.";
    for e in ParserConfig::new()
        .ignore_comments(false)
        .create_reader(xml.as_bytes())
    {
        match e? {
            XmlEvent::Comment(c) => {
                if let Some(s) = c.strip_prefix("sxournal-sha256:") {
                    if digest.is_some()
                        || s.len() != 64
                        || !s.bytes().all(|v| v.is_ascii_hexdigit())
                    {
                        return Err("Invalid PDF hash".into());
                    }
                    digest = Some(s.to_ascii_lowercase());
                }
            }
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                let attr = |key: &str| {
                    attributes
                        .iter()
                        .find(|a| a.name.local_name == key)
                        .map(|a| a.value.as_str())
                        .ok_or("Missing Xournal attribute")
                };
                data.clear();
                match name.local_name.as_str() {
                    "xournal" | "title" => {}
                    "page" => {
                        let size = [value(attr("width")?)?, value(attr("height")?)?];
                        if size.iter().any(|v| !(1.0..=50000.).contains(v)) {
                            return Err("Invalid page size".into());
                        }
                        pages.push(Page {
                            size,
                            ..Default::default()
                        });
                        layer = false;
                    }
                    "background" => match attr("type")? {
                        "solid" if attr("color")? == "white" && attr("style")? == "plain" => {}
                        "pdf" => {
                            if source.is_none() {
                                if attr("domain")? != "absolute" {
                                    return Err("This notebook uses an attached PDF. Only linked PDFs are supported.".into());
                                }
                                source = Some(PathBuf::from(attr("filename")?));
                            } else if attr("domain").is_ok() || attr("filename").is_ok() {
                                return Err(unsupported.into());
                            }
                            pages.last_mut().ok_or(unsupported)?.background = Some(
                                attr("pageno")?
                                    .parse::<u32>()?
                                    .checked_sub(1)
                                    .ok_or(unsupported)?,
                            );
                        }
                        _ => return Err(unsupported.into()),
                    },
                    "layer" if !layer => layer = true,
                    "text" | "stroke" if layer => {
                        let c = attr("color")?.strip_prefix('#').ok_or(unsupported)?;
                        if c.len() != 8 || !c.is_ascii() {
                            return Err(unsupported.into());
                        }
                        let color = [
                            u8::from_str_radix(&c[..2], 16)?,
                            u8::from_str_radix(&c[2..4], 16)?,
                            u8::from_str_radix(&c[4..6], 16)?,
                        ];
                        let (tool, points, width) = if name.local_name == "text" {
                            (
                                Tool::Text,
                                vec![[value(attr("x")?)?, value(attr("y")?)?]],
                                value(attr("size")?)?,
                            )
                        } else {
                            (
                                match attr("tool")? {
                                    "pen" => Tool::Pen,
                                    "highlighter" => Tool::Highlight,
                                    _ => return Err(unsupported.into()),
                                },
                                vec![],
                                value(attr("width")?)?,
                            )
                        };
                        if !(0.1..=200.).contains(&width) {
                            return Err(unsupported.into());
                        }
                        pages.last_mut().ok_or(unsupported)?.marks.push(Mark {
                            tool,
                            color,
                            points,
                            width,
                            text: String::new(),
                            extent: [0.; 2],
                        });
                    }
                    _ => return Err(unsupported.into()),
                }
            }
            XmlEvent::Characters(s) | XmlEvent::Whitespace(s) | XmlEvent::CData(s) => {
                data.push_str(&s)
            }
            XmlEvent::EndElement { name }
                if matches!(name.local_name.as_str(), "text" | "stroke") =>
            {
                let m = pages
                    .last_mut()
                    .and_then(|p| p.marks.last_mut())
                    .ok_or(unsupported)?;
                if m.tool == Tool::Text {
                    m.text = std::mem::take(&mut data);
                    m.extent = [
                        m.text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f32
                            * m.width
                            * 0.52,
                        m.text.lines().count() as f32 * m.width * 1.2,
                    ];
                } else {
                    let mut coords = data.split_whitespace();
                    while let Some(x) = coords.next() {
                        m.points
                            .push([value(x)?, value(coords.next().ok_or(unsupported)?)?]);
                    }
                    if m.points.len() < 2 {
                        return Err(unsupported.into());
                    }
                    if m.points.len() == 2 && m.points[0] == m.points[1] {
                        m.points.pop();
                    }
                }
            }
            _ => {}
        }
    }
    if pages.is_empty() {
        return Err(unsupported.into());
    }
    let mut book = if let Some(pdf) = source {
        let (chosen, bytes, changed) =
            link::resolve(path, &pdf, digest.as_deref(), &mut link::Dialogs)?;
        let mut b = Book::from_pdf(bytes)?;
        b.source = Some(chosen);
        b.relinked = changed;
        b
    } else {
        Book::default()
    };
    if pages
        .iter()
        .any(|p| p.background.is_some_and(|i| i as usize >= book.pages.len()))
    {
        return Err("Invalid PDF page number".into());
    }
    book.pages = pages;
    Ok(book)
}
