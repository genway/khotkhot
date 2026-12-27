//! Direct2D helpers.

use super::{Align, Face, Fill, Rect, Step, Stop, parse_path, rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessAffinityMask, SetProcessAffinityMask};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{Interface, Result, w};

impl Rect {
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }

    fn rounded(&self, radius: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT { rect: self.d2d(), radiusX: radius, radiusY: radius }
    }
}

/// Device-independent objects, shared by every window target.
pub struct Tools {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    formats: RefCell<HashMap<(Face, u32, i32, Align), IDWriteTextFormat>>,
    paths: RefCell<HashMap<*const u8, ID2D1PathGeometry>>,
    widths: RefCell<HashMap<(String, Face, u32, i32), f32>>,
}

impl Tools {
    pub fn new() -> Result<Tools> {
        unsafe {
            Ok(Tools {
                factory: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                formats: RefCell::default(),
                paths: RefCell::default(),
                widths: RefCell::default(),
            })
        }
    }

    fn format(&self, face: Face, size: f32, weight: i32, align: Align) -> Result<IDWriteTextFormat> {
        let key = (face, (size * 4.0) as u32, weight, align);
        if let Some(format) = self.formats.borrow().get(&key) {
            return Ok(format.clone());
        }
        let format = unsafe {
            let (weight, style) = (DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL);
            let family = if face == Face::Picture { w!("Segoe UI Emoji") } else { w!("Segoe UI") };
            let format = self.write.CreateTextFormat(family, None, weight, style, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
            format.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            format.SetTrimming(&trimming, &self.write.CreateEllipsisTrimmingSign(&format)?)?;
            format
        };
        self.formats.borrow_mut().insert(key, format.clone());
        Ok(format)
    }

    /// The width of a short text. Widths are kept, so this is for the names of keys and not for what people write.
    pub fn measure(&self, face: Face, text: &str, size: f32, weight: i32) -> f32 {
        let key = (text.to_owned(), face, (size * 4.0) as u32, weight);
        if let Some(width) = self.widths.borrow().get(&key) {
            return *width;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let width = self.format(face, size, weight, Align::Left).and_then(|format| unsafe {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            self.write.CreateTextLayout(&units, &format, 4000.0, 100.0)?.GetMetrics(&mut metrics)?;
            Ok(metrics.widthIncludingTrailingWhitespace)
        });
        let width = width.unwrap_or(0.0);
        self.widths.borrow_mut().insert(key, width);
        width
    }

    fn path(&self, data: &'static str) -> Result<ID2D1PathGeometry> {
        if let Some(path) = self.paths.borrow().get(&data.as_ptr()) {
            return Ok(path.clone());
        }
        let path = unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut open = false;
            for step in parse_path(data) {
                match step {
                    Step::Move(to) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(point(to), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                    }
                    Step::Line(to) => sink.AddLine(point(to)),
                    Step::Quad(control, to) => {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: point(control), point2: point(to) })
                    }
                    Step::Cubic(a, b, to) => {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: point(a), point2: point(b), point3: point(to) })
                    }
                    Step::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            path
        };
        self.paths.borrow_mut().insert(data.as_ptr(), path.clone());
        Ok(path)
    }
}

/// Whether the pictures from 2020 and later are here. Windows 10 stops before them.
pub fn has_new_pictures() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let look = || unsafe {
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let (mut fonts, mut at, mut exists) = (None, 0, false.into());
        write.GetSystemFontCollection(&mut fonts, false)?;
        let fonts = fonts.unwrap();
        fonts.FindFamilyName(w!("Segoe UI Emoji"), &mut at, &mut exists)?;
        if !exists.as_bool() {
            return Ok(false);
        }
        // The hand that snaps its fingers.
        fonts.GetFontFamily(at)?.GetFont(0)?.HasCharacter(0x1faf0).map(|has| has.as_bool())
    };
    *HAS.get_or_init(|| look().unwrap_or(false))
}

