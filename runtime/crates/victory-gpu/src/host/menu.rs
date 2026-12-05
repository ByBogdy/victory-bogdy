//! The F1 settings menu of this AMD build (GTA 6 BY BOGDY). F1 shows and
//! hides it while our window has the focus; Up/Down pick a setting,
//! Left/Right change it, Enter runs the line picked (save and restart, save
//! for the next start, reset, close), Esc closes. While it is shown the title
//! sees no keyboard (`crate::SETTINGS_MENU_OPEN`, read by the input module); a
//! pad still works.
//!
//! The settings are read once at start, so a change is saved at once (as well as by the save
//! lines) to the file `VICTORY_MENU_FILE` names (`scripts\PLAY_AMD.ps1` sets it to
//! `%LOCALAPPDATA%\VIctoryBogdy\amd-settings.txt`, and applies the allowed keys of it at every
//! start) and takes effect at the next start; "SAVE AND RESTART" closes the game as its window's
//! close does (the title ends and keeps its saves) and has the launcher start again
//! (`VICTORY_MENU_PLAY`, with `VICTORY_MENU_ARGS`) once this process has ended. The
//! `VICTORY_MENU_...` settings are the launcher's own choices (picture and AMD FSR, frame
//! generation), which it turns into its switches; the others are the switches themselves.
//!
//! In every build, as the stats panel is. Painted on the CPU when something in it changes
//! ([`look`]; `VICTORY_MENU_PLAIN=1`: white pixel letters on a black box, as before) and
//! copied onto the swap chain's buffer, in the middle of the picture, while it is shown.

pub(super) mod look;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_DOWN, VK_ESCAPE, VK_F1, VK_LBUTTON, VK_LEFT, VK_RBUTTON, VK_RETURN,
    VK_RIGHT, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
};

use super::font::{colours, glyph};
use super::{Host, HostList, transition};

const GLYPH: (u32, u32) = (5, 7);
const CELL: (u32, u32) = (6, 9);
const COLUMNS: u32 = 60;
/// Lines of the box: a title, a help line, a blank, the settings shown, a
/// blank, what the line picked does (`ABOUT`, else blank), a note and the
/// repository's link.
const ROWS: usize = ITEMS.len() + ACTIONS.len();
const MOUSE_CLICK: u16 = u16::MAX;
static MENU_GEOMETRY: Mutex<Option<(u32, u32, u32, bool)>> = Mutex::new(None);
const LINES: u32 = ROWS as u32 + 9;
/// The picture setting, and what is said of it while it is picked.
const PICTURE: &str = "VICTORY_MENU_PICTURE";
const ABOUT_PICTURE: [&str; 3] = [
    "SERIES S + AMD FSR: FASTEST. SERIES X: 2560X1440 BY THE",
    "GAME ITSELF, ITS SCENE AT 1080P (SHARPER) OR AT 1440P",
    "(SHARPEST, MOST GPU). APPLIES AT THE NEXT START.",
];
/// The frame cap, and what is said of it while it is picked.
const FPS_CAP: &str = "VICTORY_FPS_CAP";
const ABOUT_FPS_CAP: [&str; 3] = [
    "THE MOST FRAMES THE GAME RENDERS A SECOND. FRAME GEN 2X",
    "SHOWS TWICE AS MANY. A VALUE YOUR PC HOLDS ALL THE TIME",
    "GIVES AN EVEN PICTURE AND LESS HEAT. CHANGES AT ONCE.",
];
/// The mouse camera, and what is said of it while it is picked.
const MOUSE: &str = "VICTORY_MOUSE_CAPTURE";
const ABOUT_MOUSE: [&str; 3] = [
    "THE MOUSE MOVES THE CAMERA AND STAYS INSIDE THE WINDOW",
    "OF THE GAME. THE CURSOR IS FREE WHILE THIS MENU IS OPEN.",
    "CHANGES AT ONCE, WHEN THE MENU CLOSES.",
];
/// The least light of an unlit room (`ambient_rv`), and what is said of it while it is picked.
const INTERIOR: &str = "VICTORY_AMBIENT_FLOOR";
const ABOUT_INTERIOR: [&str; 3] = [
    "THE LEAST LIGHT OF A ROOM NO LAMP OR SUN LIGHTS, SO IT",
    "IS NOT BLACK. GAME: AS THE GAME DRAWS IT. OUT OF DOORS",
    "NOTHING CHANGES. CHANGES AT ONCE.",
];
/// The restart action, and what is said of it while it is picked.
const RESTART: usize = 0;
const ABOUT_RESTART: [&str; 3] = [
    "SAVES THESE SETTINGS, CLOSES THE GAME AS ITS WINDOW DOES,",
    "THEN THE LAUNCHER STARTS IT AGAIN. PROGRESS AFTER THE",
    "LAST SAVE OF THE GAME IS LOST: SAVE IN THE GAME FIRST.",
];
/// The note after the first Enter on it: the second one does it.
const CONFIRM_RESTART: &str = "ENTER AGAIN: SAVE SETTINGS, CLOSE AND RESTART THE GAME";
/// The note when a restart is asked again: the first one is under way.
const RESTART_ASKED: &str = "RESTART ALREADY ASKED: THE GAME IS CLOSING";
/// The last line of the box: where this build comes from.
const REPO: &str = "GITHUB.COM/BYBOGDY/VICTORY-BOGDY";
const RIM: u32 = 4;
const UPLOADS: usize = 4;

/// A setting: the variable, its name in the menu, the values it takes
/// (`""`: not set, the build's own default), and whether a change applies at once.
struct Item {
    var: &'static str,
    label: &'static str,
    values: &'static [(&'static str, &'static str)],
    live: bool,
}

const UNSET_ON: &[(&str, &str)] = &[("", "OFF"), ("1", "ON")];

