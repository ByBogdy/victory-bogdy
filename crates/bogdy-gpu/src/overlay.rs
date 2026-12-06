//! Panels of text the layer draws over the frame it presents: the settings
//! menu (`bogdy_hle::settings`) in the middle, the performance panel
//! ([`perf`]) in the top left corner, and the pipelines' progress
//! (`crate::pipeline`) as a card in the middle (while the title is held at
//! its start) or at the middle of the top, each shown and hidden on its own.
//! Drawn on the host side, at the output size, after the title's frame is
//! copied into the swap chain's buffer.
//!
//! A panel is opaque. It is drawn into pixels on the processor once per
//! change of its content, into an upload buffer of its own, and each
//! present while it shows copies that buffer into the back buffer
//! (`CopyTextureRegion`), on either path a picture reaches the swap chain
//! by (`Host::present`, and frame generation's own presents). Its rounded
//! corners are made by copying it in strips that leave the pixels outside
//! the radius out. With none shown, the present reads one flag and nothing
//! else is done; nothing runs on the recording threads.
//!
//! Every colour and metric is in [`theme`].

mod font;
pub mod perf;
pub mod theme;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use theme::{CELL_W, GLYPH_H, Rgb};

/// The colour (and, for a few, the type) of a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
    /// A value as it stands.
    Value,
    /// A value fixed elsewhere (by the environment).
    Fixed,
    /// "Takes effect at once".
    Now,
    /// "Takes effect at the next start".
    Later,
    /// A colour of its own (the performance panel's memory pools).
    Rgb([u8; 3]),
    /// The brand, one and a half times the font's size (each character
    /// takes one and a half columns).
    Brand,
    /// A section's name: capitals at three quarters of the font's size,
    /// each still a whole column wide (tracked out), in gold.
    Caps,
    /// The "VI" monogram: gold, in a hairline box.
    Mark,
}

/// What a row is, which sets its height and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    Plain,
    /// The panel's header band, across the whole panel (beside no
    /// sidebar).
    Title,
    /// The row the cursor is on.
    Selected,
    /// A thin row with a line across.
    Rule,
    /// A bar graph across the row, oldest bar first, the newest against
    /// the right margin: each bar's height (255 the row's) and colour.
    /// Its spans are not drawn.
    Bars(Vec<(u8, Tone)>),
    /// A row of two lines' height whose first span is drawn at twice the
    /// size (each of its characters takes two columns); the other spans
    /// stand on its baseline.
    Head,
    /// A thin bar across the row, `thick` pixels high before scaling, a
    /// pixel below the row's top: a dim track, the parts laid on it from
    /// the left (each's length in 65,535ths of the track, and its colour;
    /// [`theme::GOLD`] is drawn as a gold gradient), and a light mark
    /// across the row's height at `mark` (the same scale). The row is
    /// three pixels higher than the bar. Its spans are not drawn.
    Meter { parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8 },
    /// The panel's footer band, across the whole panel (beside no
    /// sidebar), with a hairline over it.
    Footer,
}

/// Text at a column of the panel's grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub column: u16,
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub band: Band,
    pub spans: Vec<Span>,
}

/// How a panel is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chrome {
    /// The settings menu: roomy, a header and footer band.
    Menu,
    /// A heads-up card: the performance panel, the compact progress.
    Hud,
    /// The centred loading card.
    Card,
}

/// A column of navigation at the panel's left, between its header band
/// and its footer band: the pages, the active one lit.
#[derive(Debug, Clone, PartialEq)]
pub struct Sidebar {
    /// The columns it takes; every other row's spans start after them.
    pub columns: u16,
    pub items: Vec<String>,
    pub active: usize,
}

/// A panel: rows of spans on a grid `columns` characters wide (what is
/// past the edge is cut).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub columns: u16,
    pub rows: Vec<Row>,
    pub chrome: Chrome,
    pub sidebar: Option<Sidebar>,
}

/// A place a panel is drawn at, each with a panel of its own: the middle
/// of the output (the menu's, [`show`]), its top left corner
/// ([`show_in_corner`]), the middle of its top ([`show_at_top`]) and the
/// middle again, under the menu ([`show_centred`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Middle = 0,
    Corner = 1,
    Top = 2,
    Centre = 3,
}

/// The places in the order they are copied: the menu last, over the rest.
const PLACES: [Place; 4] = [Place::Centre, Place::Top, Place::Corner, Place::Middle];

/// A place's panel: whether it shows, and the panel with its number (one
/// more at each show, over all places).
struct Slot {
    shown: AtomicBool,
    panel: Mutex<Option<(u64, Panel)>>,
}

static SLOTS: [Slot; 4] = [const { Slot { shown: AtomicBool::new(false), panel: Mutex::new(None) } }; 4];
/// Whether any panel shows: the one thing the present reads while none does.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Held while a place's flag and [`SHOWN`] change together, so that one
/// place hiding does not clear [`SHOWN`] while the other is being shown.
static CHANGING: Mutex<()> = Mutex::new(());
static NUMBER: AtomicU64 = AtomicU64::new(0);

fn put(place: Place, panel: Panel) {
    let slot = &SLOTS[place as usize];
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *slot.panel.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, panel));
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    slot.shown.store(true, Ordering::Release);
    SHOWN.store(true, Ordering::Release);
}

fn take_away(place: Place) {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    SLOTS[place as usize].shown.store(false, Ordering::Release);
    SHOWN.store(SLOTS.iter().any(|s| s.shown.load(Ordering::Acquire)), Ordering::Release);
}

/// Shows `panel` in the middle from the next present on, in place of the
/// one shown there.
pub fn show(panel: Panel) {
    put(Place::Middle, panel);
}

/// Shows no panel in the middle from the next present on.
pub fn hide() {
    take_away(Place::Middle);
}

/// Shows `panel` in the top left corner from the next present on, in place
/// of the one shown there.
pub(crate) fn show_in_corner(panel: Panel) {
    put(Place::Corner, panel);
}

/// Shows no panel in the corner from the next present on.
pub(crate) fn hide_corner() {
    take_away(Place::Corner);
}

