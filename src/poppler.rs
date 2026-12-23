//! Use Ubuntu's maintained poppler-utils. Feed the exact bytes verified on load,
//! including embedded PDFs, without leaving temporary PDF files on disk.
use crate::document::{Page, Result};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(program: &str, args: &[&str], pdf: &[u8]) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let (output, written) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || input.write_all(pdf));
        (child.wait_with_output(), writer.join())
    });
    let output = output?;
    if !output.status.success() {
        return Err(format!(
            "PDF error: {}",
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .next()
                .unwrap_or("cannot process document")
        )
        .into());
    }
    written.map_err(|_| "PDF input failed")??;
    Ok(output.stdout)
}

pub fn pages(bytes: &[u8]) -> Result<Vec<Page>> {
    let info = run(
        "/usr/bin/pdfinfo",
        &["-f", "1", "-l", "2147483647", "-"],
        bytes,
    )?;
    let info = String::from_utf8_lossy(&info);
    let mut pages = Vec::new();
    let mut count = None;
    for line in info.lines() {
        if let Some(n) = line.strip_prefix("Pages:") {
            count = Some(n.trim().parse::<usize>()?);
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        match fields.as_slice() {
            ["Page", n, "size:", w, "x", h, "pts", ..]
                if n.parse::<usize>()? == pages.len() + 1 =>
            {
                let size = [w.parse::<f32>()? / 0.75, h.parse::<f32>()? / 0.75];
                if !size.iter().all(|v| (1.0..=50000.).contains(v)) {
                    return Err("Invalid PDF dimensions".into());
                }
                pages.push(Page {
                    size,
                    background: Some(pages.len() as u32),
                    marks: vec![],
                });
            }
            ["Page", n, "rot:", angle]
                if !pages.is_empty() && n.parse::<usize>()? == pages.len() =>
            {
                if angle.parse::<i32>()?.rem_euclid(180) == 90 {
                    pages.last_mut().unwrap().size.swap(0, 1);
                }
            }
            _ => {}
        }
    }
    if pages.is_empty() || Some(pages.len()) != count {
        return Err("Cannot read PDF page sizes".into());
    }
    Ok(pages)
}

pub fn render(bytes: &[u8], index: u32, w: u32, h: u32) -> Result<image::RgbImage> {
    let page = (index + 1).to_string();
    let png = run(
        "/usr/bin/pdftocairo",
        &[
            "-png",
            "-singlefile",
            "-cropbox",
            "-f",
            &page,
            "-l",
            &page,
            "-scale-to-x",
            &w.to_string(),
            "-scale-to-y",
            &h.to_string(),
            "-",
            "-",
        ],
        bytes,
    )?;
    Ok(image::load_from_memory(&png)?.to_rgb8())
}
