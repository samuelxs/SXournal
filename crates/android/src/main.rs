//! One request per process. The JVM sends the complete input before reading
//! the response, so consume stdin before writing anything to stdout.
use std::io::{self, Read, Write};
use sxournal_core::{
    Mark, Page, Result, Tool,
    xoj::{self, Notebook, PT},
};

const MAX_XML: u64 = 16 << 20;
const MAX_REQUEST: u64 = 32 << 20;
const MAX_POINTS: usize = 600_000;

// The private wire format mirrors java.io.Data{Input,Output}Stream (big endian).
// Lengths count bytes, and coordinates on the wire use PDF points.
struct Input<'a>(&'a [u8]);
impl Input<'_> {
    fn number(&mut self) -> Result<u32> {
        let mut bytes = [0; 4];
        self.0.read_exact(&mut bytes)?;
        Ok(u32::from_be_bytes(bytes))
    }
    fn units(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.number()?) / PT)
    }
    fn string(&mut self) -> Result<String> {
        let count = self.number()? as usize;
        let (s, rest) = self
            .0
            .split_at_checked(count)
            .ok_or("Invalid string length")?;
        self.0 = rest;
        Ok(std::str::from_utf8(s)?.to_owned())
    }
    fn notebook(mut self) -> Result<Notebook> {
        if self.number()? != 1 {
            return Err("Unsupported bridge version".into());
        }
        let name = self.string()?;
        let hash = self.string()?;
        let mut pages = Vec::new();
        let mut budget = MAX_POINTS;
        for _ in 0..self.number()? {
            let size = [self.units()?, self.units()?];
            let background = self.number()?.checked_sub(1);
            let mut marks = Vec::new();
            for _ in 0..self.number()? {
                let tool = match self.number()? {
                    0 => Tool::Pen,
                    1 => Tool::Line,
                    2 => Tool::Highlight,
                    4 => Tool::Text,
                    _ => return Err("Invalid tool".into()),
                };
                let [_, r, g, b] = self.number()?.to_be_bytes();
                let width = self.units()?;
                let text = self.string()?;
                let count = self.number()? as usize;
                budget = budget.checked_sub(count).ok_or("Too many ink points")?;
                let mut points = Vec::with_capacity(count);
                for _ in 0..count {
                    points.push([self.units()?, self.units()?]);
                }
                marks.push(Mark {
                    tool,
                    color: [r, g, b],
                    width,
                    text,
                    points,
                    extent: [0.; 2],
                });
            }
            pages.push(Page {
                size,
                background,
                marks,
            });
        }
        if !self.0.is_empty() {
            return Err("Trailing notebook data".into());
        }
        Ok(Notebook {
            pages,
            source: (!name.is_empty()).then_some(name),
            digest: (!hash.is_empty()).then_some(hash),
        })
    }
}

fn string(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_be_bytes());
    out.extend(s.as_bytes());
}

fn to_android(book: Notebook) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.extend(1u32.to_be_bytes());
    let name = match book.source.as_deref() {
        Some(path) => path
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .ok_or("Missing PDF name")?,
        None => "",
    };
    string(&mut out, name);
    string(&mut out, book.digest.as_deref().unwrap_or(""));
    out.extend((book.pages.len() as u32).to_be_bytes());
    let mut budget = MAX_POINTS;
    for p in book.pages {
        for v in p.size {
            out.extend((v * PT).to_be_bytes());
        }
        let page = match p.background {
            Some(i) if i < i32::MAX as u32 => i + 1,
            None => 0,
            _ => return Err("Invalid PDF page".into()),
        };
        out.extend(page.to_be_bytes());
        out.extend((p.marks.len() as u32).to_be_bytes());
        for m in p.marks {
            budget = budget
                .checked_sub(m.points.len())
                .ok_or("Too many ink points")?;
            let tool: u32 = match m.tool {
                Tool::Pen => 0,
                Tool::Line => 1,
                Tool::Highlight => 2,
                Tool::Text => 4,
                _ => return Err("Invalid tool".into()),
            };
            out.extend(tool.to_be_bytes());
            out.push(255);
            out.extend(m.color);
            out.extend((m.width * PT).to_be_bytes());
            string(&mut out, &m.text);
            out.extend((m.points.len() as u32).to_be_bytes());
            for v in m.points.iter().flatten() {
                out.extend((v * PT).to_be_bytes());
            }
        }
    }
    Ok(out)
}
fn convert(mode: &str, input: &[u8]) -> Result<Vec<u8>> {
    match mode {
        _ if mode.starts_with("updates:") => {
            let offer = sxournal_core::updates::select(input, &mode[8..], "android")?;
            Ok(sxournal_core::updates::android_json(offer)?)
        }
        "read" => to_android(xoj::decode(input, MAX_XML)?),
        "write" => {
            let b = Input(input).notebook()?;
            xoj::encode(&b.pages, b.source.as_deref(), b.digest.as_deref(), MAX_XML)
        }
        _ => Err("Expected read or write".into()),
    }
}
fn run() -> Result<()> {
    let mut bytes = Vec::new();
    io::stdin().take(MAX_REQUEST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_REQUEST {
        return Err("Notebook too large".into());
    }
    let result = convert(&std::env::args().nth(1).ok_or("Missing command")?, &bytes)?;
    io::stdout().lock().write_all(&result)?;
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error:.256}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_android_desktop() {
        let mut page = Page {
            background: Some(1),
            ..Default::default()
        };
        for tool in [Tool::Pen, Tool::Highlight, Tool::Text] {
            page.marks.push(Mark {
                tool,
                color: [198, 65, 30],
                width: 24.,
                text: if tool == Tool::Text {
                    "Café & <π>\n日本".into()
                } else {
                    String::new()
                },
                points: vec![[12., 20.]],
                extent: [0.; 2],
            });
        }
        let hash = sxournal_core::hash(b"linked");
        let desktop = xoj::encode(
            &[page.clone()],
            Some(r"C:\source\a & b.pdf"),
            Some(&hash),
            xoj::MAX,
        )
        .unwrap();
        let wire = convert("read", &desktop).unwrap();
        let android = convert("write", &wire).unwrap();
        let b = xoj::decode(android.as_slice(), xoj::MAX).unwrap();
        assert_eq!(b.source.as_deref(), Some("a & b.pdf"));
        assert_eq!(b.digest, Some(hash));
        assert_eq!(b.pages[0].background, Some(1));
        assert_eq!(b.pages[0].marks.len(), 3);
        for (a, b) in page.marks.iter().zip(&b.pages[0].marks) {
            assert_eq!((a.tool, a.width, a.color), (b.tool, b.width, b.color));
            assert_eq!(a.points, b.points);
            assert_eq!(a.text, b.text);
        }
        for end in 0..wire.len() {
            assert!(convert("write", &wire[..end]).is_err());
        }
    }
}
