//! The layer's settings for the title (`bogdy_game::settings`): the
//! settings file beside the saves, the values it gives put into the
//! title's settings blocks at the title's own points, and the menu over
//! the game that changes them (F10, [`input`]).
//!
//! How a value reaches the title: at the entry of every
//! `frame_settings_mgr_apply` ([`applying`]), the block the title is about
//! to make current gets every value of ours, so the boot apply has them
//! before anything reads them. What this run puts in is fixed at the start
//! for an option that takes effect at the next start. An option that takes
//! effect while the title runs is changed the way the title's menu pages
//! change a setting: at the entry of the condition of the settings
//! manager's update ([`asking`]), which the title asks every frame, a copy
//! of the current block with the new value goes to the manager's set. The set keeps it as
//! pending, which the update then commits through the apply, or, for a
//! field of the title's restart list, as restart-pending with a frame
//! reset asked for, which the render thread commits at its next frame
//! boundary before it makes the renderer's resources again
//! (`bogdy_game::settings::When::Reset`).

mod file;
mod menu;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};

use bogdy_game::hooks::SettingsManager;
use bogdy_game::settings::{BLOCK_SIZE, Kind, SETTINGS, Setting, Target, When, size, size_of};

pub use menu::{
    BACK, CONFIRM, DOWN, FIRST_PERSON, LEFT, NEXT_PAGE, PREV_PAGE, RIGHT, TOGGLE, UP, input, is_open,
    is_open_relaxed,
};
#[cfg(test)]
pub use menu::set_menu_open_for_test;

/// An option's value: one of its choices, or `None`, the title's own (the
/// layer's, for one of the layer's options).
type Pick = Option<usize>;

struct Opt {
    def: &'static Setting,
    /// The file's value.
    wanted: Pick,
    /// What this run puts into the title: the file's value at the start for
    /// an option that takes effect at the next start, the last one given to
    /// the title for one that takes effect at once.
    running: Pick,
    /// A change of an option that takes effect at once, waiting for the
    /// manager's next update.
    queued: Option<Pick>,
    /// The title's own value as its blocks carry it where ours is not in
    /// them (read at its first apply for every option).
    title: Option<f64>,
    /// The environment's value, when a variable fixes the option: its text
    /// and the number.
    env: Option<(String, f64)>,
    /// VIctory Bogdy's own value for a title field left at default
    /// ([`seeds`]).
    seed: Option<Seed>,
}

/// A value VIctory Bogdy puts into a title field the file leaves at
/// default: `value` itself, or with `floor` the title's own value but at
/// least `value`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seed {
    value: f64,
    floor: bool,
}

impl Seed {
    fn resolve(self, title: Option<f64>) -> f64 {
        match title {
            Some(t) if self.floor => t.max(self.value),
            _ => self.value,
        }
    }
}

/// VIctory Bogdy beta.22's played defaults ('b22h'; set 'b22f' measured more
/// real frames a second in every draw band than beta.21's): small far
/// objects culled sooner (the RDNA 3 PC-quality 1.35 against the title's
/// 1.0), far cars simpler, grass without shadows, and the title's texture,
/// tree and far-tree (imposter) levels at least 2 (Series S runs 1, 0, 0).
/// The fields are the same members of the title's settings object our
/// beta.22 patched (`lodScale` +0xd4 = block 0x524, `smallCullThreshold`
/// +0x10c, `vehicleLodBias` +0x184, `shadowGrassShadows` +0x154,
/// `textureQuality` +0x84, `treeQuality` +0x178, `imposterQuality` +0x180,
/// each from the block's system part at +0x450).
const DEFAULT_SEEDS: &str = "vehicle_lod_bias=0.5,shadow_grass_shadows=0,texture_quality>=2,\
                             directional_shadow_quality=1,local_shadow_quality=1,reflection_quality=1,shadow_long_shadows=0,\n                             lod_scale=1.5";

/// `BOGDY_TAA_BYPASS=1` (v1.2 experiment, default off): the title's own
/// temporal anti-aliasing is seeded to 0 where the file and the menu leave it
/// at default, so a picture that DLSS or FSR already smooths in time is not
/// smoothed twice (a suspected cause of smear behind fast objects, the rear of
/// a car). A value the user sets (file, menu) always
/// wins over a seed, as with every seed. Idea: larp b76c36ce / larp-amd
/// 798bcfd4 (GPL-3.0, "TAA bypass under an external upscaler"), here as a
/// plain seed of the settings field, not tied to the upscaler being on.
fn with_taa_bypass(mut seeds: Vec<(&'static str, Seed)>, on: bool) -> Vec<(&'static str, Seed)> {
    if on && !seeds.iter().any(|(k, _)| *k == "taa") {
        seeds.push(("taa", Seed { value: 0.0, floor: false }));
    }
    seeds
}

/// The title fields VIctory Bogdy sets where the file leaves them at default:
/// `VICTORY_TITLE_DEFAULTS=key=value,key>=value,...` (keys of the file; `>=`
/// keeps a higher value of the title's), unset: [`DEFAULT_SEEDS`]; `0`,
/// `off` or empty: none, the title's own values as bogdy left them.
fn seeds(asked: Option<&str>) -> Vec<(&'static str, Seed)> {
    let text = match asked.map(str::trim) {
        None => DEFAULT_SEEDS,
        Some(t) if t.is_empty() || t == "0" || t.eq_ignore_ascii_case("off") => return Vec::new(),
        Some(t) => t,
    };
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (key, value, floor) = match part.split_once(">=") {
            Some((k, v)) => (k, v, true),
            None => match part.split_once('=') {
                Some((k, v)) => (k, v, false),
                None => {
                    tracing::error!(
                        "settings: VICTORY_TITLE_DEFAULTS: `{part}` HAS NO VALUE and is IGNORED (not key=value). In a .cmd file an unquoted `>=` is a redirect that eats the value: write set \"VICTORY_TITLE_DEFAULTS=...\" with quotes"
                    );
                    continue;
                }
            },
        };
        let key = key.trim();
        let Some(def) = SETTINGS
            .iter()
            .find(|s| s.key == key && matches!(s.target, Target::Field { .. }))
        else {
            tracing::warn!("settings: VICTORY_TITLE_DEFAULTS: `{key}` is not a title field of the file, ignored");
            continue;
        };
        match value.trim().parse::<f64>() {
            Ok(value) if value.is_finite() => out.push((def.key, Seed { value, floor })),
            _ => tracing::error!(
                "settings: VICTORY_TITLE_DEFAULTS: `{part}` HAS NO NUMBER and is IGNORED (check the quoting of `>=` in the .cmd file)"
            ),
        }
    }
    out
}

impl Opt {
    /// The number this run writes, if any.
    fn written(&self) -> Option<f64> {
        self.env
            .as_ref()
            .map(|e| e.1)
            .or_else(|| self.running.map(|i| self.def.choices[i].value))
    }

    /// What this run puts into the title's block given the title's own
    /// value there: [`Self::written`], else VIctory Bogdy's seed.
    fn put_value(&self, title: Option<f64>) -> Option<f64> {
        self.written().or_else(|| self.seed.map(|s| s.resolve(title)))
    }

    /// When a change takes effect in this run. One of the layer's own
    /// options does not go through the title's settings manager.
    fn when(&self, live: bool) -> When {
        match self.def.when {
            When::Now | When::Reset if !live && self.def.target.in_block() => {
                When::Start("no hook of the condition of the settings manager's update")
            }
            When::Reset
                if matches!(self.def.target, Target::Upscaler | Target::UpscalerScale | Target::FsrVersion)
                    && !bogdy_gpu::dlss::live() =>
            {
                When::Start("neither DLSS nor FSR is there, or no hook of the title's frame reset")
            }
            w => w,
        }
    }

    fn text(&self, pick: Pick) -> String {
        match pick {
            Some(i) => self.def.choices[i].text.to_owned(),
            None if let Some(ours) = self.def.target.layer_default() => format!("default ({ours})"),
            None if let Some(seed) = self.seed => format!("default ({})", self.number(seed.resolve(self.title))),
            None => match self.title {
                Some(v) => format!("title ({})", self.number(v)),
                None => "title".to_owned(),
            },
        }
    }

