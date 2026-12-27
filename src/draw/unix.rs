//! Draws into a picture in memory, for Linux and the Mac.

use super::{Align, Face, Fill, Rect, Step, Stop, parse_path, rect};
use cosmic_text::{Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight, Wrap};
use port::Win32::Foundation::{HWND, RECT};
use port::core::Result;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::*;

/// A line of text, ready to draw: its glyphs with their places from the start of its base line.
struct Line {
    glyphs: Vec<(CacheKey, i32, i32)>,
    width: f32,
}

/// Fonts, and the shapes of the letters that were drawn.
struct Letters {
    fonts: FontSystem,
    shapes: SwashCache,
    lines: HashMap<(String, Face, u32, i32, u32), Rc<Line>>,
}

thread_local!(static LETTERS: OnceCell<RefCell<Letters>> = const { OnceCell::new() });

fn letters<T>(act: impl FnOnce(&mut Letters) -> T) -> T {
    LETTERS.with(|letters| {
        let start = || {
            let mut fonts = FontSystem::new();
            // The first of these that the computer has.
            let names = ["Selawik", "Segoe UI", ".SF NS", "Inter", "Noto Sans", "Cantarell", "Ubuntu", "Helvetica Neue", "Liberation Sans", "DejaVu Sans"];
            let has = |name: &&&str| fonts.db().faces().any(|face| face.families.iter().any(|(family, _)| family == **name));
            if let Some(name) = names.iter().find(has) {
                fonts.db_mut().set_sans_serif_family(*name);
            }
            RefCell::new(Letters { fonts, shapes: SwashCache::new(), lines: HashMap::new() })
        };
        act(&mut letters.get_or_init(start).borrow_mut())
    })
}

/// Where the letters stand in their line, counted from its middle, as a share of their size.
const BASE: f32 = 0.355;

impl Letters {
    /// `size` is in pixels. What is wider than `most` ends in three dots.
    fn line(&mut self, face: Face, text: &str, size: f32, weight: i32, most: f32) -> Rc<Line> {
        let key = (text.to_owned(), face, (size * 16.0) as u32, weight, if most.is_finite() { (most * 4.0).max(0.0) as u32 } else { u32::MAX });
        if let Some(line) = self.lines.get(&key) {
            return line.clone();
        }
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size.max(1.0), size.max(1.0) * 1.3));
        buffer.set_wrap(Wrap::None);
        buffer.set_size(most.is_finite().then_some(most.max(1.0)), None);
        if most.is_finite() {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        }
        // Systems find pictures among their usual letters.
        let look = Attrs::new().family(Family::SansSerif);
        let look = look.weight(Weight(weight as u16));
        buffer.set_text(text, &look, Shaping::Advanced, Some(cosmic_text::Align::Left));
        buffer.shape_until_scroll(&mut self.fonts, false);
        let mut line = Line { glyphs: Vec::new(), width: 0.0 };
        if let Some(run) = buffer.layout_runs().next() {
            line.width = run.line_w;
            line.glyphs.extend(run.glyphs.iter().map(|glyph| {
                let glyph = glyph.physical((0.0, 0.0), 1.0);
                (glyph.cache_key, glyph.x, glyph.y)
            }));
        }
        // Text that grows while it moves has many sizes.
        if self.lines.len() > 2000 {
            self.lines.clear();
            self.shapes = SwashCache::new();
        }
        let line = Rc::new(line);
        self.lines.insert(key, line.clone());
        line
    }
}

/// Whether the pictures from 2020 and later are here. Current systems have them.
pub fn has_new_pictures() -> bool {
    true
}

/// What every surface shares.
pub struct Tools {
    paths: RefCell<HashMap<*const u8, Option<Path>>>,
}

impl Tools {
    pub fn new() -> Result<Tools> {
        Ok(Tools { paths: RefCell::default() })
    }

    pub fn measure(&self, face: Face, text: &str, size: f32, weight: i32) -> f32 {
        // Measured large, so that the width does not depend on the screen.
        letters(|letters| letters.line(face, text, size * 4.0, weight, f32::INFINITY).width / 4.0)
    }

