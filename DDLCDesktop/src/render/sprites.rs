//! Image loading and high-quality resampling.
//!
//! Sprites are resampled once per target size (with a proper downscaling filter) and the
//! result cached, instead of being bilinearly squashed every frame as before. This both
//! looks better (no aliasing on the 960px game sprites) and is far cheaper.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::RgbaImage;
use image::imageops::{self, FilterType};
use tiny_skia::{IntSize, Pixmap};

use super::frame::{Borders, EyeBox, FINE, Layer, LidLine, LidPath, Lids, SHUT};

/// A resampled image: source path, target size and nine-slice borders (source and target).
type ScaledKey = (PathBuf, u32, u32, Borders, Borders);

#[derive(Default)]
pub struct SpriteCache {
    originals: HashMap<PathBuf, Option<Arc<RgbaImage>>>,
    /// Image sizes, which layout asks for long after the image itself was let go.
    sizes: HashMap<PathBuf, Option<(u32, u32)>>,
    /// Stacked images (see [`SpriteCache::stacked`]), under a made-up path.
    composites: HashMap<PathBuf, Arc<RgbaImage>>,
    scaled: HashMap<ScaledKey, Arc<Pixmap>>,
    /// The same a part of a pixel lower, for somebody who breathes: the parts, and what they
    /// are of.
    lowered: HashMap<(PathBuf, u32, u32, u32), Arc<Pixmap>>,
    /// Closed eyes for a width of the whole sprite and parts of a pixel down, and where they go. Kept apart from the
    /// rest: they are tiny, and a blink must not push a whole look out.
    lids: Vec<((Lids, u32, u32), Option<Placed>)>,
}

/// A small image and its place on a larger one.
type Placed = (Arc<Pixmap>, (i32, i32));

const MAX_SCALED_ENTRIES: usize = 48;
/// Each full-size character sprite is a few MB; only recent poses are worth keeping.
const MAX_COMPOSITES: usize = 8;
const MAX_ORIGINALS: usize = 16;
const MAX_LIDS: usize = 128;
/// Two looks: she fades from one to the other.
const MAX_LOWERED: usize = 2 * (FINE as usize - 1);
/// Closed eyes blend into the face over this many pixels at the edges.
const LID_EDGE: u32 = 3;

impl SpriteCache {
    /// The size of an image file. `None` if it can't be loaded.
    pub fn size(&mut self, path: &Path) -> Option<(u32, u32)> {
        if let Some(size) = self.sizes.get(path) {
            return *size;
        }
        let size = self.original(path).map(|image| image.dimensions());
        self.sizes.insert(path.to_path_buf(), size);
        size
    }

    /// Loads the original image, unless it is still in memory.
    pub fn original(&mut self, path: &Path) -> Option<Arc<RgbaImage>> {
        if let Some(image) = self.composites.get(path) {
            return Some(image.clone());
        }
        if self.originals.len() >= MAX_ORIGINALS && !self.originals.contains_key(path) {
            // Images that failed to load stay, so each is reported only once.
            self.originals.retain(|_, image| image.is_none());
        }
        self.originals
            .entry(path.to_path_buf())
            .or_insert_with(|| match image::open(path) {
                Ok(img) => Some(Arc::new(img.to_rgba8())),
                Err(e) => {
                    log::error!("Failed to load image {}: {e}", path.display());
                    None
                }
            })
            .clone()
    }

    /// `layers` stacked on top of `base`, each moved by its offset, at full size, then
    /// resampled like [`SpriteCache::scaled`], `lower` parts of a pixel further down.
    pub fn stacked(
        &mut self,
        base: &Path,
        layers: &[Layer],
        (width, height): (u32, u32),
        lower: u32,
    ) -> Option<Arc<Pixmap>> {
        let mut key = base.as_os_str().to_owned();
        for (layer, (x, y)) in layers {
            key.push(format!("|{x},{y}|"));
            key.push(layer);
        }
        let key = (PathBuf::from(key), width, height, Borders::NONE, Borders::NONE);
        let lowered = (key.0.clone(), width, height, lower);
        let known = if lower == 0 { self.scaled.get(&key) } else { self.lowered.get(&lowered) };
        if let Some(pixmap) = known {
            return Some(pixmap.clone());
        }
        let key = key.0;
        if self.composites.contains_key(&key) {
            return self.finished(lowered);
        }

        let mut image = (*self.original(base)?).clone();
        for (layer, (x, y)) in layers {
            if let Some(layer) = self.original(layer) {
                imageops::overlay(&mut image, &*layer, *x, *y);
            }
        }
        if self.composites.len() >= MAX_COMPOSITES {
            self.composites.clear();
        }
        self.composites.insert(key, Arc::new(image));
        self.finished(lowered)
    }