    /// Display text for the F10 overlay menu (localised, unlike [`Self::text`]).
    fn display_text(&self, pick: Pick) -> String {
        if self.def.target == Target::PadReset {
            return bogdy_core::i18n::text("menu.pad.reset_value").to_owned();
        }
        match pick {
            Some(i) => display_choice(self.def.target, self.def.choices[i].text),
            None if let Some(ours) = self.def.target.layer_default() => {
                let default_word = bogdy_core::i18n::text("menu.value.default");
                let ours_label = match self.def.target {
                    // On an NVIDIA card DLSS is the default where it is there.
                    Target::Upscaler if bogdy_gpu::vendor::is_nvidia() && bogdy_gpu::dlss::dlss_ready() => {
                        "DLSS".to_owned()
                    }
                    Target::FrameGenerator if bogdy_gpu::vendor::is_nvidia() && bogdy_gpu::dlssfg::dlss_can() => {
                        "DLSS".to_owned()
                    }
                    Target::Upscaler | Target::FrameGenerator => {
                        "FSR".to_owned()
                    }
                    _ => display_choice(self.def.target, ours),
                };
                format!("{default_word} ({ours_label})")
            }
            None if let Some(seed) = self.seed => {
                let default_word = bogdy_core::i18n::text("menu.value.default");
                format!("{default_word} ({})", self.number(seed.resolve(self.title)))
            }
            None => {
                let title_word = bogdy_core::i18n::text("menu.value.title");
                match self.title {
                    Some(v) => format!("{title_word} ({})", self.number(v)),
                    None => title_word.to_owned(),
                }
            }
        }
    }

    /// A number as its choice's text if one has it.
    fn number(&self, v: f64) -> String {
        if let Some(c) = self.def.choices.iter().find(|c| (c.value - v).abs() < 1e-4) {
            return c.text.to_owned();
        }
        if let Target::OutputSize { .. } = self.def.target {
            let (w, h) = size_of(v);
            return format!("{w}x{h}");
        }
        let t = format!("{v:.3}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

struct State {
    path: PathBuf,
    file: file::File,
    opts: Vec<Opt>,
    menu: menu::Menu,
    /// The title's settings manager as the hooks found it, and whether its
    /// update is hooked (changes at once).
    manager: Option<&'static SettingsManager>,
    live: bool,
    /// The title's first apply was seen.
    applied: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// A change waits for the manager's update: the one thing the update's
/// hook reads while none does.
static QUEUED: AtomicBool = AtomicBool::new(false);
/// The settings manager update's condition was hooked: [`asking`] runs
/// every frame (the LOD scale's hold rides on it).
static LIVE: AtomicBool = AtomicBool::new(false);
/// The world LOD scale the `lod_scale` option asked for, as f32 bits (`0` =
/// nothing asked). Port of larpcity/larp 58a733cb (#1937, GPL-3.0).
static LOD_WANT: AtomicU32 = AtomicU32::new(0);
/// Where the title keeps that scale in the image (`0` until installed).
static LOD_SCALE_AT: AtomicUsize = AtomicUsize::new(0);
/// Corrections said so far, to the log's sixteen lines a run.
static LOD_SAID: AtomicU8 = AtomicU8::new(0);

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The choice of `s` whose text is `value` (any case) or whose number it
/// is; `Some(None)` for `default`, `None` if it is neither.
fn parse(s: &Setting, value: &str) -> Option<Pick> {
    // (`auto` for an option whose default is the layer's automatic choice.)
    if value.eq_ignore_ascii_case("default")
        || (value.eq_ignore_ascii_case("auto") && s.target.layer_default() == Some("auto"))
    {
        return Some(None);
    }
    if let Some(i) = s
        .choices
        .iter()
        .position(|c| c.text.eq_ignore_ascii_case(value))
    {
        return Some(Some(i));
    }
    let n = value.parse::<f64>().ok()?;
    s.choices
        .iter()
        .position(|c| (c.value - n).abs() < 1e-4)
        .map(Some)
}

/// `text` as a number from the least to the most of `choices`.
fn number_within(text: &str, choices: impl Iterator<Item = f64> + Clone) -> Option<f64> {
    let low = choices.clone().fold(f64::INFINITY, f64::min);
    let high = choices.fold(f64::NEG_INFINITY, f64::max);
    text.trim().parse::<f64>().ok().filter(|v| (low..=high).contains(v))
}

#[cfg(test)]
mod number_tests {
    use super::number_within;

    #[test]
    fn fractions_and_negatives_within_the_choices_are_taken() {
        let choices = [-2.0, -1.0, 0.0, 1.0];
        let get = |t| number_within(t, choices.into_iter());
        assert_eq!(get("-0.5"), Some(-0.5));
        assert_eq!(get(" 0.25 "), Some(0.25));
        assert_eq!(get("-3"), None);
        assert_eq!(get("x"), None);
    }
}

/// The environment's value for `s`, if a variable fixes it.
fn env(s: &Setting) -> Option<(String, f64)> {
    let var = s.env?;
    let text = std::env::var(var).ok()?;
    let value = match s.target {
        Target::UpscalerScale => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (0.33..=1.0).contains(v)),
        // A fractional option: any number between its least and most choice.
        Target::Field { kind: Kind::F32, .. } => number_within(&text, s.choices.iter().map(|c| c.value)),
        Target::Field { .. } => text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|r| (1..=1000).contains(r))
            .map(f64::from),
        // One of the option's own values, by its text, or its number; off
        // also leaves the title's upscaler unhooked
        // (`bogdy_gpu::dlss::wanted`).
        Target::Upscaler | Target::FrameGenerator => match text.trim() {
            "0" if s.target == Target::Upscaler => Some(0.0),
            "1" => Some(1.0),
            "2" => Some(2.0),
            "3" if s.target == Target::FrameGenerator => Some(3.0),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        // A strength from 0 to 1, or off.
        Target::Sharpening => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v)),
        },
        Target::Exposure => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (-2.0..=2.0).contains(v)),
        },
        // One of the option's own values, by its text.
        Target::Reflex | Target::DlssPreset => {
            s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(text.trim())).map(|c| c.value)
        }
        // The same, or the variable's numbers: 0 none, 1 or 2 one picture
        // to each frame, 3 two, 4 three.
        Target::FrameGeneration => match text.trim() {
            "0" => Some(0.0),
            "1" | "2" => Some(1.0),
            "3" => Some(2.0),
            "4" => Some(3.0),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        // One of the title's sizes, by its text (`2560x1440`).
        Target::OutputSize { .. } => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(text.trim())).map(|c| c.value),
        // The levels down, 0 to 2 (0 or 1 for a switch), or one of the
        // option's own values.
        Target::TextureDetail | Target::FirstPerson => match text.trim() {
            "0" => Some(0.0),
            "1" => Some(1.0),
            "2" if s.target == Target::TextureDetail => Some(2.0),
            t => s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(t)).map(|c| c.value),
        },
        Target::NvapiCvv | Target::SkipIntro | Target::AntiLag2 => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" | "no" => Some(0.0),
            "1" | "on" | "true" | "yes" => Some(1.0),
            _ => None,
        },
        Target::FpsMode => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "off" => Some(0.0),
            "1" | "on" => Some(1.0),
            "2" | "max" => Some(2.0),
            _ => None,
        },
        Target::Hdr => match text.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" | "no" => Some(0.0),
            "1" | "on" | "true" | "yes" | "auto" => Some(1.0),
            _ => None,
        },
        // A version the runtime's names begin with: 3 or 3.x is 3.1, 4 or
        // 4.x is 4 (`bogdy_gpu::fsr`).
        Target::FsrVersion => match text.trim() {
            t if t == "3" || t.starts_with("3.") => Some(3.1),
            t if t == "4" || t.starts_with("4.") => Some(4.0),
            _ => None,
        },
        // Whatever `bogdy_gpu::host` does not take as borderless is windowed.
        Target::DisplayMode => match text.trim().to_ascii_lowercase().as_str() {
            "borderless" | "borderless-fullscreen" | "borderless_fullscreen" => Some(1.0),
            "fullscreen" | "exclusive" => Some(2.0),
            _ => Some(0.0),
        },
        // As the mouse's reader takes them.
        Target::MouseSensitivity => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.05),
        Target::MouseInvertY => Some(if matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes") {
            1.0
        } else {
            0.0
        }),
        // As the mouse's reader takes it (`AutoCenterMode::parse`).
        Target::VehicleAutoCenter => {
            crate::modules::gameinput::mouse::AutoCenterMode::parse(&text).map(auto_center_value)
        }
        Target::DiscordPresence => Some(if crate::discord::enabled(Some(&text)) { 1.0 } else { 0.0 }),
        Target::Anisotropy => {
            let t = text.trim().trim_end_matches(['x', 'X']);
            Some(match t.parse::<u32>() {
                _ if t.is_empty() => 16.0,
                Ok(n) if (2..=16).contains(&n) => f64::from(n),
                _ => 0.0,
            })
        }
        // A button's name, as the remaps take it; empty or `default` is no
        // remap, the button itself.
        Target::PadButton(n) => match text.trim() {
            t if t.is_empty() || t.eq_ignore_ascii_case("default") => Some(f64::from(n)),
            t => crate::modules::gameinput::padmap::parse_button(t).map(|i| i as f64),
        },
        Target::PadReset => None,
        // One of the modes, by its key (`series-s-fsr`, ...).
        Target::PictureMode | Target::RtPreset => {
            s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(text.trim())).map(|c| c.value)
        }
        Target::Language => {
            let trimmed = text.trim();
            if trimmed.eq_ignore_ascii_case("auto") || trimmed.eq_ignore_ascii_case("system") {
                Some(-1.0)
            } else {
                bogdy_core::i18n::language_tag(trimmed)
                    .and_then(|tag| s.choices.iter().find(|c| c.text.eq_ignore_ascii_case(tag)))
                    .map(|c| c.value)
            }
        }
    };
    match value {
        Some(v) => Some((text.trim().to_owned(), v)),
        None => {
            tracing::warn!("settings: {var}={text} is not a value this option takes, not used");
            None
        }
    }
}