    fn path(&self, data: &'static str) -> Option<Path> {
        let make = || {
            let mut path = PathBuilder::new();
            for step in parse_path(data) {
                match step {
                    Step::Move((x, y)) => path.move_to(x, y),
                    Step::Line((x, y)) => path.line_to(x, y),
                    Step::Quad(a, (x, y)) => path.quad_to(a.0, a.1, x, y),
                    Step::Cubic(a, b, (x, y)) => path.cubic_to(a.0, a.1, b.0, b.1, x, y),
                    Step::Close => path.close(),
                }
            }
            path.finish()
        };
        self.paths.borrow_mut().entry(data.as_ptr()).or_insert_with(make).clone()
    }
}

/// The part of a surface that is drawn on, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Area {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Area {
    fn meet(self, other: Area) -> Area {
        Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    fn holds(self, other: Area) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }

    /// The whole pixels that this touches.
    fn whole(self) -> Area {
        Area { left: self.left.floor(), top: self.top.floor(), right: self.right.ceil(), bottom: self.bottom.ceil() }
    }

    fn rect(self) -> Option<tiny_skia::Rect> {
        tiny_skia::Rect::from_ltrb(self.left, self.top, self.right, self.bottom)
    }
}

/// A window's drawing surface.
pub struct Canvas {
    window: Option<HWND>,
    picture: RefCell<Pixmap>,
    scale: f32,
    /// The radius of the window's corners, in pixels.
    round: f32,
    /// Pictures of the pages that change places: the number of the change, and whether it is the old page.
    pictures: RefCell<Vec<((u32, bool), Pixmap)>>,
    /// Surfaces for what is drawn at a share of full strength.
    spare: RefCell<Vec<Pixmap>>,
    /// What `kept` drew: the place it is for, what it shows, and the picture.
    kept: RefCell<HashMap<u32, (u64, Pixmap)>>,
}

impl Canvas {
    pub fn new(_: &Tools, window: HWND, dpi: f32) -> Result<Canvas> {
        let mut size = RECT::default();
        unsafe { port::Win32::UI::WindowsAndMessaging::GetClientRect(window, &mut size)? };
        let density = port::os::density();
        let scale = dpi / 96.0 * density;
        let pixels = |length: i32| (length as f32 * density).round() as u32;
        Canvas::sized(Some(window), pixels(size.right), pixels(size.bottom), scale, 8.0 * scale)
    }

    /// A picture that is not in a window. One unit is one pixel.
    pub fn for_picture(width: u32, height: u32) -> Result<Canvas> {
        Canvas::sized(None, width, height, 1.0, 0.0)
    }

    fn sized(window: Option<HWND>, width: u32, height: u32, scale: f32, round: f32) -> Result<Canvas> {
        let picture = Pixmap::new(width.max(1), height.max(1)).ok_or_else(|| port::core::Error("no picture".into()))?;
        Ok(Canvas { window, picture: RefCell::new(picture), scale, round, pictures: RefCell::default(), spare: RefCell::default(), kept: RefCell::default() })
    }

    /// The pixels, and how many of them are in a row.
    pub fn pixels<T>(&self, act: impl FnOnce(&[u8], usize) -> T) -> T {
        let picture = self.picture.borrow();
        act(picture.data(), picture.width() as usize)
    }

    /// Draws only inside `area`, with the origin `top` below the surface's edge. A glass surface starts out clear.
    /// Returns false when the surface was lost, which does not happen here.
    pub fn paint(&self, tools: &Tools, area: Rect, top: f32, _: bool, draw: impl FnOnce(&Pen)) -> bool {
        let mut picture = self.picture.borrow_mut();
        let whole = Area { left: 0.0, top: 0.0, right: picture.width() as f32, bottom: picture.height() as f32 };
        let area = Area {
            left: area.x * self.scale,
            top: (area.y + top) * self.scale,
            right: (area.x + area.w) * self.scale,
            bottom: (area.y + area.h + top) * self.scale,
        };
        let area = area.whole().meet(whole);
        if area.is_empty() {
            return true;
        }
        clear(&mut picture, area);
        let empty = Pixmap::new(1, 1).expect("one pixel");
        let taken = std::mem::replace(&mut *picture, empty);
        let pen = Pen {
            canvas: self,
            tools,
            target: RefCell::new(taken),
            clip: Cell::new(area),
            mask: RefCell::default(),
            origin: Cell::new((0.0, top * self.scale, self.scale)),
        };
        draw(&pen);
        *picture = pen.target.into_inner();
        if let Some(window) = self.window {
            let area = RECT { left: area.left as i32, top: area.top as i32, right: area.right as i32, bottom: area.bottom as i32 };
            port::os::put(window, picture.data(), picture.width() as usize, area, self.round);
        }
        true
    }
}