    /// A stacked image resampled to its size and place.
    fn finished(&mut self, key: (PathBuf, u32, u32, u32)) -> Option<Arc<Pixmap>> {
        let (path, width, height, lower) = &key;
        if *lower == 0 {
            return self.scaled(path, *width, *height);
        }
        let image = resize_lower(&*self.original(path)?, *width, *height, *lower);
        let pixmap = Arc::new(to_pixmap(image)?);
        if self.lowered.len() >= MAX_LOWERED {
            self.lowered.clear();
        }
        self.lowered.insert(key, pixmap.clone());
        Some(pixmap)
    }

    /// Closed eyes for a sprite that is `width` wide and `lower` parts of a pixel down, and
    /// where on it they go. `None` if a face is missing: then she doesn't blink.
    pub fn lids(&mut self, lids: &Lids, width: u32, lower: u32) -> Option<Placed> {
        let key = (lids.clone(), width, lower);
        if let Some((_, known)) = self.lids.iter().find(|(known, _)| *known == key) {
            return known.clone();
        }
        let placed = self.cut_lids(lids, width, lower);
        if self.lids.len() >= MAX_LIDS {
            self.lids.clear();
        }
        self.lids.push((key, placed.clone()));
        placed
    }

    fn cut_lids(&mut self, lids: &Lids, width: u32, lower: u32) -> Option<Placed> {
        let boxes = || lids.cuts.iter().flat_map(|(_, boxes)| *boxes);
        let full = self.size(&lids.cuts.first()?.0)?;
        let scale = width as f32 / full.0 as f32;
        // Whole pixels on screen, and the part of the face that ends up there.
        let from = |edge: u32| (edge as f32 * scale).floor();
        let to = |edge: u32| (edge as f32 * scale).ceil();
        let (left, top) = (from(boxes().map(|b| b[0]).min()?), from(boxes().map(|b| b[1]).min()?));
        let (right, bottom) = (to(boxes().map(|b| b[2]).max()?), to(boxes().map(|b| b[3]).max()?));
        let source = |edge: f32, end: u32| ((edge / scale).round() as u32).min(end);
        let (x, y) = (source(left, full.0), source(top, full.1));
        let (w, h) = (source(right, full.0) - x, source(bottom, full.1) - y);

        let glasses = lids.glasses.as_ref().and_then(|path| self.original(path));
        let mut cut = RgbaImage::new(w, h); // premultiplied
        for (path, boxes) in &lids.cuts {
            let mut face = self.original(path).filter(|face| face.dimensions() == full)?;
            if let Some((open, paths)) = lids.open.as_ref().filter(|_| lids.down < SHUT) {
                let mut half = (*self.original(open).filter(|open| open.dimensions() == full)?).clone();
                for (eye, path) in boxes.iter().zip(*paths) {
                    lower_lid(&mut half, &face, eye, path, lids.down as f32 / SHUT as f32);
                }
                face = Arc::new(half);
            }
            for (px, py, out) in cut.enumerate_pixels_mut() {
                let at = (px + x, py + y);
                let share = boxes.iter().map(|b| inside(b, at)).max().unwrap_or(0);
                if share == 0 {
                    continue;
                }
                let mut pixel = *face.get_pixel(at.0, at.1);
                if let Some(glasses) = glasses.as_ref().filter(|g| g.dimensions() == full) {
                    image::Pixel::blend(&mut pixel, glasses.get_pixel(at.0, at.1));
                }
                let alpha = pixel[3] as u32 * share / LID_EDGE;
                for (i, out) in out.0.iter_mut().enumerate() {
                    let own = if i == 3 { alpha } else { pixel[i] as u32 * alpha / 255 };
                    *out = (own + *out as u32 * (255 - alpha) / 255) as u8;
                }
            }
        }
        let (width, height) = ((right - left).max(1.0) as u32, (bottom - top).max(1.0) as u32);
        let cut = if lower == 0 {
            resize(&cut, width, height)
        } else {
            resize_lower(&cut, width, height, lower)
        };
        let pixmap = Pixmap::from_vec(cut.into_raw(), IntSize::from_wh(width, height)?)?;
        Some((Arc::new(pixmap), (left as i32, top as i32)))
    }

