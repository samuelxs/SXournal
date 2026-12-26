#[cfg(windows)]
use hayro::hayro_syntax::Pdf;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};
pub use sxournal_core::{Mark, Page, Point, Result, TOOLS, Tool, distance};
pub struct Book {
    pub source: Option<std::path::PathBuf>,
    pub relinked: bool,
    pub pages: Vec<Page>,
    pub bytes: Arc<Vec<u8>>,
    #[cfg(windows)]
    pdf: Option<Pdf>,
    #[cfg(target_os = "linux")]
    pdf_pages: u32,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            pages: vec![Page::default()],
            bytes: Default::default(),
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
            bytes: Arc::new(bytes),
            ..Default::default()
        })
    }
    #[cfg(windows)]
    fn load_pdf(bytes: Vec<u8>) -> Result<Self> {
        // Share the original, unmodified bytes with the parser and recovery code.
        let bytes = Arc::new(bytes);
        let pdf = Pdf::new(Arc::clone(&bytes))?;
        let mut pages = Vec::new();
        for (index, page) in pdf.pages().iter().enumerate() {
            let (width, height) = page.render_dimensions();
            // PDF points are 1/72 inch. SXournal uses 96 units per inch.
            let size = [width / 0.75, height / 0.75];
            if size.iter().any(|v| !v.is_finite() || *v <= 0.) {
                return Err("Invalid PDF page size".into());
            }
            pages.push(Page {
                size,
                background: Some(index.try_into()?),
                marks: vec![],
            });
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
        use hayro::{
            hayro_interpret::util::TransformExt,
            kurbo::Affine,
            vello_cpu::{
                Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit,
                color::palette::css::WHITE,
            },
        };
        let pdf = self.pdf.as_ref().ok_or("Missing PDF")?;
        let page = pdf.pages().get(i as usize).ok_or("Missing PDF page")?;
        let (width, height) = page.render_dimensions();
        // Rasterize on the CPU. Only the finished pixels reach the UI graphics context.
        // Use exact output dimensions, including when a notebook resizes a PDF page.
        let mut ctx = RenderContext::new(w.try_into()?, h.try_into()?);
        let transform =
            Affine::scale_non_uniform(w as f64 / width as f64, h as f64 / height as f64)
                * page.initial_transform(true).to_kurbo();
        hayro::render_into(
            page,
            &hayro::RenderCache::new(),
            &Default::default(),
            &Default::default(),
            &mut ctx,
            transform,
        );
        ctx.flush();
        let mut pixels = Pixmap::new(ctx.width(), ctx.height());
        ctx.render_with(
            &mut pixels,
            &mut Resources::default(),
            RasterizerSettings {
                target_init: TargetInit::Clear(WHITE),
                ..Default::default()
            },
        );
        let mut rgb = image::RgbImage::new(w, h);
        for (dst, src) in rgb
            .as_mut()
            .chunks_exact_mut(3)
            .zip(pixels.data_as_u8_slice().chunks_exact(4))
        {
            dst.copy_from_slice(&src[..3]);
        }
        Ok(rgb)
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
            Some(pdf) => pdf.pages().len().try_into()?,
            None => 0,
        };
        sxournal_core::validate_pages(pages, Some(count))
    }
}
