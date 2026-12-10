//! Text for everything sakura draws itself (title bars, the lock screen, password prompts): rasterised with
//! fontdue from the shdntw sakura face (Latin + Japanese) and JetBrains Mono, cached as memory buffers.

use std::collections::HashMap;

use fontdue::{Font, FontSettings};
use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    utils::Transform,
};

pub const FACE_PATHS: &[&str] = &[
    "/usr/share/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf",
    "/usr/share/fonts/TTF/ShdntwSakura-Regular.ttf",
    "~/.local/share/fonts/ShdntwSakura-Regular.ttf",
];
pub const MONO_PATHS: &[&str] = &[
    "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
];
pub const CJK_PATHS: &[&str] = &[
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Style {
    Face,
    Mono,
}

pub struct Text {
    face: Option<Font>,
    mono: Option<Font>,
    cjk: Option<Font>,
    cache: HashMap<(Style, String, u32, [u8; 4]), (MemoryRenderBuffer, (i32, i32))>,
    /// the screen's scale: text_el rasterises at px × scale
    pub scale: f64,
    /// the logical position of the screen being drawn (text is placed in global coordinates)
    pub origin: (f64, f64),
}

fn load(paths: &[&str]) -> Option<Font> {
    let home = std::env::var("HOME").unwrap_or_default();
    for p in paths {
        let p = p.replace('~', &home);
        if let Ok(bytes) = std::fs::read(&p) {
            if let Ok(f) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

impl Text {
    pub fn new() -> Self {
        let face = load(FACE_PATHS);
        let mono = load(MONO_PATHS);
        let cjk = load(CJK_PATHS);
        if face.is_none() && mono.is_none() {
            tracing::warn!("no font found for sakura's own text (install the shdntw sakura font or JetBrains Mono)");
        }
        Self { face, mono, cjk, cache: HashMap::new(), scale: 1.0, origin: (0.0, 0.0) }
    }

    fn fonts(&self, style: Style) -> Vec<&Font> {
        let mut v = Vec::new();
        let first = match style {
            Style::Face => self.face.as_ref().or(self.mono.as_ref()),
            Style::Mono => self.mono.as_ref().or(self.face.as_ref()),
        };
        v.extend(first);
        // fallbacks for characters the first font lacks (kanji in mono, etc.)
        for f in [self.face.as_ref(), self.mono.as_ref(), self.cjk.as_ref()].into_iter().flatten() {
            if !v.iter().any(|x| std::ptr::eq(*x, f)) {
                v.push(f);
            }
        }
        v
    }

    /// Width in pixels of a string, without drawing it.
    pub fn width(&self, style: Style, s: &str, px: f32) -> i32 {
        let fonts = self.fonts(style);
        let mut w = 0.0;
        for ch in s.chars() {
            let f = fonts.iter().find(|f| f.lookup_glyph_index(ch) != 0).or(fonts.first());
            if let Some(f) = f {
                w += f.metrics(ch, px).advance_width;
            }
        }
        w.ceil() as i32
    }

    /// Cut a string to fit max_w pixels, with an ellipsis.
    pub fn fit(&self, style: Style, s: &str, px: f32, max_w: i32) -> String {
        if self.width(style, s, px) <= max_w {
            return s.to_string();
        }
        let mut out = String::new();
        for ch in s.chars() {
            let try_ = format!("{out}{ch}…");
            if self.width(style, &try_, px) > max_w {
                break;
            }
            out.push(ch);
        }
        format!("{out}…")
    }

    /// The string as an ARGB buffer (cached). Returns the buffer and its size.
    pub fn render(&mut self, style: Style, s: &str, px: f32, rgba: [u8; 4]) -> Option<(MemoryRenderBuffer, (i32, i32))> {
        if s.is_empty() {
            return None;
        }
        let key = (style, s.to_string(), (px * 10.0) as u32, rgba);
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let fonts = self.fonts(style);
        let base = fonts.first()?;
        let lm = base.horizontal_line_metrics(px);
        let (ascent, descent) = lm.map(|m| (m.ascent, m.descent)).unwrap_or((px * 0.8, -px * 0.2));
        let h = (ascent - descent).ceil().max(1.0) as i32 + 2;
        let w = self.width(style, s, px).max(1) + 2;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let mut x = 1.0f32;
        for ch in s.chars() {
            let f = fonts.iter().find(|f| f.lookup_glyph_index(ch) != 0).copied().unwrap_or(base);
            let (m, bitmap) = f.rasterize(ch, px);
            let gx = (x + m.xmin as f32).round() as i32;
            let gy = (ascent - m.height as f32 - m.ymin as f32).round() as i32 + 1;
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let a = bitmap[(row * m.width as i32 + col) as usize] as u32;
                    if a == 0 {
                        continue;
                    }
                    let (px_, py_) = (gx + col, gy + row);
                    if px_ < 0 || py_ < 0 || px_ >= w || py_ >= h {
                        continue;
                    }
                    let i = ((py_ * w + px_) * 4) as usize;
                    let a = a * rgba[3] as u32 / 255;
                    let old = buf[i + 3] as u32;
                    if a <= old {
                        continue;
                    }
                    // premultiplied ARGB8888, little endian: B G R A
                    buf[i] = (rgba[2] as u32 * a / 255) as u8;
                    buf[i + 1] = (rgba[1] as u32 * a / 255) as u8;
                    buf[i + 2] = (rgba[0] as u32 * a / 255) as u8;
                    buf[i + 3] = a as u8;
                }
            }
            x += m.advance_width;
        }
        let mb = MemoryRenderBuffer::from_slice(&buf, Fourcc::Argb8888, (w, h), 1, Transform::Normal, None);
        if self.cache.len() > 600 {
            self.cache.clear();
        }
        self.cache.insert(key, (mb.clone(), (w, h)));
        Some((mb, (w, h)))
    }
}

pub fn hex(c: &str) -> [u8; 4] {
    let c = c.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0);
    [p(0), p(2), p(4), 255]
}
