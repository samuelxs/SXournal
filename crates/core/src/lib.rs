//! Portable notebook data and editing rules. Coordinates use 96 units per inch.
use emath::{Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(test)]
mod tests;
pub mod updates;
pub mod xoj;

/// Each entry owns a snapshot for one completed edit, independent of UI state.
#[derive(Default)]
pub struct History {
    undo: std::collections::VecDeque<(usize, Page)>,
    redo: std::collections::VecDeque<(usize, Page)>,
}
impl History {
    pub fn record(&mut self, index: usize, page: Page) {
        self.undo.push_back((index, page));
        if self.undo.len() > 100 {
            self.undo.pop_front();
        }
        self.redo.clear();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn step(&mut self, pages: &mut [Page], redo: bool) -> Option<usize> {
        let (source, dest) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let page = pages.get_mut(source.back()?.0)?;
        let (index, old) = source.pop_back()?;
        dest.push_back((index, std::mem::replace(page, old)));
        Some(index)
    }
}

pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Tool {
    Pen,
    Line,
    Highlight,
    Erase,
    Select,
    Text,
    Pan,
}
pub const TOOLS: [Tool; 7] = [
    Tool::Pen,
    Tool::Line,
    Tool::Highlight,
    Tool::Erase,
    Tool::Select,
    Tool::Text,
    Tool::Pan,
];
pub type Point = [f32; 2];
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<Point>,
    pub color: [u8; 3],
    pub width: f32,
    pub text: String,
    pub extent: Point,
}
pub fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let v = b - a;
    (p - (a + v * ((p - a).dot(v) / v.length_sq().max(0.000001)).clamp(0., 1.))).length()
}
impl Mark {
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::from_min_size(self.points[0].into(), self.extent.into());
        for p in &self.points {
            r.extend_with((*p).into());
        }
        if self.tool == Tool::Text {
            r
        } else {
            r.expand(self.width / 2.)
        }
    }
    pub fn hit(&self, p: Pos2, tol: f32) -> bool {
        if !self.bounds().expand(tol).contains(p) {
            return false;
        }
        self.tool == Tool::Text
            || p.distance(self.points[0].into()) <= tol + self.width / 2.
            || self
                .points
                .windows(2)
                .any(|w| distance(p, w[0].into(), w[1].into()) <= tol + self.width / 2.)
    }
    pub fn shift(&mut self, d: emath::Vec2) {
        for p in &mut self.points {
            *p = (Pos2::from(*p) + d).into()
        }
    }
    pub fn extend(&mut self, p: Pos2, snap: bool) {
        if self.tool == Tool::Pen {
            self.points.push(p.into());
            return;
        }
        let a = Pos2::from(self.points[0]);
        let d = p - a;
        let p = if snap || d.y.abs() < d.x.abs() * 0.09 {
            if d.x.abs() >= d.y.abs() {
                pos2(p.x, a.y)
            } else {
                pos2(a.x, p.y)
            }
        } else {
            p
        };
        self.points.truncate(1);
        self.points.push(p.into());
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Page {
    pub size: Point,
    pub background: Option<u32>,
    pub marks: Vec<Mark>,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            size: vec2(794., 1123.).into(),
            background: None,
            marks: vec![],
        }
    }
}

pub fn validate_pages(pages: &[Page], pdf_page_count: Option<u32>) -> Result<()> {
    if pages.is_empty()
        || pages.iter().any(|p| {
            p.size.iter().any(|v| !(1.0..=50000.).contains(v))
                || p.background
                    .is_some_and(|i| pdf_page_count.is_some_and(|count| i >= count))
                || p.marks.iter().any(|m| {
                    m.points.is_empty()
                        || !matches!(
                            m.tool,
                            Tool::Pen | Tool::Line | Tool::Highlight | Tool::Text
                        )
                        || (m.tool == Tool::Text && m.points.len() != 1)
                        || !(0.1..=200.).contains(&m.width)
                        || m.points
                            .iter()
                            .flatten()
                            .any(|x| !x.is_finite() || x.abs() > 100000.)
                })
        })
    {
        return Err("Invalid notebook".into());
    }
    Ok(())
}
