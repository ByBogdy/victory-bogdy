//! The look of the F1 menu: smooth text (Windows' own fonts through GDI) on a dark panel with
//! one accent. Painted on the CPU when something in it changes and never else; the frame only
//! copies the finished picture while the menu is shown, as before. `None` wherever GDI gives
//! nothing: the menu is then the pixel letters it was.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::core::w;

/// The panel in units of the menu's scale (a 540th of the picture's height, whole pixels).
pub(super) const WIDTH: u32 = 420;
const SIDE: i32 = 16;
const HEADER: i32 = 40;
const ROW: i32 = 15;
const GAP: i32 = 7;
const FOOTER: i32 = 70;

/// Row at a point in the graphical menu, in unscaled panel coordinates.
pub(super) fn row_at(y: i32, settings: usize, rows: usize) -> Option<usize> {
    let mut top = HEADER;
    for row in 0..rows {
        if row == settings {
            top += GAP;
        }
        if y >= top && y < top + ROW {
            return Some(row);
        }
        top += ROW;
    }
    None
}

/// The panel's height for so many settings and actions.
pub(super) const fn height(rows: usize) -> u32 {
    (HEADER + ROW * rows as i32 + 2 * GAP + FOOTER) as u32
}

type Rgb = [u8; 3];
const TOP: Rgb = [22, 18, 36];
const BOTTOM: Rgb = [11, 10, 18];
const PICKED: Rgb = [52, 34, 70];
const LINE: Rgb = [48, 42, 66];
const PINK: Rgb = [255, 78, 138];
const ORANGE: Rgb = [255, 160, 72];
const WHITE: Rgb = [244, 242, 250];
const SOFT: Rgb = [172, 166, 192];
const DIM: Rgb = [122, 116, 144];
const GREEN: Rgb = [104, 222, 160];

/// A line of the menu.
pub(super) struct Row {
    pub(super) label: String,
    /// The value shown (a setting) or none (an action).
    pub(super) value: Option<String>,
    pub(super) changed: bool,
    pub(super) live: bool,
    pub(super) picked: bool,
}

/// What is shown.
pub(super) struct Page {
    pub(super) rows: Vec<Row>,
    /// How many of `rows` are settings; the actions follow after a gap.
    pub(super) settings: usize,
    pub(super) about: [&'static str; 3],
    pub(super) note: String,
    pub(super) link: &'static str,
}

fn mix(a: Rgb, b: Rgb, at: i32, of: i32) -> Rgb {
    let of = of.max(1);
    std::array::from_fn(|i| {
        ((i32::from(a[i]) * (of - at) + i32::from(b[i]) * at) / of).clamp(0, 255) as u8
    })
}

/// A picture GDI writes text into.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    size: (i32, i32),
}

