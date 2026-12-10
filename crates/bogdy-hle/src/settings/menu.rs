//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `bogdy_gpu::overlay`.

use std::time::{Duration, Instant};

use bogdy_game::settings::{Page, Target, When};
use bogdy_gpu::overlay::{self, Band, Chrome, Panel, Row, Sidebar, Span, Tone};

use super::{Pick, QUEUED, State, file, save, state};
use crate::modules::gameinput::mouse;

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// Not the menu's: F7 switches the `first_person` option, menu open or not.
pub const FIRST_PERSON: u32 = 0x200;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

/// The panel's columns: the sidebar's, then the options' ([`CONTENT`]).
const COLUMNS: u16 = SIDEBAR + CONTENT;
const SIDEBAR: u16 = 18;
/// The options' columns, beside the sidebar (the label, value and when
/// columns below are counted from its start).
const CONTENT: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// Waiting for the key of a control: whether everything has been let go
    /// since it was asked for.
    capture: Option<bool>,
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default).
    edit: Option<usize>,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line for the next panel (a refused change).
    note: Option<String>,
}

const PAGES: [Page; 3] = [Page::Picture, Page::Untested, Page::Controls];
/// After the settings' pages: the keyboard and mouse keys (`controls.ini`,
/// `super::keys`).
const KEYS_PAGE: usize = PAGES.len();
const PAGE_COUNT: usize = PAGES.len() + 1;

/// The options of page `page`, by index into the state's.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    (0..s.opts.len())
        .filter(|&i| PAGES.get(page) == Some(&s.opts[i].def.page))
        .collect()
}

/// Where `pick` stands in an option's picks: the default first.
fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Whether the menu is shown (the map's mouse stays out of the way while it is).
pub fn is_open() -> bool {
    #[cfg(test)]
    if TEST_OPEN.get() {
        return true;
    }
    state().as_ref().is_some_and(|s| s.menu.open)
}

#[cfg(test)]
thread_local! {
    static TEST_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Lets a test of the window messages stand behind an open menu.
#[cfg(test)]
pub fn set_menu_open_for_test(open: bool) {
    TEST_OPEN.set(open);
}

/// [`is_open`] without taking the settings' lock: a mirror of the flag,
/// set wherever the menu opens or closes. Read by the program's export
/// `bogdy_engine_menu_open` (Bogdy Menu asks it from its own thread).
static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the menu is shown, read without a lock ([`OPEN`]).
pub fn is_open_relaxed() -> bool {
    OPEN.load(std::sync::atomic::Ordering::Acquire)
}

/// The menu's share of a poll of the input: `held`, the actions held now,
/// and whether anything at all is pressed. True if the title is to get no
/// input from this poll.
pub fn input(held: u32, anything: bool, keys: &[u8]) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if let Some(armed) = s.menu.capture {
        capture(s, armed, held, anything, keys);
        return true;
    }
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        // Its choices are off, on.
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            OPEN.store(true, std::sync::atomic::Ordering::Release);
            s.menu.swallow = false;
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    }
    true
}