    /// The image resampled to exactly `width` x `height`, premultiplied for drawing.
    pub fn scaled(&mut self, path: &Path, width: u32, height: u32) -> Option<Arc<Pixmap>> {
        self.get(path, width, height, Borders::NONE, Borders::NONE)
    }

    /// The image nine-slice scaled to `width` x `height`: its `borders` are drawn at
    /// `border_scale` target pixels per source pixel, and only the middle stretches.
    pub fn framed(
        &mut self,
        path: &Path,
        width: u32,
        height: u32,
        borders: Borders,
        border_scale: f32,
    ) -> Option<Arc<Pixmap>> {
        let px = |v: u32| (v as f32 * border_scale).round() as u32;
        // Edges may not take up more than the whole target.
        let fit = |a: u32, b: u32, room: u32| {
            let (a, b) = (px(a), px(b));
            if a + b <= room {
                (a, b)
            } else {
                let a = (room as u64 * a as u64 / (a + b).max(1) as u64) as u32;
                (a, room - a)
            }
        };
        let (left, right) = fit(borders.left, borders.right, width);
        let (top, bottom) = fit(borders.top, borders.bottom, height);
        let target = Borders::new(left, top, right, bottom);
        self.get(path, width, height, borders, target)
    }

    fn get(
        &mut self,
        path: &Path,
        width: u32,
        height: u32,
        source: Borders,
        target: Borders,
    ) -> Option<Arc<Pixmap>> {
        let (width, height) = (width.max(1), height.max(1));
        let key = (path.to_path_buf(), width, height, source, target);
        if let Some(pixmap) = self.scaled.get(&key) {
            return Some(pixmap.clone());
        }

        let original = self.original(path)?;
        let resized = if source == Borders::NONE {
            resize(&original, width, height)
        } else {
            nine_slice(&original, width, height, source, target)
        };
        let pixmap = Arc::new(to_pixmap(resized)?);

        if self.scaled.len() >= MAX_SCALED_ENTRIES {
            // Window size changed a lot; old sizes are unlikely to come back.
            self.scaled.clear();
        }
        self.scaled.insert(key, pixmap.clone());
        Some(pixmap)
    }
}

/// How far `(x, y)` is inside `edges`: 0 (not at all) to [`LID_EDGE`].
fn inside(edges: &EyeBox, (x, y): (u32, u32)) -> u32 {
    let [left, top, right, bottom] = *edges;
    if x < left || y < top || x >= right || y >= bottom {
        return 0;
    }
    (x - left + 1).min(y - top + 1).min(right - x).min(bottom - y).min(LID_EDGE)
}

/// The line through three points, at `x`; level beyond them.
fn along(line: &LidLine, x: f32) -> f32 {
    let [(a, ya), (b, yb), (c, yc)] = *line;
    let x = x.clamp(a, c);
    ya * (x - b) * (x - c) / ((a - b) * (a - c))
        + yb * (x - a) * (x - c) / ((b - a) * (b - c))
        + yc * (x - a) * (x - b) / ((c - a) * (c - b))
}