/// Windows starts a thread for software drawing on every core that it sees, and all of them wake for each small picture.
/// So it sees only one while it starts. Typing then takes about a third of the processor time, and pages draw as fast.
pub fn on_few_cores<T>(start: impl FnOnce() -> T) -> T {
    unsafe {
        let (process, mut usual, mut all) = (GetCurrentProcess(), 0, 0);
        let known = GetProcessAffinityMask(process, &mut usual, &mut all).is_ok() && usual != 0;
        if known {
            let _ = SetProcessAffinityMask(process, usual & usual.wrapping_neg());
        }
        let started = start();
        if known {
            let _ = SetProcessAffinityMask(process, usual);
        }
        started
    }
}

/// A window's drawing surface.
pub struct Canvas {
    target: ID2D1RenderTarget,
    solid: ID2D1SolidColorBrush,
    gradients: RefCell<HashMap<*const Stop, ID2D1LinearGradientBrush>>,
    /// Brushes between two colors, which are slow to make.
    blends: RefCell<HashMap<(u32, u32), ID2D1LinearGradientBrush>>,
    /// Pictures of the pages that change places: the number of the change, and whether it is the old page.
    pictures: RefCell<Vec<((u32, bool), ID2D1Bitmap)>>,
    /// Letters that are pictures, and how large they were drawn. Windows needs milliseconds for each.
    stickers: RefCell<Vec<(String, f32, ID2D1Bitmap)>>,
    /// What `kept` drew: the place it is for, what it shows, and the picture.
    kept: RefCell<HashMap<u32, (u64, ID2D1Bitmap)>>,
}

impl Canvas {
    pub fn new(tools: &Tools, window: HWND, dpi: f32) -> Result<Canvas> {
        unsafe {
            let mut client = RECT::default();
            GetClientRect(window, &mut client)?;
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                // The window is small and mostly still. Software drawing starts faster and needs far less memory
                // than a graphics driver, and moving pages are drawn from pictures.
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let window = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: window,
                pixelSize: D2D_SIZE_U { width: client.right as u32, height: client.bottom as u32 },
                presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS,
            };
            on_few_cores(|| Canvas::on(tools.factory.CreateHwndRenderTarget(&properties, &window)?.cast()?))
        }
    }

    /// Follows the window to a new size and keeps what was made. Its pictures stay a little blurred until `renew`.
    pub fn resize(&self, width: u32, height: u32, dpi: f32) -> bool {
        unsafe {
            self.target.SetDpi(dpi, dpi);
            self.target.cast::<ID2D1HwndRenderTarget>().and_then(|target| target.Resize(&D2D_SIZE_U { width, height })).is_ok()
        }
    }

    /// Pictures are drawn again, for a new size.
    pub fn renew(&self) {
        self.stickers.borrow_mut().clear();
        self.kept.borrow_mut().clear();
    }

    /// Draws into a picture in memory, which the target is bound to first. One unit is one pixel.
    pub fn for_picture(tools: &Tools) -> Result<(ID2D1DCRenderTarget, Canvas)> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = unsafe { tools.factory.CreateDCRenderTarget(&properties)? };
        let canvas = Canvas::on(target.cast()?)?;
        Ok((target, canvas))
    }

    fn on(target: ID2D1RenderTarget) -> Result<Canvas> {
        let solid = unsafe { target.CreateSolidColorBrush(&color(0), None)? };
        Ok(Canvas { target, solid, gradients: RefCell::default(), blends: RefCell::default(), pictures: RefCell::default(), stickers: RefCell::default(), kept: RefCell::default() })
    }

    /// Draws only inside `area`, with the origin `top` below the surface's edge. A glass surface starts out clear.
    /// Returns false when the surface was lost and must be created again.
    pub fn paint(&self, tools: &Tools, area: Rect, top: f32, glass: bool, draw: impl FnOnce(&Pen)) -> bool {
        unsafe {
            self.target.BeginDraw();
            let pen = Pen { canvas: self, tools, target: self.target.clone(), origin: Cell::new((0.0, top, 1.0)) };
            pen.place(0.0, 0.0, 1.0);
            // Colored text edges need a solid page behind them.
            self.target.SetTextAntialiasMode(if glass { D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE } else { D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE });
            self.target.PushAxisAlignedClip(&area.d2d(), D2D1_ANTIALIAS_MODE_ALIASED);
            self.target.Clear(None);
            draw(&pen);
            self.target.PopAxisAlignedClip();
            !matches!(self.target.EndDraw(None, None), Err(error) if error.code() == D2DERR_RECREATE_TARGET)
        }
    }
}