fn close(s: &mut State) {
    s.menu.open = false;
    OPEN.store(false, std::sync::atomic::Ordering::Release);
    s.menu.edit = None;
    s.menu.repeat = None;
    s.menu.note = None;
    if s.menu.capture.take().is_some() {
        mouse::set_capturing_rebind(false);
    }
    s.menu.swallow = true;
    overlay::hide();
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == KEYS_PAGE {
        act_on_keys(s, act);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let n = s.opts[o].def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            change(s, o, pick(e));
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 && s.opts[o].def.target == Target::PadReset {
        reset_pads(s);
        s.menu.note = Some(bogdy_core::i18n::text("menu.note.pad_reset").to_owned());
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(bogdy_core::i18n::format("menu.note.fixed_by_env", &[&var]));
            }
            None => s.menu.edit = Some(index(s.opts[o].wanted)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    keep_in_view(s);
}

/// The cursor's row stays in view.
fn keep_in_view(s: &mut State) {
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// The keys page's rows before the controls: the layout, keyboard driving
/// and the reset.
const KEY_HEAD: usize = 3;
const KEY_ROWS: usize = KEY_HEAD + mouse::CONTROLS.len();

/// What a poll means while the menu waits for a control's key.
#[derive(Debug, PartialEq, Eq)]
enum Capture {
    Wait(bool),
    Cancel,
    Clear,
    Bind(u8),
}

/// `armed` is false until everything (the Enter or the A that asked) has been
/// let go. Escape, F1 or a pad's B cancel, Delete unbinds.
fn capture_step(armed: bool, held: u32, anything: bool, keys: &[u8], mouse_vk: Option<u8>) -> Capture {
    if !armed {
        return Capture::Wait(!anything && mouse_vk.is_none());
    }
    match mouse_vk.or_else(|| keys.first().copied()) {
        Some(0x1B | 0x70) => Capture::Cancel,
        Some(0x2E) => Capture::Clear,
        Some(vk) => Capture::Bind(vk),
        None if held & BACK != 0 => Capture::Cancel,
        None => Capture::Wait(true),
    }
}

fn capture(s: &mut State, armed: bool, held: u32, anything: bool, keys: &[u8]) {
    let row = s.menu.cursor[KEYS_PAGE];
    let Some(meta) = row.checked_sub(KEY_HEAD).and_then(|i| mouse::CONTROLS.get(i)) else {
        s.menu.capture = None;
        return;
    };
    let done = match capture_step(armed, held, anything, keys, mouse::take_rebind_mouse_vk()) {
        Capture::Wait(armed) => {
            s.menu.capture = Some(armed);
            return;
        }
        Capture::Cancel => Ok(None),
        Capture::Clear => mouse::clear_control(meta.key).map(|_| Some(format!("{}: unbound", meta.label))),
        Capture::Bind(vk) => mouse::rebind_control(meta.key, vk).map(|(name, _)| {
            let also: Vec<&str> = mouse::CONTROLS
                .iter()
                .filter(|m| m.key != meta.key && mouse::format_binding(m.key).split(", ").any(|k| k == name))
                .map(|m| m.label)
                .collect();
            let mut line = format!("{}: {name}", meta.label);
            if !also.is_empty() {
                line.push_str(&format!(" (also: {})", also.join(", ")));
            }
            Some(line)
        }),
    };
    s.menu.capture = None;
    mouse::set_capturing_rebind(false);
    s.menu.note = done.unwrap_or_else(|e| Some(format!("controls.ini not saved: {e}")));
    show(s);
}

fn act_on_keys(s: &mut State, act: u32) {
    let at = s.menu.cursor[KEYS_PAGE];
    s.menu.note = None;
    if act & UP != 0 {
        s.menu.cursor[KEYS_PAGE] = (at + KEY_ROWS - 1) % KEY_ROWS;
    } else if act & DOWN != 0 {
        s.menu.cursor[KEYS_PAGE] = (at + 1) % KEY_ROWS;
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = KEYS_PAGE - 1;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = 0;
    } else if act & CONFIRM != 0 {
        let saved = match at {
            0 => mouse::set_profile(if mouse::profile() == mouse::Profile::Classic {
                mouse::Profile::Modern
            } else {
                mouse::Profile::Classic
            }),
            1 => mouse::set_keyboard_driving(!mouse::keyboard_driving_wanted()),
            2 => mouse::reset_defaults(),
            _ => {
                mouse::set_capturing_rebind(true);
                s.menu.capture = Some(false);
                return;
            }
        };
        if let Err(e) = saved {
            s.menu.note = Some(format!("controls.ini not saved: {e}"));
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    keep_in_view(s);
}

/// Label, value and description of row `i` of the keys page.
fn key_row(i: usize) -> (&'static str, String, &'static str) {
    match i {
        0 => (
            "Layout",
            mouse::profile().label().to_owned(),
            "Enter switches between Classic PC and Modern PC. Replaces every key below.",
        ),
        1 => (
            "Keyboard driving",
            if mouse::keyboard_driving_wanted() { "on" } else { "off" }.to_owned(),
            "At the wheel W / S are gas / brake, Shift / Ctrl lean.",
        ),
        2 => (
            "Reset keys",
            "Enter".to_owned(),
            "Classic PC keys, sensitivity 1, nothing inverted, vehicle camera auto-center back to the launcher's choice (else on).",
        ),
        _ => mouse::CONTROLS
            .get(i - KEY_HEAD)
            .map_or(("", String::new(), ""), |m| (m.label, mouse::format_binding(m.key), m.about)),
    }
}

/// The keys page, row for row like [`panel`]'s others.
fn keys_panel(s: &State, mut rows: Vec<Row>, page_names: &[&str]) -> Panel {
    let at = s.menu.cursor[KEYS_PAGE];
    let top = s.menu.top[KEYS_PAGE];
    let count = format!("{} / {KEY_ROWS}", at + 1);
    let count_at = CONTENT.saturating_sub(bogdy_core::i18n::display_width(&count) as u16 + 1);
    rows.push(row(
        Band::Plain,
        vec![span(1, page_names[KEYS_PAGE], Tone::Caps), span(count_at, count, Tone::Dim)],
    ));
    rows.push(row(Band::Plain, vec![span(1, "Saved to controls.ini, takes effect at once.", Tone::Dim)]));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let i = top + slot;
        if i >= KEY_ROWS {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        }
        let (label, mut value, _) = key_row(i);
        let selected = i == at;
        if selected && s.menu.capture.is_some() {
            value = "< press a key >".to_owned();
        }
        let tone = if selected { Tone::Heading } else { Tone::Text };
        rows.push(row(
            if selected { Band::Selected } else { Band::Plain },
            vec![span(LABEL_AT, label, tone), span(VALUE_AT, value, Tone::Value)],
        ));
    }
    rows.push(rule());
    let mut about = wrap(key_row(at).2, (CONTENT - 2) as usize);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let effect = ["Enter: change. Then press a key or mouse button.", "Delete unbinds, Escape cancels."];
    for line in effect {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Now)]));
    }
    rows.push(row(Band::Plain, vec![span(1, s.menu.note.clone().unwrap_or_default(), Tone::Later)]));
    rows.push(row(Band::Footer, vec![span(1, bogdy_core::i18n::text("menu.hints.browse"), Tone::Dim)]));
    Panel {
        columns: COLUMNS,
        rows,
        chrome: Chrome::Menu,
        sidebar: Some(Sidebar {
            columns: SIDEBAR,
            items: page_names.iter().map(|n| (*n).to_owned()).collect(),
            active: KEYS_PAGE,
        }),
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    opt.wanted = to;
    let text = to.map_or("default", |i| def.choices[i].text);
    s.file.set(def.key, text, def.page);
    let saved = match save(&s.path, &s.file.text()) {
        Ok(()) => format!("written to {}", s.path.display()),
        Err(e) => format!("not written to {} ({e})", s.path.display()),
    };
    let opt = &mut s.opts[o];
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
    // A picture mode picked sets its options (each as its own change); its
    // console is the launcher's, at the next start. Custom changes nothing.
    // The switch follows the pick at once (only the status reads it; the
    // launcher reads the file), else the status never shows the console the
    // next start takes.
    if def.target == Target::PictureMode {
        super::ours(def.target, to.map(|i| def.choices[i].value));
    }
    if def.target == Target::PictureMode
        && let Some(mode) = to
    {
        for (o, pick) in super::picture_mode_picks(&s.opts, mode) {
            change(s, o, pick);
        }
    }
    // A ray-tracing preset picked sets the title's ray-tracing options (each
    // its own change, at once) and the host's update rate (`ours`).
    if def.target == Target::RtPreset {
        super::ours(def.target, to.map(|i| def.choices[i].value));
        if let Some(preset) = to {
            for (o, pick) in super::rt_preset_picks(&s.opts, preset) {
                change(s, o, pick);
            }
        }
    }
}

/// Every gamepad button back to its default (itself), in the file and at
/// once; one an environment variable fixes stays as it is.
fn reset_pads(s: &mut State) {
    let pads: Vec<usize> = (0..s.opts.len())
        .filter(|&i| matches!(s.opts[i].def.target, Target::PadButton(_)) && s.opts[i].env.is_none())
        .collect();
    for o in pads {
        change(s, o, None);
    }
}

/// Words / characters of `text` in lines of at most `width` display columns.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut col = 0usize;
    let mut is_first_word = true;
    for word in text.split_whitespace() {
        let word_w = bogdy_core::i18n::display_width(word);
        let need_space = usize::from(!is_first_word && col > 0);
        if col > 0 && col + need_space + word_w <= width {
            let line = lines.last_mut().expect("one line at least");
            if need_space > 0 {
                line.push(' ');
                col += 1;
            }
            line.push_str(word);
            col += word_w;
        } else if word_w <= width {
            if col > 0 {
                lines.push(String::new());
            }
            let line = lines.last_mut().expect("one line at least");
            line.push_str(word);
            col = word_w;
        } else {
            // Long CJK run or unspaced token: break on char boundaries by display width.
            if col > 0 && need_space > 0 {
                let first_cw = word.chars().next().map_or(1, bogdy_core::i18n::char_width);
                if col + 1 + first_cw <= width {
                    lines.last_mut().expect("one line at least").push(' ');
                    col += 1;
                } else {
                    lines.push(String::new());
                    col = 0;
                }
            }
            for ch in word.chars() {
                let cw = bogdy_core::i18n::char_width(ch);
                if col > 0 && col + cw > width {
                    lines.push(String::new());
                    col = 0;
                }
                lines.last_mut().expect("one line at least").push(ch);
                col += cw;
            }
        }
        is_first_word = false;
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => (bogdy_core::i18n::text("menu.when.now"), Tone::Now),
        When::Reset => (bogdy_core::i18n::text("menu.when.reset"), Tone::Now),
        When::Start(_) => (bogdy_core::i18n::text("menu.when.start"), Tone::Later),
    }
}

