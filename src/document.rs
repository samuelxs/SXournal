use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
pub use sxournal_core::{Mark, Page, Point, Result, TOOLS, Tool, distance};
#[cfg(windows)]
use windows::{Data::Pdf::*, Storage::Streams::*};
pub struct Book {
    pub source: Option<std::path::PathBuf>,
    pub relinked: bool,
    pub pages: Vec<Page>,
    pub bytes: Vec<u8>,
    #[cfg(windows)]
    pdf: Option<PdfDocument>,
    #[cfg(target_os = "linux")]
    pdf_pages: u32,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            pages: vec![Page::default()],
            bytes: vec![],
            #[cfg(windows)]
            pdf: None,
            #[cfg(target_os = "linux")]
            pdf_pages: 0,
            source: None,
            relinked: false,
        }
    }
}
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
impl Book {
    pub fn from_pdf(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() > 512 << 20 {
            return Err("PDF exceeds 512 MiB".into());
        }
        Self::load_pdf(bytes)
    }
    #[cfg(target_os = "linux")]
    fn load_pdf(bytes: Vec<u8>) -> Result<Self> {
        let pages = crate::poppler::pages(&bytes)?;
        Ok(Self {
            pdf_pages: pages.len() as u32,
            pages,
            bytes,
            ..Default::default()
        })
    }
    #[cfg(windows)]
    fn load_pdf(bytes: Vec<u8>) -> Result<Self> {
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s.GetOutputStreamAt(0)?)?;
        w.WriteBytes(&bytes)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        s.Seek(0)?;
        let pdf = PdfDocument::LoadFromStreamAsync(&s)?.join()?;
        let mut pages = vec![];
        for i in 0..pdf.PageCount()? {
            let page = pdf.GetPage(i)?;
            let size = page.Size()?;
            pages.push(Page {
                size: [size.Width, size.Height],
                background: Some(i),
                marks: vec![],
            });
            page.Close()?;
        }
        if pages.is_empty() {
            return Err("Empty PDF".into());
        }
        Ok(Self {
            pages,
            bytes,
            pdf: Some(pdf),
            source: None,
            relinked: false,
        })
    }
    pub fn raster(&self, page: &Page, scale: f32) -> Result<image::RgbImage> {
        let [w, h] = page.size.map(|v| (v * scale).round().max(1.) as u32);
        if w > 10000 || h > 10000 || w as u64 * h as u64 > 32000000 {
            return Err("Page too large".into());
        }
        let Some(i) = page.background else {
            return Ok(image::RgbImage::from_pixel(w, h, image::Rgb([255; 3])));
        };
        #[cfg(target_os = "linux")]
        return crate::poppler::render(&self.bytes, i, w, h);
        #[cfg(windows)]
        self.render_pdf(i, w, h)
    }
    #[cfg(windows)]
    fn render_pdf(&self, i: u32, w: u32, h: u32) -> Result<image::RgbImage> {
        let p = self.pdf.as_ref().ok_or("Missing PDF")?.GetPage(i)?;
        let opt = PdfPageRenderOptions::new()?;
        opt.SetDestinationWidth(w)?;
        opt.SetDestinationHeight(h)?;
        let stream = InMemoryRandomAccessStream::new()?;
        p.RenderWithOptionsToStreamAsync(&stream, &opt)?.join()?;
        p.Close()?;
        let r = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let n = stream.Size()? as u32;
        let mut bytes = vec![0; n as usize];
        r.LoadAsync(n)?.join()?;
        r.ReadBytes(&mut bytes)?;
        // Windows may scale the requested bitmap to the system display DPI.
        // Keep the raster in notebook coordinates for annotation and PDF export.
        let image = image::load_from_memory(&bytes)?.to_rgb8();
        if image.dimensions() == (w, h) {
            Ok(image)
        } else {
            Ok(image::imageops::resize(
                &image,
                w,
                h,
                image::imageops::FilterType::Triangle,
            ))
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if crate::xoj::is_xoj(path) {
            return crate::xoj::save(self, path);
        }
        use zip::{ZipWriter, write::SimpleFileOptions};
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        let mut z = ZipWriter::new(&mut tmp);
        z.start_file("pages-v1.json", SimpleFileOptions::default())?;
        let json = serde_json::to_vec(&self.pages)?;
        if json.len() > 128 << 20 {
            return Err("Annotation data exceeds 128 MiB".into());
        }
        z.write_all(&json)?;
        if !self.bytes.is_empty() {
            z.start_file("original.pdf", SimpleFileOptions::default())?;
            z.write_all(&self.bytes)?;
        }
        z.finish()?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Self> {
        if crate::xoj::is_xoj(path) {
            return crate::xoj::open(path);
        }
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
        {
            let mut book = Self::from_pdf(fs::read(path)?)?;
            book.source = Some(std::path::absolute(path)?);
            return Ok(book);
        }
        let mut z = zip::ZipArchive::new(fs::File::open(path)?)?;
        let pages: Vec<Page> = serde_json::from_reader(std::io::BufReader::new(
            z.by_name("pages-v1.json")?.take(128 << 20),
        ))?;
        let mut book = if pages.iter().any(|p| p.background.is_some()) {
            let mut bytes = vec![];
            z.by_name("original.pdf")?
                .take(512 << 20)
                .read_to_end(&mut bytes)?;
            Self::from_pdf(bytes)?
        } else {
            Self::default()
        };
        book.validate_pages(&pages)?;
        book.pages = pages;
        Ok(book)
    }
    pub fn validate_pages(&self, pages: &[Page]) -> Result<()> {
        #[cfg(target_os = "linux")]
        let count = self.pdf_pages;
        #[cfg(windows)]
        let count = match &self.pdf {
            Some(pdf) => pdf.PageCount()?,
            None => 0,
        };
        sxournal_core::validate_pages(pages, Some(count))
    }
}