/// The first value of each is what the launcher starts with. Only what this AMD build and its
/// launcher (`scripts\PLAY_AMD.ps1`, which takes these keys and values alone) do.
#[rustfmt::skip]
const ITEMS: &[Item] = &[
    // The launcher's own choices.
    Item { var: PICTURE, label: "PICTURE", values: &[("series-s-fsr", "SERIES S + AMD FSR"), ("series-s", "SERIES S (NO PC FSR)"), ("1080p-to-1440p", "SERIES X 1080P TO 1440P"), ("1080p-fsr", "SERIES X 1080P + AMD FSR TO 1440P"), ("native-1440p", "SERIES X NATIVE 1440P"), ("series-x", "SERIES X (GAME DEFAULT)")], live: false },
    Item { var: "VICTORY_MENU_FSR_QUALITY", label: "AMD FSR (SERIES S)", values: &[("quality", "QUALITY"), ("balanced", "BALANCED"), ("performance", "PERFORMANCE")], live: false },
    // Which FSR upscaler the DLL makes (`streamline::pc_fsr`): 3.1 is faster on cards without FSR 4's units, softer.
    Item { var: "VICTORY_FSR_VERSION", label: "AMD FSR VERSION", values: &[("", "AUTO"), ("3.1", "3.1 (FASTER, SOFTER)"), ("4", "4 (SHARPER)")], live: false },
    // AMD FSR 3 frame generation (Series S picture only); generated frames are not real FPS.
    Item { var: "VICTORY_MENU_FRAMEGEN", label: "FRAME GEN (SERIES S + FSR)", values: &[("0", "OFF"), ("2", "2X")], live: false },
    // 16x where the title already filters anisotropically (sampler::raised_anisotropy; the default since beta16B).
    Item { var: "VICTORY_ANISOTROPY", label: "TEXTURE FILTERING", values: &[("16", "16X ANISOTROPIC"), ("title", "GAME DEFAULT")], live: false },
    // The least light of an unlit room (`ambient_rv::set_interior_light`; with the default sets' estimate).
    Item { var: INTERIOR, label: "INTERIOR LIGHT", values: &[("0", "GAME"), ("low", "LOW"), ("medium", "MEDIUM"), ("high", "HIGH")], live: true },
    // A cap on the frames the game renders (`pace`): frame generation shows twice as many.
    Item { var: FPS_CAP, label: "FPS LIMIT (REAL FRAMES)", values: &[("", "OFF"), ("20", "20"), ("24", "24"), ("30", "30"), ("40", "40"), ("50", "50"), ("60", "60"), ("90", "90"), ("120", "120"), ("144", "144")], live: true },
    Item { var: "VICTORY_FPS_LINE", label: "FPS AT THE TOP", values: &[("1", "ON"), ("0", "OFF")], live: true },
    Item { var: "VICTORY_PANEL", label: "STATS PANEL (F3)", values: &[("0", "OFF"), ("1", "ON")], live: true },
    Item { var: "VICTORY_FULLSCREEN", label: "FULLSCREEN (NO BORDER)", values: UNSET_ON, live: false },
    // The mouse moves the camera (the pad's right stick) and stays in the window. The input
    // module reads these three at each use, so they change while the game runs.
    Item { var: MOUSE, label: "MOUSE CAMERA (CAPTURE)", values: &[("1", "ON"), ("0", "OFF")], live: true },
    Item { var: "VICTORY_MOUSE_SENSITIVITY", label: "MOUSE CAMERA SPEED", values: &[("1", "NORMAL"), ("0.5", "LOW"), ("1.5", "HIGH"), ("2", "VERY HIGH"), ("3", "FASTEST")], live: true },
    Item { var: "VICTORY_MOUSE_INVERT_Y", label: "INVERT MOUSE CAMERA Y", values: &[("0", "OFF"), ("1", "ON")], live: true },
    // Assignments take effect after restart. Each source button can choose a
    // logical face button; duplicate targets are allowed on purpose.
    Item { var: "VICTORY_KEY_A", label: "KEYBOARD: A / CONFIRM", values: &[("", "ENTER (DEFAULT)"), ("32", "SPACE"), ("69", "E"), ("70", "F")], live: false },
    Item { var: "VICTORY_KEY_B", label: "KEYBOARD: B / BACK", values: &[("", "BACKSPACE (DEFAULT)"), ("27", "ESC"), ("71", "G"), ("81", "Q")], live: false },
    Item { var: "VICTORY_KEY_X", label: "KEYBOARD: X", values: &[("", "X (DEFAULT)"), ("82", "R"), ("69", "E"), ("70", "F")], live: false },
    Item { var: "VICTORY_KEY_Y", label: "KEYBOARD: Y", values: &[("", "Y (DEFAULT)"), ("84", "T"), ("81", "Q"), ("71", "G")], live: false },
    Item { var: "VICTORY_PAD_A", label: "GAMEPAD: A BUTTON", values: &[("", "A (DEFAULT)"), ("B", "B"), ("X", "X"), ("Y", "Y")], live: false },
    Item { var: "VICTORY_PAD_B", label: "GAMEPAD: B BUTTON", values: &[("", "B (DEFAULT)"), ("A", "A"), ("X", "X"), ("Y", "Y")], live: false },
    Item { var: "VICTORY_PAD_X", label: "GAMEPAD: X BUTTON", values: &[("", "X (DEFAULT)"), ("A", "A"), ("B", "B"), ("Y", "Y")], live: false },
    Item { var: "VICTORY_PAD_Y", label: "GAMEPAD: Y BUTTON", values: &[("", "Y (DEFAULT)"), ("A", "A"), ("B", "B"), ("X", "X")], live: false },
    Item { var: "VICTORY_IME_ENGLISH", label: "ENGLISH KEYBOARD", values: UNSET_ON, live: false },
    Item { var: "VICTORY_DISCORD_PRESENCE", label: "DISCORD RICH PRESENCE", values: &[("", "ON"), ("0", "OFF")], live: false },
];
/// The lines after the settings.
const ACTIONS: [&str; 4] = [
    "SAVE AND RESTART NOW",
    "SAVE FOR NEXT START",
    "RESET ALL TO RECOMMENDED",
    "CLOSE",
];

fn get(var: &str) -> String {
    std::env::var(var).unwrap_or_default()
}

/// Where the menu saves: the file `VICTORY_MENU_FILE` names (`victory play` sets it); else,
/// however the game was started (a script, another launcher), the one `victory play` reads at
/// every start, `victory-settings.txt` in `VICTORY_HOME` or `%LOCALAPPDATA%\victory`.
fn settings_file() -> Option<std::path::PathBuf> {
    let set = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
    };
    set("VICTORY_MENU_FILE")
        .or_else(|| set("VICTORY_HOME").map(|home| home.join("victory-settings.txt")))
        .or_else(|| {
            set("LOCALAPPDATA").map(|base| base.join("victory").join("victory-settings.txt"))
        })
}

/// The first start of a new victory.exe: the seconds it plays before it starts
/// again by itself (`VICTORY_WARMUP_RESTART`, set by the launcher while the exe
/// has no mark under `%LOCALAPPDATA%\victory\warmed`). On the RTX 5070, every
/// new build's first run stayed at a flat 14 fps (Present ~40 ms) for as long as
/// it ran, and every later run was normal (27-29 fps), even after a first run of
/// 45 seconds; a copy of an exe already run was fast at once (2026-11-27). Likely
/// the driver's cache of the program; not ours to fix, so it is run through once.
/// Draws in a frame from which the warm-up's time counts: the game's scenes
/// (loading into the world: about 300, in the world: thousands), not its
/// title screen and menus (about 10).
const SCENE_DRAWS: u64 = 100;

pub(crate) fn warmup_seconds() -> Option<u64> {
    get("VICTORY_WARMUP_RESTART")
        .parse()
        .ok()
        .filter(|s| *s > 0)
}