/// Shows `panel` in the middle of the top from the next present on, in
/// place of the one shown there.
pub(crate) fn show_at_top(panel: Panel) {
    put(Place::Top, panel);
}

/// Shows no panel at the top from the next present on.
pub(crate) fn hide_top() {
    take_away(Place::Top);
}

/// Shows `panel` as a card in the middle (under the menu, if it shows)
/// from the next present on, in place of the one shown there.
pub(crate) fn show_centred(panel: Panel) {
    put(Place::Centre, panel);
}

/// Shows no card in the middle from the next present on.
pub(crate) fn hide_centred() {
    take_away(Place::Centre);
}

/// Whether a panel is to be drawn.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire)
}

/// How a panel is drawn: the scale of its pixels, and its spacing before
/// scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// Pixels of the picture for one before scaling; need not be whole.
    scale: f32,
    /// Around the rows, and between the panel's sides and its text.
    margin: u32,
    /// A plain row's height.
    row: u32,
    /// The corners' radius.
    radius: u32,
    chrome: Chrome,
}

impl Look {
    fn of(chrome: Chrome, scale: f32) -> Look {
        use theme::*;
        let (margin, row, radius) = match chrome {
            Chrome::Menu => (MENU_MARGIN, MENU_ROW, MENU_RADIUS),
            Chrome::Hud => (HUD_MARGIN, HUD_ROW, HUD_RADIUS),
            Chrome::Card => (CARD_MARGIN, CARD_ROW, CARD_RADIUS),
        };
        Look { scale, margin, row, radius, chrome }
    }

    /// A length before scaling, in the picture's pixels.
    fn px(&self, v: u32) -> u32 {
        (v as f32 * self.scale).round() as u32
    }
}

/// `a` at `at` = 0 to `b` at `at` = `of`.
fn mix(a: Rgb, b: Rgb, at: u32, of: u32) -> Rgb {
    let (t, n) = (at.min(of.max(1)), of.max(1));
    std::array::from_fn(|i| ((a[i] as u32 * (n - t) + b[i] as u32 * t) / n) as u8)
}

/// A span's look: its colour, its glyphs' size (times the font's), the
/// columns each of its characters advances, and whether it is set in
/// capitals.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Type {
    colour: Rgb,
    size: f32,
    advance: f32,
    caps: bool,
}

fn type_of(tone: Tone) -> Type {
    let plain = |colour| Type { colour, size: 1.0, advance: 1.0, caps: false };
    match tone {
        Tone::Heading => plain(theme::IVORY),
        Tone::Text => plain(theme::TEXT),
        Tone::Dim => plain(theme::DIM),
        Tone::Value => plain(theme::GOLD_LIGHT),
        Tone::Fixed => plain(theme::ROSE),
        Tone::Now => plain(theme::SAGE),
        Tone::Later => plain(theme::AMBER),
        Tone::Rgb(colour) => plain(colour),
        Tone::Brand => Type { colour: theme::IVORY, size: theme::BRAND_SIZE, advance: theme::BRAND_SIZE, caps: false },
        Tone::Caps => Type { colour: theme::GOLD, size: theme::CAPS_SIZE, advance: 1.0, caps: true },
        Tone::Mark => plain(theme::GOLD),
    }
}

/// The columns `text` takes in `tone`, rounded up.
pub fn columns_of(text: &str, tone: Tone) -> u16 {
    (bogdy_core::i18n::display_width(text) as f32 * type_of(tone).advance).ceil() as u16
}

fn row_height(band: &Band, look: &Look) -> u32 {
    match band {
        Band::Title => theme::TITLE_H,
        Band::Footer => theme::FOOTER_H,
        Band::Rule => theme::RULE_H,
        Band::Bars(_) | Band::Head => 2 * look.row,
        Band::Meter { thick, .. } => u32::from(*thick) + 3,
        Band::Plain | Band::Selected => look.row,
    }
}

/// Whether a band spans the whole panel, beside no sidebar.
fn full_width(band: &Band) -> bool {
    matches!(band, Band::Title | Band::Footer)
}

/// Where the first row starts before scaling: a title row against the
/// border, any other a margin below it.
fn top(panel: &Panel, look: &Look) -> u32 {
    if panel.rows.first().is_some_and(|r| r.band == Band::Title) { 1 } else { look.margin }
}

/// Below the last row before scaling: a footer against the border, any
/// other a margin.
fn bottom(panel: &Panel, look: &Look) -> u32 {
    if panel.rows.last().is_some_and(|r| r.band == Band::Footer) { 1 } else { look.margin }
}

/// The panel's size in pixels before scaling.
fn size(panel: &Panel, look: &Look) -> (u32, u32) {
    let width = 2 * look.margin + u32::from(panel.columns) * CELL_W;
    let height =
        top(panel, look) + bottom(panel, look) + panel.rows.iter().map(|r| row_height(&r.band, look)).sum::<u32>();
    (width, height)
}

/// The largest whole scale at which a panel fits the output, from one for
/// each 1080 rows of it; 0 if it does not fit at 1.
fn scale(panel: &Panel, width: u32, height: u32) -> u32 {
    let (w, h) = size(panel, &Look::of(panel.chrome, 1.0));
    let mut s = (height / 1080).max(1);
    while s > 0 && (w * s > width || h * s > height) {
        s -= 1;
    }
    s
}

/// For row `dy` (from the picture's top or bottom edge) of a corner of
/// radius `radius`, how many pixels at the row's ends fall outside the
/// rounded corner: a pixel is inside if its centre is.
fn corner_inset(radius: u32, dy: u32) -> u32 {
    if dy >= radius {
        return 0;
    }
    let r = radius as f32;
    let v = r - (dy as f32 + 0.5);
    let half = (r * r - v * v).max(0.0).sqrt();
    (r - half - 0.5).ceil().max(0.0) as u32
}