/// Draws one eye of `face` with its lid `down` (0 to 1): the lashes of the `closed` face and
/// the fold above them on the way there, skin above and the open eye still showing below.
fn lower_lid(face: &mut RgbaImage, closed: &RgbaImage, eye: &EyeBox, path: &LidPath, down: f32) {
    /// Of all of the game's heads.
    const SKIN: [f32; 3] = [255.0, 245.0, 223.0];
    /// The fold is this far above the lashes, and they hang this far below their line.
    const FOLD: f32 = 14.0;
    const TIPS: f32 = 5.0;
    let [left, top, right, bottom] = *eye;
    let (width, height) = ((right - left) as usize, (bottom - top) as usize);
    let open = imageops::crop_imm(face, left, top, right - left, bottom - top).to_image();
    let shut = imageops::crop_imm(closed, left, top, right - left, bottom - top).to_image();
    let (from, to) = (path.shut[0].0, path.shut[2].0);
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let furthest = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
    let rgb = |image: &RgbaImage, x: usize, y: usize| {
        let pixel = image.get_pixel(x as u32, y as u32);
        [0, 1, 2].map(|i| pixel[i] as f32)
    };
    let column = |x: usize| (left as usize + x) as f32;
    // Lashes and fold on their own: how much of them is in a pixel, and their colour.
    let ink = |x: usize, y: usize| {
        let line = along(&path.shut, column(x));
        let at = (top as usize + y) as f32;
        let sides = ((column(x) - (from - 2.0)).min(to + 3.0 - column(x)) / 2.0).clamp(0.0, 1.0);
        let colour = rgb(&shut, x, y);
        if at <= line - FOLD || at > line + TIPS {
            return (0.0, colour);
        }
        let share = ((furthest(colour, SKIN) - 14.0) / 40.0).clamp(0.0, 1.0) * sides;
        let pure = [0, 1, 2].map(|i| {
            if share > 0.0 { ((colour[i] - SKIN[i] * (1.0 - share)) / share).clamp(0.0, 255.0) } else { 0.0 }
        });
        (share, pure)
    };
    let mut drawn = vec![([0.0f32; 3], 0.0f32); width * height];
    for x in 0..width {
        let shut_line = along(&path.shut, column(x));
        let open_line = along(&path.open, column(x)).min(shut_line);
        let lift = (shut_line - open_line) * (1.0 - down);
        // The corners reach further out than closed lashes do: there the eye fades.
        let corner = (from + 4.0 - column(x)).max(column(x) - (to - 4.0)) / 5.0;
        let corner = corner.clamp(0.0, 1.0) * (down * 1.6).min(1.0);
        for y in 0..height {
            let at = (top as usize + y) as f32;
            let (is_open, is_shut) = (rgb(&open, x, y), rgb(&shut, x, y));
            // Her brow and the skin near it change little by little.
            let high = ((open_line - 14.0 - at) / 3.0).clamp(0.0, 1.0) * (1.0 - down);
            let covered = (shut_line - lift - 3.0 - at + 0.5).clamp(0.0, 1.0);
            let skin = if ink(x, y).0 > 0.0 { SKIN } else { is_shut };
            // The lashes come from further down, between two rows.
            let source = at - top as f32 + lift;
            let (row, part) = (source as usize, source.fract());
            let (a, b) = (ink(x, row.min(height - 1)), ink(x, (row + 1).min(height - 1)));
            let share = mix(a.0, b.0, part);
            let colour = [0, 1, 2].map(|i| {
                let lash = (a.1[i] * a.0 * (1.0 - part) + b.1[i] * b.0 * part) / share.max(0.001);
                let lid = mix(skin[i], is_open[i], high);
                let eye = mix(is_open[i], is_shut[i], corner);
                mix(mix(eye, lid, covered), lash, share)
            });
            // Hair and all else that is the same on both faces stays.
            let differs = ((furthest(is_open, is_shut) - 4.0) / 10.0).clamp(0.0, 1.0);
            drawn[y * width + x] = (colour, differs.max(share));
        }
    }
    for y in 0..height {
        for x in 0..width {
            let near = (y.saturating_sub(1)..=(y + 1).min(height - 1))
                .flat_map(|y| (x.saturating_sub(1)..=(x + 1).min(width - 1)).map(move |x| (x, y)));
            let share = near.map(|(x, y)| drawn[y * width + x].1).fold(0.0, f32::max);
            let is_open = rgb(&open, x, y);
            let colour = drawn[y * width + x].0;
            let pixel = face.get_pixel_mut(left + x as u32, top + y as u32);
            for i in 0..3 {
                pixel[i] = mix(is_open[i], colour[i], share).round() as u8;
            }
        }
    }
}