/// The start's notice lines for the warm-up start ([`warmup_seconds`]).
pub(crate) fn warmup_notice(seconds: u64) -> Vec<String> {
    vec![
        "FIRST START OF THIS VERSION: A ONE-TIME WARM-UP".to_owned(),
        format!("THE GAME RESTARTS BY ITSELF {seconds} SECONDS AFTER IT"),
        "LOADS INTO THE GAME (PRESS A AT THE TITLE SCREEN)".to_owned(),
        "THIS HAPPENS ONCE PER NEW VERSION, AND IS NEEDED:".to_owned(),
        "WITHOUT IT THE FIRST RUN STAYS AT ABOUT 14 FPS".to_owned(),
        String::new(),
    ]
}

/// Starts `command_line` in a console window of its own, with that console's input and output.
/// (`std::process::Command` always hands its child this process's standard handles: the restarted
/// launcher then wrote into the old launcher's pipe and log, not its own window, and kept the old
/// launcher waiting on that pipe.)
fn new_console(command_line: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_CONSOLE, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
    };
    let mut line: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();
    // SAFETY: plain structs, zero is their empty value.
    let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `line` is a writable, terminated UTF-16 string; no handles inherited; this
    // process's environment and folder.
    let made = unsafe {
        CreateProcessW(
            std::ptr::null(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NEW_CONSOLE,
            std::ptr::null(),
            std::ptr::null(),
            &startup,
            &mut process,
        )
    };
    if made == 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the two handles CreateProcessW gave, closed once.
    unsafe {
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    Ok(())
}

/// `text` as one PowerShell single-quoted string: each character PowerShell reads as a single
/// quote (the plain one and the four typographic ones) is doubled, and so stands for itself.
fn single_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// The new console's PowerShell line: waits until process `pid` (this one) is gone, then runs
/// `play` with `args` (both written by the launcher; `play` is quoted here). A launcher that
/// fails keeps its window until Enter.
fn restart_command(play: &str, args: &str, pid: u32) -> String {
    format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Get-Process -Name victory-amd -ErrorAction SilentlyContinue | Wait-Process -Timeout 90 -ErrorAction SilentlyContinue; Start-Sleep 1; & {} {args}; if ($LASTEXITCODE) {{ Read-Host 'The start failed (see above). Press Enter to close this window' }}",
        single_quoted(play)
    )
}

/// The new console's command line: `shell` running `command`. The AMD launcher names its
/// PowerShell 7 (`VICTORY_MENU_SHELL`): Windows PowerShell 5.1, the fallback, drops empty
/// arguments to programs and splits a quoted folder that ends in `\`.
fn console_line(shell: &str, command: &str) -> String {
    format!(
        "\"{shell}\" -NoProfile -ExecutionPolicy Bypass -Command \"{}\"",
        command.replace('"', "\\\"")
    )
}

/// Whether a change of `item` shows at once. Frame generation does when this run started with
/// it ready (AMD FSR frame generation: the launcher's Series S + AMD FSR picture).
fn live(item: &Item) -> bool {
    item.live || (item.var == "VICTORY_MENU_FRAMEGEN" && crate::streamline::framegen_live())
}

/// Whether the frame-rate line is shown at the top while the menu is closed
/// (`VICTORY_FPS_LINE=0`: not; the menu changes it).
fn fps_line_on() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| {
        AtomicBool::new(std::env::var_os("VICTORY_FPS_LINE").is_none_or(|v| v != "0"))
    })
}

/// That line: the frames rendered a second and, while frame generation shows more, those shown.
fn fps_line() -> Option<String> {
    if !fps_line_on().load(Ordering::Relaxed) {
        return None;
    }
    // The stats panel has that corner (F3), and says the same.
    if super::panel::shown().load(Ordering::Relaxed) {
        return None;
    }
    let fps = f64::from(super::METER_FPS_TENTHS.load(Ordering::Relaxed)) / 10.0;
    if fps <= 0.0 {
        return None;
    }
    // FSR frame generation: presented and real frames, from the same source
    // as the F3 panel (`fsr::display`).
    if let Some(d) = crate::streamline::fsr::display(fps) {
        return Some(crate::streamline::fsr::fps_line_text(&d));
    }
    Some(match crate::streamline::shown_per_frame() {
        1 => format!("FPS: {fps:.1}"),
        per => format!("FPS: {fps:.1}  FG: {:.1}", fps * f64::from(per)),
    })
}

/// The index of `value` among the item's values (an unknown value: shown as
/// itself, at the end).
fn index_of(item: &Item, value: &str) -> Option<usize> {
    item.values.iter().position(|(v, _)| *v == value)
}

/// What the menu shows for `value`: its label, an unknown value as itself,
/// and a value the launcher did not set (a start without play.ps1) as
/// "NOT SET" rather than a blank.
fn shown_value(item: &Item, value: &str) -> String {
    match index_of(item, value) {
        Some(i) => item.values[i].1.to_owned(),
        None if value.is_empty() => "NOT SET".to_owned(),
        None => value.to_ascii_uppercase(),
    }
}

/// Keys pressed, gathered on a thread of their own every 10 ms: a frame
/// lasts 50 ms and more, and a short press would fall between two frames.
fn keys() -> &'static Mutex<Vec<u16>> {
    static KEYS: OnceLock<Mutex<Vec<u16>>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("settings menu keys".into())
            .spawn(|| {
                const WATCHED: [u16; 9] = [
                    VK_F1, VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_ESCAPE, VK_LBUTTON,
                    VK_RBUTTON,
                ];
                let mut was = [false; WATCHED.len()];
                loop {
                    std::thread::sleep(Duration::from_millis(10));
                    let mut process = 0;
                    // SAFETY: plain queries; room for the answer.
                    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
                    let ours = process == std::process::id();
                    for (i, &vk) in WATCHED.iter().enumerate() {
                        // SAFETY: a plain query.
                        let down = ours && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
                        if down && !was[i] {
                            // The mouse works the open menu too (players asked, 2026-12-03): the
                            // left button as Enter, the right one as Down. Closed, it is the game's.
                            let vk = match mouse_key(vk) {
                                Some(_) if !crate::SETTINGS_MENU_OPEN.load(Ordering::Relaxed) => {
                                    None
                                }
                                Some(key) => Some(key),
                                None => Some(vk),
                            };
                            if let Some(vk) = vk {
                                keys().lock().unwrap_or_else(|e| e.into_inner()).push(vk);
                            }
                        }
                        was[i] = down;
                    }
                }
            });
        Mutex::new(Vec::new())
    })
}

/// The menu key a mouse button stands for: the left one Enter, the right one Down.
fn mouse_key(vk: u16) -> Option<u16> {
    match vk {
        VK_LBUTTON => Some(MOUSE_CLICK),
        VK_RBUTTON => Some(VK_DOWN),
        _ => None,
    }
}