pub struct Pen<'a> {
    canvas: &'a Canvas,
    tools: &'a Tools,
    target: ID2D1RenderTarget,
    /// The place of the origin, and how much larger everything is drawn.
    origin: Cell<(f32, f32, f32)>,
}

impl Pen<'_> {
    fn brush(&self, fill: Fill, area: Rect) -> Option<ID2D1Brush> {
        let (stops, end) = match fill {
            Fill::Color(value) => {
                unsafe { self.canvas.solid.SetColor(&color(value)) };
                return Some(self.canvas.solid.clone().into());
            }
            Fill::Down(stops, lean) => (stops, (area.x + area.w * lean, area.y + area.h)),
            Fill::Across(stops) => (stops, (area.x + area.w, area.y)),
            Fill::Blend(top, bottom) => unsafe {
                let mut blends = self.canvas.blends.borrow_mut();
                if blends.len() > 200 {
                    blends.clear();
                }
                if !blends.contains_key(&(top, bottom)) {
                    let target = &self.canvas.target;
                    let list = [(0.0, top), (1.0, bottom)].map(|(at, value)| D2D1_GRADIENT_STOP { position: at, color: color(value) });
                    let stops = target.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
                    blends.insert((top, bottom), target.CreateLinearGradientBrush(&Default::default(), None, &stops).ok()?);
                }
                let brush = &blends[&(top, bottom)];
                brush.SetStartPoint(point((area.x, area.y)));
                brush.SetEndPoint(point((area.x, area.y + area.h)));
                return Some(brush.clone().into());
            },
        };
        let mut gradients = self.canvas.gradients.borrow_mut();
        if !gradients.contains_key(&stops.as_ptr()) {
            let list: Vec<_> = stops.iter().map(|(at, value)| D2D1_GRADIENT_STOP { position: *at, color: color(*value) }).collect();
            let brush = unsafe {
                let target = &self.canvas.target;
                let stops = target.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
                target.CreateLinearGradientBrush(&Default::default(), None, &stops).ok()?
            };
            gradients.insert(stops.as_ptr(), brush);
        }
        let brush = &gradients[&stops.as_ptr()];
        unsafe {
            brush.SetStartPoint(point((area.x, area.y)));
            brush.SetEndPoint(point(end));
        }
        Some(brush.clone().into())
    }

    pub fn fill(&self, area: Rect, radius: f32, fill: Fill) {
        if let Some(brush) = self.brush(fill, area) {
            unsafe { self.target.FillRoundedRectangle(&area.rounded(radius), &brush) };
        }
    }

    /// Draws a line just inside the edge.
    pub fn outline(&self, area: Rect, radius: f32, value: u32, width: f32) {
        let area = area.inset(width / 2.0, width / 2.0, width / 2.0, width / 2.0);
        if let Some(brush) = self.brush(Fill::Color(value), area) {
            let rounded = area.rounded(radius - width / 2.0);
            unsafe { self.target.DrawRoundedRectangle(&rounded, &brush, width, None) };
        }
    }

    /// The thin light along a raised edge.
    pub fn glint(&self, area: Rect, radius: f32, value: u32) {
        self.clip(rect(area.x, area.y, area.w, radius * 0.6), || self.outline(area, radius, value, 1.0));
    }

    pub fn clip(&self, area: Rect, draw: impl FnOnce()) {
        unsafe {
            self.target.PushAxisAlignedClip(&area.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            draw();
            self.target.PopAxisAlignedClip();
        }
    }

    fn place(&self, x: f32, y: f32, scale: f32) {
        let (left, top, zoom) = self.origin.get();
        let matrix = Matrix3x2 { M11: scale * zoom, M12: 0.0, M21: 0.0, M22: scale * zoom, M31: left + x * zoom, M32: top + y * zoom };
        unsafe { self.target.SetTransform(&matrix) };
    }

    fn placed(&self, (x, y): (f32, f32), scale: f32, draw: impl FnOnce()) {
        self.place(x, y, scale);
        draw();
        self.place(0.0, 0.0, 1.0);
    }

    /// Moves everything that `draw` draws.
    pub fn shifted(&self, x: f32, y: f32, draw: impl FnOnce()) {
        self.zoomed(x, y, 1.0, draw);
    }

    /// Moves everything that `draw` draws, and makes it larger or smaller.
    pub fn zoomed(&self, x: f32, y: f32, scale: f32, draw: impl FnOnce()) {
        let (left, top, zoom) = self.origin.get();
        self.origin.set((left + x * zoom, top + y * zoom, zoom * scale));
        self.place(0.0, 0.0, 1.0);
        draw();
        self.origin.set((left, top, zoom));
        self.place(0.0, 0.0, 1.0);
    }

    /// Draws a whole page moved, and at a share of full strength. The first call for a `key` takes a picture
    /// and the next ones reuse it. `back` is the color behind a solid page.
    pub fn picture(&self, key: (u32, bool), back: Option<u32>, strength: f32, by: (f32, f32), draw: impl FnOnce(&Pen)) {
        let mut pictures = self.canvas.pictures.borrow_mut();
        unsafe {
            if !pictures.iter().any(|(taken, _)| *taken == key) {
                pictures.retain(|(taken, _)| taken.0 == key.0);
                let options = D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE;
                let Ok(target) = self.canvas.target.CreateCompatibleRenderTarget(None, None, None, options) else { return };
                target.BeginDraw();
                target.Clear(back.map(color).as_ref().map(|color| color as _));
                target.SetTextAntialiasMode(self.target.GetTextAntialiasMode());
                if let Ok(target) = target.cast() {
                    let pen = Pen { canvas: self.canvas, tools: self.tools, target, origin: self.origin.clone() };
                    pen.place(0.0, 0.0, 1.0);
                    draw(&pen);
                }
                let Ok(bitmap) = target.EndDraw(None, None).and_then(|_| target.GetBitmap()) else { return };
                pictures.push((key, bitmap));
            }
            if let Some((_, bitmap)) = pictures.iter().find(|(taken, _)| *taken == key) {
                let (size, origin) = (bitmap.GetSize(), self.origin.get());
                let area = rect(by.0 - origin.0, by.1 - origin.1, size.width, size.height).d2d();
                self.target.DrawBitmap(bitmap, Some(&area), strength, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    /// Draws `area` once for each `key`, and from a picture until the key changes. `place` is a number of its own.
    pub fn kept(&self, place: u32, key: u64, area: Rect, draw: impl FnOnce(&Pen)) {
        let (left, top, zoom) = self.origin.get();
        let known = self.canvas.kept.borrow().get(&place).filter(|(taken, _)| *taken == key).map(|(_, bitmap)| bitmap.clone());
        let take = || unsafe {
            let size = D2D_SIZE_F { width: area.w, height: area.h };
            let target = self.canvas.target.CreateCompatibleRenderTarget(Some(&size), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
            target.BeginDraw();
            target.Clear(None);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let pen = Pen { canvas: self.canvas, tools: self.tools, target: target.cast()?, origin: Cell::new((-area.x, -area.y, 1.0)) };
            pen.place(0.0, 0.0, 1.0);
            draw(&pen);
            target.EndDraw(None, None)?;
            target.GetBitmap()
        };
        let Some(bitmap) = known.or_else(|| take().ok()) else { return };
        unsafe {
            let (mut across, mut down) = (0.0, 0.0);
            self.target.GetDpi(&mut across, &mut down);
            // On whole pixels it stays sharp.
            let whole = |start: f32, at: f32| (((start + at * zoom) * across / 96.0).round() * 96.0 / across - start) / zoom;
            let size = bitmap.GetSize();
            let area = rect(whole(left, area.x), whole(top, area.y), size.width, size.height);
            self.target.DrawBitmap(&bitmap, Some(&area.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
        self.canvas.kept.borrow_mut().insert(place, (key, bitmap));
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
        let everything = D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX };
        let layer = D2D1_LAYER_PARAMETERS {
            contentBounds: everything,
            maskTransform: Matrix3x2::identity(),
            opacity: strength,
            // Text keeps its colored edges when the page behind it is solid.
            layerOptions: match unsafe { self.target.GetTextAntialiasMode() } {
                D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE => D2D1_LAYER_OPTIONS_INITIALIZE_FOR_CLEARTYPE,
                _ => D2D1_LAYER_OPTIONS_NONE,
            },
            ..Default::default()
        };
        unsafe {
            self.target.PushLayer(&layer, None);
            draw();
            self.target.PopLayer();
        }
    }

    /// Fills an SVG path. Gradients span `size`.
    pub fn path(&self, data: &'static str, at: (f32, f32), size: (f32, f32), fill: Fill) {
        if let (Ok(path), Some(brush)) = (self.tools.path(data), self.brush(fill, rect(0.0, 0.0, size.0, size.1))) {
            self.placed(at, 1.0, || unsafe { self.target.FillGeometry(&path, &brush, None) });
        }
    }

    pub fn line(&self, data: &'static str, at: (f32, f32), scale: f32, value: u32, width: f32) {
        if let (Ok(path), Some(brush)) = (self.tools.path(data), self.brush(Fill::Color(value), rect(0.0, 0.0, 1.0, 1.0))) {
            self.placed(at, scale, || unsafe { self.target.DrawGeometry(&path, &brush, width / scale, None) });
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
    /// Draws a letter that is a picture. `area` has to hold all of it.
    fn sticker(&self, text: &str, area: Rect, format: &IDWriteTextFormat, brush: &ID2D1Brush) -> Result<()> {
        let (left, top, zoom) = self.origin.get();
        let mut stickers = self.canvas.stickers.borrow_mut();
        // One that was drawn a little larger will do while it moves.
        let fits = |(drawn, scale, _): &(String, f32, ID2D1Bitmap)| drawn == text && (zoom..=zoom * 1.12).contains(scale);
        unsafe {
            if !stickers.iter().any(fits) {
                let size = D2D_SIZE_F { width: area.w * zoom, height: area.h * zoom };
                let target = self.canvas.target.CreateCompatibleRenderTarget(Some(&size), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)?;
                target.BeginDraw();
                target.Clear(None);
                target.SetTransform(&Matrix3x2 { M11: zoom, M12: 0.0, M21: 0.0, M22: zoom, M31: -area.x * zoom, M32: -area.y * zoom });
                let units: Vec<u16> = text.encode_utf16().collect();
                target.DrawText(&units, format, &area.d2d(), brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
                target.EndDraw(None, None)?;
                if stickers.len() >= 100 {
                    stickers.clear();
                }
                stickers.push((text.into(), zoom, target.GetBitmap()?));
            }
            // The smallest that fits is the sharpest.
            let best = stickers.iter().filter(|sticker| fits(sticker)).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((_, scale, bitmap)) = best {
                let (mut across, mut down) = (0.0, 0.0);
                self.target.GetDpi(&mut across, &mut down);
                // On whole pixels it stays sharp.
                let whole = |start: f32, at: f32| (((start + at * zoom) * across / 96.0).round() * 96.0 / across - start) / zoom;
                let size = bitmap.GetSize();
                let area = rect(whole(left, area.x), whole(top, area.y), size.width / scale, size.height / scale);
                self.target.DrawBitmap(bitmap, Some(&area.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
        Ok(())
    }

    pub fn text_in(&self, face: Face, text: &str, area: Rect, size: f32, weight: i32, align: Align, value: u32) {
        let units: Vec<u16> = text.encode_utf16().collect();
        if let (Ok(format), Some(brush)) = (self.tools.format(face, size, weight, align), self.brush(Fill::Color(value), area)) {
            if face == Face::Picture {
                let _ = self.sticker(text, area, &format, &brush);
                return;
            }
            let (options, measure) = (D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            unsafe { self.target.DrawText(&units, &format, &area.d2d(), &brush, options, measure) };
        }
    }
}

fn point((x, y): (f32, f32)) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn color(value: u32) -> D2D1_COLOR_F {
    let [r, g, b, a] = value.to_be_bytes().map(|x| x as f32 / 255.0);
    D2D1_COLOR_F { r, g, b, a }
}