fn setting_label(def: &bogdy_game::settings::Setting) -> String {
    if let Target::PadButton(n) = def.target {
        let name = super::pad_button_name(bogdy_game::settings::PAD_BUTTON_NAMES[usize::from(n)]);
        return bogdy_core::i18n::format("setting.pad_button.label", &[&name]);
    }
    let key = format!("setting.{}.label", def.key);
    bogdy_core::i18n::lookup(&key).unwrap_or(def.label).to_owned()
}

fn setting_about(def: &bogdy_game::settings::Setting) -> &str {
    let key = match def.target {
        Target::PadButton(_) => "setting.pad_button.about".to_owned(),
        _ => format!("setting.{}.about", def.key),
    };
    bogdy_core::i18n::lookup(&key).unwrap_or(def.about)
}

/// The header band: the VI monogram, the brand, and the menu's name in
/// capitals (`menu.title` is "BY BOGDY 6 PC EDITION · <name>").
fn header() -> Row {
    let title = bogdy_core::i18n::text("menu.title");
    let (brand, name) = match title.split_once('·') {
        Some((brand, name)) => (brand.trim(), name.trim()),
        None => (title, ""),
    };
    let mut spans = vec![span(0, "VI", Tone::Mark), span(4, brand, Tone::Brand)];
    if !name.is_empty() {
        spans.push(span(4 + overlay::columns_of(brand, Tone::Brand) + 3, name, Tone::Caps));
    }
    row(Band::Title, spans)
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &State) {
    overlay::show(panel(s));
}