/// Row under a click in client coordinates. The menu is centred in the
/// output, and the first three text lines are its heading and help.
fn row_at(
    (width, height, scale, graphical): (u32, u32, u32, bool),
    (x, y): (i32, i32),
    selected: usize,
) -> Option<usize> {
    let (w, h) = size(scale);
    let (left, top) = (
        (width.saturating_sub(w)) / 2,
        (height.saturating_sub(h)) / 2,
    );
    let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
    if x < left || x >= left + w || y < top || y >= top + h {
        return None;
    }
    let panel_y = (y - top) / scale;
    let visible = if graphical {
        return look::row_at(panel_y as i32, ITEMS.len(), ROWS);
    } else {
        usize::try_from(panel_y / CELL.1).ok()?.checked_sub(3)?
    };
    if visible >= ROWS {
        return None;
    }
    let total = ITEMS.len() + ACTIONS.len();
    let first = selected
        .saturating_sub(ROWS / 2)
        .min(total.saturating_sub(ROWS));
    (first + visible < total).then_some(first + visible)
}

fn clicked_row(selected: usize) -> Option<usize> {
    let geometry = (*MENU_GEOMETRY.lock().unwrap_or_else(|e| e.into_inner()))?;
    let mut point = POINT::default();
    // SAFETY: plain cursor queries for our foreground window.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null()
            || GetCursorPos(&mut point) == 0
            || ScreenToClient(window, &mut point) == 0
        {
            return None;
        }
    }
    row_at(geometry, (point.x, point.y), selected)
}

/// The box's size in pixels: the panel's, which the pixel letters have room in too.
const fn size(scale: u32) -> (u32, u32) {
    (look::WIDTH * scale, look::height(ROWS) * scale)
}

const _: () = assert!(look::WIDTH >= COLUMNS * CELL.0 + 2 * RIM);
const _: () = assert!(look::height(ROWS) >= LINES * CELL.1 + 2 * RIM);

fn lit(lines: &[String], x: u32, y: u32) -> bool {
    let (Some(x), Some(y)) = (x.checked_sub(RIM), y.checked_sub(RIM)) else {
        return false;
    };
    if x % CELL.0 >= GLYPH.0 || y % CELL.1 >= GLYPH.1 || x / CELL.0 >= COLUMNS {
        return false;
    }
    let Some(&c) = lines
        .get((y / CELL.1) as usize)
        .and_then(|l| l.as_bytes().get((x / CELL.0) as usize))
    else {
        return false;
    };
    (glyph(c.to_ascii_uppercase())[(y % CELL.1) as usize] >> (GLYPH.0 - 1 - x % CELL.0)) & 1 != 0
}

/// The lines in pixel letters; of one line (the frame rate) only the rows it takes.
fn painted(lines: &[String], scale: u32, colours: [&[u8]; 2], pitch: usize) -> Vec<u8> {
    let (width, mut height) = size(scale);
    if lines.len() == 1 {
        height = height.min((CELL.1 + 2 * RIM) * scale);
    }
    let bytes = colours[0].len();
    let mut out = vec![0; pitch * height as usize];
    for y in 0..height / scale {
        let top = pitch * (y * scale) as usize;
        for x in 0..width / scale {
            let colour = colours[usize::from(lit(lines, x, y))];
            for i in 0..scale {
                let at = top + (x * scale + i) as usize * bytes;
                out[at..at + bytes].copy_from_slice(colour);
            }
        }
        for i in 1..scale as usize {
            out.copy_within(top..top + pitch, top + i * pitch);
        }
    }
    out
}

struct Buffers {
    format: DXGI_FORMAT,
    scale: u32,
    pitch: u32,
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    card: ID3D12Resource,
    turn: usize,
    fresh: bool,
    /// The card's buffer was copied into before (it is in the copy-source state;
    /// at first it is in the common state, promoted by the first copy).
    used: bool,
}

// SAFETY: free-threaded resources, and memory only written under the presenter's lock.
unsafe impl Send for Buffers {}

impl Buffers {
    fn new(host: &Host, format: DXGI_FORMAT, scale: u32) -> Option<Buffers> {
        let (width, height) = size(scale);
        let pitch = (width * colours(format)?[0].len() as u32).next_multiple_of(256);
        let bytes = u64::from(pitch) * u64::from(height);
        let uploads = (0..UPLOADS)
            .map(|_| host.upload_buffer(bytes))
            .collect::<Option<Vec<_>>>()?;
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut card: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a buffer.
        unsafe {
            host.device
                .CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut card,
                )
                .ok()?;
        }
        Some(Buffers {
            format,
            scale,
            pitch,
            uploads,
            card: card?,
            turn: 0,
            fresh: false,
            used: false,
        })
    }

    fn write(&mut self, lines: &[String], page: Option<&look::Page>) {
        let Some(colours) = colours(self.format) else {
            return;
        };
        let pitch = self.pitch as usize;
        let picture = page
            .and_then(|page| look::picture(page, self.scale, self.format, pitch))
            .unwrap_or_else(|| painted(lines, self.scale, colours, pitch));
        self.turn = (self.turn + 1) % UPLOADS;
        // SAFETY: a mapped upload buffer of the picture's size, which the card read frames ago.
        unsafe {
            std::ptr::copy_nonoverlapping(
                picture.as_ptr(),
                self.uploads[self.turn].1,
                picture.len(),
            )
        };
        self.fresh = true;
    }
}

/// The menu of a presenter.
pub(super) struct Menu {
    /// The values chosen, by item (as at start until changed).
    values: Vec<String>,
    /// The values at start.
    started: Vec<String>,
    /// The line picked: an item, or an action after them.
    at: usize,
    note: String,
    changed: bool,
    /// What the buffer holds: the frame-rate line, or (none) the menu's lines.
    painted: Option<String>,
    buffers: Option<Buffers>,
    failed: bool,
}

impl Menu {
    pub(super) fn new() -> Menu {
        // Start the key thread now: F1 must be seen while the menu is closed.
        let _ = keys();
        // `VICTORY_MENU_OPEN=1`: shown from the start (to look at it in a run nobody presses keys in).
        if std::env::var_os("VICTORY_MENU_OPEN").is_some_and(|v| v == "1") {
            crate::SETTINGS_MENU_OPEN.store(true, Ordering::Relaxed);
        }
        let values: Vec<String> = ITEMS.iter().map(|i| get(i.var)).collect();
        Menu {
            started: values.clone(),
            values,
            at: 0,
            note: String::new(),
            changed: true,
            painted: None,
            buffers: None,
            failed: false,
        }
    }

    fn open() -> bool {
        crate::SETTINGS_MENU_OPEN.load(Ordering::Relaxed)
    }

