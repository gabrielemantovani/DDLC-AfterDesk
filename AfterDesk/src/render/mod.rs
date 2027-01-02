//! CPU rendering of [`Frame`]s into a premultiplied RGBA pixmap.
//!
//! Rendering is platform independent; getting the pixels on screen is the job of
//! [`crate::platform::Presenter`].

pub mod frame;
mod sprites;
pub mod text;

use std::path::Path;

use tiny_skia::Pixmap;

pub use frame::{
    Align, Borders, DrawItem, Frame, PixelRect, Placement, Rgba, SpriteItem, TextItem, TextMarks,
    font_px,
};
use frame::FINE;
use sprites::SpriteCache;
pub use text::TextEngine;

pub struct Renderer {
    text: TextEngine,
    sprites: SpriteCache,
    /// Cached static layer and what it was built from.
    base: Option<((u32, u32), Vec<SpriteItem>, Pixmap)>,
    canvas: Pixmap,
    /// Where the text caret was drawn in the last rendered frame.
    caret: Option<PixelRect>,
}

impl Renderer {
    pub fn new(font_dir: &Path) -> Self {
        Self {
            text: TextEngine::new(font_dir),
            sprites: SpriteCache::default(),
            base: None,
            canvas: Pixmap::new(1, 1).expect("1x1 pixmap"),
            caret: None,
        }
    }

    /// Where the text caret is on screen (window pixels), if one was drawn last frame.
    pub fn caret(&self) -> Option<PixelRect> {
        self.caret
    }

    /// Text measurement for layout.
    pub fn text(&mut self) -> &mut TextEngine {
        &mut self.text
    }

    /// Size in pixels of an image file (for layout). `None` if it can't be loaded.
    pub fn image_size(&mut self, path: &Path) -> Option<(u32, u32)> {
        self.sprites.size(path)
    }

    pub fn render(&mut self, frame: &Frame) -> &Pixmap {
        let size = frame.size.max(1);
        let (margin, width) = (frame.margin, size + frame.margin * 2);

        let base_valid =
            matches!(&self.base, Some((s, items, _)) if *s == (size, margin) && *items == frame.base);
        if !base_valid {
            let mut base = Pixmap::new(width, size).expect("valid size");
            for item in &frame.base {
                self.draw_sprite(&mut base, size, margin, item);
            }
            self.base = Some(((size, margin), frame.base.clone(), base));
        }

        if self.canvas.width() != width || self.canvas.height() != size {
            self.canvas = Pixmap::new(width, size).expect("valid size");
        }
        let base = &self.base.as_ref().expect("base built above").2;
        self.canvas.data_mut().copy_from_slice(base.data());

        let mut canvas = std::mem::replace(&mut self.canvas, Pixmap::new(1, 1).expect("1x1"));
        self.caret = None;
        for item in &frame.overlay {
            match item {
                DrawItem::Sprite(sprite) => self.draw_sprite(&mut canvas, size, margin, sprite),
                DrawItem::Text(text) => self.draw_text(&mut canvas, size, margin, text),
                DrawItem::Fill((x, y, w, h), color) => {
                    let s = size as f32;
                    // Whole pixels, so that neighbours meet without a seam.
                    let edge = |x: f32| (x * s).round() + margin as f32;
                    let (left, top) = (edge(*x), (y * s).round());
                    let (right, bottom) = (edge(x + w), ((y + h) * s).round());
                    let rect = tiny_skia::Rect::from_ltrb(left, top, right, bottom);
                    let mut paint = tiny_skia::Paint::default();
                    let c = color;
                    if let (Some(rect), Some(color)) =
                        (rect, tiny_skia::Color::from_rgba(c.r, c.g, c.b, c.a))
                    {
                        paint.set_color(color);
                        canvas.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
                    }
                }
            }
        }
        self.canvas = canvas;
        &self.canvas
    }