/// Gives the layer the value of one of its own options that takes effect
/// while the title runs (`None`: its default); nothing for the others.
fn ours(target: Target, value: Option<f64>) {
    use bogdy_gpu::reflex::{self, Mode};
    match target {
        Target::Reflex => reflex::set(match value {
            Some(0.0) => Mode::Off,
            Some(2.0) => Mode::Boost,
            _ => Mode::On,
        }),
        Target::FrameGeneration => {
            bogdy_gpu::dlssfg::ask(value.unwrap_or(0.0) as u32);
        }
        Target::Upscaler => bogdy_gpu::dlss::ask_upscaler(value.map(|v| v as u32)),
        Target::UpscalerScale => bogdy_gpu::dlss::ask_scale(value.unwrap_or(0.5)),
        Target::Sharpening => bogdy_gpu::sharpen::ask(value.unwrap_or(0.0)),
        Target::Exposure => bogdy_gpu::planes::ask_exposure(value.unwrap_or(0.0)),
        Target::FrameGenerator => {
            // XeSS makes its own swap chain at the start: asked for at the next start; FSR's generator meanwhile.
            bogdy_gpu::xefg::ask_setting(value == Some(4.0));
            bogdy_gpu::dlssfg::ask_generator(value.map(|v| v as u32).filter(|v| *v != 4));
        }
        Target::TextureDetail => bogdy_gpu::cardmem::ask_texture_drop(value.unwrap_or(0.0) as u32),
        Target::NvapiCvv => bogdy_gpu::nvapi::ask(value.is_some_and(|v| v >= 0.5)),
        // The switch its reader reads (the environment's wins), then read
        // again: taken at the title's next game tick.
        Target::AntiLag2 => {
            bogdy_core::switches::set(
                bogdy_gpu::antilag::SWITCH,
                value.map(|v| if v >= 0.5 { "1" } else { "0" }),
            );
            bogdy_gpu::antilag::changed();
        }
        Target::FirstPerson => crate::firstperson::set(value == Some(1.0)),
        Target::FsrVersion => {
            bogdy_core::switches::set(
                "BOGDY_FSR_VERSION",
                value.map(|v| if v >= 3.5 { "4" } else { "3.1" }),
            );
            bogdy_gpu::dlss::ask_remake();
        }
        Target::DisplayMode => bogdy_core::switches::set(
            "BOGDY_DISPLAY_MODE",
            value.map(|v| match v as u32 {
                1 => "borderless",
                2 => "fullscreen",
                _ => "windowed",
            }),
        ),
        Target::MouseSensitivity => {
            crate::modules::gameinput::mouse::set_sensitivity_from_settings(value.map(|v| v as f32));
        }
        Target::MouseInvertY => {
            crate::modules::gameinput::mouse::set_invert_y_from_settings(value.map(|v| v >= 0.5));
        }
        Target::VehicleAutoCenter => {
            crate::modules::gameinput::mouse::set_vehicle_auto_center_from_settings(value.map(auto_center_mode));
        }
        Target::DiscordPresence => crate::discord::set(value.is_none_or(|v| v >= 0.5)),
        Target::Anisotropy => bogdy_core::switches::set(
            "BOGDY_ANISOTROPY",
            value.map(|v| if v >= 2.0 { "16" } else { "title" }),
        ),
        Target::FpsMode => {
            let preset = fps_preset(value);
            crate::population::set_crowd(preset.map(|p| p.people));
            crate::population::set_traffic(preset.map(|p| p.cars));
        }
        Target::Hdr => bogdy_core::switches::set("BOGDY_HDR", value.map(|v| if v >= 0.5 { "1" } else { "0" })),
        Target::SkipIntro => bogdy_core::switches::set(
            crate::modules::bink::SWITCH,
            value.map(|v| if v >= 0.5 { "1" } else { "0" }),
        ),
        Target::PadButton(n) => {
            let names = bogdy_game::settings::PAD_BUTTON_NAMES;
            bogdy_core::switches::set(
                crate::modules::gameinput::padmap::SWITCHES[usize::from(n)],
                value.and_then(|v| names.get(v as usize).copied()),
            );
            crate::modules::gameinput::padmap::reload();
        }
        // The menu's own action (`menu::reset_pads`).
        Target::PadReset => {}
        Target::Language => {
            const LANG_TAGS: [&str; 9] =
                ["en", "de", "fr", "pl", "tr", "zh-CN", "zh-TW", "es", "pt-BR"];
            let tag = match value {
                Some(v) if v >= 0.0 => LANG_TAGS.get(v as usize).copied(),
                _ => None,
            };
            bogdy_core::i18n::set_language(tag);
        }
        // What the launcher starts the next run as, and what the status says.
        Target::PictureMode => bogdy_core::switches::set(
            "VICTORY_PICTURE_MODE",
            value
                .and_then(|v| bogdy_game::settings::PICTURE_MODES.get(v as usize))
                .map(|m| m.key),
        ),
        // The host's half of the preset (the title's fields are its picks).
        Target::RtPreset => bogdy_gpu::rt_set_lite(
            value
                .and_then(|v| bogdy_game::settings::RT_PRESETS.get(v as usize))
                .is_some_and(|p| p.lite),
        ),
        // NVIDIA's rows only: the preset NGX is asked for at its start.
        Target::DlssPreset => bogdy_core::switches::set("BOGDY_DLSS_PRESET", value.map(dlss_preset_text)),
        Target::Field { .. } | Target::OutputSize { .. } => {}
    }
}

/// The `vehicle_auto_center` value of a mode: 0 off, 1 on, 2 auto.
fn auto_center_value(mode: crate::modules::gameinput::mouse::AutoCenterMode) -> f64 {
    use crate::modules::gameinput::mouse::AutoCenterMode;
    match mode {
        AutoCenterMode::Off => 0.0,
        AutoCenterMode::On => 1.0,
        AutoCenterMode::Auto => 2.0,
    }
}

/// The mode of a `vehicle_auto_center` value ([`auto_center_value`]'s inverse).
fn auto_center_mode(value: f64) -> crate::modules::gameinput::mouse::AutoCenterMode {
    use crate::modules::gameinput::mouse::AutoCenterMode;
    if value >= 1.5 {
        AutoCenterMode::Auto
    } else if value >= 0.5 {
        AutoCenterMode::On
    } else {
        AutoCenterMode::Off
    }
}

#[cfg(test)]
#[test]
fn vehicle_auto_center_values_round_trip_through_their_modes() {
    use crate::modules::gameinput::mouse::AutoCenterMode;
    for mode in [AutoCenterMode::Off, AutoCenterMode::On, AutoCenterMode::Auto] {
        assert_eq!(auto_center_mode(auto_center_value(mode)), mode);
    }
}

/// The `BOGDY_DLSS_PRESET` text of a `dlss_preset` value: `auto`, else the
/// preset's letter.
fn dlss_preset_text(value: f64) -> &'static str {
    const LETTERS: [&str; 15] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O"];
    match value as usize {
        n @ 1..=15 => LETTERS[n - 1],
        _ => "auto",
    }
}

/// VIctory Bogdy V2.0: the card the rows are for: an NVIDIA card's
/// generation, anything else [`bogdy_game::settings::Gpu::Other`] (every row
/// as before).
fn rows_gpu() -> bogdy_game::settings::Gpu {
    match bogdy_gpu::vendor::nvidia_arch() {
        Some(arch) => bogdy_game::settings::Gpu::Nvidia { dlss_fg: arch.dlss_fg(), multi_frame: arch.multi_frame() },
        None => bogdy_game::settings::Gpu::Other,
    }
}

/// The options picture mode `mode` (an index of
/// [`bogdy_game::settings::PICTURE_MODES`]) sets, as (index into `opts`,
/// pick); those a variable fixes are left out (the variable wins).
fn picture_mode_picks(opts: &[Opt], mode: usize) -> Vec<(usize, Pick)> {
    let Some(m) = bogdy_game::settings::PICTURE_MODES.get(mode) else {
        return Vec::new();
    };
    sets_picks(opts, m.sets)
}