    fn lines(&self) -> Vec<String> {
        let total = ITEMS.len() + ACTIONS.len();
        let first = self
            .at
            .saturating_sub(ROWS / 2)
            .min(total.saturating_sub(ROWS));
        let mut out = vec![
            "GTA 6 BY BOGDY - AMD SETTINGS     F1 OR ESC CLOSES".to_owned(),
            "UP/DOWN/RCLICK PICK  LEFT/RIGHT CHANGE  ENTER/CLICK DOES IT".to_owned(),
            String::new(),
        ];
        for row in first..(first + ROWS).min(total) {
            let cursor = if row == self.at { '>' } else { ' ' };
            let line = if let Some(item) = ITEMS.get(row) {
                let value = &self.values[row];
                let shown = shown_value(item, value);
                let mark = if *value != self.started[row] {
                    if live(item) { " *LIVE" } else { " *" }
                } else if live(item) {
                    " LIVE"
                } else {
                    ""
                };
                format!("{cursor} {:<27} < {shown} >{mark}", item.label)
            } else {
                format!("{cursor} {}", ACTIONS[row - ITEMS.len()])
            };
            out.push(line.chars().take(COLUMNS as usize).collect());
        }
        while out.len() < 3 + ROWS {
            out.push(String::new());
        }
        out.push(String::new());
        out.extend(self.about().iter().map(|l| (*l).to_owned()));
        out.push(if self.note.is_empty() {
            "* = CHANGED: APPLIES AT THE NEXT START UNLESS LIVE".to_owned()
        } else {
            self.note.clone()
        });
        out.push(REPO.to_owned());
        out
    }

    /// What is said of the line picked, under the lines.
    fn about(&self) -> [&'static str; 3] {
        if self.at == ITEMS.len() + RESTART {
            return ABOUT_RESTART;
        }
        match ITEMS.get(self.at).map(|i| i.var) {
            Some(PICTURE) => ABOUT_PICTURE,
            Some(FPS_CAP) => ABOUT_FPS_CAP,
            Some(MOUSE) => ABOUT_MOUSE,
            Some(INTERIOR) => ABOUT_INTERIOR,
            _ => [""; 3],
        }
    }

    /// What [`look`] paints; none with `VICTORY_MENU_PLAIN=1`.
    fn page(&self) -> Option<look::Page> {
        static PLAIN: OnceLock<bool> = OnceLock::new();
        if *PLAIN.get_or_init(|| std::env::var_os("VICTORY_MENU_PLAIN").is_some_and(|v| v == "1")) {
            return None;
        }
        let settings = ITEMS.iter().enumerate().map(|(i, item)| look::Row {
            label: item.label.to_owned(),
            value: Some(shown_value(item, &self.values[i])),
            changed: self.values[i] != self.started[i],
            live: live(item),
            picked: i == self.at,
        });
        let actions = ACTIONS.iter().enumerate().map(|(i, label)| look::Row {
            label: (*label).to_owned(),
            value: None,
            changed: false,
            live: false,
            picked: ITEMS.len() + i == self.at,
        });
        Some(look::Page {
            rows: settings.chain(actions).collect(),
            settings: ITEMS.len(),
            about: self.about(),
            note: self.note.clone(),
            link: REPO,
        })
    }

    /// Changes item `i` by `step` (+1 / -1) through its values.
    fn change(&mut self, i: usize, step: isize) {
        let item = &ITEMS[i];
        let n = item.values.len() as isize;
        let now = index_of(item, &self.values[i]).map_or(-1, |x| x as isize);
        let next = if now < 0 {
            if step > 0 { 0 } else { n - 1 }
        } else {
            (now + step).rem_euclid(n)
        };
        self.values[i] = item.values[next as usize].0.to_owned();
        if live(item) {
            self.apply_live(i);
        }
        self.note.clear();
    }

    /// A setting the build reads at each use: changed in this run's environment at once.
    fn apply_live(&self, i: usize) {
        let (var, value) = (ITEMS[i].var, &self.values[i]);
        // SAFETY: the variables changed here are read by this build with
        // std::env::var at each use; Windows' environment block is locked by
        // the process heap's routines, and std holds its own lock.
        unsafe {
            if value.is_empty() {
                std::env::remove_var(var);
            } else {
                std::env::set_var(var, value);
            }
        }
        match var {
            // Off (0) or the frames shown for each one rendered, from the next present on.
            "VICTORY_MENU_FRAMEGEN" => crate::streamline::set_framegen(value.parse().unwrap_or(0)),
            "VICTORY_FPS_LINE" => fps_line_on().store(value != "0", Ordering::Relaxed),
            "VICTORY_PANEL" => super::panel::shown().store(value == "1", Ordering::Relaxed),
            // From the next present on.
            FPS_CAP => super::pace::set_cap(value),
            INTERIOR => crate::ambient_rv::set_interior_light(value),
            _ => {}
        }
    }