    fn draw_sprite(&mut self, canvas: &mut Pixmap, size: u32, margin: u32, item: &SpriteItem) {
        let s = size as f32;
        let (x, y, w, h) = match item.placement {
            Placement::FitWidth { x, y } => {
                let Some((iw, ih)) = self.image_size(&item.path) else {
                    return;
                };
                let h = (ih as f32 * s / iw.max(1) as f32).round();
                (x * s, y * s, s, h)
            }
            Placement::Stretch { x, y, w, h } => (x * s, y * s, w * s, h * s),
            Placement::Frame { x, y, w, h, .. } => (x * s, y * s, w * s, h * s),
        };
        let (w, h) = (w.round() as u32, h.round() as u32);
        if w == 0 || h == 0 {
            return;
        }
        // Down to a part of a pixel, for which there are drawings of their own.
        let down = (item.nudge.1 * FINE as f32).round() as i32;
        let (down, lower) = (down.div_euclid(FINE as i32), down.rem_euclid(FINE as i32) as u32);
        let pixmap = match item.placement {
            Placement::Frame { borders, scale, .. } => {
                self.sprites.framed(&item.path, w, h, borders, scale * s)
            }
            _ if !item.layers.is_empty() => {
                self.sprites.stacked(&item.path, &item.layers, (w, h), lower)
            }
            _ => self.sprites.scaled(&item.path, w, h),
        };
        let Some(mut pixmap) = pixmap else {
            return;
        };
        if let Some((layers, share)) = &item.previous
            && let Some((base, layers)) = layers.split_first()
            && let Some(previous) = self.sprites.stacked(&base.0, layers, (w, h), lower)
        {
            pixmap = std::sync::Arc::new(mix(&pixmap, &previous, *share));
        }
        let lids = item.lids.as_ref().and_then(|lids| self.sprites.lids(lids, w, lower));
        let y = y.round() as i32 + down;
        if item.smear > 0.0 {
            if let Some((lids, (left, top))) = lids {
                draw_over(std::sync::Arc::make_mut(&mut pixmap), &lids, left, top);
            }
            let x = x + item.nudge.0;
            let (smeared, left) = smear(&pixmap, x - x.floor(), item.smear);
            let x = x.floor() as i32 + margin as i32 - left;
            draw_over(canvas, &darken(std::sync::Arc::new(smeared), item.brightness), x, y);
            return;
        }
        let x = x.round() as i32 + margin as i32 + item.nudge.0.round() as i32;
        draw_over(canvas, &darken(pixmap, item.brightness), x, y);
        if let Some((lids, (left, top))) = lids {
            draw_over(canvas, &darken(lids, item.brightness), x + left, y + top);
        }
    }

    fn draw_text(&mut self, canvas: &mut Pixmap, size: u32, margin: u32, item: &TextItem) {
        let s = size as f32;
        let (cx, cy) = item.center;
        let (w, h) = item.size;
        let caret = self.text.draw(
            canvas,
            item,
            ((cx - w / 2.0) * s + margin as f32, (cy - h / 2.0) * s),
            w * s,
            font_px(size, item.font_size),
        );
        self.caret = caret.or(self.caret);
    }
}

/// Draws `image` over `canvas` with its top left corner at `(x, y)`. Whole pixels need none of
/// tiny-skia's resampling, which took most of the time of a frame.
fn draw_over(canvas: &mut Pixmap, image: &Pixmap, x: i32, y: i32) {
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    let (iw, ih) = (image.width() as i32, image.height() as i32);
    let (left, right) = (x.max(0), (x + iw).min(cw));
    if left >= right {
        return;
    }
    let bytes = |n: i32| n as usize * 4;
    let canvas = canvas.data_mut();
    for row in y.max(0)..(y + ih).min(ch) {
        let from = bytes((row - y) * iw + left - x);
        let to = bytes(row * cw + left);
        let length = bytes(right - left);
        let source = image.data()[from..from + length].chunks_exact(4);
        for (d, s) in canvas[to..to + length].chunks_exact_mut(4).zip(source) {
            match s[3] {
                0 => {}
                255 => d.copy_from_slice(s),
                alpha => {
                    let rest = 255 - alpha as u32;
                    for (d, s) in d.iter_mut().zip(s) {
                        *d = s.saturating_add(((*d as u32 * rest + 127) / 255) as u8);
                    }
                }
            }
        }
    }
}