/// The boxes (left, top, right, bottom; right and bottom past the end) of a
/// `width` x `height` picture with corners of `radius` that are inside its
/// rounded outline: the corner rows in strips (rows of the same inset
/// together) and the rows between them in one box.
fn strips(width: u32, height: u32, radius: u32) -> Vec<(u32, u32, u32, u32)> {
    let radius = radius.min(width / 2).min(height / 2);
    let mut out = Vec::new();
    if radius == 0 {
        out.push((0, 0, width, height));
        return out;
    }
    let mut runs: Vec<(u32, u32, u32)> = Vec::new(); // (inset, first dy, rows)
    for dy in 0..radius {
        let inset = corner_inset(radius, dy);
        match runs.last_mut() {
            Some(run) if run.0 == inset => run.2 += 1,
            _ => runs.push((inset, dy, 1)),
        }
    }
    for &(inset, dy, rows) in &runs {
        out.push((inset, dy, width - inset, dy + rows));
    }
    if height > 2 * radius {
        out.push((0, radius, width, height - radius));
    }
    for &(inset, dy, rows) in runs.iter().rev() {
        out.push((inset, height - dy - rows, width - inset, height - dy));
    }
    out
}

/// A panel drawn: `width` x `height` pixels, RGB, rows top to bottom; the
/// pixels outside its rounded corners of `radius` are not part of it.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub radius: u32,
    pub pixels: Vec<[u8; 3]>,
}

/// Pixels being drawn on.
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<Rgb>,
}

impl Canvas {
    fn paint(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, colour: &dyn Fn(u32, u32) -> Rgb) {
        let (x0, x1) = (x0.min(self.width), x1.min(self.width));
        for y in y0..y1.min(self.height) {
            let row = (y * self.width) as usize;
            for x in x0..x1 {
                self.pixels[row + x as usize] = colour(x - x0, y - y0);
            }
        }
    }

    fn fill(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, colour: Rgb) {
        self.paint(x0, y0, x1, y1, &|_, _| colour);
    }

    /// Lays `colour` over the pixel at (x, y) by `cover` (0 to 1).
    fn blend(&mut self, x: u32, y: u32, colour: Rgb, cover: f32) {
        if x >= self.width || y >= self.height || cover <= 0.0 {
            return;
        }
        let at = (y * self.width + x) as usize;
        let under = self.pixels[at];
        self.pixels[at] = std::array::from_fn(|n| {
            (f32::from(under[n]) + (f32::from(colour[n]) - f32::from(under[n])) * cover.min(1.0)).round() as u8
        });
    }

    /// A 1px-thick box outline (picture pixels).
    fn outline(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, one: u32, colour: Rgb) {
        self.fill(x0, y0, x1, y0 + one, colour);
        self.fill(x0, y1.saturating_sub(one), x1, y1, colour);
        self.fill(x0, y0, x0 + one, y1, colour);
        self.fill(x1.saturating_sub(one), y0, x1, y1, colour);
    }
}

/// Text to draw: where (before scaling) it starts and its top, the right
/// edge it is cut at, its type and the text.
struct Text<'a> {
    left: f32,
    top: f32,
    limit: f32,
    kind: Type,
    text: &'a str,
}

/// Draws `t` on `canvas` at `look`'s scale. A glyph's pixels are laid over
/// the picture by how much of each of the picture's they cover, so text
/// keeps its shape at a scale or size that is not whole; at a whole one
/// every pixel is covered wholly or not at all.
fn draw_text(canvas: &mut Canvas, look: &Look, t: &Text, is_zh_tw: bool) {
    let upper;
    let text = if t.kind.caps {
        upper = t.text.to_uppercase();
        upper.as_str()
    } else {
        t.text
    };
    let mut x = t.left;
    let k = look.scale * t.kind.size;
    for c in text.chars() {
        let cw = bogdy_core::i18n::char_width(c) as f32 * t.kind.advance * CELL_W as f32;
        if x + cw > t.limit + 0.01 {
            break;
        }
        if c != ' ' {
            if c.is_ascii() {
                let glyph = font::glyph(c);
                // In the middle of its cell.
                let inset = (cw - theme::GLYPH_W as f32 * t.kind.size) / 2.0;
                let (ox, oy) = (((x + inset) * look.scale).round(), (t.top * look.scale).round());
                let (gw, gh) = (glyph[0].len() as f32, glyph.len() as f32);
                let (x0, y0) = (ox as u32, oy as u32);
                let (x1, y1) = ((ox + gw * k).ceil() as u32, (oy + gh * k).ceil() as u32);
                for py in y0..y1.min(canvas.height) {
                    let (v0, v1) = (((py as f32 - oy) / k).max(0.0), ((py as f32 + 1.0 - oy) / k).min(gh));
                    for px in x0..x1.min(canvas.width) {
                        let (u0, u1) = (((px as f32 - ox) / k).max(0.0), ((px as f32 + 1.0 - ox) / k).min(gw));
                        let mut cover = 0.0f32;
                        for gy in (v0 as usize)..(v1.ceil() as usize).min(glyph.len()) {
                            let tall = v1.min(gy as f32 + 1.0) - v0.max(gy as f32);
                            if tall <= 0.0 {
                                continue;
                            }
                            for gx in (u0 as usize)..(u1.ceil() as usize).min(glyph[gy].len()) {
                                if glyph[gy][gx] {
                                    cover += tall * (u1.min(gx as f32 + 1.0) - u0.max(gx as f32)).max(0.0);
                                }
                            }
                        }
                        canvas.blend(px, py, t.kind.colour, cover * k * k);
                    }
                }
            } else {
                let (x0, y0) = ((x * look.scale).round() as u32, (t.top * look.scale).round() as u32);
                let cell_w = (cw * look.scale).round().max(1.0) as u32;
                let cell_h = (GLYPH_H as f32 * k).round().max(1.0) as u32;
                if let Some(mask) = font::rasterize_unicode(c, cell_w, cell_h, is_zh_tw) {
                    for my in 0..cell_h {
                        for mx in 0..cell_w {
                            let alpha = mask[(my * cell_w + mx) as usize];
                            if alpha > 0 {
                                canvas.blend(x0 + mx, y0 + my, t.kind.colour, f32::from(alpha) / 255.0);
                            }
                        }
                    }
                }
            }
        }
        x += cw;
    }
}