/// The options ray-tracing preset `preset` (an index of
/// [`bogdy_game::settings::RT_PRESETS`]) sets, as [`picture_mode_picks`].
fn rt_preset_picks(opts: &[Opt], preset: usize) -> Vec<(usize, Pick)> {
    bogdy_game::settings::RT_PRESETS.get(preset).map_or_else(Vec::new, |p| sets_picks(opts, p.sets))
}

/// `sets` (the file's key and value) as (index into `opts`, pick); those a
/// variable fixes are left out.
fn sets_picks(opts: &[Opt], sets: &[(&str, &str)]) -> Vec<(usize, Pick)> {
    sets
        .iter()
        .filter_map(|(key, value)| {
            let o = opts.iter().position(|o| o.def.key == *key)?;
            if opts[o].env.is_some() {
                return None;
            }
            Some((o, parse(opts[o].def, value)?))
        })
        .collect()
}

/// The strength `fps_mode`'s value names; none for off.
fn fps_preset(value: Option<f64>) -> Option<&'static bogdy_game::settings::FpsPreset> {
    let i = value.filter(|v| *v >= 0.5)? as usize;
    bogdy_game::settings::FPS_MODES.get(i.saturating_sub(1))
}

/// The console's name in the menu.
fn console_name(series_s: bool) -> &'static str {
    if series_s { "Series S" } else { "Series X" }
}

/// The picture mode's status: the console of this run, and the one the
/// mode asks the launcher for, when that is the other one.
fn picture_status() -> String {
    let now = crate::console::current() == crate::console::Console::SeriesS;
    let asked = bogdy_core::switches::var("VICTORY_PICTURE_MODE")
        .and_then(|k| bogdy_game::settings::picture_mode(&k))
        .map(|m| m.console == "series-s");
    match asked {
        Some(next) if next != now => bogdy_core::i18n::format(
            "status.picture_mode_next",
            &[&console_name(now), &console_name(next)],
        ),
        _ => bogdy_core::i18n::format("status.picture_mode_running", &[&console_name(now)]),
    }
}

fn display_choice(target: Target, text: &str) -> String {
    if target == Target::Language {
        return bogdy_core::i18n::language_name(text).unwrap_or(text).to_owned();
    }
    if let Target::PadButton(_) = target {
        return pad_button_name(text);
    }
    if target == Target::PictureMode && text != "custom" {
        return bogdy_core::i18n::lookup(&format!("menu.choice.picture_mode.{}", text.replace('-', "_")))
            .unwrap_or(text)
            .to_owned();
    }
    let key = match text {
        "custom" => Some("menu.default.picture_custom"),
        "ultra quality" => Some("menu.choice.ultra_quality"),
        "off" => Some("menu.choice.off"),
        "on" => Some("menu.choice.on"),
        "low" => Some("menu.choice.low"),
        "medium" => Some("menu.choice.medium"),
        "high" => Some("menu.choice.high"),
        "ultra" => Some("menu.choice.ultra"),
        "quality" => Some("menu.choice.quality"),
        "balanced" => Some("menu.choice.balanced"),
        "performance" => Some("menu.choice.performance"),
        "ultra performance" => Some("menu.choice.ultra_performance"),
        "boost" => Some("menu.choice.boost"),
        "full" => Some("menu.choice.full"),
        "1 level down" => Some("menu.choice.1_level_down"),
        "2 levels down" => Some("menu.choice.2_levels_down"),
        "auto" => Some("menu.choice.auto"),
        "title" => Some("menu.value.title"),
        "windowed" => Some("menu.choice.windowed"),
        "borderless" => Some("menu.choice.borderless"),
        "fullscreen" => Some("menu.choice.fullscreen"),
        "controls.ini, else 1" => Some("menu.default.controls_ini"),
        _ => None,
    };
    key.map_or_else(|| text.to_owned(), |k| bogdy_core::i18n::text(k).to_owned())
}

/// A gamepad button's name in the menu (`PAD_BUTTON_NAMES`' `text`): the
/// sticks' clicks, View, Menu and the d-pad in the menu's language.
fn pad_button_name(text: &str) -> String {
    let key = match text {
        "LS" => "pad.button.ls",
        "RS" => "pad.button.rs",
        "View" => "pad.button.view",
        "Menu" => "pad.button.menu",
        "Up" => "pad.button.up",
        "Down" => "pad.button.down",
        "Left" => "pad.button.left",
        "Right" => "pad.button.right",
        _ => return text.to_owned(),
    };
    bogdy_core::i18n::text(key).to_owned()
}

/// What gamepad button `n` gives the title now, for the menu.
fn pad_status(n: u8) -> String {
    use crate::modules::gameinput::padmap::{self, Origin};
    let (to, origin) = padmap::now(usize::from(n));
    let name = pad_button_name(bogdy_game::settings::PAD_BUTTON_NAMES[to]);
    match origin {
        Origin::Off => bogdy_core::i18n::text("status.pad_remap_off").to_owned(),
        Origin::Environment => bogdy_core::i18n::format(
            "status.pad_now_env",
            &[&name, &padmap::SWITCHES[usize::from(n)]],
        ),
        Origin::ControlsIni => bogdy_core::i18n::format("status.pad_now_controls", &[&name]),
        Origin::Settings | Origin::Default => bogdy_core::i18n::format("status.pad_now", &[&name]),
    }
}

/// How one of the layer's own options stands, where it can say: a line
/// for the menu, empty with nothing to say.
fn ours_status(target: Target) -> String {
    match target {
        Target::Reflex => bogdy_gpu::reflex::status(),
        Target::AntiLag2 => bogdy_gpu::antilag::status(),
        Target::FrameGeneration => bogdy_gpu::dlssfg::status(),
        Target::Upscaler | Target::UpscalerScale => bogdy_gpu::dlss::status(),
        Target::Sharpening => bogdy_gpu::sharpen::status(),
        Target::Exposure => bogdy_gpu::planes::exposure_status(),
        Target::FrameGenerator => bogdy_gpu::dlssfg::status(),
        Target::TextureDetail => bogdy_gpu::cardmem::texture_drop_status(),
        Target::NvapiCvv => bogdy_gpu::nvapi::status(),
        Target::FsrVersion => bogdy_gpu::dlss::status(),
        Target::DiscordPresence => crate::discord::status(),
        Target::PadButton(n) => pad_status(n),
        Target::PictureMode => picture_status(),
        Target::RtPreset => format!("host refits moving structures every {} frame(s)", bogdy_gpu::rt_refit_every()),
        Target::DlssPreset => bogdy_gpu::dlss::status(),
        Target::VehicleAutoCenter => {
            let mode = crate::modules::gameinput::mouse::vehicle_auto_center_mode();
            if mode != crate::modules::gameinput::mouse::AutoCenterMode::On && !crate::vehicle::auto_center_hook_active() {
                format!("now {} (camera hook not placed: at the next start)", mode.as_str())
            } else {
                format!("now {}", mode.as_str())
            }
        }
        Target::PadReset
        | Target::Language
        | Target::FirstPerson
        | Target::DisplayMode
        | Target::MouseSensitivity
        | Target::MouseInvertY
        | Target::Anisotropy
        | Target::SkipIntro
        | Target::Hdr
        | Target::FpsMode
        | Target::Field { .. }
        | Target::OutputSize { .. } => String::new(),
    }
}