/// `image` moved right by a part of a pixel and averaged over `length` pixels (at least 1)
/// sideways, and how many columns were added on the left for that.
fn smear(image: &Pixmap, right: f32, length: f32) -> (Pixmap, i32) {
    let (w, h) = (image.width() as usize, image.height());
    let extra = (length / 2.0).ceil() as usize + 1;
    let mut out = Pixmap::new((w + 2 * extra) as u32, h).expect("valid size");
    // Where each new column begins and ends on the old ones: a whole one, and how much more.
    let at = |x: f32| {
        let x = x.clamp(0.0, w as f32);
        (x as usize, (x.fract() * 256.0) as u32)
    };
    let spans: Vec<_> = (0..w + 2 * extra)
        .map(|x| {
            let middle = x as f32 + 0.5 - extra as f32 - right;
            (at(middle - length / 2.0), at(middle + length / 2.0))
        })
        .collect();
    let share = 1.0 / (length * 256.0);
    let mut sums = vec![[0u32; 4]; w + 2]; // of all pixels before this one
    let rows = image.data().chunks_exact(w * 4).zip(out.data_mut().chunks_exact_mut((w + 2 * extra) * 4));
    for (old, new) in rows {
        for (x, pixel) in old.chunks_exact(4).enumerate() {
            sums[x + 1] = std::array::from_fn(|i| sums[x][i] + pixel[i] as u32);
        }
        sums[w + 1] = sums[w];
        for (pixel, ((a, a_part), (b, b_part))) in new.chunks_exact_mut(4).zip(&spans) {
            if sums[*a] == sums[b + 1] {
                continue; // nothing there
            }
            // In 256ths of a pixel. Up to a column, everything left of it:
            let upto = |x: usize, part: u32| -> [u32; 4] {
                std::array::from_fn(|i| sums[x][i] * (256 - part) + sums[x + 1][i] * part)
            };
            let (from, to) = (upto(*a, *a_part), upto(*b, *b_part));
            let mean: [f32; 4] = std::array::from_fn(|i| (to[i] - from[i]) as f32 * share + 0.5);
            for (value, mean) in pixel.iter_mut().zip(mean) {
                *value = mean as u8;
            }
        }
    }
    (out, extra as i32)
}

/// `new` with `share` (0 to 1) of `old`, which has the same size, still showing.
fn mix(new: &Pixmap, old: &Pixmap, share: f32) -> Pixmap {
    let mut mixed = new.clone();
    let share = (share.clamp(0.0, 1.0) * 256.0) as u32;
    for (n, o) in mixed.data_mut().iter_mut().zip(old.data()) {
        *n = ((*n as u32 * (256 - share) + *o as u32 * share) >> 8) as u8;
    }
    mixed
}

/// `pixmap` with its colour channels multiplied by `brightness` (alpha unchanged).
fn darken(pixmap: std::sync::Arc<Pixmap>, brightness: f32) -> std::sync::Arc<Pixmap> {
    if brightness >= 1.0 {
        return pixmap;
    }
    let mut dark = (*pixmap).clone();
    let scale = (brightness.max(0.0) * 256.0) as u16;
    for px in dark.data_mut().chunks_exact_mut(4) {
        // premultiplied, so scaling RGB alone keeps the pixel valid
        for c in &mut px[..3] {
            *c = ((*c as u16 * scale) >> 8) as u8;
        }
    }
    std::sync::Arc::new(dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smear_keeps_her_place_and_her_colours() {
        let mut image = Pixmap::new(20, 1).unwrap();
        image.data_mut()[8 * 4..12 * 4].fill(200);
        let look = |right, length| {
            let (out, left) = smear(&image, right, length);
            let alpha: Vec<u32> = out.data().chunks_exact(4).map(|p| p[3] as u32).collect();
            let total: u32 = alpha.iter().sum();
            let middle: u32 = alpha.iter().zip(0..).map(|(a, x)| a * x).sum();
            (alpha, total, middle as f32 / total as f32 - left as f32)
        };
        let (still, total, middle) = look(0.0, 1.0);
        assert_eq!((still.iter().filter(|a| **a == 200).count(), total, middle), (4, 800, 9.5));
        for (right, length) in [(0.5, 1.0), (0.25, 3.0), (0.0, 8.0)] {
            let (alpha, total, middle) = look(right, length);
            assert!(total.abs_diff(800) <= 8 && (middle - 9.5 - right).abs() < 0.1, "{alpha:?}");
        }
    }
}