/// Draws `panel` as `look` has it. An edge is its place before scaling
/// times the look's scale, rounded to a pixel.
fn raster(panel: &Panel, look: Look) -> Picture {
    let (w, h) = size(panel, &look);
    let px = |v: u32| look.px(v);
    let (width, height) = (px(w).max(1), px(h).max(1));
    let one = px(1).max(1);
    let radius = px(look.radius).min(width / 2).min(height / 2);
    // The ground: a gradient down the panel.
    let mut c = Canvas {
        width,
        height,
        pixels: (0..height)
            .flat_map(|y| std::iter::repeat_n(mix(theme::GROUND_TOP, theme::GROUND_BOTTOM, y, height), width as usize))
            .collect(),
    };
    let ground = |y: u32| mix(theme::GROUND_TOP, theme::GROUND_BOTTOM, y, height);

    // Where the sidebar is, before scaling: its right edge and the first
    // column of text beside it.
    let side_cols = panel.sidebar.as_ref().map_or(0, |s| u32::from(s.columns));
    let text_left = look.margin + side_cols * CELL_W;
    let side_right = (side_cols > 0).then(|| look.margin + (side_cols - 1) * CELL_W);
    // The sidebar runs from under the header to over the footer.
    let rows_top = top(panel, &look);
    let mut y = rows_top;
    let mut side_from = rows_top;
    let mut side_to = h - bottom(panel, &look);
    for row in &panel.rows {
        let rh = row_height(&row.band, &look);
        match row.band {
            Band::Title if y == rows_top => side_from = y + rh,
            Band::Footer => {
                side_to = side_to.min(y);
            }
            _ => {}
        }
        y += rh;
    }

    let mut texts: Vec<Text> = Vec::new();
    // Marks' boxes, drawn after the bands: picture pixels.
    let mut boxes: Vec<(u32, u32, u32, u32)> = Vec::new();

    if let (Some(side), Some(right)) = (&panel.sidebar, side_right) {
        c.fill(0, px(side_from), px(right), px(side_to), theme::SIDEBAR);
        c.fill(px(right), px(side_from), px(right) + one, px(side_to), theme::HAIRLINE);
        let kind = |lit: bool| Type {
            colour: if lit { theme::GOLD_LIGHT } else { theme::DIM },
            size: theme::NAV_SIZE,
            advance: 1.0,
            caps: true,
        };
        for (i, item) in side.items.iter().enumerate() {
            let iy = side_from + theme::NAV_TOP + i as u32 * theme::NAV_ROW;
            if iy + theme::NAV_ROW > side_to {
                break;
            }
            let lit = i == side.active;
            if lit {
                let (x0, x1) = (one, px(right));
                let span = x1.saturating_sub(x0);
                c.paint(x0, px(iy), x1, px(iy + theme::NAV_ROW), &|x, _| mix(theme::LIFT, theme::SIDEBAR, x, span));
                c.fill(
                    x0,
                    px(iy + theme::ACCENT_INSET),
                    x0 + px(theme::ACCENT_BAR).max(one),
                    px(iy + theme::NAV_ROW - theme::ACCENT_INSET),
                    theme::GOLD,
                );
            }
            let kind = kind(lit);
            // Capitals stand on the baseline: their height in the middle.
            let caps_h = theme::BASELINE as f32 * kind.size;
            texts.push(Text {
                left: look.margin as f32,
                top: iy as f32 + (theme::NAV_ROW as f32 - caps_h) / 2.0,
                limit: right as f32 - 4.0,
                kind,
                text: item,
            });
        }
    }

    let mut y = rows_top;
    for row in &panel.rows {
        let rh = row_height(&row.band, &look);
        let (y0, y1) = (px(y), px(y + rh));
        let whole = full_width(&row.band);
        let left = if whole { look.margin } else { text_left };
        let right = w - look.margin;
        match &row.band {
            Band::Title => {
                c.fill(one, y0, width - one, y1, theme::HEADER);
                // A hairline under it, gold at the left fading to the hairline.
                let fade = width * 2 / 5;
                c.paint(one, y1.saturating_sub(one), width - one, y1, &|x, _| mix(theme::GOLD, theme::HAIRLINE, x, fade));
            }
            Band::Footer => {
                c.fill(one, y0, width - one, y1, theme::FOOTER);
                c.fill(one, y0, width - one, y0 + one, theme::HAIRLINE);
            }
            Band::Selected => {
                // Clear of the sidebar's hairline, in the margin before the text.
                let (x0, x1) = (px(left - look.margin / 2 + 4), width - px(look.margin / 2));
                let span = x1.saturating_sub(x0);
                c.paint(x0, y0, x1, y1, &|x, yy| mix(theme::LIFT, ground(y0 + yy), x, span));
                c.fill(
                    x0,
                    px(y + theme::ACCENT_INSET),
                    x0 + px(theme::ACCENT_BAR).max(one),
                    px(y + rh - theme::ACCENT_INSET),
                    theme::GOLD,
                );
            }
            Band::Rule => {
                let line = px(y + rh / 2);
                let (x0, x1) = (px(left), px(right));
                let span = x1.saturating_sub(x0).max(1);
                let edge = span / 6;
                c.paint(x0, line, x1, line + one, &|x, _| {
                    let from_edge = x.min(span - x);
                    mix(ground(line), theme::RULE, from_edge, edge)
                });
            }
            Band::Bars(bars) => {
                // A baseline, and the bars standing on it in slots of three
                // (two of bar, one of gap) before scaling.
                let base = y + rh - 1;
                c.fill(px(left), px(base), px(right), y1, theme::RULE);
                let shown = bars.len().min(((right - left) / 3) as usize);
                let mut x = right - shown as u32 * 3;
                for &(tall, tone_of) in &bars[bars.len() - shown..] {
                    let bar = (u32::from(tall) * (rh - 2) / 255).max(u32::from(tall > 0));
                    c.fill(px(x), px(base - bar), px(x + 2), px(base), type_of(tone_of).colour);
                    x += 3;
                }
                y += rh;
                continue;
            }
            Band::Meter { parts, mark, thick } => {
                let (l, r) = (px(left), px(right));
                let (t, b) = (px(y + 1), px(y + 1 + u32::from(*thick)));
                let b = b.max(t + 1);
                c.fill(l, t, r, b, theme::TRACK);
                let along = |at: u64| l + (at * u64::from(r - l) / u64::from(u16::MAX)) as u32;
                let mut at = 0u64;
                for &(len, colour) in parts {
                    let next = (at + u64::from(len)).min(u64::from(u16::MAX));
                    let (a, z) = (along(at), along(next));
                    if colour == theme::GOLD {
                        // Deep gold to light along the fill, a lighter top
                        // line for a sheen.
                        let span = z.saturating_sub(a).max(1);
                        c.paint(a, t, z, b, &|x, yy| {
                            let base = mix(theme::GOLD_DEEP, theme::GOLD_LIGHT, x, span);
                            if yy < one && b - t > 2 * one { mix(base, theme::IVORY, 1, 3) } else { base }
                        });
                    } else {
                        c.fill(a, t, z, b, colour);
                    }
                    at = next;
                }
                if let Some(mark) = mark {
                    let x = along(u64::from(*mark)).min(r - one);
                    c.fill(x, y0, x + one, y1, theme::IVORY);
                }
                y += rh;
                continue;
            }
            Band::Plain | Band::Head => {}
        }
        // The row's spans share a baseline, set by the largest of them, in
        // the middle of the row.
        let head = row.band == Band::Head;
        let kinds: Vec<Type> = row
            .spans
            .iter()
            .enumerate()
            .map(|(n, s)| {
                let k = type_of(s.tone);
                if head && n == 0 { Type { size: 2.0, advance: 2.0, ..k } } else { k }
            })
            .collect();
        let largest = kinds.iter().map(|k| k.size).fold(1.0f32, f32::max);
        let baseline =
            y as f32 + (rh as f32 - GLYPH_H as f32 * largest) / 2.0 + theme::BASELINE as f32 * largest;
        let limit = (look.margin + u32::from(panel.columns) * CELL_W) as f32;
        let origin = if whole { look.margin } else { text_left };
        for (span, kind) in row.spans.iter().zip(kinds) {
            let x = (origin + u32::from(span.column) * CELL_W) as f32;
            let top = baseline - theme::BASELINE as f32 * kind.size;
            if span.tone == Tone::Mark {
                let wide = columns_of(&span.text, span.tone) as f32 * CELL_W as f32;
                let (bx0, bx1) = (x - 5.0, x + wide + 5.0);
                let (by0, by1) = (top - 6.0, baseline + 6.0);
                boxes.push((
                    (bx0.max(0.0) * look.scale).round() as u32,
                    (by0.max(0.0) * look.scale).round() as u32,
                    (bx1 * look.scale).round() as u32,
                    (by1 * look.scale).round() as u32,
                ));
            }
            texts.push(Text { left: x, top, limit, kind, text: &span.text });
        }
        y += rh;
    }
    for (x0, y0, x1, y1) in boxes {
        c.outline(x0, y0, x1, y1, one, theme::GOLD_DEEP);
    }
    let is_zh_tw = bogdy_core::i18n::language() == "zh-TW";
    for t in &texts {
        draw_text(&mut c, &look, t, is_zh_tw);
    }

    // The frame: a hairline around, following the corners, and a bevel
    // just inside the top.
    let r = radius;
    c.fill(r, one, width - r, 2 * one, theme::BEVEL);
    c.fill(r, 0, width - r, one, theme::HAIRLINE);
    c.fill(r, height - one, width - r, height, theme::HAIRLINE);
    c.fill(0, r, one, height - r, theme::HAIRLINE);
    c.fill(width - one, r, width, height - r, theme::HAIRLINE);
    if r > 0 {
        let rf = r as f32;
        for dy in 0..r {
            for dx in 0..r {
                // From the corner's centre, for the top left corner; the
                // others mirror it.
                let (vx, vy) = (rf - (dx as f32 + 0.5), rf - (dy as f32 + 0.5));
                let d = (vx * vx + vy * vy).sqrt();
                if dx < corner_inset(r, dy) {
                    // Outside: not copied; the ground, for a preview.
                    continue;
                }
                let colour = if d > rf - one as f32 { Some(theme::HAIRLINE) } else { None };
                if let Some(colour) = colour {
                    for (x, yy) in [(dx, dy), (width - 1 - dx, dy), (dx, height - 1 - dy), (width - 1 - dx, height - 1 - dy)] {
                        c.blend(x, yy, colour, 1.0);
                    }
                }
            }
        }
    }
    Picture { width, height, radius, pixels: c.pixels }
}