fn clear(picture: &mut Pixmap, area: Area) {
    let width = picture.width() as usize;
    let (left, right) = (area.left as usize * 4, area.right as usize * 4);
    for row in picture.data_mut().chunks_exact_mut(width * 4).take(area.bottom as usize).skip(area.top as usize) {
        row[left..right].fill(0);
    }
}

pub struct Pen<'a> {
    canvas: &'a Canvas,
    tools: &'a Tools,
    target: RefCell<Pixmap>,
    clip: Cell<Area>,
    /// The last mask that was needed, and its area.
    mask: RefCell<Option<(Area, Mask)>>,
    /// The place of the origin in pixels, and how much larger everything is drawn.
    origin: Cell<(f32, f32, f32)>,
}

impl Pen<'_> {
    fn paint_of(fill: Fill, area: Rect) -> Option<Paint<'static>> {
        let line = |stops: &[Stop], end: (f32, f32)| {
            let stops = stops.iter().map(|(at, value)| GradientStop::new(*at, color(*value))).collect();
            LinearGradient::new(Point::from_xy(area.x, area.y), Point::from_xy(end.0, end.1), stops, SpreadMode::Pad, Transform::identity())
        };
        let shader = match fill {
            Fill::Color(value) if value & 0xff == 0 => return None,
            Fill::Color(value) => Shader::SolidColor(color(value)),
            Fill::Down(stops, lean) => line(stops, (area.x + area.w * lean, area.y + area.h))?,
            Fill::Across(stops) => line(stops, (area.x + area.w, area.y))?,
            Fill::Blend(top, bottom) => line(&[(0.0, top), (1.0, bottom)], (area.x, area.y + area.h))?,
        };
        Some(Paint { shader, anti_alias: true, ..Default::default() })
    }

    /// Draws a path, or a line along it. `at` and `scale` place it in the pen's own units.
    fn stroke_or_fill(&self, path: &Path, paint: &Paint, line: Option<f32>, at: (f32, f32), scale: f32) {
        let (left, top, zoom) = self.origin.get();
        let place = Transform::from_row(scale * zoom, 0.0, 0.0, scale * zoom, left + at.0 * zoom, top + at.1 * zoom);
        let Some(bounds) = path.bounds().transform(place) else { return };
        // Sharp corners of a line reach further than half its width.
        let more = line.map_or(1.0, |width| width * scale * zoom * 2.5 + 1.0);
        let bounds = Area { left: bounds.left() - more, top: bounds.top() - more, right: bounds.right() + more, bottom: bounds.bottom() + more };
        self.masked(bounds, |target, mask| match line {
            Some(width) => target.stroke_path(path, paint, &Stroke { width, ..Default::default() }, place, mask),
            None => target.fill_path(path, paint, FillRule::Winding, place, mask),
        });
    }

    /// Calls `draw` with the mask of the clip, if what is drawn inside `bounds` needs one.
    fn masked(&self, bounds: Area, draw: impl FnOnce(&mut Pixmap, Option<&Mask>)) {
        let clip = self.clip.get();
        if clip.meet(bounds).is_empty() {
            return;
        }
        let mut target = self.target.borrow_mut();
        let whole = Area { left: 0.0, top: 0.0, right: target.width() as f32, bottom: target.height() as f32 };
        if clip.holds(bounds.meet(whole)) {
            return draw(&mut target, None);
        }
        let mut kept = self.mask.borrow_mut();
        if kept.as_ref().is_none_or(|(area, _)| *area != clip) {
            let mut mask = kept.take().map(|(_, mask)| mask).or_else(|| Mask::new(target.width(), target.height()));
            if let (Some(mask), Some(area)) = (&mut mask, clip.rect()) {
                mask.clear();
                mask.fill_path(&PathBuilder::from_rect(area), FillRule::Winding, true, Transform::identity());
            }
            *kept = mask.map(|mask| (clip, mask));
        }
        draw(&mut target, kept.as_ref().map(|(_, mask)| mask));
    }

    pub fn fill(&self, area: Rect, radius: f32, fill: Fill) {
        if let (Some(path), Some(paint)) = (rounded(area, radius), Pen::paint_of(fill, area)) {
            self.stroke_or_fill(&path, &paint, None, (0.0, 0.0), 1.0);
        }
    }

    /// Draws a line just inside the edge.
    pub fn outline(&self, area: Rect, radius: f32, value: u32, width: f32) {
        let area = area.inset(width / 2.0, width / 2.0, width / 2.0, width / 2.0);
        if let (Some(path), Some(paint)) = (rounded(area, radius - width / 2.0), Pen::paint_of(Fill::Color(value), area)) {
            self.stroke_or_fill(&path, &paint, Some(width), (0.0, 0.0), 1.0);
        }
    }

    /// The thin light along a raised edge.
    pub fn glint(&self, area: Rect, radius: f32, value: u32) {
        self.clip(rect(area.x, area.y, area.w, radius * 0.6), || self.outline(area, radius, value, 1.0));
    }

    pub fn clip(&self, area: Rect, draw: impl FnOnce()) {
        let before = self.clip.get();
        let (left, top, zoom) = self.origin.get();
        let area = Area {
            left: left + area.x * zoom,
            top: top + area.y * zoom,
            right: left + (area.x + area.w) * zoom,
            bottom: top + (area.y + area.h) * zoom,
        };
        self.clip.set(before.meet(area));
        if !self.clip.get().is_empty() {
            draw();
        }
        self.clip.set(before);
    }

    /// Moves everything that `draw` draws.
    pub fn shifted(&self, x: f32, y: f32, draw: impl FnOnce()) {
        self.zoomed(x, y, 1.0, draw);
    }

    /// Moves everything that `draw` draws, and makes it larger or smaller.
    pub fn zoomed(&self, x: f32, y: f32, scale: f32, draw: impl FnOnce()) {
        let before = self.origin.get();
        let (left, top, zoom) = before;
        self.origin.set((left + x * zoom, top + y * zoom, zoom * scale));
        draw();
        self.origin.set(before);
    }

    /// Puts one picture onto the surface.
    fn stamp(&self, picture: &Pixmap, at: (f32, f32), strength: f32) {
        let look = PixmapPaint { opacity: strength, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Nearest };
        let at = (at.0.round() as i32, at.1.round() as i32);
        let (left, top) = (at.0 as f32, at.1 as f32);
        let bounds = Area { left, top, right: left + picture.width() as f32, bottom: top + picture.height() as f32 };
        self.masked(bounds, |target, mask| target.draw_pixmap(at.0, at.1, picture.as_ref(), &look, Transform::identity(), mask));
    }

    /// Draws a whole page moved, and at a share of full strength. The first call for a `key` takes a picture
    /// and the next ones reuse it. `back` is the color behind a solid page.
    pub fn picture(&self, key: (u32, bool), back: Option<u32>, strength: f32, by: (f32, f32), draw: impl FnOnce(&Pen)) {
        let zoom = self.origin.get().2;
        let mut pictures = self.canvas.pictures.borrow_mut();
        if !pictures.iter().any(|(taken, _)| *taken == key) {
            pictures.retain(|(taken, _)| taken.0 == key.0);
            let (width, height) = (self.target.borrow().width(), self.target.borrow().height());
            let Some(mut target) = Pixmap::new(width, height) else { return };
            if let Some(back) = back {
                target.fill(color(back));
            }
            let clip = Area { left: 0.0, top: 0.0, right: width as f32, bottom: height as f32 };
            let (target, origin) = (RefCell::new(target), self.origin.clone());
            let pen = Pen { canvas: self.canvas, tools: self.tools, target, clip: Cell::new(clip), mask: RefCell::default(), origin };
            draw(&pen);
            pictures.push((key, pen.target.into_inner()));
        }
        if let Some((_, picture)) = pictures.iter().find(|(taken, _)| *taken == key) {
            // It has the whole surface, with the origin where it was.
            self.stamp(picture, (by.0 * zoom, by.1 * zoom), strength);
        }
    }

    /// Draws `area` once for each `key`, and from a picture until the key changes. `place` is a number of its own.
    pub fn kept(&self, place: u32, key: u64, area: Rect, draw: impl FnOnce(&Pen)) {
        let (left, top, zoom) = self.origin.get();
        // Without the small movement of a click, for which a new picture would be too slow.
        let scale = self.canvas.scale;
        if !self.canvas.kept.borrow().get(&place).is_some_and(|(taken, _)| *taken == key) {
            let (width, height) = ((area.w * scale).ceil(), (area.h * scale).ceil());
            let Some(target) = Pixmap::new(width as u32, height as u32) else { return };
            let clip = Area { left: 0.0, top: 0.0, right: width, bottom: height };
            let origin = Cell::new((-area.x * scale, -area.y * scale, scale));
            // The surfaces to spare have the window's size.
            let spare = self.canvas.spare.take();
            let pen = Pen { canvas: self.canvas, tools: self.tools, target: RefCell::new(target), clip: Cell::new(clip), mask: RefCell::default(), origin };
            draw(&pen);
            self.canvas.spare.replace(spare);
            self.canvas.kept.borrow_mut().insert(place, (key, pen.target.into_inner()));
        }
        if let Some((_, picture)) = self.canvas.kept.borrow().get(&place) {
            self.stamp(picture, (left + area.x * zoom, top + area.y * zoom), 1.0);
        }
    }

    pub fn forget_pictures(&self) {
        self.canvas.pictures.borrow_mut().clear();
    }

    /// Draws at a share of full strength.
    pub fn faded(&self, strength: f32, draw: impl FnOnce()) {
        if strength >= 1.0 {
            return draw();
        }
        if strength <= 0.0 {
            return;
        }
        let area = self.clip.get().whole();
        let size = (self.target.borrow().width(), self.target.borrow().height());
        let spare = self.canvas.spare.borrow_mut().pop().filter(|spare| (spare.width(), spare.height()) == size);
        let Some(mut layer) = spare.or_else(|| Pixmap::new(size.0, size.1)) else { return };
        clear(&mut layer, area);
        let below = self.target.replace(layer);
        draw();
        let layer = self.target.replace(below);
        let look = PixmapPaint { opacity: strength, ..Default::default() };
        if let Some(part) = area.rect().and_then(|area| area.round()) {
            // Only the part that could have changed.
            let place = Transform::identity();
            if let Some(part_of) = layer.as_ref().clone_rect(part) {
                self.target.borrow_mut().draw_pixmap(part.x(), part.y(), part_of.as_ref(), &look, place, None);
            }
        }
        self.canvas.spare.borrow_mut().push(layer);
    }

    /// Fills an SVG path. Gradients span `size`.
    pub fn path(&self, data: &'static str, at: (f32, f32), size: (f32, f32), fill: Fill) {
        if let (Some(path), Some(paint)) = (self.tools.path(data), Pen::paint_of(fill, rect(0.0, 0.0, size.0, size.1))) {
            self.stroke_or_fill(&path, &paint, None, at, 1.0);
        }
    }

    pub fn line(&self, data: &'static str, at: (f32, f32), scale: f32, value: u32, width: f32) {
        if let (Some(path), Some(paint)) = (self.tools.path(data), Pen::paint_of(Fill::Color(value), rect(0.0, 0.0, 1.0, 1.0))) {
            self.stroke_or_fill(&path, &paint, Some(width / scale), at, scale);
        }
    }

    pub fn measure(&self, text: &str, size: f32, weight: i32) -> f32 {
        self.tools.measure(Face::Plain, text, size, weight)
    }

    pub fn dot(&self, (x, y): (f32, f32), radius: f32, value: u32) {
        self.fill(rect(x - radius, y - radius, radius * 2.0, radius * 2.0), radius, Fill::Color(value));
    }

    pub fn text(&self, text: &str, area: Rect, size: f32, weight: i32, align: Align, value: u32) {
        self.text_in(Face::Plain, text, area, size, weight, align, value);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_in(&self, face: Face, text: &str, area: Rect, size: f32, weight: i32, align: Align, value: u32) {
        let (left, top, zoom) = self.origin.get();
        letters(|letters| {
            let mut pixels = size * zoom;
            let room = area.w * zoom;
            let mut line = letters.line(face, text, pixels, weight, f32::INFINITY);
            if line.width > room {
                // Fonts are not equally wide. A little smaller is better than cut off.
                pixels *= (room / line.width).max(0.88);
                line = letters.line(face, text, pixels, weight, room + 0.5);
            }
            let x = left + area.x * zoom
                + match align {
                    Align::Left => 0.0,
                    Align::Center => (room - line.width) / 2.0,
                    Align::Right => room - line.width,
                };
            let y = top + (area.y + area.h / 2.0) * zoom + pixels * BASE;
            let clip = self.clip.get().whole();
            let (x, y) = (x.round() as i32, y.round() as i32);
            let ink = value.to_be_bytes().map(u32::from);
            let mut target = self.target.borrow_mut();
            let width = target.width() as i32;
            let (first, last) = (clip.left as i32, clip.right as i32);
            let data = target.data_mut();
            for (key, dx, dy) in &line.glyphs {
                let Some(shape) = letters.shapes.get_image(&mut letters.fonts, *key) else { continue };
                let (gx, gy) = (x + dx + shape.placement.left, y + dy - shape.placement.top);
                let (w, h) = (shape.placement.width as i32, shape.placement.height as i32);
                for row in (clip.top as i32 - gy).max(0)..h.min(clip.bottom as i32 - gy) {
                    for column in (first - gx).max(0)..w.min(last - gx) {
                        let from = (row * w + column) as usize;
                        // Emoji bring their own colors.
                        let (cover, rgb) = match shape.content {
                            SwashContent::Mask => (shape.data[from] as u32, [ink[0], ink[1], ink[2]]),
                            SwashContent::Color => {
                                let part = &shape.data[from * 4..from * 4 + 4];
                                (part[3] as u32, [part[0], part[1], part[2]].map(u32::from))
                            }
                            SwashContent::SubpixelMask => (shape.data[from * 4 + 1] as u32, [ink[0], ink[1], ink[2]]),
                        };
                        let cover = cover * ink[3] / 255;
                        if cover == 0 {
                            continue;
                        }
                        let to = (((gy + row) * width + gx + column) * 4) as usize;
                        let pixel = &mut data[to..to + 4];
                        for (part, color) in pixel.iter_mut().zip([rgb[0], rgb[1], rgb[2], 255]) {
                            *part = ((color * cover + *part as u32 * (255 - cover) + 127) / 255) as u8;
                        }
                    }
                }
            }
        });
    }
}

fn color(value: u32) -> Color {
    let [r, g, b, a] = value.to_be_bytes();
    Color::from_rgba8(r, g, b, a)
}

fn rounded(area: Rect, radius: f32) -> Option<Path> {
    let Rect { x, y, w, h } = area;
    let radius = radius.min(w / 2.0).min(h / 2.0);
    if radius <= 0.05 {
        return tiny_skia::Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
    }
    // The distance of the control points that makes a curve round.
    let k = radius * (1.0 - 0.552_285);
    let (right, bottom) = (x + w, y + h);
    let mut path = PathBuilder::new();
    path.move_to(x + radius, y);
    path.line_to(right - radius, y);
    path.cubic_to(right - k, y, right, y + k, right, y + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(right, bottom - k, right - k, bottom, right - radius, bottom);
    path.line_to(x + radius, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - radius);
    path.line_to(x, y + radius);
    path.cubic_to(x, y + k, x + k, y, x + radius, y);
    path.close();
    path.finish()
}