    /// Writes the changed values over those in the settings file.
    fn save(&mut self) -> bool {
        let Some(path) = settings_file() else {
            self.note = "NO FOLDER FOR THE SETTINGS FILE".to_owned();
            return false;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut kept: Vec<(String, String)> = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                l.split_once('=')
                    .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            })
            .filter(|(k, _)| k.starts_with("VICTORY_"))
            .collect();
        for (i, item) in ITEMS.iter().enumerate() {
            if self.values[i] == self.started[i] {
                continue;
            }
            kept.retain(|(k, _)| k != item.var);
            kept.push((item.var.to_owned(), self.values[i].clone()));
        }
        let mut text = String::from(
            "# Saved by the F1 menu; applied over the play settings at every start (an empty value: unset).\r\n",
        );
        for (k, v) in &kept {
            text.push_str(&format!("{k}={v}\r\n"));
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                tracing::info!(path = %path.display(), "settings menu: saved");
                self.started = self.values.clone();
                self.note = if std::env::var_os("VICTORY_MENU_FILE").is_some() {
                    "SAVED. APPLIES AT THE NEXT START"
                } else {
                    // Started some other way (a script, another launcher): the file `victory play`
                    // reads at every start, which this start did not.
                    "SAVED. APPLIES WHEN VICTORY.EXE STARTS THE GAME"
                }
                .to_owned();
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "settings menu: not saved");
                self.note = "COULD NOT SAVE THE SETTINGS FILE".to_owned();
                false
            }
        }
    }

    /// Starts the launcher again in a new console once this process has ended, and closes the
    /// game as its window's close button does: the title is suspended (it has its second to
    /// save, as on the console), the pipeline cache is kept, then the process ends. (The NVIDIA
    /// menu this replaces ended the process at once, skipping both.)
    fn restart(&mut self) {
        // Once a run: each waiting console would start a game of its own when this one ends.
        // (Only the present thread runs the menu.)
        static ASKED: AtomicBool = AtomicBool::new(false);
        if ASKED.load(Ordering::Relaxed) {
            self.note = RESTART_ASKED.to_owned();
            return;
        }
        let Some(play) = std::env::var_os("VICTORY_MENU_PLAY") else {
            self.note = "SAVED. START THE LAUNCHER AGAIN YOURSELF".to_owned();
            return;
        };
        // The title's own window: only its close suspends the title (which saves) first.
        let Some(window) = super::hooked_title_window() else {
            self.note = "SAVED. CLOSE THE GAME AND START IT AGAIN".to_owned();
            return;
        };
        let shell = std::env::var("VICTORY_MENU_SHELL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "powershell.exe".to_owned());
        let command = restart_command(
            &play.to_string_lossy(),
            &get("VICTORY_MENU_ARGS"),
            std::process::id(),
        );
        ASKED.store(true, Ordering::Relaxed);
        match new_console(&console_line(&shell, &command)) {
            Ok(()) => {
                tracing::info!(command, "settings menu: restarting");
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    PostMessageW, SC_CLOSE, WM_SYSCOMMAND,
                };
                // SAFETY: the title's window, of this process; the message its close button sends.
                let posted = unsafe { PostMessageW(window.0, WM_SYSCOMMAND, SC_CLOSE as usize, 0) };
                self.note = if posted != 0 {
                    "SAVED. CLOSING THE GAME, THEN IT STARTS AGAIN"
                } else {
                    // The new console still waits for this process: closing the game starts it.
                    "SAVED. CLOSE THE GAME: IT THEN STARTS AGAIN"
                }
                .to_owned();
            }
            Err(e) => {
                ASKED.store(false, Ordering::Relaxed);
                tracing::warn!(error = %e, "settings menu: restart failed");
                self.note = "SAVED, BUT THE RESTART FAILED".to_owned();
            }
        }
    }

    /// The warm-up start ([`warmup_seconds`]): once the game has drawn whole
    /// scenes for that long, this exe is marked as warmed up
    /// (`VICTORY_WARMUP_MARK`) and the game starts again. The time counts
    /// from the first frame of [`SCENE_DRAWS`] draws or more, not from the
    /// start: a player who waited on the title screen ("press A", about ten
    /// draws a frame) was restarted after 20 seconds and still had the 14 fps
    /// first run after it (2026-11-27).
    fn warmup(&mut self) {
        static BEGAN: OnceLock<std::time::Instant> = OnceLock::new();
        static DONE: AtomicBool = AtomicBool::new(false);
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let Some(seconds) = warmup_seconds() else {
            return;
        };
        if DONE.load(Ordering::Relaxed) {
            return;
        }
        let ever = crate::list::draws_ever();
        let this_frame = ever.saturating_sub(LAST.swap(ever, Ordering::Relaxed));
        if BEGAN.get().is_none() && this_frame < SCENE_DRAWS {
            return;
        }
        if BEGAN.get_or_init(std::time::Instant::now).elapsed() < Duration::from_secs(seconds) {
            return;
        }
        DONE.store(true, Ordering::Relaxed);
        let mark = std::path::PathBuf::from(get("VICTORY_WARMUP_MARK"));
        if !mark.as_os_str().is_empty() {
            if let Some(dir) = mark.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(
                &mark,
                "this victory.exe was warmed up (its first start, then a restart)\r\n",
            );
        }
        tracing::info!(seconds, mark = %mark.display(), "first start of this victory.exe: warmed up; the game starts again");
        self.restart();
    }

    /// Removes the settings file: the launcher's own (recommended) settings at the next start.
    fn reset(&mut self) {
        if let Some(path) = settings_file() {
            let _ = std::fs::remove_file(path);
        }
        self.note = "RESET. RECOMMENDED SETTINGS AT THE NEXT START".to_owned();
    }

    /// Changes a setting and saves it at once: many players changed settings and closed the
    /// menu without the save lines, and lost them. The save lines stay (and restart).
    fn change_and_save(&mut self, i: usize, step: isize) {
        self.change(i, step);
        if self.save() && live(&ITEMS[i]) {
            self.note = "SAVED. ON NOW".to_owned();
        }
    }

    /// A frame was presented: the keys pressed since the last one.
    pub(super) fn frame(&mut self) {
        self.warmup();
        let pressed = std::mem::take(&mut *keys().lock().unwrap_or_else(|e| e.into_inner()));
        if pressed.is_empty() {
            return;
        }
        let total = ITEMS.len() + ACTIONS.len();
        for mut vk in pressed {
            let open = Self::open();
            if vk == VK_F1 || (open && vk == VK_ESCAPE) {
                crate::SETTINGS_MENU_OPEN.store(!open && vk == VK_F1, Ordering::Relaxed);
                tracing::info!(
                    open = !open && vk == VK_F1,
                    "settings menu (the title gets no keys while open)"
                );
                self.note.clear();
                self.changed = true;
                continue;
            }
            if !open {
                continue;
            }
            if vk == MOUSE_CLICK {
                let Some(row) = clicked_row(self.at) else {
                    continue;
                };
                self.at = row;
                vk = VK_RETURN;
            }
            // Only an Enter right after the first one closes and restarts the game.
            let confirmed = self.note == CONFIRM_RESTART;
            if confirmed {
                self.note.clear();
            }
            match vk {
                VK_UP => self.at = (self.at + total - 1) % total,
                VK_DOWN => self.at = (self.at + 1) % total,
                VK_LEFT if self.at < ITEMS.len() => self.change_and_save(self.at, -1),
                VK_RIGHT if self.at < ITEMS.len() => self.change_and_save(self.at, 1),
                VK_RETURN if self.at < ITEMS.len() => self.change_and_save(self.at, 1),
                VK_RETURN => match self.at - ITEMS.len() {
                    RESTART if !confirmed => self.note = CONFIRM_RESTART.to_owned(),
                    RESTART => {
                        if self.save() {
                            self.restart();
                        }
                    }
                    1 => {
                        self.save();
                    }
                    2 => self.reset(),
                    _ => crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed),
                },
                _ => {}
            }
            self.changed = true;
        }
    }

    /// Records the copy of the box onto `back` (in the copy-destination state).
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
    ) {
        if self.failed || colours(format).is_none() {
            // A menu that cannot be shown must not keep the keyboard from the title.
            if crate::SETTINGS_MENU_OPEN.swap(false, Ordering::Relaxed) {
                tracing::warn!(
                    "the settings menu cannot be painted: closed, the title has the keyboard"
                );
            }
            return;
        }
        // Closed: the frame-rate line in the top left corner, if it is wanted and there is a rate.
        let open = Self::open();
        let line = if open { None } else { fps_line() };
        if !open && line.is_none() {
            return;
        }
        // Our own copies are not part of a recorded frame (the recorder is in diagnostics builds).
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = (height / 540).max(1);
        if self
            .buffers
            .as_ref()
            .is_none_or(|b| (b.format, b.scale) != (format, scale))
        {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, format, scale);
            self.failed = self.buffers.is_none();
            self.changed = true;
        }
        if self.painted != line {
            self.painted = line.clone();
            self.changed = true;
        }
        let lines = if self.changed {
            Some(
                line.as_ref()
                    .map_or_else(|| self.lines(), |l| vec![l.clone()]),
            )
        } else {
            None
        };
        let page = if lines.is_some() && open {
            self.page()
        } else {
            None
        };
        let graphical = if lines.is_some() {
            page.is_some()
        } else {
            MENU_GEOMETRY
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some_and(|g| g.3)
        };
        *MENU_GEOMETRY.lock().unwrap_or_else(|e| e.into_inner()) =
            open.then_some((width, height, scale, graphical));
        let Some(buffers) = &mut self.buffers else {
            return;
        };
        if let Some(lines) = lines {
            self.changed = false;
            buffers.write(&lines, page.as_ref());
        }
        // The whole box in the middle, or of it the first line's part in the corner.
        let (w, h) = match &line {
            Some(l) => (
                (l.len() as u32 * CELL.0 + 2 * RIM) * scale,
                (CELL.1 + 2 * RIM) * scale,
            ),
            None => size(scale),
        };
        let (w, h) = (w.min(width), h.min(height));
        let (x, y) = if line.is_some() {
            (0, 0)
        } else {
            ((width - w) / 2, (height - h) / 2)
        };
        let list = &list.list;
        // SAFETY: an open list and live resources; the box lies within both.
        unsafe {
            if std::mem::take(&mut buffers.fresh) {
                if std::mem::replace(&mut buffers.used, true) {
                    list.ResourceBarrier(&[transition(
                        &buffers.card,
                        D3D12_RESOURCE_STATE_COPY_SOURCE,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                    )]);
                }
                list.CopyResource(&buffers.card, &buffers.uploads[buffers.turn].0);
                list.ResourceBarrier(&[transition(
                    &buffers.card,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                )]);
            }
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&buffers.card),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: format,
                            Width: size(scale).0,
                            Height: size(scale).1,
                            Depth: 1,
                            RowPitch: buffers.pitch,
                        },
                    },
                },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(back),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            let part = D3D12_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: w,
                bottom: h,
                back: 1,
            };
            list.CopyTextureRegion(&to, x, y, 0, &from, Some(&part));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_saved_at_once_however_the_game_was_started() {
        let home = std::env::temp_dir().join(format!("victory-menu-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // SAFETY: no other test in this crate reads these two.
        unsafe {
            std::env::remove_var("VICTORY_MENU_FILE");
            std::env::set_var("VICTORY_HOME", &home);
        }
        let mut menu = Menu {
            values: ITEMS.iter().map(|_| String::new()).collect(),
            started: Vec::new(),
            at: 0,
            note: String::new(),
            changed: false,
            painted: None,
            buffers: None,
            failed: false,
        };
        menu.started = menu.values.clone();
        let quality = ITEMS
            .iter()
            .position(|i| i.var == "VICTORY_MENU_FSR_QUALITY")
            .expect("in the menu");
        menu.change_and_save(quality, 1);
        let text = std::fs::read_to_string(home.join("victory-settings.txt"))
            .expect("saved without a save line");
        assert!(text.contains("VICTORY_MENU_FSR_QUALITY=quality"), "{text}");
        assert_eq!(menu.note, "SAVED. APPLIES WHEN VICTORY.EXE STARTS THE GAME");
        // Every note fits the box and has its letters.
        for note in [
            menu.note.as_str(),
            "SAVED. ON NOW",
            "SAVED. APPLIES AT THE NEXT START",
            "NO FOLDER FOR THE SETTINGS FILE",
            "SAVED. START THE LAUNCHER AGAIN YOURSELF",
            "SAVED. CLOSE THE GAME AND START IT AGAIN",
            "SAVED. CLOSING THE GAME, THEN IT STARTS AGAIN",
            "SAVED. CLOSE THE GAME: IT THEN STARTS AGAIN",
            "SAVED, BUT THE RESTART FAILED",
            RESTART_ASKED,
            "RESET. RECOMMENDED SETTINGS AT THE NEXT START",
            CONFIRM_RESTART,
        ] {
            assert!(note.len() <= COLUMNS as usize, "{note}");
            assert!(note.bytes().all(|c| glyph(c) != glyph(b'#')), "{note}");
        }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn every_line_fits_and_every_character_has_a_picture() {
        let mut menu = Menu {
            values: ITEMS.iter().map(|_| String::new()).collect(),
            started: Vec::new(),
            at: 0,
            note: String::new(),
            changed: false,
            painted: None,
            buffers: None,
            failed: false,
        };
        menu.started = menu.values.clone();
        for at in 0..ITEMS.len() + ACTIONS.len() {
            menu.at = at;
            for line in menu.lines() {
                assert!(line.len() <= COLUMNS as usize, "{line}");
                for c in line.bytes() {
                    assert_ne!(
                        glyph(c.to_ascii_uppercase()),
                        glyph(b'#'),
                        "{line}: {}",
                        c as char
                    );
                }
            }
        }
    }

    /// Writes the panel as a picture to look at (`VICTORY_MENU_PICTURE_OUT`, run with --ignored).
    #[test]
    #[ignore]
    fn paints_the_panel_to_a_file() {
        let out = std::env::var("VICTORY_MENU_PICTURE_OUT").expect("a file to write");
        let started: Vec<String> = ITEMS.iter().map(|i| i.values[0].0.to_owned()).collect();
        let mut values = started.clone();
        values[2] = "2".to_owned();
        let menu = Menu {
            values,
            started,
            at: 0,
            note: "SAVED. APPLIES AT THE NEXT START".to_owned(),
            changed: false,
            painted: None,
            buffers: None,
            failed: false,
        };
        let (width, height) = size(2);
        let began = std::time::Instant::now();
        let format = DXGI_FORMAT_B8G8R8A8_UNORM;
        let page = menu.page().expect("not plain");
        let picture = look::picture(&page, 2, format, width as usize * 4).expect("painted");
        println!("{width}x{height} painted in {:?}", began.elapsed());
        let mut file = Vec::from(*b"BM");
        file.extend((54 + picture.len() as u32).to_le_bytes());
        file.extend([0; 4]);
        for v in [54u32, 40, width, (-(height as i32)) as u32, 1 | 32 << 16] {
            file.extend(v.to_le_bytes());
        }
        file.extend([0; 24]);
        file.extend(&picture);
        std::fs::write(out, file).expect("written");
    }

    #[test]
    fn the_link_is_always_right_under_the_note() {
        let mut menu = Menu {
            values: ITEMS.iter().map(|_| String::new()).collect(),
            started: Vec::new(),
            at: 0,
            note: String::new(),
            changed: false,
            painted: None,
            buffers: None,
            failed: false,
        };
        menu.started = menu.values.clone();
        for note in ["", "SAVED"] {
            menu.note = note.to_owned();
            for at in 0..ITEMS.len() + ACTIONS.len() {
                menu.at = at;
                let lines = menu.lines();
                assert_eq!(lines.len(), LINES as usize);
                let n = lines.len();
                assert!(
                    lines[n - 2].starts_with("* = CHANGED") || lines[n - 2] == note,
                    "{}",
                    lines[n - 2]
                );
                assert_eq!(lines[n - 1], REPO);
                // What a restart does, and what each picture is, is said while it is picked, and only then.
                let about = &lines[n - 5..n - 2];
                if at == ITEMS.len() + RESTART {
                    assert_eq!(about, ABOUT_RESTART);
                } else if at < ITEMS.len() && ITEMS[at].var == PICTURE {
                    assert_eq!(about, ABOUT_PICTURE);
                } else if at < ITEMS.len() && ITEMS[at].var == FPS_CAP {
                    assert_eq!(about, ABOUT_FPS_CAP);
                } else if at < ITEMS.len() && ITEMS[at].var == MOUSE {
                    assert_eq!(about, ABOUT_MOUSE);
                } else if at < ITEMS.len() && ITEMS[at].var == INTERIOR {
                    assert_eq!(about, ABOUT_INTERIOR);
                } else {
                    assert!(about.iter().all(String::is_empty), "{about:?}");
                }
            }
        }
        assert_eq!(ACTIONS[RESTART], "SAVE AND RESTART NOW");
        assert_eq!(ITEMS.iter().filter(|i| i.var == PICTURE).count(), 1);
        assert_eq!(ITEMS.iter().filter(|i| i.var == FPS_CAP).count(), 1);
        assert_eq!(ITEMS.iter().filter(|i| i.var == MOUSE).count(), 1);
        // The first value is what the launcher starts with: the mouse camera on, no frame cap.
        let first = |var| {
            ITEMS
                .iter()
                .find(|i| i.var == var)
                .expect("in the menu")
                .values[0]
                .0
        };
        assert_eq!((first(MOUSE), first(FPS_CAP)), ("1", ""));
    }

    #[test]
    fn values_cycle_both_ways() {
        let mut menu = Menu {
            values: ITEMS.iter().map(|i| i.values[0].0.to_owned()).collect(),
            started: Vec::new(),
            at: 0,
            note: String::new(),
            changed: false,
            painted: None,
            buffers: None,
            failed: false,
        };
        menu.started = menu.values.clone();
        let n = ITEMS[0].values.len();
        for _ in 0..n {
            menu.change(0, 1);
        }
        assert_eq!(menu.values[0], ITEMS[0].values[0].0);
        menu.change(0, -1);
        assert_eq!(menu.values[0], ITEMS[0].values[n - 1].0);
    }

    #[test]
    fn the_restart_waits_for_this_process_and_quotes_the_launcher() {
        let line = restart_command(r"C:\Program Files\It's\pwsh.exe", "-File 'x.ps1'", 4242);
        // The wait comes first: the launcher never starts while this game still runs.
        assert!(
            line.starts_with("Wait-Process -Id 4242 -ErrorAction SilentlyContinue; "),
            "{line}"
        );
        assert!(
            line.contains(r"& 'C:\Program Files\It''s\pwsh.exe' -File 'x.ps1';"),
            "{line}"
        );
        assert!(!line.contains('"'), "{line}");
        // The typographic single quotes end a PowerShell string too: doubled as well.
        assert_eq!(
            single_quoted("O\u{2019}Brien's"),
            "'O\u{2019}\u{2019}Brien''s'"
        );
        // The AMD launcher's PowerShell 7, quoted, runs the line (no double quote is in it).
        assert_eq!(
            console_line(r"C:\Program Files\PowerShell\7\pwsh.exe", "a; b"),
            r#""C:\Program Files\PowerShell\7\pwsh.exe" -NoProfile -ExecutionPolicy Bypass -Command "a; b""#
        );
    }

    /// The launcher (`scripts\PLAY_AMD.ps1`) takes only the keys and values it allows from the
    /// file the menu saves: every one the menu can write must be among them.
    #[test]
    fn mouse_buttons_stand_for_enter_and_down() {
        assert_eq!(mouse_key(VK_LBUTTON), Some(MOUSE_CLICK));
        assert_eq!(mouse_key(VK_RBUTTON), Some(VK_DOWN));
        assert_eq!(mouse_key(VK_F1), None);
        assert!(
            "UP/DOWN/RCLICK PICK  LEFT/RIGHT CHANGE  ENTER/CLICK DOES IT".len() <= COLUMNS as usize
        );
    }

    #[test]
    fn mouse_click_selects_the_visible_menu_row() {
        let geometry = (1920, 1080, 2, false);
        let (w, h) = size(2);
        let left = (geometry.0 - w) / 2;
        let top = (geometry.1 - h) / 2;
        assert_eq!(
            row_at(
                geometry,
                ((left + 20) as i32, (top + (3 * CELL.1 + 4) * 2) as i32),
                0
            ),
            Some(0)
        );
        assert_eq!(
            row_at(
                geometry,
                ((left + 20) as i32, (top + (4 * CELL.1 + 4) * 2) as i32),
                0
            ),
            Some(1)
        );
        assert_eq!(row_at(geometry, (0, 0), 0), None);
        let graphical = (1920, 1080, 2, true);
        let left = (graphical.0 - w) / 2;
        let top = (graphical.1 - h) / 2;
        assert_eq!(
            row_at(graphical, ((left + 20) as i32, (top + 41 * 2) as i32), 0),
            Some(0)
        );
        assert_eq!(
            row_at(graphical, ((left + 20) as i32, (top + 56 * 2) as i32), 0),
            Some(1)
        );
    }

    #[test]
    fn every_value_the_menu_saves_is_one_the_launcher_takes() {
        let launcher =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scripts/PLAY_AMD.ps1");
        let text = std::fs::read_to_string(&launcher).expect("the AMD launcher is in the tree");
        for item in ITEMS {
            let at = text
                .find(&format!("{} = @(", item.var))
                .unwrap_or_else(|| panic!("{} is not allowed by the launcher", item.var));
            let rest = &text[at..];
            let allowed = &rest[..rest.find(')').expect("a closed list")];
            for (value, _) in item.values {
                assert!(
                    allowed.contains(&format!("'{value}'")),
                    "{}={value} is not allowed: {allowed}",
                    item.var
                );
            }
        }
    }
}