/// How a back buffer's texel is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Texel {
    Rgba8,
    Bgra8,
    Rgb10a2,
    /// Four half floats; the colours are made linear.
    Rgba16f,
}

impl Texel {
    pub(crate) fn bytes(self) -> usize {
        if self == Texel::Rgba16f { 8 } else { 4 }
    }
}

/// An f32 in [0, 1] as an IEEE half (normal values and zero only).
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

/// Writes `picture` into `to`, rows `pitch` bytes apart, as `texel`s.
/// The colours are display values: stored as they are in the eight- and
/// ten-bit formats (which the title's frame fills with display values),
/// made linear for the float one.
///
/// # Safety
/// `to` must be writable for `pitch * picture.height` bytes, and `pitch`
/// at least `picture.width * texel.bytes()`.
pub(crate) unsafe fn encode(picture: &Picture, texel: Texel, to: *mut u8, pitch: usize) {
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    for y in 0..picture.height as usize {
        let row = &picture.pixels[y * picture.width as usize..(y + 1) * picture.width as usize];
        // SAFETY: inside the caller's rows.
        let out = unsafe { to.add(y * pitch) };
        for (x, &[r, g, b]) in row.iter().enumerate() {
            // SAFETY: as above; `x` is below the width.
            unsafe {
                match texel {
                    Texel::Rgba8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([r, g, b, 255]),
                    Texel::Bgra8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([b, g, r, 255]),
                    Texel::Rgb10a2 => {
                        let ten = |v: u8| u32::from(v) * 1023 / 255;
                        let v = ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30;
                        out.add(4 * x).cast::<u32>().write_unaligned(v);
                    }
                    Texel::Rgba16f => {
                        let v = [half(linear(r)), half(linear(g)), half(linear(b)), half(1.0)];
                        out.add(8 * x).cast::<[u16; 4]>().write_unaligned(v);
                    }
                }
            }
        }
    }
}

