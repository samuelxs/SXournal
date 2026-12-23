use crate::document::*;
use ab_glyph::{Font, FontRef, ScaleFont, point};
use image::RgbImage;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
fn blend(img: &mut RgbImage, x: i32, y: i32, c: [u8; 3], alpha: f32) {
    if let Some(pixel) = img.get_pixel_mut_checked(x as u32, y as u32) {
        for (d, s) in pixel.0.iter_mut().zip(c) {
            *d = (*d as f32 * (1. - alpha) + s as f32 * alpha).round() as u8;
        }
    }
}
fn draw(img: &mut RgbImage, m: &Mark, s: f32, font: &FontRef) {
    if m.tool == Tool::Text {
        let f = font.as_scaled(m.width * s);
        for (n, line) in m.text.lines().enumerate() {
            let mut cursor = point(
                m.points[0][0] * s,
                m.points[0][1] * s + f.ascent() + n as f32 * f.height(),
            );
            for ch in line.chars() {
                let mut g = f.scaled_glyph(ch);
                g.position = cursor;
                cursor.x += f.h_advance(g.id);
                if let Some(g) = f.outline_glyph(g) {
                    let b = g.px_bounds();
                    g.draw(|x, y, a| {
                        blend(
                            img,
                            b.min.x as i32 + x as i32,
                            b.min.y as i32 + y as i32,
                            m.color,
                            a,
                        )
                    });
                }
            }
        }
        return;
    }
    let r = m.width * s / 2.;
    for (i, p) in m.points.iter().enumerate() {
        let a = eframe::egui::Pos2::from(m.points[i.saturating_sub(1)]) * s;
        let b = eframe::egui::Pos2::from(*p) * s;
        if i == 0 && m.points.len() > 1 {
            continue;
        }
        let bounds = eframe::egui::Rect::from_two_pos(a, b).expand(r + 1.);
        for y in (bounds.top() as i32).max(0)..(bounds.bottom() as i32).min(img.height() as i32) {
            for x in (bounds.left() as i32).max(0)..(bounds.right() as i32).min(img.width() as i32)
            {
                let d = distance(eframe::egui::pos2(x as f32 + 0.5, y as f32 + 0.5), a, b);
                let coverage = (r + 0.5 - d).clamp(0., 1.);
                if coverage > 0. {
                    blend(
                        img,
                        x,
                        y,
                        m.color,
                        coverage * if m.tool == Tool::Highlight { 0.38 } else { 1. },
                    )
                }
            }
        }
    }
}
impl Book {
    pub fn export(&self) -> Result<Vec<u8>> {
        let font = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)?;
        let mut pdf = Pdf::new();
        let root = Ref::new(2);
        pdf.catalog(Ref::new(1)).pages(root);
        let ids: Vec<_> = (0..self.pages.len())
            .map(|i| Ref::new(3 + 3 * i as i32))
            .collect();
        pdf.pages(root)
            .kids(ids.iter().copied())
            .count(ids.len() as i32);
        for (page, id) in self.pages.iter().zip(ids) {
            let [w, h] = page.size.map(|v| v * 0.75);
            let s = 2f32.min(3000. / page.size[0].max(page.size[1]));
            let mut img = self.raster(page, s)?;
            for m in &page.marks {
                draw(&mut img, m, s, &font)
            }
            let mut data = vec![];
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 94).encode_image(&img)?;
            let name = Name(b"Page");
            let image_id = id.next();
            let content_id = image_id.next();
            let mut p = pdf.page(id);
            p.parent(root)
                .media_box(Rect::new(0., 0., w, h))
                .contents(content_id);
            p.resources().x_objects().pair(name, image_id);
            p.finish();
            let mut im = pdf.image_xobject(image_id, &data);
            im.filter(Filter::DctDecode);
            im.width(img.width() as i32)
                .height(img.height() as i32)
                .bits_per_component(8);
            im.color_space().device_rgb();
            im.finish();
            let mut c = Content::new();
            c.transform([w, 0., 0., h, 0., 0.]);
            c.x_object(name);
            pdf.stream(content_id, &c.finish());
        }
        Ok(pdf.finish())
    }
}