/// [`resize`], with everything `lower` parts of a pixel further down. As sharp as that: the
/// image is sampled anew, not the finished drawing moved. Written out because it happens while
/// she moves, and `imageops` takes longer than a frame.
fn resize_lower(image: &RgbaImage, width: u32, height: u32, lower: u32) -> RgbaImage {
    /// Which old pixels a new one is made of: the first, and the share of each.
    fn shares(old: u32, new: u32, moved: f32) -> Vec<(usize, Vec<f32>)> {
        let ratio = old as f32 / new as f32;
        let reach = ratio.max(1.0);
        let share = |new: u32| {
            let middle = (new as f32 + 0.5 - moved) * ratio;
            let first = ((middle - reach).floor().max(0.0) as u32).min(old - 1);
            let last = ((middle + reach).ceil() as u32).clamp(first + 1, old);
            let weight = |old: u32| (1.0 - (old as f32 + 0.5 - middle).abs() / reach).max(0.0);
            let weights: Vec<f32> = (first..last).map(weight).collect();
            let total = weights.iter().sum::<f32>().max(f32::EPSILON);
            (first as usize, weights.into_iter().map(|weight| weight / total).collect())
        };
        (0..new).map(share).collect()
    }
    let row_bytes = image.width() as usize * 4;
    let columns = shares(image.width(), width, 0.0);
    let rows = shares(image.height(), height, lower as f32 / FINE as f32);
    let mut out = RgbaImage::new(width, height);
    let mut sums = vec![0.0f32; row_bytes];
    for (new, (first, weights)) in out.chunks_exact_mut(width as usize * 4).zip(&rows) {
        sums.fill(0.0);
        for (row, share) in image.as_raw()[first * row_bytes..].chunks_exact(row_bytes).zip(weights) {
            for (sum, value) in sums.iter_mut().zip(row) {
                *sum += *value as f32 * share;
            }
        }
        for (pixel, (first, weights)) in new.chunks_exact_mut(4).zip(&columns) {
            let mut colour = [0.5f32; 4];
            for (old, share) in sums[first * 4..].chunks_exact(4).zip(weights) {
                for (sum, value) in colour.iter_mut().zip(old) {
                    *sum += value * share;
                }
            }
            for (value, sum) in pixel.iter_mut().zip(colour) {
                *value = sum as u8;
            }
        }
    }
    out
}

fn resize(image: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if image.dimensions() == (width, height) {
        image.clone()
    } else {
        imageops::resize(image, width, height, FilterType::Triangle)
    }
}

/// Splits `image` into a 3x3 grid along `source` and scales each cell into the matching
/// cell of a `width` x `height` image split along `target`.
fn nine_slice(
    image: &RgbaImage,
    width: u32,
    height: u32,
    source: Borders,
    target: Borders,
) -> RgbaImage {
    let (iw, ih) = image.dimensions();
    // Cell boundaries along each axis: [0, first edge, second edge, end].
    let src_x = [
        0,
        source.left.min(iw),
        iw.saturating_sub(source.right).max(source.left.min(iw)),
        iw,
    ];
    let src_y = [
        0,
        source.top.min(ih),
        ih.saturating_sub(source.bottom).max(source.top.min(ih)),
        ih,
    ];
    let dst_x = [0, target.left, width - target.right, width];
    let dst_y = [0, target.top, height - target.bottom, height];

    let mut out = RgbaImage::new(width, height);
    for row in 0..3 {
        for col in 0..3 {
            let (sx, sw) = (src_x[col], src_x[col + 1] - src_x[col]);
            let (sy, sh) = (src_y[row], src_y[row + 1] - src_y[row]);
            let (dx, dw) = (dst_x[col], dst_x[col + 1] - dst_x[col]);
            let (dy, dh) = (dst_y[row], dst_y[row + 1] - dst_y[row]);
            if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
                continue;
            }
            let cell = imageops::crop_imm(image, sx, sy, sw, sh).to_image();
            imageops::replace(&mut out, &resize(&cell, dw, dh), dx as i64, dy as i64);
        }
    }
    out
}