/// The panel to draw at `place`: its number, its picture and the look it
/// was drawn with (`look_of` gives it, or none if the panel does not fit),
/// unless it is the one numbered `drawn`. Drawn outside the place's lock,
/// which [`show`] takes.
fn picture(place: Place, drawn: u64, look_of: impl FnOnce(&Panel) -> Option<Look>) -> Option<(u64, Picture, Look)> {
    let (number, panel) = {
        let panel = SLOTS[place as usize].panel.lock().unwrap_or_else(|e| e.into_inner());
        let (number, panel) = panel.as_ref()?;
        if *number == drawn {
            return None;
        }
        (*number, panel.clone())
    };
    let look = look_of(&panel)?;
    Some((number, raster(&panel, look), look))
}

/// Offline previews of panels (tests, screenshots), with no card.
pub mod preview {
    use super::{Look, Panel, Picture, corner_inset, raster, scale};

    /// `panel` drawn as the menu or the loading card would be on an output
    /// of `width` x `height` (a whole scale), or `None` if it does not fit.
    pub fn whole(panel: &Panel, width: u32, height: u32) -> Option<Picture> {
        let s = scale(panel, width, height);
        (s > 0).then(|| raster(panel, Look::of(panel.chrome, s as f32)))
    }

    /// `panel` drawn at `scale` (the HUD's, which need not be whole).
    pub fn at(panel: &Panel, scale: f32) -> Picture {
        raster(panel, Look::of(panel.chrome, scale))
    }

    /// `picture` laid at (x, y) over `backdrop` (`bw` wide), leaving the
    /// pixels outside its rounded corners as the backdrop's, as the copy
    /// does.
    pub fn lay(backdrop: &mut [[u8; 3]], bw: u32, picture: &Picture, x: u32, y: u32) {
        let bh = backdrop.len() as u32 / bw.max(1);
        for py in 0..picture.height {
            let dy = py.min(picture.height - 1 - py);
            let inset = corner_inset(picture.radius, dy);
            for px in inset..picture.width.saturating_sub(inset) {
                let (tx, ty) = (x + px, y + py);
                if tx < bw && ty < bh {
                    backdrop[(ty * bw + tx) as usize] = picture.pixels[(py * picture.width + px) as usize];
                }
            }
        }
    }

    /// RGB pixels as a PNG file (stored, uncompressed deflate).
    pub fn png(width: u32, height: u32, pixels: &[[u8; 3]]) -> Vec<u8> {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = !0u32;
            for &b in data {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
                }
            }
            !crc
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            let crc = crc32(&out[start..]);
            out.extend_from_slice(&crc.to_be_bytes());
        }
        let mut raw = Vec::with_capacity((width as usize * 3 + 1) * height as usize);
        for row in pixels.chunks(width as usize).take(height as usize) {
            raw.push(0);
            raw.extend(row.iter().flatten());
        }
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
        for (i, block) in blocks.iter().enumerate() {
            z.push(u8::from(i + 1 == blocks.len()));
            let len = block.len() as u16;
            z.extend_from_slice(&len.to_le_bytes());
            z.extend_from_slice(&(!len).to_le_bytes());
            z.extend_from_slice(block);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &v in &raw {
            a = (a + u32::from(v)) % 65_521;
            b = (b + a) % 65_521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut head = Vec::new();
        head.extend_from_slice(&width.to_be_bytes());
        head.extend_from_slice(&height.to_be_bytes());
        head.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &head);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    /// A stand-in for the game's frame behind a panel: a dim blue-grey
    /// gradient, as a scene at dusk.
    pub fn backdrop(width: u32, height: u32) -> Vec<[u8; 3]> {
        (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let t = (x + y) as f32 / (width + height) as f32;
                    [(70.0 + 60.0 * t) as u8, (88.0 + 40.0 * t) as u8, (110.0 + 20.0 * (1.0 - t)) as u8]
                })
            })
            .collect()
    }
}

/// `picture` made `fx` as wide and `fy` as high, each pixel the mean of what it covers
/// (iceboerg00/larp-amd 8c1bd53): the window stretches the swap chain's buffer to another
/// shape (a monitor that is not 16:9), and the title's picture is drawn narrower to make up
/// for it (`planes::aspect_viewport`); so is a panel, or the window would stretch it.
fn squeeze(picture: Picture, fx: f32, fy: f32) -> Picture {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let nw = ((w as f32 * fx).round() as usize).clamp(1, w.max(1));
    let nh = ((h as f32 * fy).round() as usize).clamp(1, h.max(1));
    if nw == w && nh == h {
        return picture;
    }
    // Each of `to` taking the mean of the `from` it covers, along one axis.
    fn weights(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
        let step = from as f32 / to as f32;
        (0..to)
            .map(|i| {
                let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
                (a.floor() as usize..(b.ceil() as usize).min(from))
                    .map(|j| (j, ((j + 1) as f32).min(b) - (j as f32).max(a)))
                    .filter(|&(_, wt)| wt > 0.0)
                    .map(|(j, wt)| (j, wt / step))
                    .collect()
            })
            .collect()
    }
    let (wx, wy) = (weights(w, nw), weights(h, nh));
    let mut across = vec![[0f32; 3]; nw * h];
    for y in 0..h {
        for (x, taps) in wx.iter().enumerate() {
            let mut sum = [0f32; 3];
            for &(j, wt) in taps {
                let p = picture.pixels[y * w + j];
                for n in 0..3 {
                    sum[n] += f32::from(p[n]) * wt;
                }
            }
            across[y * nw + x] = sum;
        }
    }
    let mut pixels = vec![[0u8; 3]; nw * nh];
    for (y, taps) in wy.iter().enumerate() {
        for x in 0..nw {
            let mut sum = [0f32; 3];
            for &(j, wt) in taps {
                let p = across[j * nw + x];
                for n in 0..3 {
                    sum[n] += p[n] * wt;
                }
            }
            pixels[y * nw + x] = sum.map(|v| v.round().clamp(0.0, 255.0) as u8);
        }
    }
    let radius = (picture.radius as f32 * fx.min(fy)).round() as u32;
    Picture { width: nw as u32, height: nh as u32, radius, pixels }
}