/// Writes the file's text, through a new file put in its place.
fn save(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("ini.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// The size the title lays its UI out in at an output size `(w, h)` other
/// than 3840x2160 (its legacy UI flag, +0x638, and size, +0x63C/+0x640):
/// 2160 high and of the output's aspect (3840x2160 at 16:9; 3440x1440
/// 5160x2160, 5120x1440 7680x2160). The title anchors its menus and HUD to
/// that size's edges at their 16:9 scale, so at 21:9 or 32:9 they reach the
/// picture's edges, and the UI plane it presents has the picture's aspect.
/// `BOGDY_UI_SIZE=WxH` gives another (3840x2160: the UI kept to 16:9).
/// The UI size the title actually uses at output `(w, h)`: 3840x2160 at a 3840x2160 output
/// (its stock layout: the legacy UI size is written only for other sizes, see `put`), else
/// [`ui_size_for`]. (V2.1 audit: the UI pool must be sized from this one, not from
/// `BOGDY_UI_SIZE` at 3840x2160.)
pub fn ui_size_used(w: u32, h: u32) -> (u32, u32) {
    if (w, h) == (3840, 2160) { (3840, 2160) } else { ui_size_for(w, h) }
}

pub fn ui_size_for(w: u32, h: u32) -> (u32, u32) {
    static GIVEN: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    let given = *GIVEN.get_or_init(|| {
        std::env::var("BOGDY_UI_SIZE")
            .ok()
            .and_then(|v| {
                let (w, h) = v.trim().split_once(['x', 'X'])?;
                Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
            })
            .filter(|&(w, h): &(u32, u32)| (640..=7680).contains(&w) && (360..=4320).contains(&h))
    });
    given.unwrap_or_else(|| bogdy_game::settings::ui_size_for(w, h))
}

/// Returns the explicitly requested output resolution `(width, height)` from
/// `BOGDY_RESOLUTION` or `settings.ini`, or `None` when left at default.
pub fn requested_resolution() -> Option<(u32, u32)> {
    let guard = state();
    let s = guard.as_ref()?;
    for o in &s.opts {
        if matches!(o.def.target, Target::OutputSize { .. }) {
            let val = o
                .env
                .as_ref()
                .map(|(_, v)| *v)
                .or_else(|| o.running.map(|i| o.def.choices[i].value));
            if let Some(v) = val {
                return Some(size_of(v));
            }
        }
    }
    None
}

/// Reads the settings file at `path`, writing it with its defaults first
/// if there is none, and says in the log what it changes. Call before the
/// title runs.
pub fn load(path: PathBuf) {
    // VIctory Bogdy V2.0: the rows for this card (every row as before but on NVIDIA's).
    let rows = bogdy_game::settings::offered(rows_gpu());
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let text = file::default_text(&rows);
            match save(&path, &text) {
                Ok(()) => println!(
                    "settings       {} written with its defaults",
                    path.display()
                ),
                Err(e) => tracing::warn!(
                    "settings: {} not written ({e}), the defaults are used",
                    path.display()
                ),
            }
            text
        }
        Err(e) => {
            tracing::warn!(
                "settings: {} not read ({e}), the defaults are used",
                path.display()
            );
            String::new()
        }
    };
    let file = file::File::parse(&text);
    let taa_bypass = std::env::var("BOGDY_TAA_BYPASS").is_ok_and(|v| v.trim() == "1");
    bogdy_gpu::v12::note("TAA_BYPASS", bogdy_gpu::v12::on_off(taa_bypass));
    let seeded = with_taa_bypass(seeds(std::env::var("VICTORY_TITLE_DEFAULTS").ok().as_deref()), taa_bypass);
    let mut opts: Vec<Opt> = rows
        .iter()
        .copied()
        .map(|def| Opt {
            def,
            wanted: None,
            running: None,
            queued: None,
            title: None,
            env: env(def),
            seed: seeded.iter().find(|(k, _)| *k == def.key).map(|(_, s)| *s),
        })
        .collect();
    if !seeded.is_empty() {
        let list: Vec<String> = seeded
            .iter()
            .map(|(k, s)| format!("{k}{}{}", if s.floor { ">=" } else { "=" }, s.value))
            .collect();
        println!(
            "settings       VIctory Bogdy defaults for title fields left at default: {} (VICTORY_TITLE_DEFAULTS=0: none)",
            list.join(", ")
        );
    }
    for line in file.strays() {
        tracing::warn!(
            "settings: {} line {line}: not a `key = value` line, ignored",
            path.display()
        );
    }
    for e in file.entries() {
        let Some(o) = opts.iter_mut().find(|o| o.def.key == e.key) else {
            if bogdy_game::settings::nvidia_only_key(e.key) {
                tracing::debug!("settings: {} line {}: `{}` is an NVIDIA card's, left alone", path.display(), e.line, e.key);
                continue;
            }
            tracing::warn!(
                "settings: {} line {}: unknown key `{}`, ignored",
                path.display(),
                e.line,
                e.key
            );
            continue;
        };
        match parse(o.def, e.value) {
            Some(pick) => o.wanted = pick,
            None => tracing::warn!(
                "settings: {} line {}: `{}` is not a value of {} ({}), ignored",
                path.display(),
                e.line,
                e.value,
                e.key,
                file::values(o.def)
            ),
        }
    }
    // A picture mode the environment fixes (`VICTORY_PICTURE_MODE`) sets its
    // options over the file's, as a variable wins over the file. One the file
    // gives set them when it was picked in the menu, which wrote them.
    if let Some(pm) = opts.iter().position(|o| o.def.target == Target::PictureMode)
        && let Some((text, v)) = opts[pm].env.clone()
    {
        let picks = picture_mode_picks(&opts, v as usize);
        for &(o, pick) in &picks {
            opts[o].wanted = pick;
        }
        println!(
            "settings       picture mode {text} (VICTORY_PICTURE_MODE): {}",
            picks
                .iter()
                .map(|&(o, pick)| format!("{}={}", opts[o].def.key, opts[o].text(pick)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    // A ray-tracing preset the environment fixes (`VICTORY_RT_PRESET`) sets
    // its options over the file's, as the picture mode's.
    if let Some(rp) = opts.iter().position(|o| o.def.target == Target::RtPreset)
        && let Some((text, v)) = opts[rp].env.clone()
    {
        let picks = rt_preset_picks(&opts, v as usize);
        for &(o, pick) in &picks {
            opts[o].wanted = pick;
        }
        println!(
            "settings       ray tracing {text} (VICTORY_RT_PRESET): {}",
            picks
                .iter()
                .map(|&(o, pick)| format!("{}={}", opts[o].def.key, opts[o].text(pick)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    for o in &mut opts {
        o.running = o.wanted;
        // A variable its reader reads itself wins there: the settings give
        // nothing for it.
        let value = if o.def.target.reader_reads_env() && o.env.is_some() {
            None
        } else {
            o.written()
        };
        if o.def.target != Target::Language || value.is_some() {
            ours(o.def.target, value);
        }
    }
    if let Some(fm) = opts.iter().position(|o| o.def.target == Target::FpsMode) {
        let value = opts[fm].env.as_ref().map(|(_, v)| *v).or_else(|| opts[fm].written());
        if let Some(preset) = fps_preset(value) {
            let picks = sets_picks(&opts, preset.sets);
            for &(o, pick) in &picks {
                opts[o].running = pick;
            }
            println!(
                "settings       FPS mode: people {}%, cars {}%, {}",
                (preset.people * 100.0).round(),
                (preset.cars * 100.0).round(),
                picks
                    .iter()
                    .map(|&(o, pick)| format!("{}={}", opts[o].def.key, opts[o].text(pick)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    let set: Vec<String> = opts
        .iter()
        .filter(|o| o.wanted.is_some())
        .map(|o| format!("{}={}", o.def.key, o.text(o.wanted)))
        .collect();
    let fixed: Vec<String> = opts
        .iter()
        .filter_map(|o| {
            o.env
                .as_ref()
                .map(|(t, _)| format!("{}={t} ({})", o.def.key, o.def.env.unwrap_or_default()))
        })
        .collect();
    println!(
        "settings       {}: {}{}",
        path.display(),
        if set.is_empty() {
            "every option at default (the title's own values)".to_owned()
        } else {
            format!(
                "{} of {} options set: {}",
                set.len(),
                opts.len(),
                set.join(", ")
            )
        },
        if fixed.is_empty() {
            String::new()
        } else {
            format!("; fixed by the environment: {}", fixed.join(", "))
        }
    );
    for o in opts.iter().filter(|o| matches!(o.def.target, Target::OutputSize { .. })) {
        let given = match (&o.env, o.running) {
            (Some((_, v)), _) => format!("{} from {}", o.number(*v), o.def.env.unwrap_or_default()),
            (None, Some(i)) => format!("{} from {}", o.def.choices[i].text, path.display()),
            (None, None) => "the title's own, its saved setting".to_owned(),
        };
        println!("resolution     the title's output size this run: {given}");
    }
    *state() = Some(State {
        path,
        file,
        opts,
        menu: menu::Menu::default(),
        manager: None,
        live: false,
        applied: false,
    });
}

/// The title's settings manager is hooked: its apply always, its update's
/// condition if `live` (else every change waits for the next start).
pub fn hooked(manager: &'static SettingsManager, live: bool) {
    LIVE.store(live, Ordering::Relaxed);
    if let Some(s) = state().as_mut() {
        s.manager = Some(manager);
        s.live = live;
    }
    #[cfg(feature = "diagnostics")]
    if live {
        let _ = count::TABLE.set(manager);
        bogdy_gpu::on_report(count::report);
    }
}

/// Whether the title's update's condition is hooked ([`asking`] runs every
/// frame, with the LOD scale's hold in it).
pub fn live() -> bool {
    LIVE.load(Ordering::Relaxed)
}

/// Where the title keeps its world LOD scale, in the image
/// (`bogdy_game::hooks::LodScale`).
pub fn lod_scale_at(at: usize) {
    LOD_SCALE_AT.store(at, Ordering::Relaxed);
}

/// The value the `lod_scale` option asks this run for, `None` for the
/// title's own (`0` = nothing asked).
fn lod_want(want: Option<f64>) {
    LOD_WANT.store(want.map_or(0, |v| (v as f32).to_bits()), Ordering::Relaxed);
}

/// One look at the title's world LOD scale and its correction: the value
/// found before the write, when it wrote. Nothing is touched while nothing
/// is asked for, and an equal value is not written again.
fn lod_hold(want: u32, at: usize) -> Option<u32> {
    if want == 0 || at == 0 {
        return None;
    }
    // SAFETY: the global the table names, in the image at `at` (the table's
    // RVA plus the base, stored before the title ran): a f32, read and
    // written as the u32 the title's own store makes it.
    let was = unsafe { (at as *const u32).read_volatile() };
    if was == want {
        return None;
    }
    // SAFETY: as above; the same width and alignment the title stores it with.
    unsafe { (at as *mut u32).write_volatile(want) };
    Some(was)
}

/// Whether a correction may be said: sixteen lines a run, then silence.
fn lod_say(said: &AtomicU8) -> bool {
    let n = said.load(Ordering::Relaxed);
    if n >= 16 {
        return false;
    }
    said.store(n + 1, Ordering::Relaxed);
    true
}

/// One hold of the title's world LOD scale: what the `lod_scale` option
/// asked for is put back whenever the title has replaced it (its LOD
/// start-up stores 1.0, a subsystem init 0.0, and the per-frame consumer
/// divides by it). Called at the entry of the settings manager update's
/// condition (every frame in the world), or from a thread when that
/// condition is not watched.
pub fn lod_scale_once() {
    let want = LOD_WANT.load(Ordering::Relaxed);
    let Some(was) = lod_hold(want, LOD_SCALE_AT.load(Ordering::Relaxed)) else {
        return;
    };
    if lod_say(&LOD_SAID) {
        tracing::info!(
            "settings: object detail distance put back to {} (the title's LOD start-up stored {})",
            f32::from_bits(want),
            f32::from_bits(was)
        );
    }
}

/// Diagnostics: what the hooks of the manager's update and of its condition
/// saw since the last report, so a run's log says whether a change made in
/// the menu was given, held by a flag of the manager ([`asking`] gives
/// nothing while either is set), and committed by an update.
#[cfg(feature = "diagnostics")]
mod count {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use bogdy_game::hooks::SettingsManager;

    /// The manager's offsets, read at every entry without the state's lock.
    pub(super) static TABLE: OnceLock<&'static SettingsManager> = OnceLock::new();
    /// Updates entered, and times the update's condition was asked.
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static ASKED: AtomicU64 = AtomicU64::new(0);
    /// Of them, with the pending flag set and with the restart flag set at
    /// entry, whether or not a change of ours waited.
    static PENDING: AtomicU64 = AtomicU64::new(0);
    static RESTART: AtomicU64 = AtomicU64::new(0);
    /// Of them, with a change of ours waiting, and of those held by a flag.
    static WAITING: AtomicU64 = AtomicU64::new(0);
    static HELD: AtomicU64 = AtomicU64::new(0);
    /// Sets of ours given, and of those the title took as no change.
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    static UNCHANGED: AtomicU64 = AtomicU64::new(0);

    /// At the update's entry.
    ///
    /// # Safety
    /// As [`super::updating`].
    pub(super) unsafe fn entered(manager: usize) {
        CALLS.fetch_add(1, Relaxed);
        let Some(m) = TABLE.get() else { return };
        // SAFETY: the manager's flag bytes (the caller; offsets of the table).
        let (pending, restart) = unsafe {
            (
                ((manager + m.pending_flag_at) as *const u8).read() != 0,
                ((manager + m.restart_flag_at) as *const u8).read() != 0,
            )
        };
        PENDING.fetch_add(u64::from(pending), Relaxed);
        RESTART.fetch_add(u64::from(restart), Relaxed);
    }

    pub(super) fn asked() {
        ASKED.fetch_add(1, Relaxed);
    }

    pub(super) fn waiting() {
        WAITING.fetch_add(1, Relaxed);
    }

    pub(super) fn held() {
        HELD.fetch_add(1, Relaxed);
    }

    pub(super) fn given(changed: bool) {
        GIVEN.fetch_add(1, Relaxed);
        UNCHANGED.fetch_add(u64::from(!changed), Relaxed);
    }

    /// The report's line: when the update ran or a change of ours waits.
    pub(super) fn report() {
        let take = |c: &AtomicU64| c.swap(0, Relaxed);
        let (calls, asked) = (take(&CALLS), take(&ASKED));
        let (pending, restart) = (take(&PENDING), take(&RESTART));
        let (waiting, held) = (take(&WAITING), take(&HELD));
        let (given, unchanged) = (take(&GIVEN), take(&UNCHANGED));
        let queued = super::QUEUED.load(Relaxed);
        if calls == 0 && given == 0 && !queued {
            return;
        }
        tracing::debug!(
            "settings manager's update since the last report: {calls} calls, at entry the pending flag set in \
             {pending} and the restart flag in {restart}; its condition asked {asked} times, {waiting} with a \
             change of ours waiting, {held} of them held by a flag; {given} sets given ({unchanged} taken as no \
             change); a change of ours waiting now: {}",
            if queued { "yes" } else { "no" }
        );
    }
}

/// Reads a field of a settings block.
///
/// # Safety
/// `block` must be a settings block of [`BLOCK_SIZE`] bytes.
unsafe fn read(block: *const u8, at: usize, kind: Kind) -> f64 {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => f64::from(p.read()),
            Kind::U32 => f64::from(p.cast::<u32>().read_unaligned()),
            Kind::I32 => f64::from(p.cast::<i32>().read_unaligned()),
            Kind::F32 => f64::from(p.cast::<f32>().read_unaligned()),
        }
    }
}

/// Writes a field of a settings block.
///
/// # Safety
/// As [`read`], and the block writable.
unsafe fn write(block: *mut u8, at: usize, kind: Kind, v: f64) {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => p.write(u8::from(v != 0.0)),
            Kind::U32 => p.cast::<u32>().write_unaligned(v as u32),
            Kind::I32 => p.cast::<i32>().write_unaligned(v as i32),
            Kind::F32 => p.cast::<f32>().write_unaligned(v as f32),
        }
    }
}

/// The value an option has in a settings block; `None` for one of the
/// layer's own options.
///
/// # Safety
/// As [`read`].
unsafe fn get(block: *const u8, target: Target) -> Option<f64> {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => Some(read(block, at, kind)),
            Target::OutputSize { width_at, height_at } => Some(size(
                read(block, width_at, Kind::U32) as u32,
                read(block, height_at, Kind::U32) as u32,
            )),
            Target::UpscalerScale
            | Target::Reflex
            | Target::AntiLag2
            | Target::Upscaler
            | Target::Sharpening
            | Target::Exposure
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::TextureDetail
            | Target::NvapiCvv
            | Target::FirstPerson
            | Target::Language
            | Target::FsrVersion
            | Target::DisplayMode
            | Target::MouseSensitivity
            | Target::MouseInvertY
            | Target::VehicleAutoCenter
            | Target::DiscordPresence
            | Target::Anisotropy
            | Target::SkipIntro
            | Target::Hdr
            | Target::FpsMode
            | Target::PadButton(_)
            | Target::PadReset
            | Target::PictureMode
            | Target::RtPreset
            | Target::DlssPreset => None,
        }
    }
}

/// Puts an option's value into a settings block; nothing for one of the
/// layer's own options.
///
/// # Safety
/// As [`write`].
unsafe fn put(block: *mut u8, target: Target, v: f64) {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => write(block, at, kind, v),
            Target::OutputSize { width_at, height_at } => {
                let (w, h) = size_of(v);
                write(block, width_at, Kind::U32, f64::from(w));
                write(block, height_at, Kind::U32, f64::from(h));
                // When rendering below 4K (e.g. 2560x1440 or 1920x1080 on Series X), enable
                // the title's legacy 4K UI layout flag (+0x638) and size (+0x63C/+0x640) so
                // HUD/menus scale properly and match the patched UI memory pool (Issues #7, #14).
                if (w, h) != (3840, 2160) {
                    let (uw, uh) = ui_size_for(w, h);
                    write(block, 0x638, Kind::Bool, 1.0);
                    write(block, 0x63C, Kind::U32, f64::from(uw));
                    write(block, 0x640, Kind::U32, f64::from(uh));
                }
            }
            Target::UpscalerScale
            | Target::Reflex
            | Target::AntiLag2
            | Target::Upscaler
            | Target::Sharpening
            | Target::Exposure
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::TextureDetail
            | Target::NvapiCvv
            | Target::FirstPerson
            | Target::Language
            | Target::FsrVersion
            | Target::DisplayMode
            | Target::MouseSensitivity
            | Target::MouseInvertY
            | Target::VehicleAutoCenter
            | Target::DiscordPresence
            | Target::Anisotropy
            | Target::SkipIntro
            | Target::Hdr
            | Target::FpsMode
            | Target::PadButton(_)
            | Target::PadReset
            | Target::PictureMode
            | Target::RtPreset
            | Target::DlssPreset => {}
        }
    }
}

/// At the entry of `frame_settings_mgr_apply(manager, block, flag)`: our
/// values into `block`, which the title is about to make current; the
/// title's own values read from it first where ours are not in it.
///
/// # Safety
/// `block` must be the title's settings block, [`BLOCK_SIZE`] bytes,
/// writable, and not read by another thread meanwhile.
pub unsafe fn applying(block: *mut u8) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let first = !s.applied;
    s.applied = true;
    let mut ours = Vec::new();
    for o in &mut s.opts {
        if o.def.key == "lod_scale" {
            // V1.4: the file's choice, else the default seed (V1.6-test6: 1.5,
            // objects and trees stay detailed farther; V1.4/V1.5 had 0.75, about
            // 2000 fewer draws a frame in traffic).
            lod_want(o.written().or_else(|| o.seed.map(|seed| seed.resolve(None))));
        }
        // SAFETY: the caller's block.
        let Some(was) = (unsafe { get(block, o.def.target) }) else {
            continue;
        };
        // (The title's own value: the one read at the first apply, else this one.)
        match o.put_value(o.title.or(Some(was))) {
            None => o.title = Some(was),
            Some(v) => {
                if first {
                    o.title = Some(was);
                }
                // SAFETY: as above, and writable (the caller).
                unsafe { put(block, o.def.target, v) };
                if first {
                    ours.push(format!(
                        "{} {} (the title's {})",
                        o.def.key,
                        o.number(v),
                        o.number(was)
                    ));
                }
                if o.def.env == Some("BOGDY_FRAME_RATE") && o.env.is_some() && was != v {
                    println!(
                        "frame rate     the title's settings held a cap of {was} frames a second: made {v} (BOGDY_FRAME_RATE)"
                    );
                }
            }
        }
    }
    if first {
        // Diagnostics: what the block holds for the far-tree levels once ours are in,
        // so a seed that did not take (empty or dropped) is seen in the log.
        let mut tree = Vec::new();
        for o in &s.opts {
            if matches!(
                o.def.key,
                "tree_quality" | "imposter_quality" | "tex_lod_scale_slod1" | "tex_lod_scale_slod2"
                    | "tex_lod_scale_slod3" | "tex_lod_scale_slod4" | "tree_tessellation_enabled"
            ) {
                // SAFETY: the caller's block.
                let now = unsafe { get(block, o.def.target) };
                tree.push(format!(
                    "{}={} ({})",
                    o.def.key,
                    now.map_or_else(|| "n/a".to_owned(), |v| o.number(v)),
                    if o.seed.is_some() || o.written().is_some() { "seeded" } else { "NOT seeded: the title's own" }
                ));
            }
        }
        tracing::info!("settings: far-tree levels in the title's block after seeding: {}", tree.join(", "));
        println!(
            "settings       the title's first settings apply: {}",
            if ours.is_empty() {
                "nothing of ours in it".to_owned()
            } else {
                format!("ours put in: {}", ours.join(", "))
            }
        );
    }
}

/// At the entry of `frame_settings_mgr_update(manager)`, in a diagnostics
/// build: counted.
///
/// # Safety
/// `manager` must be the title's settings manager.
#[cfg(feature = "diagnostics")]
pub unsafe fn updating(manager: usize) {
    // SAFETY: the caller's.
    unsafe { count::entered(manager) };
}

/// At the entry of `frame_settings_mgr_needs_update(manager)`: a change
/// waiting to take effect in this run goes to the manager's set in a copy
/// of its current block, unless the manager holds a pending or a
/// restart-pending block of its own (then at a later frame).
///
/// The place is the title's: the manager's update is a node of a job
/// graph the title begins every frame, and this function is the node's
/// condition. With the settings file idle and nothing pending it answers
/// no and the update is not entered, which is every frame of the world;
/// the update itself is no place to hand a change over. The condition is
/// asked every frame, after the frame before's run of the graph was waited
/// for and before this one's update can be queued, so the set races with
/// no update, and its answer then has the pending flag the set raised:
/// the update commits the change in the same frame. A change of the
/// restart list needs no update (`bogdy_game::settings::When::Reset`).
///
/// # Safety
/// `manager` must be the title's settings manager, at the entry of its
/// update's condition.
pub unsafe fn asking(manager: usize) {
    lod_scale_once();
    #[cfg(feature = "diagnostics")]
    count::asked();
    if !QUEUED.load(Ordering::Acquire) {
        return;
    }
    #[cfg(feature = "diagnostics")]
    count::waiting();
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let Some(m) = s.manager else { return };
    // SAFETY: the manager's flag bytes (the caller; offsets of the table).
    let busy = unsafe {
        ((manager + m.pending_flag_at) as *const u8).read() != 0
            || ((manager + m.restart_flag_at) as *const u8).read() != 0
    };
    if busy {
        #[cfg(feature = "diagnostics")]
        count::held();
        return;
    }
    // Aligned as the title's own blocks; a copy the title only reads.
    let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
    let block = copy.as_mut_ptr().cast::<u8>();
    // SAFETY: the manager's current block, BLOCK_SIZE bytes; written only
    // on this thread (by the apply).
    unsafe {
        std::ptr::copy_nonoverlapping((manager + m.current_at) as *const u8, block, BLOCK_SIZE)
    };
    let mut given = Vec::new();
    for o in &mut s.opts {
        let Some(pick) = o.queued.take() else {
            continue;
        };
        o.running = pick;
        if o.def.target.in_block()
            && let Some(v) = pick
                .map(|i| o.def.choices[i].value)
                .or_else(|| o.seed.map(|s| s.resolve(o.title)))
                .or(o.title)
        {
            // SAFETY: our copy, BLOCK_SIZE bytes.
            unsafe { put(block, o.def.target, v) };
            given.push(format!("{}={}", o.def.key, o.number(v)));
        }
    }
    QUEUED.store(false, Ordering::Release);
    drop(guard);
    if given.is_empty() {
        return;
    }
    // SAFETY: the manager's vtable and its set slot (the table); the set
    // reads the copy (frame_settings_copy into its pending block) and does
    // not keep it.
    let changed = unsafe {
        let vtable = *(manager as *const usize);
        let set: extern "system" fn(usize, usize) -> u8 =
            std::mem::transmute(*((vtable + m.set_slot) as *const usize));
        set(manager, block as usize)
    };
    #[cfg(feature = "diagnostics")]
    count::given(changed & 1 != 0);
    println!(
        "settings       given at once to the title's settings manager ({}): {}{}",
        thread(),
        given.join(", "),
        if changed & 1 != 0 {
            ""
        } else {
            "; it took no change"
        }
    );
    drop(copy);
}

/// The calling thread, for the log.
fn thread() -> String {
    // SAFETY: a plain query.
    let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    format!("thread {id}")
}

#[cfg(test)]
mod lod_tests {
    use std::sync::atomic::{AtomicU8, Ordering};

    use super::{lod_hold, lod_say};

    #[test]
    fn should_correct_only_a_differing_lod_value_and_say_it_sixteen_times() {
        let mut cell = 1.0f32.to_bits();
        let at = std::ptr::addr_of_mut!(cell) as usize;
        let read = || unsafe { (at as *const u32).read_volatile() };
        assert_eq!(lod_hold(0.85f32.to_bits(), at), Some(1.0f32.to_bits()));
        assert_eq!(f32::from_bits(read()), 0.85);
        assert_eq!(lod_hold(0.85f32.to_bits(), at), None);
        assert_eq!(lod_hold(0, at), None);
        assert_eq!(lod_hold(0.85f32.to_bits(), 0), None);
        let said = AtomicU8::new(0);
        for _ in 0..16 {
            assert!(lod_say(&said));
        }
        assert!(!lod_say(&said));
        assert_eq!(said.load(Ordering::Relaxed), 16);
    }
}

#[cfg(test)]
mod seed_tests {
    use super::{Seed, seeds};

    #[test]
    fn should_seed_the_b22h_values_when_unset() {
        let s = seeds(None);
        let get = |k: &str| s.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
        // V1.3: nothing of trees or small objects; those made trees pop in.
        assert_eq!(get("small_cull_threshold"), None);
        assert_eq!(get("vehicle_lod_bias"), Some(Seed { value: 0.5, floor: false }));
        assert_eq!(get("shadow_grass_shadows"), Some(Seed { value: 0.0, floor: false }));
        assert_eq!(get("texture_quality"), Some(Seed { value: 2.0, floor: true }));
        assert_eq!(get("tree_quality"), None);
        assert_eq!(get("imposter_quality"), None);
        assert_eq!(get("reflection_quality"), Some(Seed { value: 1.0, floor: false }));
        // V1.6-test6: a longer object detail distance by default.
        assert_eq!(get("lod_scale"), Some(Seed { value: 1.5, floor: false }));
        assert_eq!(s.len(), 8);
    }

    #[test]
    fn should_seed_nothing_when_off() {
        assert!(seeds(Some("0")).is_empty());
        assert!(seeds(Some("off")).is_empty());
        assert!(seeds(Some(" ")).is_empty());
    }

    #[test]
    fn should_skip_unknown_keys_and_layer_options() {
        let s = seeds(Some("nope=1, sharpening=0.5, lod_scale=0.75, tree_quality>=x"));
        assert_eq!(s, vec![("lod_scale", Seed { value: 0.75, floor: false })]);
    }

    #[test]
    fn should_keep_a_higher_title_value_under_a_floor() {
        let floor = Seed { value: 2.0, floor: true };
        assert_eq!(floor.resolve(Some(3.0)), 3.0);
        assert_eq!(floor.resolve(Some(1.0)), 2.0);
        assert_eq!(floor.resolve(None), 2.0);
        assert_eq!(Seed { value: 1.35, floor: false }.resolve(Some(4.0)), 1.35);
    }
}
#[cfg(test)]
mod pad_tests {
    use super::{SETTINGS, Target, file, parse};

    fn pad_setting(key: &str) -> &'static bogdy_game::settings::Setting {
        SETTINGS.iter().find(|s| s.key == key).expect("a pad option")
    }

    #[test]
    fn should_read_a_button_name_in_the_file_as_its_choice() {
        let a = pad_setting("pad_a");
        assert_eq!(parse(a, "default"), Some(None));
        assert_eq!(parse(a, "B"), Some(Some(1)));
        assert_eq!(parse(a, "right"), Some(Some(13)));
        assert_eq!(parse(a, "7"), Some(Some(7)));
        assert_eq!(parse(a, "Z"), None);
    }

    #[test]
    fn should_write_every_pad_button_but_not_the_reset_into_the_file() {
        let text = file::default_text(&SETTINGS.iter().collect::<Vec<_>>());
        assert!(text.contains("[controls]"));
        for s in SETTINGS.iter().filter(|s| matches!(s.target, Target::PadButton(_))) {
            assert!(text.contains(&format!("{} = default", s.key)), "{} missing", s.key);
        }
        assert!(!text.contains("pad_reset"));
    }
}
#[cfg(test)]
mod picture_mode_tests {
    use bogdy_game::settings::{PICTURE_MODES, SETTINGS, Target};

    use super::{Opt, parse, picture_mode_picks};

    fn opts() -> Vec<Opt> {
        SETTINGS
            .iter()
            .map(|def| Opt { def, wanted: None, running: None, queued: None, title: None, env: None, seed: None })
            .collect()
    }

    #[test]
    fn should_write_the_menus_30_fps_cap_over_the_titles_own() {
        let mut opts = opts();
        let o = opts.iter_mut().find(|o| o.def.key == "frame_rate").unwrap();
        o.running = o.def.choices.iter().position(|c| c.text == "30");
        assert_eq!(o.put_value(Some(60.0)), Some(30.0));
        // BOGDY_FRAME_RATE wins over the menu.
        o.env = Some(("60".to_owned(), 60.0));
        assert_eq!(o.put_value(Some(30.0)), Some(60.0));
    }

    fn pick_of(opts: &[Opt], picks: &[(usize, super::Pick)], key: &str) -> Option<String> {
        picks
            .iter()
            .find(|(o, _)| opts[*o].def.key == key)
            .map(|&(o, p)| p.map_or_else(|| "default".to_owned(), |i| opts[o].def.choices[i].text.to_owned()))
    }

    #[test]
    fn should_set_every_rt_option_of_each_preset() {
        let opts = opts();
        for (i, p) in bogdy_game::settings::RT_PRESETS.iter().enumerate() {
            assert_eq!(super::rt_preset_picks(&opts, i).len(), p.sets.len(), "{}", p.key);
        }
        let off = super::rt_preset_picks(&opts, 0);
        assert_eq!(pick_of(&opts, &off, "rt_dynamic_shadows").as_deref(), Some("off"));
        assert_eq!(pick_of(&opts, &off, "bvh_quality").as_deref(), Some("low"));
        let full = super::rt_preset_picks(&opts, 2);
        assert_eq!(pick_of(&opts, &full, "rt_directional_shadows").as_deref(), Some("default"));
    }

    #[test]
    fn should_set_every_option_of_each_mode() {
        let opts = opts();
        for (i, m) in PICTURE_MODES.iter().enumerate() {
            assert_eq!(picture_mode_picks(&opts, i).len(), m.sets.len(), "{}", m.key);
        }
    }

    #[test]
    fn should_render_1080p_into_1440p_when_1080p_fsr() {
        let opts = opts();
        let mode = PICTURE_MODES.iter().position(|m| m.key == "1080p-fsr").unwrap();
        let picks = picture_mode_picks(&opts, mode);
        assert_eq!(pick_of(&opts, &picks, "resolution").as_deref(), Some("2560x1440"));
        assert_eq!(pick_of(&opts, &picks, "upscaler").as_deref(), Some("fsr"));
        let scale = opts.iter().find(|o| o.def.key == "upscaler_mode").unwrap();
        let at = parse(scale.def, "ultra quality").unwrap().unwrap();
        assert!((scale.def.choices[at].value * 1440.0 - 1080.0).abs() < 1e-9);
    }

    #[test]
    fn should_turn_frame_generation_off_when_no_pc_upscaler() {
        let opts = opts();
        for (i, m) in PICTURE_MODES.iter().enumerate() {
            let picks = picture_mode_picks(&opts, i);
            if pick_of(&opts, &picks, "upscaler").as_deref() == Some("off") {
                assert_eq!(pick_of(&opts, &picks, "frame_generation").as_deref(), Some("off"), "{}", m.key);
            }
        }
    }

    #[test]
    fn should_leave_out_options_a_variable_fixes() {
        let mut opts = opts();
        let res = opts.iter().position(|o| o.def.key == "resolution").unwrap();
        opts[res].env = Some(("1920x1080".to_owned(), 0.0));
        let mode = PICTURE_MODES.iter().position(|m| m.key == "native-1440p").unwrap();
        let picks = picture_mode_picks(&opts, mode);
        assert!(picks.iter().all(|&(o, _)| o != res));
        assert!(!picks.is_empty());
    }

    #[test]
    fn should_set_nothing_when_custom_or_unknown() {
        assert!(picture_mode_picks(&opts(), PICTURE_MODES.len()).is_empty());
    }

    #[test]
    fn should_take_the_mode_by_its_key_from_the_variable() {
        let def = SETTINGS.iter().find(|s| s.target == Target::PictureMode).unwrap();
        assert_eq!(parse(def, "1080p-to-1440p"), Some(Some(2)));
        assert_eq!(parse(def, "default"), Some(None));
        assert_eq!(parse(def, "series-z"), None);
    }
}

#[cfg(test)]
mod taa_bypass_tests {
    use super::*;

    #[test]
    fn should_seed_taa_to_zero_only_when_on_and_not_already_seeded() {
        let base = seeds(None);
        assert!(!with_taa_bypass(base.clone(), false).iter().any(|(k, _)| *k == "taa"));
        let on = with_taa_bypass(base.clone(), true);
        let taa: Vec<_> = on.iter().filter(|(k, _)| *k == "taa").collect();
        assert_eq!(taa.len(), 1);
        assert_eq!(taa[0].1, Seed { value: 0.0, floor: false });
        assert_eq!(on.len(), base.len() + 1);
        // A seed the user named keeps its value.
        let named = with_taa_bypass(seeds(Some("taa=1")), true);
        assert_eq!(named.iter().filter(|(k, _)| *k == "taa").count(), 1);
        assert_eq!(named[0].1.value, 1.0);
    }
}
#[cfg(test)]
mod fps_mode_tests {
    use bogdy_game::settings::{FPS_MODES, SETTINGS};

    #[test]
    fn every_option_of_fps_mode_is_one_the_file_takes() {
        for preset in FPS_MODES {
            for (key, value) in preset.sets {
                let s = SETTINGS.iter().find(|s| s.key == *key).unwrap_or_else(|| panic!("no option {key}"));
                assert!(super::parse(s, value).flatten().is_some() || super::parse(s, value).is_some(), "{key}={value}");
            }
            assert!(preset.people > 0.0 && preset.people <= 1.0 && preset.cars > 0.0 && preset.cars <= 1.0);
        }
    }
}