/// Converts straight RGBA into tiny-skia's premultiplied RGBA.
fn to_pixmap(image: RgbaImage) -> Option<Pixmap> {
    let size = IntSize::from_wh(image.width(), image.height())?;
    let mut data = image.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(data, size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn memory_is_bounded_and_looks_are_reused() {
        let dir = tempfile::tempdir().unwrap();
        let file = |i: usize| dir.path().join(format!("{i}.png"));
        for i in 0..40 {
            RgbaImage::from_pixel(4, 4, Rgba([i as u8, 0, 0, 255])).save(file(i)).unwrap();
        }
        let mut cache = SpriteCache::default();
        let first = cache.stacked(&file(0), &[(file(1), (0, 0))], (2, 2), 0).unwrap();
        assert_eq!(first.data()[0], 1, "the layer is on top");
        assert!(cache.original(&dir.path().join("missing.png")).is_none());
        for i in 2..40 {
            cache.stacked(&file(0), &[(file(i), (0, 0))], (2, 2), 0).unwrap();
        }
        assert!(cache.originals.len() <= MAX_ORIGINALS && cache.composites.len() <= MAX_COMPOSITES);
        assert!(cache.originals.contains_key(&dir.path().join("missing.png")));

        // Seen before: drawn from the finished picture, even with the files gone.
        assert_eq!(cache.size(&file(0)), Some((4, 4)));
        cache.originals.clear();
        cache.composites.clear();
        std::fs::remove_file(file(0)).unwrap();
        assert!(Arc::ptr_eq(&first, &cache.stacked(&file(0), &[(file(1), (0, 0))], (2, 2), 0).unwrap()));
        assert_eq!(cache.size(&file(0)), Some((4, 4)));
    }

    #[test]
    fn a_blink_only_touches_the_eyes_and_evicts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str| dir.path().join(name);
        RgbaImage::from_pixel(96, 96, Rgba([200, 0, 0, 255])).save(file("open.png")).unwrap();
        RgbaImage::from_pixel(96, 96, Rgba([0, 200, 0, 255])).save(file("closed.png")).unwrap();
        let mut cache = SpriteCache::default();
        let look = cache.stacked(&file("open.png"), &[], (48, 48), 0).unwrap();
        const EYES: &[EyeBox] = &[[20, 40, 40, 60]];
        let lids = Lids { cuts: vec![(file("closed.png"), EYES)], glasses: None, open: None, down: SHUT };
        let (cut, at) = cache.lids(&lids, 48, 0).unwrap();
        assert_eq!((at, cut.width(), cut.height()), ((10, 20), 10, 10));
        let middle = cut.pixel(5, 5).unwrap();
        assert_eq!((middle.green(), middle.alpha()), (200, 255));
        assert!(cut.pixel(0, 0).unwrap().alpha() < 200, "soft at the edges");
        assert_eq!((cache.scaled.len(), cache.composites.len()), (1, 1));
        assert!(Arc::ptr_eq(&look, &cache.stacked(&file("open.png"), &[], (48, 48), 0).unwrap()));
        let missing = Lids { cuts: vec![(file("missing.png"), EYES)], glasses: None, open: None, down: SHUT };
        assert!(cache.lids(&missing, 48, 0).is_none());
    }

    #[test]
    fn a_lowered_image_is_as_sharp_and_only_lower() {
        let image = RgbaImage::from_fn(96, 96, |x, y| {
            Rgba([(x * 37 % 256) as u8, (y * 53 % 256) as u8, (x * y % 256) as u8, 255])
        });
        for size in [60, 96, 130] {
            let (whole, ours) = (resize(&image, size, size), resize_lower(&image, size, size, 0));
            assert!(whole.iter().zip(ours.iter()).all(|(a, b)| a.abs_diff(*b) <= 1), "{size}");
            // By all of its parts it is a whole pixel lower.
            let lower = resize_lower(&image, size, size, FINE);
            let above = imageops::crop_imm(&ours, 0, 0, size, size - 1).to_image();
            let below = imageops::crop_imm(&lower, 0, 1, size, size - 1).to_image();
            assert!(above.iter().zip(below.iter()).all(|(a, b)| a.abs_diff(*b) <= 1), "{size}");
        }
    }

    #[test]
    fn nine_slice_keeps_borders_crisp() {
        // 8x4 image: 1px red border around a white middle.
        let border = Rgba([255, 0, 0, 255]);
        let fill = Rgba([255, 255, 255, 255]);
        let image = RgbaImage::from_fn(8, 4, |x, y| {
            if x == 0 || y == 0 || x == 7 || y == 3 {
                border
            } else {
                fill
            }
        });
        let one = Borders::new(1, 1, 1, 1);
        let out = nine_slice(&image, 40, 12, one, one);

        assert_eq!(out.dimensions(), (40, 12));
        // the border stays exactly one pixel wide on every side
        for (x, y) in [(0, 6), (39, 6), (20, 0), (20, 11), (0, 0), (39, 11)] {
            assert_eq!(*out.get_pixel(x, y), border, "({x}, {y})");
        }
        for (x, y) in [(1, 6), (38, 6), (20, 1), (20, 10), (20, 6)] {
            assert_eq!(*out.get_pixel(x, y), fill, "({x}, {y})");
        }
    }
}