/// How much narrower (or lower) a panel is drawn on an output `width` x `height`, so that
/// the window's stretch gives it back its shape, in 4096ths: `(4096, 4096)` when the
/// window has the buffer's shape. `BOGDY_PANEL_SQUEEZE=0`: never squeezed (as before).
fn squeeze_of(width: u32, height: u32) -> (u32, u32) {
    if std::env::var("BOGDY_PANEL_SQUEEZE").is_ok_and(|v| v.trim() == "0") {
        return (4096, 4096);
    }
    match crate::planes::aspect_viewport([width, height]) {
        Some(vp) if width > 0 && height > 0 => (
            ((vp.Width / width as f32) * 4096.0).round().clamp(256.0, 4096.0) as u32,
            ((vp.Height / height as f32) * 4096.0).round().clamp(256.0, 4096.0) as u32,
        ),
        _ => (4096, 4096),
    }
}

#[cfg(test)]
#[test]
fn should_squeeze_panel_by_box_filter_and_keep_it_when_factor_is_one() {
    let black_white = vec![[0, 0, 0], [255, 255, 255]].repeat(4);
    let same = squeeze(Picture { width: 4, height: 2, radius: 4, pixels: black_white }, 1.0, 1.0);
    assert_eq!((same.width, same.height, same.radius), (4, 2, 4));
    let half = squeeze(same, 0.5, 1.0);
    assert_eq!((half.width, half.height, half.radius), (2, 2, 2));
    assert!(half.pixels.iter().all(|p| p[0] == 128 || p[0] == 127));
}

pub(crate) use copy::record;

/// The copy of the drawn panel into the back buffer (D3D12).
mod copy {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{Chrome, Look, PLACES, Panel, Place, SLOTS, Texel, encode, picture, scale, size, squeeze, squeeze_of, strips};

    /// A place's drawn panel: an upload buffer laid out as a texture of the
    /// back buffer's format, for one output, and the number of the panel in
    /// it. A changed panel is drawn into a new buffer; the one before lives
    /// on with the lists that copy from it.
    struct Drawn {
        output: (u32, u32, i32, (u32, u32)),
        buffer: Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>,
        number: u64,
        /// How far the picture stands in from the output's edges (the
        /// corner's and the top's panels).
        inset: u32,
        /// The boxes of the picture inside its rounded corners.
        strips: Vec<(u32, u32, u32, u32)>,
    }

    /// Between the corner's panel and the output's edges, before scaling.
    const CORNER_INSET: u32 = 16;

    /// The scale the corner's panel is drawn at: the monitor's scale for
    /// text (its DPI over 96) times how much the picture is stretched into
    /// the window, so that the panel is as large on the screen as the
    /// system's setting asks of text. At 96 DPI it is 3/4: the font's lines
    /// are 18 pixels, a little above the system's own text. In eighths, so
    /// that the panel's edges fall the same from one drawing to the next.
    fn corner_scale(back_height: u32) -> f32 {
        const AT_96_DPI: f32 = 0.75;
        let (dpi, client_height) = crate::host::shown_dpi().unwrap_or((96, back_height));
        let stretch = if client_height > 0 { back_height as f32 / client_height as f32 } else { 1.0 };
        ((dpi as f32 / 96.0 * AT_96_DPI * stretch * 8.0).round() / 8.0).clamp(0.5, 4.0)
    }