impl Canvas {
    fn new(width: i32, height: i32) -> Option<Canvas> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // (Top row first.)
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: plain GDI objects of our own; freed in `drop`, or here.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(dc);
                return None;
            };
            let before = SelectObject(dc, bitmap.into());
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas {
                dc,
                bitmap,
                before,
                bits: bits.cast(),
                size: (width, height),
            })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the section's pixels, 32 bits each, alive as long as the bitmap; what GDI
        // still holds back is written first.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.size.0 * self.size.1) as usize)
        }
    }

    /// Fills a rectangle; the colour by the pixel's place in it.
    fn fill(&mut self, [x, y, w, h]: [i32; 4], colour: impl Fn(i32, i32) -> Rgb) {
        let (width, height) = self.size;
        let pixels = self.pixels();
        for row in y.max(0)..(y + h).min(height) {
            for column in x.max(0)..(x + w).min(width) {
                let [r, g, b] = colour(column - x, row - y);
                pixels[(row * width + column) as usize] = u32::from_be_bytes([0, r, g, b]);
            }
        }
    }

    fn text(&mut self, font: HFONT, place: [i32; 4], colour: Rgb, right: bool, text: &str) {
        if text.is_empty() {
            return;
        }
        let [x, y, w, h] = place;
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let side = if right { DT_RIGHT } else { DT_LEFT };
        let [r, g, b] = colour;
        // SAFETY: our device context, a live font and buffers that outlive the calls.
        unsafe {
            let before = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, COLORREF(u32::from_le_bytes([r, g, b, 0])));
            DrawTextW(
                self.dc,
                &mut wide,
                &mut rect,
                side | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            SelectObject(self.dc, before);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: our own objects, the bitmap no longer selected.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A font of Windows' own, freed when dropped.
struct Font(HFONT);

impl Font {
    fn new(pixels: i32, weight: i32) -> Font {
        // SAFETY: plain creation; Windows picks its nearest font where the named one is missing.
        Font(unsafe {
            CreateFontW(
                -pixels,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            )
        })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: our own font, selected nowhere.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

/// The panel's pixels, `0x00RRGGBB`, row by row without gaps.
fn painted(page: &Page, scale: u32) -> Option<Vec<u32>> {
    let s = scale as i32;
    let (width, height) = (WIDTH as i32 * s, height(page.rows.len()) as i32 * s);
    let mut c = Canvas::new(width, height)?;
    let fonts = [(16, 700), (9, 600), (9, 400), (8, 400)].map(|(size, w)| Font::new(size * s, w));
    if fonts.iter().any(|f| f.0.is_invalid()) {
        return None;
    }
    let [title, strong, plain, small] = [0, 1, 2, 3].map(|i: usize| fonts[i].0);
    let inner = width - 2 * SIDE * s;
    c.fill([0, 0, width, height], |_, y| mix(TOP, BOTTOM, y, height));
    c.fill([0, 0, width, 2 * s], |x, _| mix(PINK, ORANGE, x, width));
    c.text(
        title,
        [SIDE * s, 5 * s, inner, 21 * s],
        WHITE,
        false,
        "GTA 6 BY BOGDY",
    );
    c.text(
        small,
        [SIDE * s, 24 * s, inner, 11 * s],
        SOFT,
        false,
        "AMD settings",
    );
    let keys = "↑ ↓  pick     ← →  change     Enter  do it     F1  close";
    c.text(small, [SIDE * s, 24 * s, inner, 11 * s], DIM, true, keys);
    c.fill(
        [SIDE * s, (HEADER - 3) * s, inner, (s / 2).max(1)],
        |_, _| LINE,
    );
    let mut y = HEADER * s;
    for (i, row) in page.rows.iter().enumerate() {
        if i == page.settings {
            y += GAP * s;
        }
        if row.picked {
            c.fill([SIDE / 2 * s, y, width - SIDE * s, ROW * s], |x, _| {
                mix(PICKED, BOTTOM, x / 2, width)
            });
            c.fill([SIDE / 2 * s, y, 2 * s, ROW * s], |_, y| {
                mix(PINK, ORANGE, y, ROW * s)
            });
        }
        let font = if row.picked { strong } else { plain };
        let place = [SIDE * s, y, inner, ROW * s];
        let colour = match (row.picked, &row.value) {
            (true, _) => WHITE,
            (false, Some(_)) => SOFT,
            (false, None) => ORANGE,
        };
        c.text(font, place, colour, false, &row.label);
        if let Some(value) = &row.value {
            // (A column of its own for what is marked, so that the values line up.)
            let mark = 44 * s;
            let colour = if row.changed { ORANGE } else { WHITE };
            let shown = if row.picked {
                format!("‹  {value}  ›")
            } else {
                value.clone()
            };
            c.text(
                font,
                [place[0], y, inner - mark, ROW * s],
                colour,
                true,
                &shown,
            );
            let (colour, mark) = match (row.live, row.changed) {
                (true, _) => (GREEN, "live"),
                (false, true) => (ORANGE, "restart"),
                (false, false) => (DIM, ""),
            };
            c.text(small, place, colour, true, mark);
        }
        y += ROW * s;
    }
    y += GAP * s;
    c.fill([SIDE * s, y, inner, (s / 2).max(1)], |_, _| LINE);
    y += 4 * s;
    for line in page.about {
        c.text(small, [SIDE * s, y, inner, 11 * s], SOFT, false, line);
        y += 11 * s;
    }
    c.text(
        strong,
        [SIDE * s, y + 2 * s, inner, 13 * s],
        WHITE,
        false,
        &page.note,
    );
    c.text(
        small,
        [SIDE * s, y + 17 * s, inner, 11 * s],
        DIM,
        false,
        page.link,
    );
    Some(c.pixels().to_vec())
}

/// A half of `v` in 0..=1.
fn half(v: f32) -> [u8; 2] {
    if v < 6.2e-5 {
        return [0, 0];
    }
    let bits = v.to_bits();
    let exponent = (bits >> 23) as i32 - 127 + 15;
    (((exponent as u32) << 10 | (bits >> 13 & 0x3ff)) as u16).to_le_bytes()
}

/// A colour as a pixel of the swap chain's format.
fn pixel(colour: u32, format: DXGI_FORMAT) -> Option<([u8; 8], usize)> {
    let [_, r, g, b] = colour.to_be_bytes();
    let mut out = [0u8; 8];
    let bytes = match format {
        DXGI_FORMAT_R8G8B8A8_UNORM => {
            out[..4].copy_from_slice(&[r, g, b, 0xFF]);
            4
        }
        DXGI_FORMAT_B8G8R8A8_UNORM => {
            out[..4].copy_from_slice(&[b, g, r, 0xFF]);
            4
        }
        DXGI_FORMAT_R10G10B10A2_UNORM => {
            let ten = |v: u8| u32::from(v) * 1023 / 255;
            let all = ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30;
            out[..4].copy_from_slice(&all.to_le_bytes());
            4
        }
        DXGI_FORMAT_R16G16B16A16_FLOAT => {
            for (i, v) in [r, g, b].into_iter().enumerate() {
                let linear = (f32::from(v) / 255.0).powf(2.2);
                out[2 * i..2 * i + 2].copy_from_slice(&half(linear));
            }
            out[6..].copy_from_slice(&[0, 0x3C]);
            8
        }
        _ => return None,
    };
    Some((out, bytes))
}

/// The panel in the swap chain's format, rows `pitch` bytes apart.
pub(super) fn picture(
    page: &Page,
    scale: u32,
    format: DXGI_FORMAT,
    pitch: usize,
) -> Option<Vec<u8>> {
    convert(
        &painted(page, scale)?,
        (WIDTH * scale) as usize,
        format,
        pitch,
    )
}

/// What the numbers panel is painted with, kept from one painting to the next: making the fonts
/// anew each time is most of what it costs.
struct Board {
    size: (u32, u32),
    scale: u32,
    // (Before the fonts: dropped first, it lets go of the one selected.)
    canvas: Canvas,
    fonts: [Font; 2],
    /// The picture without its text.
    ground: Vec<u32>,
}

impl Board {
    fn new(size: (u32, u32), scale: u32) -> Option<Board> {
        let (width, height, s) = (size.0 as i32, size.1 as i32, scale as i32);
        let mut canvas = Canvas::new(width, height)?;
        let fonts = [700, 400].map(|weight| Font::new(8 * s, weight));
        if fonts.iter().any(|f| f.0.is_invalid()) {
            return None;
        }
        canvas.fill([0, 0, width, height], |_, y| mix(TOP, BOTTOM, y, height));
        canvas.fill([0, 0, width, s], |x, _| mix(PINK, ORANGE, x, width));
        let ground = canvas.pixels().to_vec();
        Some(Board {
            size,
            scale,
            canvas,
            fonts,
            ground,
        })
    }
}

thread_local! {
    static BOARD: std::cell::RefCell<Option<Board>> = const { std::cell::RefCell::new(None) };
}

/// The numbers panel (F3) in the menu's look: `lines` in a box of `size` pixels, a line `step`
/// units of `scale` high, the first one standing out and whose it is beside the last.
pub(in crate::host) fn numbers(
    lines: &[String],
    size: (u32, u32),
    scale: u32,
    step: u32,
    format: DXGI_FORMAT,
    pitch: usize,
) -> Option<Vec<u8>> {
    BOARD.with_borrow_mut(|board| {
        if board
            .as_ref()
            .is_none_or(|b| (b.size, b.scale) != (size, scale))
        {
            *board = Board::new(size, scale);
        }
        let b = board.as_mut()?;
        let (s, step, width) = (scale as i32, (step * scale) as i32, size.0 as i32);
        b.canvas.pixels().copy_from_slice(&b.ground);
        let place = |i: usize| [5 * s, 3 * s + i as i32 * step, width - 10 * s, step];
        for (i, line) in lines.iter().enumerate() {
            let (font, colour) = if i == 0 { (0, WHITE) } else { (1, SOFT) };
            b.canvas
                .text(b.fonts[font].0, place(i), colour, false, line);
        }
        let last = place(lines.len().saturating_sub(1));
        b.canvas.text(b.fonts[0].0, last, PINK, true, "BY BOGDY");
        convert(b.canvas.pixels(), width as usize, format, pitch)
    })
}

/// Pixels `0x00RRGGBB` in the swap chain's format, rows `pitch` bytes apart.
fn convert(pixels: &[u32], width: usize, format: DXGI_FORMAT, pitch: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; pitch * (pixels.len() / width)];
    // Neighbours mostly share their colour.
    let mut last = (pixels[0], pixel(pixels[0], format)?);
    for (row, line) in pixels.chunks_exact(width).enumerate() {
        for (x, &colour) in line.iter().enumerate() {
            if colour != last.0 {
                last = (colour, pixel(colour, format)?);
            }
            let (bytes, n) = last.1;
            let at = row * pitch + x * n;
            out[at..at + n].copy_from_slice(&bytes[..n]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        let row = |label: &str, value: Option<&str>, changed, live, picked| Row {
            label: label.into(),
            value: value.map(Into::into),
            changed,
            live,
            picked,
        };
        Page {
            rows: vec![
                row(
                    "PICTURE",
                    Some("SERIES X 1080P + AMD FSR TO 1440P"),
                    false,
                    false,
                    true,
                ),
                row("FRAME GEN (SERIES S + FSR)", Some("2X"), true, false, false),
                row("FPS AT THE TOP", Some("ON"), false, true, false),
                row("SAVE AND RESTART NOW", None, false, false, false),
            ],
            settings: 3,
            about: ["What the line picked does", "", ""],
            note: "SAVED. APPLIES AT THE NEXT START".into(),
            link: "GITHUB.COM/BYBOGDY/VICTORY-BOGDY",
        }
    }

    #[test]
    fn should_fill_the_panel_in_every_format_when_painted() {
        for (format, bytes) in [
            (DXGI_FORMAT_R8G8B8A8_UNORM, 4),
            (DXGI_FORMAT_B8G8R8A8_UNORM, 4),
            (DXGI_FORMAT_R10G10B10A2_UNORM, 4),
            (DXGI_FORMAT_R16G16B16A16_FLOAT, 8),
        ] {
            let pitch = (WIDTH as usize * bytes).next_multiple_of(256);
            let out = picture(&page(), 1, format, pitch).expect("GDI paints");
            assert_eq!(out.len(), pitch * height(4) as usize);
            assert!(out[..bytes].iter().any(|b| *b != 0));
        }
        assert!(picture(&page(), 1, DXGI_FORMAT_R8_UNORM, 512).is_none());
    }

    #[test]
    fn should_know_the_halves_of_black_and_white() {
        assert_eq!(half(0.0), [0, 0]);
        assert_eq!(half(1.0), [0, 0x3C]);
        assert_eq!(half(0.5), [0, 0x38]);
    }
}