/// The menu as it stands: a header band, the pages in a sidebar, the page's
/// options beside it, and the key hints in a footer band.
fn panel(s: &State) -> Panel {
    let page = s.menu.page;
    let mut rows = vec![header()];
    let page_names = [
        bogdy_core::i18n::text("menu.page.picture"),
        bogdy_core::i18n::text("menu.page.untested"),
        bogdy_core::i18n::text("menu.page.controls"),
        "Keys & mouse",
    ];
    if page == KEYS_PAGE {
        return keys_panel(s, rows, &page_names);
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let about_page = match PAGES[page] {
        Page::Picture => bogdy_core::i18n::text("menu.page_about.picture"),
        Page::Untested => bogdy_core::i18n::text("menu.page_about.untested"),
        Page::Controls => bogdy_core::i18n::text("menu.page_about.controls"),
    };
    let count = format!("{} / {}", at + 1, list.len());
    let count_at = CONTENT.saturating_sub(bogdy_core::i18n::display_width(&count) as u16 + 1);
    rows.push(row(
        Band::Plain,
        vec![span(1, page_names[page], Tone::Caps), span(count_at, count, Tone::Dim)],
    ));
    rows.push(row(Band::Plain, vec![span(1, about_page, Tone::Dim)]));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, setting_label(opt.def), label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, bogdy_core::i18n::text("menu.when.env"), Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", opt.display_text(pick(e))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, opt.display_text(opt.wanted), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    let mut about = selected.map_or_else(Vec::new, |o| wrap(setting_about(o.def), (CONTENT - 2) as usize));
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                bogdy_core::i18n::format("menu.effect.env", &[&var, text]),
                Tone::Fixed,
                String::new(),
            ),
            _ => {
                let when = o.when(s.live);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    bogdy_core::i18n::format("menu.status.this_run", &[&o.display_text(o.running)])
                } else {
                    super::ours_status(o.def.target)
                };
                (file::when_localized(when), tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (CONTENT - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                bogdy_core::i18n::text("menu.status.no_hooks"),
                Tone::Fixed,
            )],
        );
    }
    let hints = if s.menu.edit.is_some() {
        bogdy_core::i18n::text("menu.hints.edit")
    } else {
        bogdy_core::i18n::text("menu.hints.browse")
    };
    rows.push(row(Band::Footer, vec![span(1, hints, Tone::Dim)]));
    Panel {
        columns: COLUMNS,
        rows,
        chrome: Chrome::Menu,
        sidebar: Some(Sidebar {
            columns: SIDEBAR,
            items: page_names.iter().map(|n| (*n).to_owned()).collect(),
            active: page,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bogdy_game::settings::SETTINGS;
    use bogdy_gpu::overlay::{Band, Chrome, Tone, preview};

    use super::super::{Opt, State, file};
    use super::{CONTENT, Menu, PAGES, VISIBLE, panel};

    fn sample() -> State {
        State {
            path: PathBuf::from("settings-test.ini"),
            file: file::File::parse(""),
            opts: SETTINGS
                .iter()
                .map(|def| Opt { def, wanted: None, running: None, queued: None, title: None, env: None, seed: None })
                .collect(),
            menu: Menu::default(),
            manager: None,
            live: false,
            applied: false,
        }
    }

    #[test]
    fn should_lay_out_header_sidebar_list_and_footer_when_built() {
        let s = sample();
        let p = panel(&s);
        assert_eq!(p.chrome, Chrome::Menu);
        assert_eq!(p.rows.first().map(|r| &r.band), Some(&Band::Title));
        assert_eq!(p.rows.last().map(|r| &r.band), Some(&Band::Footer));
        let side = p.sidebar.as_ref().expect("a sidebar");
        assert_eq!(side.items.len(), PAGES.len() + 1);
        assert_eq!(side.active, 0);
        assert_eq!(p.columns, side.columns + CONTENT);
        // The monogram and the brand head the panel.
        assert_eq!(p.rows[0].spans[0].tone, Tone::Mark);
        assert_eq!(p.rows[0].spans[1].tone, Tone::Brand);
        // One selected row among the visible options.
        let selected = p.rows.iter().filter(|r| r.band == Band::Selected).count();
        assert_eq!(selected, 1);
        assert!(p.rows.iter().filter(|r| matches!(r.band, Band::Plain | Band::Selected)).count() >= VISIBLE);
    }

    #[test]
    fn should_lay_out_the_keys_page_like_the_others() {
        let mut s = sample();
        let rows = panel(&s).rows.len();
        s.menu.page = PAGES.len();
        s.menu.cursor[PAGES.len()] = 3;
        let p = panel(&s);
        assert_eq!(p.rows.len(), rows);
        assert_eq!(p.rows.iter().filter(|r| r.band == Band::Selected).count(), 1);
        assert!(preview::whole(&p, 1280, 720).is_some());
    }

    #[test]
    fn should_fit_720p_1080p_and_4k_when_rastered() {
        let p = panel(&sample());
        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let picture = preview::whole(&p, w, h).unwrap_or_else(|| panic!("menu does not fit {w}x{h}"));
            assert!(picture.width <= w && picture.height <= h);
        }
    }

    /// Writes PNG previews of the menu, the HUD and the loading card on a
    /// stand-in backdrop to `BOGDY_UI_SHOTS` (a folder), in English and
    /// Spanish. Does nothing without it.
    #[test]
    fn should_write_previews_when_asked() {
        let Some(dir) = std::env::var_os("BOGDY_UI_SHOTS").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("shots folder");
        let save = |name: &str, w: u32, h: u32, pictures: &[(&bogdy_gpu::overlay::Picture, u32, u32)]| {
            let mut back = preview::backdrop(w, h);
            for &(p, x, y) in pictures {
                preview::lay(&mut back, w, p, x, y);
            }
            std::fs::write(dir.join(name), preview::png(w, h, &back)).expect("png written");
        };
        for lang in ["en", "es"] {
            bogdy_core::i18n::set_language(Some(lang));
            for (w, h, tag) in [(1920u32, 1080u32, "1080p"), (3840, 2160, "4k")] {
                let mut s = sample();
                // The cursor a few rows down, on the first page.
                s.menu.cursor[0] = 3;
                let menu = preview::whole(&panel(&s), w, h).expect("fits");
                let (mx, my) = ((w - menu.width) / 2, (h - menu.height) / 2);
                save(&format!("f1-menu-{lang}-{tag}.png"), w, h, &[(&menu, mx, my)]);
                s.menu.page = 2;
                s.menu.edit = Some(1);
                let controls = preview::whole(&panel(&s), w, h).expect("fits");
                save(&format!("f1-menu-controls-edit-{lang}-{tag}.png"), w, h, &[(&controls, mx, my)]);
            }
        }
        bogdy_core::i18n::set_language(Some("en"));
    }
}
#[cfg(test)]
mod capture_tests {
    use super::{BACK, CONFIRM, Capture, capture_step};

    #[test]
    fn should_bind_the_next_key_after_the_enter_is_let_go() {
        assert_eq!(capture_step(false, CONFIRM, true, &[0x0D], None), Capture::Wait(false));
        assert_eq!(capture_step(false, 0, false, &[], None), Capture::Wait(true));
        assert_eq!(capture_step(true, 0, false, &[], None), Capture::Wait(true));
        assert_eq!(capture_step(true, CONFIRM, true, &[0x0D], None), Capture::Bind(0x0D));
        assert_eq!(capture_step(true, 0, true, &[b'K'], None), Capture::Bind(b'K'));
        assert_eq!(capture_step(true, 0, false, &[], Some(0x05)), Capture::Bind(0x05));
        assert_eq!(capture_step(true, 0, true, &[0x2E], None), Capture::Clear);
        assert_eq!(capture_step(true, BACK, true, &[0x1B], None), Capture::Cancel);
        assert_eq!(capture_step(true, BACK, true, &[], None), Capture::Cancel);
    }
}