    static DRAWN: [Mutex<Option<Drawn>>; 4] = [const { Mutex::new(None) }; 4];

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    /// Records into `list` the copies of the panels shown into `back` (in
    /// the copy-destination state, `width` x `height` of `format`), drawing
    /// a panel first if it changed. Returns the buffers copied from, which
    /// the caller keeps until the list has run; `None` if nothing was
    /// recorded.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        let texel = texel(format)?;
        let buffers: Vec<ID3D12Resource> = PLACES
            .iter()
            .filter(|&&place| SLOTS[place as usize].shown.load(std::sync::atomic::Ordering::Acquire))
            .filter_map(|&place| record_one(host, list, back, format, texel, width, height, place))
            .collect();
        (!buffers.is_empty()).then_some(buffers)
    }

    /// [`record`] for the panel at `place`.
    #[allow(clippy::too_many_arguments)]
    fn record_one(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        texel: Texel,
        width: u32,
        height: u32,
        place: Place,
    ) -> Option<ID3D12Resource> {
        let mut drawn = DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        let sq = squeeze_of(width, height);
        let output = (width, height, format.0, sq);
        if drawn.as_ref().is_some_and(|d| d.output != output) {
            *drawn = None;
        }
        let d = drawn.get_or_insert_with(|| Drawn { output, buffer: None, number: 0, inset: 0, strips: Vec::new() });
        let look_of = |panel: &Panel| match place {
            Place::Middle | Place::Centre => {
                let s = scale(panel, width, height);
                (s > 0).then(|| Look::of(panel.chrome, s as f32))
            }
            Place::Corner | Place::Top => {
                let chrome = if panel.chrome == Chrome::Menu { Chrome::Hud } else { panel.chrome };
                let look = Look::of(chrome, corner_scale(height));
                let (w, h) = size(panel, &look);
                (look.px(w + 2 * CORNER_INSET) <= width && look.px(h + 2 * CORNER_INSET) <= height).then_some(look)
            }
        };
        if let Some((number, picture, look)) = picture(place, d.number, look_of) {
            let picture = squeeze(picture, sq.0 as f32 / 4096.0, sq.1 as f32 / 4096.0);
            let pitch = (picture.width as u64 * texel.bytes() as u64)
                .next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
            let (resource, data) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
            let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: format,
                    Width: picture.width,
                    Height: picture.height,
                    Depth: 1,
                    RowPitch: pitch as u32,
                },
            };
            // SAFETY: the new buffer, mapped, is `pitch` bytes a row for the
            // picture's rows, and nothing reads it yet.
            unsafe { encode(&picture, texel, data, pitch as usize) };
            d.buffer = Some((resource, footprint));
            d.number = number;
            d.inset = if matches!(place, Place::Middle | Place::Centre) { 0 } else { look.px(CORNER_INSET) };
            d.strips = strips(picture.width, picture.height, picture.radius);
        }
        let (buffer, footprint) = d.buffer.as_ref()?;
        let f = footprint.Footprint;
        let inset = d.inset;
        if f.Width + inset > width || f.Height + inset > height {
            return None;
        }
        let (x, y) = match place {
            Place::Middle | Place::Centre => ((width - f.Width) / 2, (height - f.Height) / 2),
            Place::Corner => (inset, inset),
            Place::Top => ((width - f.Width) / 2, inset),
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(back) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        for &(left, top, right, bottom) in &d.strips {
            if right <= left || bottom <= top {
                continue;
            }
            let src = D3D12_BOX { left, top, front: 0, right, bottom, back: 1 };
            // SAFETY: an open list; the back buffer is a copy destination and
            // holds the footprint at (x, y), the box inside the footprint;
            // the caller keeps the buffer until the list has run.
            unsafe { list.CopyTextureRegion(&to, x + left, y + top, 0, &from, Some(&raw const src)) };
        }
        Some(buffer.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(column: u16, text: &str, tone: Tone) -> Span {
        Span { column, text: text.to_owned(), tone }
    }

    fn menu_like() -> Panel {
        let mut rows = vec![Row {
            band: Band::Title,
            spans: vec![span(0, "VI", Tone::Mark), span(4, "BY BOGDY 6 PC EDITION", Tone::Brand), span(26, "Settings", Tone::Caps)],
        }];
        rows.push(Row { band: Band::Plain, spans: vec![span(1, "Picture", Tone::Caps)] });
        rows.push(Row { band: Band::Rule, spans: Vec::new() });
        for i in 0..14 {
            let band = if i == 2 { Band::Selected } else { Band::Plain };
            rows.push(Row { band, spans: vec![span(2, "Option", Tone::Text), span(34, "value", Tone::Value)] });
        }
        rows.push(Row { band: Band::Rule, spans: Vec::new() });
        for _ in 0..5 {
            rows.push(Row { band: Band::Plain, spans: vec![span(1, "About", Tone::Text)] });
        }
        rows.push(Row { band: Band::Footer, spans: vec![span(1, "Up/Down move", Tone::Dim)] });
        Panel {
            columns: 94,
            rows,
            chrome: Chrome::Menu,
            sidebar: Some(Sidebar { columns: 18, items: vec!["Picture".into(), "Untested".into(), "Controls".into()], active: 0 }),
        }
    }

    #[test]
    fn should_round_corners_when_the_row_is_near_the_edge() {
        assert!(corner_inset(10, 0) >= 3);
        assert_eq!(corner_inset(10, 9), 0);
        assert_eq!(corner_inset(10, 10), 0);
        assert_eq!(corner_inset(0, 0), 0);
        for dy in 1..10 {
            assert!(corner_inset(10, dy) <= corner_inset(10, dy - 1));
        }
    }

    #[test]
    fn should_cover_each_inside_pixel_once_when_split_into_strips() {
        for (w, h, r) in [(300, 200, 10), (120, 40, 8), (50, 30, 20), (10, 10, 0)] {
            let mut seen = vec![0u8; (w * h) as usize];
            for (l, t, rr, b) in strips(w, h, r) {
                for y in t..b {
                    for x in l..rr {
                        seen[(y * w + x) as usize] += 1;
                    }
                }
            }
            let r = r.min(w / 2).min(h / 2);
            for y in 0..h {
                let inset = corner_inset(r, y.min(h - 1 - y));
                for x in 0..w {
                    let inside = x >= inset && x < w - inset;
                    assert_eq!(seen[(y * w + x) as usize], u8::from(inside), "{w}x{h} r{r} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn should_fit_the_menu_when_the_output_is_720p_and_scale_it_at_4k() {
        let panel = menu_like();
        assert_eq!(scale(&panel, 1280, 720), 1);
        assert_eq!(scale(&panel, 1920, 1080), 1);
        assert_eq!(scale(&panel, 3840, 2160), 2);
    }

    #[test]
    fn should_draw_sidebar_and_accent_when_rastered() {
        let picture = raster(&menu_like(), Look::of(Chrome::Menu, 1.0));
        let (w, h) = size(&menu_like(), &Look::of(Chrome::Menu, 1.0));
        assert_eq!((picture.width, picture.height), (w, h));
        // Gold is used: the active page's bar and the selected row's.
        assert!(picture.pixels.iter().any(|&p| p == theme::GOLD));
        // The sidebar's ground is there, under the header.
        let at = |x: u32, y: u32| picture.pixels[(y * picture.width + x) as usize];
        assert_eq!(at(10, theme::TITLE_H + 200), theme::SIDEBAR);
    }

    #[test]
    fn should_keep_text_crisp_when_the_scale_is_whole() {
        let panel = Panel {
            columns: 4,
            rows: vec![Row { band: Band::Plain, spans: vec![span(0, "H", Tone::Heading)] }],
            chrome: Chrome::Hud,
            sidebar: None,
        };
        let picture = raster(&panel, Look::of(Chrome::Hud, 2.0));
        // At a whole scale a glyph's pixels are covered wholly: pure ivory.
        let ivory = picture.pixels.iter().filter(|&&p| p == theme::IVORY).count();
        assert!(ivory >= 4 * 20, "{ivory}");
    }

    #[test]
    fn should_write_a_valid_png_signature_and_size() {
        let png = preview::png(3, 2, &[[1, 2, 3]; 6]);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
    }
}
