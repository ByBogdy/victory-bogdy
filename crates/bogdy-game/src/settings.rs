//! The title's graphics settings the layer offers the player (the
//! settings file and the menu over the game, `bogdy_hle::settings`):
//! where each lies in the title's settings block, its type, the values
//! offered, and when a change reaches the picture.
//!
//! The block (0x6F8 bytes) is the one `frame_settings_mgr_apply` takes
//! and makes current: a profile part at +0x10 and the system part at
//! +0x450, whose graphics part is at +0x460, its advanced graphics part
//! at +0x4E0 and its video part at +0x628. Offsets here are of the
//! block, as read in the title's code.

/// The size of a settings block.
pub const BLOCK_SIZE: usize = 0x6F8;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One byte, 0 or 1.
    Bool,
    U32,
    I32,
    F32,
}

/// What an option sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A field of the title's settings block, at this offset.
    Field { at: usize, kind: Kind },
    /// The render size while an upscaler of ours answers the title's, as
    /// a part of the output size (`apps/bogdy` `fsr_render_size`).
    UpscalerScale,
    /// The driver's low latency mode (`bogdy_gpu::reflex`): 0 off, 1 on,
    /// 2 on with boost.
    Reflex,
    /// VIctory Bogdy: AMD Radeon Anti-Lag 2 (`bogdy_gpu::antilag`,
    /// `VICTORY_ANTILAG2`): 0 off, 1 on (AMD cards only).
    AntiLag2,
    /// What answers the title's upscaler (`bogdy_gpu::dlss`): 0 the
    /// title's own, 1 DLSS, 2 FSR.
    Upscaler,
    /// The upscaled picture's sharpening (`bogdy_gpu::sharpen`): 0 off
    /// to 1.
    Sharpening,
    /// Live exposure brightness offset in EV (`bogdy_gpu::planes`): -2.0 to +2.0.
    Exposure,
    /// The pictures frame generation makes to each of the title's frames
    /// (`bogdy_gpu::dlssfg`): 0 none, 1 to 3.
    FrameGeneration,
    /// What generates them (`bogdy_gpu::dlssfg`): 1 DLSS, 2 FSR.
    FrameGenerator,
    /// The levels below the title's choice every streamed texture is asked
    /// for (`bogdy_gpu::cardmem` `ask_texture_drop`): 0 to 2.
    TextureDetail,
    /// Opt-in NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR /
    /// expanded BAR1 (> 256 MiB) when D3D12 `GPU_UPLOAD` is unavailable: 0 off, 1 on.
    NvapiCvv,
    /// The title's first-person view (`bogdy_hle::firstperson`): 0 off,
    /// 1 on.
    FirstPerson,
    /// Display language for the layer's menu, overlay and advisor
    /// (`bogdy_core::i18n`): index into `LANGUAGE_TAGS`, or `None` for auto.
    Language,
    /// A size, two u32 fields of the title's settings block: the width at
    /// `width_at`, the height at `height_at`. Its choices' values are
    /// [`size`]'s.
    OutputSize { width_at: usize, height_at: usize },
    /// The AMD FSR version FSR's runtime is asked for
    /// (`BOGDY_FSR_VERSION`, `bogdy_gpu::fsr`): `None` the runtime's own
    /// pick, 3.1 or 4.
    FsrVersion,
    /// The window's mode at start (`BOGDY_DISPLAY_MODE`, `bogdy_gpu::host`):
    /// 0 windowed, 1 borderless, 2 full screen.
    DisplayMode,
    /// The mouse's look sensitivity (`BOGDY_MOUSE_SENS`,
    /// `bogdy_hle::modules::gameinput::mouse`).
    MouseSensitivity,
    /// The mouse's vertical look inverted (`BOGDY_MOUSE_INVERT_Y`): 0 off,
    /// 1 on.
    MouseInvertY,
    /// The vehicle camera's auto-center (`BOGDY_VEHICLE_AUTO_CENTER`,
    /// `bogdy_hle::vehicle`): 0 off, 1 on (the title's own), 2 auto (held
    /// free 1.5 s after mouse motion).
    VehicleAutoCenter,
    /// VIctory Bogdy's Discord Rich Presence (`VICTORY_DISCORD_PRESENCE`,
    /// `bogdy_hle::discord`): 0 off, 1 on.
    DiscordPresence,
    /// The least anisotropy of the title's anisotropic samplers
    /// (`BOGDY_ANISOTROPY`, `bogdy_gpu::sampler`): 0 the title's own, 16.
    Anisotropy,
    /// The intro videos skipped (`VICTORY_SKIP_INTRO`,
    /// `bogdy_hle::modules::bink`): 0 off, 1 on.
    SkipIntro,
    /// HDR10 output (`BOGDY_HDR`, `bogdy_gpu::hdr`): 0 off, 1 auto (on
    /// while Windows shows the display in HDR).
    Hdr,
    /// VIctory Bogdy's FPS mode (`BOGDY_FPS_MODE`): 0 off, 1 on, 2 max.
    /// Fewer people and cars ([`FPS_MODES`]) and cheaper shadows,
    /// reflections and small objects; texture and detail distances stay.
    FpsMode,
    /// What the gamepad button [`PAD_BUTTON_NAMES`]`[n]` gives the title
    /// (`VICTORY_PAD_<NAME>`, `bogdy_hle::modules::gameinput::padmap`): the
    /// index of another of those buttons; default, itself.
    PadButton(u8),
    /// The menu's action that puts every [`Target::PadButton`] back to its
    /// default. Never written to the file.
    PadReset,
    /// VIctory Bogdy's picture mode (`VICTORY_PICTURE_MODE`, [`PICTURE_MODES`]):
    /// the index of a mode, which sets the console the launcher starts the
    /// title as and the picture options of [`PictureMode::sets`] together.
    PictureMode,
    /// VIctory Bogdy's ray-tracing preset (`VICTORY_RT_PRESET`, [`RT_PRESETS`]):
    /// the index of a preset, which sets the title's ray-tracing options of
    /// [`RtPreset::sets`] together and the host's bottom-level update rate
    /// (`bogdy_gpu::rt::set_lite`). Never removes ray tracing from the build.
    RtPreset,
    /// VIctory Bogdy V2.0, NVIDIA cards only: DLSS's preset
    /// (`BOGDY_DLSS_PRESET`, `bogdy_gpu::dlss`): 0 auto (by mode), else
    /// NGX's preset number (5 E, 10 J ... 13 M); default the card's.
    DlssPreset,
}

/// The gamepad buttons a [`Target::PadButton`] remaps, by index: the
/// file's and the environment's names (Xbox layout).
pub const PAD_BUTTON_NAMES: [&str; 14] =
    ["A", "B", "X", "Y", "LB", "RB", "LS", "RS", "View", "Menu", "Up", "Down", "Left", "Right"];

impl Target {
    /// The text of what the layer does with one of its own options left
    /// at default; `None` for a field of the title's, whose default is the
    /// title's value.
    pub const fn layer_default(self) -> Option<&'static str> {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } => None,
            Target::Upscaler => Some("FSR"),
            Target::UpscalerScale => Some("performance"),
            Target::Sharpening => Some("off"),
            Target::Exposure => Some("0.0 EV"),
            Target::Reflex => Some("on"),
            Target::AntiLag2 => Some("off"),
            Target::FrameGeneration => Some("off"),
            Target::FrameGenerator => Some("FSR"),
            Target::TextureDetail => Some("full"),
            Target::NvapiCvv => Some("off"),
            Target::Language => Some("auto"),
            Target::FirstPerson => Some("off"),
            Target::FsrVersion => Some("auto"),
            Target::DisplayMode => Some("windowed"),
            Target::MouseSensitivity => Some("controls.ini, else 1"),
            Target::MouseInvertY => Some("off"),
            Target::VehicleAutoCenter => Some("controls.ini, else on"),
            Target::DiscordPresence => Some("on"),
            Target::Anisotropy => Some("16x"),
            Target::SkipIntro => Some("off"),
            Target::Hdr => Some("auto"),
            Target::FpsMode => Some("off"),
            Target::PadButton(n) => Some(PAD_BUTTON_NAMES[n as usize]),
            Target::PadReset => Some("reset"),
            Target::PictureMode => Some("custom"),
            Target::RtPreset => Some("custom"),
            Target::DlssPreset => Some("the card's"),
        }
    }

    /// Whether it is only an action of the menu, not an option of the file.
    pub const fn menu_only(self) -> bool {
        matches!(self, Target::PadReset)
    }

    /// Whether the part of the layer it changes reads the option's
    /// environment variable itself (so the settings give it nothing while
    /// the variable is set: the variable wins).
    pub const fn reader_reads_env(self) -> bool {
        matches!(
            self,
            Target::FsrVersion
                | Target::AntiLag2
                | Target::DisplayMode
                | Target::MouseSensitivity
                | Target::MouseInvertY
                | Target::VehicleAutoCenter
                | Target::Anisotropy
                | Target::SkipIntro
                | Target::Hdr
                | Target::FpsMode
                | Target::PadButton(_)
                | Target::DlssPreset
        )
    }

    /// Whether it sets fields of the title's settings block (else it is one
    /// of the layer's own options).
    pub const fn in_block(self) -> bool {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } => true,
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
            | Target::DlssPreset => false,
        }
    }
}

/// One of VIctory Bogdy's picture modes, the launcher's picture choice of
/// beta.22 (`VICTORY_MENU_PICTURE`) as this layer's options make it: the
/// console the launcher starts the title as (`scripts/PLAY_AMD.ps1` reads
/// `picture_mode` from the settings file, or `VICTORY_PICTURE_MODE`), and
/// the options a pick of it in the menu sets, as the file's key and value.
/// Frame generation is its own option, as in beta.22; a mode without a PC
/// upscaler turns it off, since it needs one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureMode {
    /// The file's value, and the `picture_mode` choice's text.
    pub key: &'static str,
    /// `series-s` or `series-x`: the launcher's `--console`.
    pub console: &'static str,
    pub sets: &'static [(&'static str, &'static str)],
}

/// The modes, in the order of the `picture_mode` choices.
pub const PICTURE_MODES: &[PictureMode] = &[
    // Series S with AMD FSR in place of the title's upscaler (beta.22's
    // recommended picture, FSR at quality).
    PictureMode {
        key: "series-s-fsr",
        console: "series-s",
        sets: &[("resolution", "default"), ("upscaler", "fsr"), ("upscaler_mode", "quality"), ("scaling_mode", "default")],
    },
    // Series S with the title's own upscaler.
    PictureMode {
        key: "series-s",
        console: "series-s",
        sets: &[
            ("resolution", "default"),
            ("upscaler", "off"),
            ("scaling_mode", "default"),
            ("frame_generation", "off"),
        ],
    },
    // Series X, 2560x1440 output, the scene at 1920x1080 (3/4) by the
    // title's own upscaler.
    PictureMode {
        key: "1080p-to-1440p",
        console: "series-x",
        sets: &[
            ("resolution", "2560x1440"),
            ("upscaler", "off"),
            ("scaling_mode", "3/4"),
            ("frame_generation", "off"),
        ],
    },
    // Series X, the 1920x1080 scene upscaled to 2560x1440 by AMD FSR (0.75).
    PictureMode {
        key: "1080p-fsr",
        console: "series-x",
        sets: &[
            ("resolution", "2560x1440"),
            ("upscaler", "fsr"),
            ("upscaler_mode", "ultra quality"),
            ("scaling_mode", "default"),
        ],
    },
    // Series X, 2560x1440 output and scene (the most GPU).
    PictureMode {
        key: "native-1440p",
        console: "series-x",
        sets: &[
            ("resolution", "2560x1440"),
            ("upscaler", "off"),
            ("scaling_mode", "1/1"),
            ("frame_generation", "off"),
        ],
    },
    // Series X as the title has it.
    PictureMode {
        key: "series-x",
        console: "series-x",
        sets: &[
            ("resolution", "default"),
            ("upscaler", "off"),
            ("scaling_mode", "default"),
            ("frame_generation", "off"),
        ],
    },
];

/// One of VIctory Bogdy's ray-tracing presets: the title's ray-tracing
/// options it sets (the file's key and value) and whether the host updates
/// moving bottom levels every other frame (`lite`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtPreset {
    /// The `ray_tracing` choice's text.
    pub key: &'static str,
    pub sets: &'static [(&'static str, &'static str)],
    /// Bottom-level updates (refits) every other frame on the host.
    pub lite: bool,
}

/// The presets, in the order of the `ray_tracing` choices. The title's
/// `rt_*` fields are untested (their offsets are the settings block's, what
/// each value does in the renderer was not read): `off` sets every one of
/// them to its lowest value and `bvh_quality` to low; `lite` keeps the
/// sun's ray-traced shadows at medium and turns the rest down, and refits
/// moving structures every other frame; `full` gives the fields back to
/// the title (its own values) and refits every frame.
/// One strength of [`Target::FpsMode`].
pub struct FpsPreset {
    /// The part of the people and of the cars the title makes.
    pub people: f32,
    pub cars: f32,
    /// Options (the file's key and value) held while it is on.
    pub sets: &'static [(&'static str, &'static str)],
}

/// `fps_mode` on, then max.
pub const FPS_MODES: &[FpsPreset] = &[
    FpsPreset {
        people: 0.6,
        cars: 0.6,
        sets: &[
            ("local_shadow_quality", "low"),
            ("reflection_quality", "low"),
            ("mirror_quality", "low"),
            ("small_cull_threshold", "1"),
        ],
    },
    FpsPreset {
        people: 0.35,
        cars: 0.4,
        sets: &[
            ("local_shadow_quality", "low"),
            ("reflection_quality", "low"),
            ("mirror_quality", "low"),
            ("small_cull_threshold", "1"),
        ],
    },
];

pub const RT_PRESETS: &[RtPreset] = &[
    RtPreset {
        key: "off",
        sets: &[
            ("rt_directional_shadows", "low"),
            ("rt_local_shadows", "low"),
            ("rt_lod_light_shadows", "off"),
            ("rt_dynamic_shadows", "off"),
            ("bvh_quality", "low"),
        ],
        lite: true,
    },
    RtPreset {
        key: "lite",
        sets: &[
            ("rt_directional_shadows", "medium"),
            ("rt_local_shadows", "low"),
            ("rt_lod_light_shadows", "off"),
            ("rt_dynamic_shadows", "off"),
            ("bvh_quality", "low"),
        ],
        lite: true,
    },
    RtPreset {
        key: "full",
        sets: &[
            ("rt_directional_shadows", "default"),
            ("rt_local_shadows", "default"),
            ("rt_lod_light_shadows", "default"),
            ("rt_dynamic_shadows", "default"),
            ("bvh_quality", "default"),
        ],
        lite: false,
    },
];

/// The mode whose key is `key` (any case).
pub fn picture_mode(key: &str) -> Option<&'static PictureMode> {
    PICTURE_MODES.iter().find(|m| m.key.eq_ignore_ascii_case(key.trim()))
}

/// A size as one number, a [`Choice`]'s value for [`Target::OutputSize`]:
/// width x 65536 + height. Both sides are below 65536, so the number is
/// below 2^32 and an f64 holds it exactly; [`size_of`] gives the two back.
pub const fn size(width: u32, height: u32) -> f64 {
    (width as u64 * 65536 + height as u64) as f64
}

/// The title's UI size for an output size `(w, h)`: 2160 high, as the
/// title's UI is made for, and of the output's aspect, the width even;
/// 3840x2160 for every 16:9 size.
pub fn ui_size_for(w: u32, h: u32) -> (u32, u32) {
    if w == 0 || h == 0 || u64::from(w) * 9 == u64::from(h) * 16 {
        return (3840, 2160);
    }
    let width = (u64::from(w) * 2160).div_ceil(u64::from(h));
    ((width.next_multiple_of(2) as u32).clamp(640, 7680), 2160)
}

/// The width and the height of a number made by [`size`].
pub fn size_of(v: f64) -> (u32, u32) {
    let n = v as u64;
    ((n >> 16) as u32, (n & 0xFFFF) as u32)
}

/// When a changed value reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// While it runs: the title does not list the field among those
    /// whose change needs a restart (`frame_settings_needs_restart_cmp`),
    /// and the change goes the way the title's own changes go (its
    /// settings manager's set, then its commit at the manager's update).
    Now,
    /// While it runs, by the title's frame reset: the title lists the
    /// field among those whose change it keeps apart
    /// (`frame_settings_needs_restart_cmp`). Its settings manager's set
    /// puts such a change into its restart-pending block and asks for a
    /// frame reset; at the next frame boundary the render thread commits
    /// the block, gives the alias pool back, runs the 48 callbacks that
    /// make the targets, pools and passes again from the current
    /// settings, and builds the pool anew (the frame reset).
    /// The change goes to the same set as one that takes
    /// effect at once.
    Reset,
    /// At the next start, for the reason given: the field's only reader
    /// runs once.
    Start(&'static str),
}

/// The page of the menu and the section of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Fields whose effect was read in the title's code, and the layer's
    /// own option.
    Picture,
    /// Fields the title reads whose effect on this host is not known.
    Untested,
    /// The gamepad's buttons (VIctory Bogdy's remaps).
    Controls,
}

/// One value offered: its text in the file and the menu, and the number
/// stored (as the field's kind; for one of the layer's own options, as its
/// [`Target`] says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub text: &'static str,
    pub value: f64,
}

/// One option of the file and the menu.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The file's key (ours, not the title's).
    pub key: &'static str,
    pub page: Page,
    pub label: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub target: Target,
    pub choices: &'static [Choice],
    pub when: When,
    /// An environment variable that sets the same thing and wins over
    /// the file.
    pub env: Option<&'static str>,
}

const fn c(text: &'static str, value: f64) -> Choice {
    Choice { text, value }
}

const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
/// The title's quality levels (its enum table 0x146D70D18 also has
/// Custom 4 and Special 5, which are not offered).
const QUALITY: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0), c("ultra", 3.0)];

const fn field(at: usize, kind: Kind) -> Target {
    Target::Field { at, kind }
}

const fn untested(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    at: usize,
    kind: Kind,
    choices: &'static [Choice],
    when: When,
) -> Setting {
    Setting { key, page: Page::Untested, label, about, target: field(at, kind), choices, when, env: None }
}

/// A [`Target::PadButton`]'s values: the buttons of [`PAD_BUTTON_NAMES`],
/// valued by their index.
const PAD_BUTTONS: &[Choice] = &[
    c("A", 0.0),
    c("B", 1.0),
    c("X", 2.0),
    c("Y", 3.0),
    c("LB", 4.0),
    c("RB", 5.0),
    c("LS", 6.0),
    c("RS", 7.0),
    c("View", 8.0),
    c("Menu", 9.0),
    c("Up", 10.0),
    c("Down", 11.0),
    c("Left", 12.0),
    c("Right", 13.0),
];

const PAD_ABOUT: &str = "What the game gets when this gamepad button is pressed (Xbox names; PlayStation: A cross, B circle, X square, Y triangle). The menu over the game always reads the buttons as they are. Also controls.ini's pad_<button> keys; this file wins over them.";

/// The option of gamepad button `n` of [`PAD_BUTTON_NAMES`].
const fn pad(key: &'static str, label: &'static str, n: u8, env: &'static str) -> Setting {
    Setting {
        key,
        page: Page::Controls,
        label,
        about: PAD_ABOUT,
        target: Target::PadButton(n),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: Some(env),
    }
}

/// Every option, in the order of the file and the menu. Left out of the
/// title's graphics, advanced graphics and video parts: what the layer's
/// presentation decides on this host (adapter and output, the other
/// resolutions, refresh rate, the window, triple buffering) and the HDR
/// fields (the layer's swap chain is not an HDR one).
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "language",
        page: Page::Picture,
        label: "Language",
        about: "Display language for the menu, performance overlay and advisor. Takes effect immediately.",
        target: Target::Language,
        choices: &[
            c("en", 0.0),
            c("de", 1.0),
            c("fr", 2.0),
            c("pl", 3.0),
            c("tr", 4.0),
            c("zh-CN", 5.0),
            c("zh-TW", 6.0),
            c("es", 7.0),
            c("pt-BR", 8.0),
        ],
        when: When::Now,
        env: Some("BOGDY_LANGUAGE"),
    },
    Setting {
        key: "picture_mode",
        page: Page::Picture,
        label: "Picture mode",
        about: "Sets console, resolution, upscaler and render size together: Series S + AMD FSR (fastest), Series S, or Series X at 2560x1440 with its scene at 1080p (game upscaler or AMD FSR) or at 1440p (sharpest, most GPU). Frame generation stays its own option. Custom: each option as set.",
        // PICTURE_MODES: a pick in the menu sets the options of the mode;
        // the console is the launcher's (scripts/PLAY_AMD.ps1).
        target: Target::PictureMode,
        choices: &[
            c("series-s-fsr", 0.0),
            c("series-s", 1.0),
            c("1080p-to-1440p", 2.0),
            c("1080p-fsr", 3.0),
            c("native-1440p", 4.0),
            c("series-x", 5.0),
        ],
        when: When::Start("the launcher starts the game as Series S or Series X"),
        env: Some("VICTORY_PICTURE_MODE"),
    },
    Setting {
        key: "ray_tracing",
        page: Page::Picture,
        label: "Ray tracing",
        about: "Ray-tracing preset, at once: off (the title's ray-traced shadows at their lowest, structures at low quality), lite (sun shadows at medium, the rest low, moving structures updated every other frame: less GPU and CPU) or full (the title's own). Custom: each option as set.",
        // RT_PRESETS: a pick in the menu sets the title's rt_* fields and
        // the host's update rate (bogdy_gpu::rt::set_lite).
        target: Target::RtPreset,
        choices: &[c("off", 0.0), c("lite", 1.0), c("full", 2.0)],
        when: When::Now,
        env: Some("VICTORY_RT_PRESET"),
    },
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolution",
        about: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).",
        // video.resolutionFullscreen: frame_settings_fill_device_cfg copies
        // it into the device config and takes the mode of that size from
        // the title's own fixed list (the five 16:9 sizes; a wider one is
        // put in it at start, bogdy's hooks::mode_list_for_resolution). rdev_init makes the window and the back
        // buffers at the config's size, once; nothing makes the back
        // buffers again for a changed size.
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        choices: &[
            c("3840x2160", size(3840, 2160)),
            // Wider than 16:9 (21:9, 32:9): not in the title's own list;
            // put there at start, the UI laid out for the aspect.
            c("5120x2160", size(5120, 2160)),
            c("5120x1440", size(5120, 1440)),
            c("3840x1600", size(3840, 1600)),
            c("3440x1440", size(3440, 1440)),
            c("2560x1080", size(2560, 1080)),
            c("2560x1440", size(2560, 1440)),
            c("1920x1080", size(1920, 1080)),
            c("1664x936", size(1664, 936)),
            c("1280x720", size(1280, 720)),
        ],
        when: When::Start("the title makes its window and back buffers at this size once, at start"),
        env: Some("BOGDY_RESOLUTION"),
    },
    Setting {
        key: "display_mode",
        page: Page::Picture,
        label: "Display mode",
        about: "The window at start: windowed, or borderless covering the screen. Full screen is borderless too (the layer's swap chain never takes the screen exclusively). Alt+Enter still switches while the game runs.",
        // bogdy_gpu::host: posted to the window thread once the swap chain is
        // made (`WM_APP_BORDERLESS`).
        target: Target::DisplayMode,
        choices: &[c("windowed", 0.0), c("borderless", 1.0), c("fullscreen", 2.0)],
        when: When::Start("the window's mode is set once, when its swap chain is made"),
        env: Some("BOGDY_DISPLAY_MODE"),
    },
    Setting {
        key: "frame_rate",
        page: Page::Picture,
        label: "Frame-rate cap",
        about: "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock. Unlimited asks for 240.",
        // video.frameRateLimit: frame_settings_apply_display_q makes the
        // target interval and the game timer's least step from it at
        // every apply. A true zero is not passed on: the title divides by it.
        target: field(0x660, Kind::U32),
        choices: &[c("30", 30.0), c("40", 40.0), c("60", 60.0), c("120", 120.0), c("unlimited", 240.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_RATE"),
    },
    Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Upscaler",
        about: "What upscales the picture: AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off).",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("fsr", 2.0)],
        when: When::Reset,
        env: Some("BOGDY_UPSCALER"),
    },
    Setting {
        key: "fsr_version",
        page: Page::Picture,
        label: "AMD FSR version",
        about: "The FSR version FSR's runtime runs while FSR upscales: auto, the runtime's own pick (FSR 4 where the card offers it, else 3.1); 3.1 (faster, softer); or 4 (sharper, AMD cards that offer it).",
        // bogdy_gpu::fsr::create reads it at every context the title makes:
        // at start and at each of its frame resets, which the layer asks
        // for while FSR upscales (bogdy_gpu::dlss::ask_remake).
        target: Target::FsrVersion,
        choices: &[c("3.1", 3.1), c("4", 4.0)],
        when: When::Reset,
        env: Some("BOGDY_FSR_VERSION"),
    },
    Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Upscaler mode",
        about: "Render size while DLSS or FSR upscales, each side as a part of the output's: native 1 (sharpest, slowest), ultra quality 0.75, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.",
        target: Target::UpscalerScale,
        choices: &[
            // 1920x1080 of 2560x1440 (the 1080p-fsr picture mode).
            c("native", 1.0),
            c("ultra quality", 0.75),
            c("quality", 2.0 / 3.0),
            c("balanced", 0.58),
            c("performance", 0.5),
            c("ultra performance", 1.0 / 3.0),
        ],
        when: When::Reset,
        env: Some("BOGDY_UPSCALER_SCALE"),
    },
    Setting {
        key: "upscaler_sharpening",
        page: Page::Picture,
        label: "Upscaler sharpening",
        about: "Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. The title's own sharpening never runs with an upscaler.",
        target: Target::Sharpening,
        choices: &[
            c("off", 0.0),
            c("0.1", 0.1),
            c("0.2", 0.2),
            c("0.3", 0.3),
            c("0.4", 0.4),
            c("0.5", 0.5),
            c("0.6", 0.6),
            c("0.7", 0.7),
            c("0.8", 0.8),
            c("0.9", 0.9),
            c("1", 1.0),
        ],
        when: When::Now,
        env: Some("BOGDY_SHARPENING"),
    },
    Setting {
        key: "exposure",
        page: Page::Picture,
        label: "Exposure (EV)",
        about: "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.",
        target: Target::Exposure,
        choices: &[
            c("-2.0", -2.0),
            c("-1.5", -1.5),
            c("-1.0", -1.0),
            c("-0.75", -0.75),
            c("-0.5", -0.5),
            c("-0.25", -0.25),
            c("0.0", 0.0),
            c("+0.25", 0.25),
            c("+0.5", 0.5),
            c("+0.75", 0.75),
            c("+1.0", 1.0),
            c("+1.5", 1.5),
            c("+2.0", 2.0),
        ],
        when: When::Now,
        env: Some("BOGDY_EXPOSURE"),
    },
    Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Frame generation",
        about: "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR makes one). Needs DLSS or FSR upscaling.",
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_GENERATION"),
    },
    Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames: AMD FSR's, MVFG (the layer's own, any card, up to 4x) or Intel XeSS (2x, takes effect at the next start; needs the xess folder's DLLs). FSR and MVFG work live. On RX 9000, after choosing MVFG restart the game once: the layer then paces its frames instead of AMD's swap chain.",
        target: Target::FrameGenerator,
        choices: &[c("fsr", 2.0), c("mvfg", 3.0), c("xess", 4.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_GENERATOR"),
    },
    Setting {
        key: "texture_detail",
        page: Page::Picture,
        label: "Texture detail",
        about: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9).",
        target: Target::TextureDetail,
        choices: &[c("full", 0.0), c("1 level down", 1.0), c("2 levels down", 2.0)],
        when: When::Now,
        env: Some("BOGDY_TEXTURE_DETAIL"),
    },
    Setting {
        key: "anisotropy",
        page: Page::Picture,
        label: "Texture filtering",
        about: "Samplers the title already filters anisotropically filter at 16x (sharper ground and walls at an angle, costs little GPU time), or at the title's own level. Point, linear and shadow samplers are never changed.",
        // bogdy_gpu::sampler::raised_anisotropy: sampler descriptors only,
        // read once at the first one made.
        target: Target::Anisotropy,
        choices: &[c("16x", 16.0), c("title", 0.0)],
        when: When::Start("samplers take it once, when the first one is made"),
        env: Some("BOGDY_ANISOTROPY"),
    },
    Setting {
        key: "first_person",
        page: Page::Picture,
        label: "First-person view",
        about: "The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Game build 1.0.2.1 only.",
        target: Target::FirstPerson,
        choices: SWITCH,
        when: When::Now,
        env: Some("BOGDY_FIRST_PERSON"),
    },
    Setting {
        key: "mouse_sensitivity",
        page: Page::Controls,
        label: "Mouse sensitivity",
        about: "How fast the mouse turns the camera, a factor on the layer's own speed. Default: controls.ini's sensitivity, else 1. Wins over controls.ini.",
        target: Target::MouseSensitivity,
        choices: &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0)],
        when: When::Now,
        env: Some("BOGDY_MOUSE_SENS"),
    },
    Setting {
        key: "mouse_invert_y",
        page: Page::Controls,
        label: "Invert mouse Y",
        about: "Moving the mouse forward looks down instead of up. Default: controls.ini's invert_y, else off. Wins over controls.ini.",
        target: Target::MouseInvertY,
        choices: SWITCH,
        when: When::Now,
        env: Some("BOGDY_MOUSE_INVERT_Y"),
    },
    Setting {
        key: "vehicle_auto_center",
        page: Page::Controls,
        label: "Vehicle camera auto-center",
        about: "On: the vehicle camera swings back behind the car (the game's own). Off: it stays where you left it. Auto: it stays put for 1.5 s after you move the mouse, then centers. F8 cycles it while driving. Default: controls.ini's vehicle_auto_center, else on. Wins over controls.ini. If it was on at start, off or auto take effect at the next start.",
        // bogdy_hle::vehicle: the camera hook is placed at start unless the
        // mode is on; once placed, every mode switches at once.
        target: Target::VehicleAutoCenter,
        choices: &[c("on", 1.0), c("off", 0.0), c("auto", 2.0)],
        when: When::Now,
        env: Some("BOGDY_VEHICLE_AUTO_CENTER"),
    },
    Setting {
        key: "discord_presence",
        page: Page::Picture,
        label: "Discord Rich Presence",
        about: "Shows on your Discord profile that you play BY BOGDY 6 PC EDITION. Local only: it speaks to the Discord app on this PC through its pipe (needs PowerShell 7), no other network.",
        target: Target::DiscordPresence,
        choices: SWITCH,
        when: When::Now,
        env: Some("VICTORY_DISCORD_PRESENCE"),
    },
    Setting {
        key: "fps_mode",
        page: Page::Picture,
        label: "FPS mode",
        about: "More frames a second in busy places. On: 60% of the people and cars, cheaper local shadows, reflections and mirrors, tiny objects not drawn. Max: about 40% of them, with the same cheaper effects. Textures and detail distance stay. Off: the game as set.",
        target: Target::FpsMode,
        choices: &[c("off", 0.0), c("on", 1.0), c("max", 2.0)],
        when: When::Start("FPS mode is put in once, at start"),
        env: Some("BOGDY_FPS_MODE"),
    },
    Setting {
        key: "hdr",
        page: Page::Picture,
        label: "HDR",
        about: "Auto (default): HDR10 output while Windows shows the display in HDR, otherwise SDR. Off: always SDR.",
        // bogdy_gpu::hdr: read once, before the title asks for HDR.
        target: Target::Hdr,
        choices: &[c("off", 0.0), c("auto", 1.0)],
        when: When::Start("the title asks for HDR once, at start"),
        env: Some("BOGDY_HDR"),
    },
    Setting {
        key: "skip_intro",
        page: Page::Picture,
        label: "Skip intro videos",
        about: "The opening videos at start end at once and the game goes straight on. Only the videos named in VICTORY_SKIP_INTRO_LIST; videos in the game (TV, phone, cutscenes) always play.",
        // bogdy_hle::modules::bink: read when each video opens, and the
        // intro plays before the menu can open.
        target: Target::SkipIntro,
        choices: SWITCH,
        when: When::Start("the intro videos play at start, before the menu can open"),
        env: Some("VICTORY_SKIP_INTRO"),
    },
    Setting {
        key: "scaling_mode",
        page: Page::Picture,
        label: "Render scale (title's)",
        about: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.",
        // advancedGraphics.scalingMode: frame_render_ratio_by_mode_q.
        target: field(0x594, Kind::I32),
        choices: &[
            c("1/1", 0.0),
            c("1/2", 1.0),
            c("2/3", 2.0),
            c("3/4", 3.0),
            c("4/5", 4.0),
            c("5/6", 5.0),
            c("7/8", 6.0),
            c("9/10", 7.0),
            c("11/12", 8.0),
            c("14/15", 9.0),
            c("29/30", 10.0),
        ],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "taa",
        page: Page::Picture,
        label: "Temporal anti-aliasing",
        about: "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default).",
        // graphics.taa: frame_settings_apply_sharpen_taa_fsr (> 0, == 1).
        target: field(0x4CC, Kind::I32),
        choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur",
        page: Page::Picture,
        label: "Motion blur",
        about: "The title's motion blur.",
        // advancedGraphics.motionBlur: frame_settings_apply_motion_blur.
        target: field(0x56C, Kind::Bool),
        choices: SWITCH,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur_limit",
        page: Page::Picture,
        label: "Motion blur limit",
        about: "Longest blur, the limit of the motion blur's length (the title's default is 16).",
        // advancedGraphics.motionBlurLimit: read every frame by
        // frame_settings_apply_motion_blur.
        target: field(0x570, Kind::F32),
        choices: &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "motion_blur_scale",
        page: Page::Picture,
        label: "Motion blur scale",
        about: "Strength of the motion blur, a factor on its length (the title's default is 1).",
        target: field(0x574, Kind::F32),
        choices: &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "gamma",
        page: Page::Picture,
        label: "Gamma",
        about: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).",
        // graphics.gamma: frame_render_settings_init_q at the renderer's
        // start, and frame_settings_listener_gamma_q, a listener of the
        // settings manager's, at every apply that changes it.
        target: field(0x490, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
            c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0),
            c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0),
            c("29", 29.0), c("30", 30.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "sync_interval",
        page: Page::Picture,
        label: "Sync interval",
        about: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.",
        // video.vSync: frame_settings_target_fps.
        target: field(0x664, Kind::U32),
        choices: &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)],
        when: When::Reset,
        env: None,
    },
    untested("desired_fps", "Desired frame rate", "A frame rate the title keeps beside the cap; no reader of it was found.", 0x49c, Kind::U32, &[c("30", 30.0), c("40", 40.0), c("60", 60.0)], When::Now),
    untested("directional_shadow_quality", "Sun shadow quality", "Quality of the sun's shadows.", 0x4a0, Kind::I32, QUALITY, When::Reset),
    untested("global_illumination_quality", "Global illumination quality", "Quality of the global illumination.", 0x4a8, Kind::I32, QUALITY, When::Reset),
    untested("graphics_quality_preset", "Graphics quality preset", "The title's graphics preset number; no reader of it was found.", 0x4ac, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("lighting_quality", "Lighting quality", "Quality of the lighting.", 0x4b4, Kind::I32, QUALITY, When::Now),
    untested("local_shadow_quality", "Local shadow quality", "Quality of the shadows of local lights.", 0x4b8, Kind::I32, QUALITY, When::Reset),
    untested("mirror_quality", "Mirror quality", "Quality of mirror reflections.", 0x4bc, Kind::I32, QUALITY, When::Reset),
    untested("particle_quality", "Particle quality", "Quality of particles.", 0x4c0, Kind::I32, QUALITY, When::Now),
    untested("reflection_quality", "Reflection quality", "Quality of reflections.", 0x4c4, Kind::I32, QUALITY, When::Reset),
    untested("subsurface_scatter_quality", "Subsurface scattering", "Quality of subsurface scattering (skin and the like).", 0x4c8, Kind::I32, QUALITY, When::Reset),
    untested("tessellation", "Tessellation", "Tessellation level.", 0x4d0, Kind::I32, QUALITY, When::Now),
    untested("texture_quality", "Texture quality", "Texture quality; no reader of it was found.", 0x4d4, Kind::I32, QUALITY, When::Now),
    untested("volumetrics_quality", "Volumetrics quality", "Quality of volumetric effects (fog, light shafts).", 0x4d8, Kind::I32, QUALITY, When::Now),
    untested("water_quality", "Water quality", "Quality of water.", 0x4dc, Kind::I32, QUALITY, When::Now),
    untested("async_compute_enabled", "Asynchronous compute", "Lets the title run work on its asynchronous compute queue.", 0x4f0, Kind::Bool, SWITCH, When::Now),
    untested("alpha_transmission", "Light through thin surfaces", "Quality of light through thin surfaces (leaves, cloth).", 0x4f4, Kind::I32, QUALITY, When::Now),
    untested("bvh_quality", "Ray-tracing structure quality", "Quality of the ray-tracing structures.", 0x4f8, Kind::I32, QUALITY, When::Now),
    untested("damage_models_enabled", "Damage models", "Damage models of vehicles and objects.", 0x4fc, Kind::Bool, SWITCH, When::Now),
    untested("decal_quality", "Decal quality", "Quality of decals.", 0x500, Kind::I32, QUALITY, When::Now),
    untested("decoration_resolution_shift", "Decoration texture shift", "Resolution of decoration textures, as a power-of-two shift down.", 0x504, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Reset),
    untested("deepsurface_quality", "Deep surface quality", "Quality of deep surfaces (snow, mud, sand that deforms).", 0x508, Kind::I32, QUALITY, When::Reset),
    untested("directional_screen_space_shadow_quality", "Sun screen-space shadows", "Quality of the sun's screen-space shadows.", 0x50c, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("fur_display_quality", "Fur display quality", "Quality of fur.", 0x514, Kind::I32, QUALITY, When::Now),
    untested("grass_lod", "Grass detail distance", "Distance scale of grass detail.", 0x518, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("hair_gpu_memory_budget", "Hair memory budget", "Memory budget of hair on the card.", 0x51c, Kind::I32, QUALITY, When::Now),
    untested("hair_simulation_quality", "Hair simulation quality", "Quality of the hair simulation.", 0x520, Kind::I32, QUALITY, When::Now),
    Setting {
        key: "lod_scale",
        page: Page::Untested,
        label: "Object detail distance",
        about: "Distance scale of object detail.",
        target: field(0x524, Kind::F32),
        choices: &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("0.85", 0.85), c("0.9", 0.9), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)],
        when: When::Now,
        env: Some("BOGDY_LOD_SCALE"),
    },
    untested("tex_lod_scale_global", "Texture distance, all", "Texture detail distance scale, all textures.", 0x528, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_mat_high", "Texture distance, high mat.", "Texture detail distance scale, high-detail materials.", 0x52c, Kind::F32, &[c("0.0625", 0.0625), c("0.125", 0.125), c("0.1875", 0.1875), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("tex_lod_scale_mat_med", "Texture distance, medium mat.", "Texture detail distance scale, medium-detail materials.", 0x530, Kind::F32, &[c("0.125", 0.125), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("2", 2.0)], When::Now),
    untested("tex_lod_scale_mat_low", "Texture distance, low mat.", "Texture detail distance scale, low-detail materials.", 0x534, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_buildings", "Texture distance, buildings", "Texture detail distance scale, buildings.", 0x538, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_objects", "Texture distance, objects", "Texture detail distance scale, objects.", 0x53c, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_hd", "Texture distance, HD models", "Texture detail distance scale, high-detail models.", 0x540, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_orphan_hd", "Texture distance, lone HD", "Texture detail distance scale, high-detail models without a parent.", 0x544, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    Setting {
        key: "tex_lod_scale_lod",
        page: Page::Untested,
        label: "Texture distance, distant",
        about: "Texture detail distance scale, distant models.",
        target: field(0x548, Kind::F32),
        choices: &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("8", 8.0)],
        when: When::Now,
        env: Some("BOGDY_TEX_LOD_DISTANT"),
    },
    untested("tex_lod_scale_slod1", "Texture distance, far 1", "Texture detail distance scale, far models, level 1.", 0x54c, Kind::F32, &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("16", 16.0)], When::Now),
    untested("tex_lod_scale_slod2", "Texture distance, far 2", "Texture detail distance scale, far models, level 2.", 0x550, Kind::F32, &[c("2", 2.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("32", 32.0)], When::Now),
    untested("tex_lod_scale_slod3", "Texture distance, far 3", "Texture detail distance scale, far models, level 3.", 0x554, Kind::F32, &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("64", 64.0)], When::Now),
    untested("tex_lod_scale_slod4", "Texture distance, far 4", "Texture detail distance scale, far models, level 4.", 0x558, Kind::F32, &[c("8", 8.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("48", 48.0), c("64", 64.0), c("128", 128.0)], When::Now),
    untested("small_cull_threshold", "Small object cull size", "Size under which small objects are not drawn.", 0x55c, Kind::F32, &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("max_tex_upgrades_per_frame", "Texture upgrades a frame", "Texture detail upgrades the streamer makes a frame at most.", 0x560, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("5", 5.0), c("10", 10.0), c("20", 20.0), c("40", 40.0)], When::Now),
    untested("texture_streaming_quality", "Texture streaming quality", "Quality of texture streaming.", 0x564, Kind::I32, QUALITY, When::Now),
    untested("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", "Resolution of lens flares, as a power-of-two division of the screen.", 0x568, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)], When::Now),
    untested("ped_max_texture_quality", "People texture limit", "Highest texture quality of people.", 0x57c, Kind::I32, QUALITY, When::Now),
    untested("ped_prop_max_texture_quality", "People props texture limit", "Highest texture quality of people's props.", 0x580, Kind::I32, QUALITY, When::Now),
    untested("pom_quality", "Parallax occlusion quality", "Quality of parallax occlusion mapping.", 0x584, Kind::I32, QUALITY, When::Now),
    untested("rt_directional_shadows", "Ray-traced sun shadows", "Ray-traced shadows of the sun.", 0x588, Kind::I32, QUALITY, When::Now),
    untested("rt_local_shadows", "Ray-traced local shadows", "Ray-traced shadows of local lights.", 0x58c, Kind::I32, QUALITY, When::Now),
    untested("rt_lod_light_shadows", "Ray-traced distant lights", "Ray-traced shadows of distant lights.", 0x590, Kind::Bool, SWITCH, When::Now),
    untested("rt_dynamic_shadows", "Ray-traced moving shadows", "Ray-traced shadows of moving objects.", 0x591, Kind::Bool, SWITCH, When::Now),
    untested("shadow_alpha_shadow_quality", "See-through shadow quality", "Quality of shadows of see-through surfaces.", 0x59c, Kind::I32, QUALITY, When::Now),
    untested("shadow_alpha_tinted_shadows", "Tinted see-through shadows", "Tinted shadows of see-through surfaces.", 0x5a0, Kind::Bool, SWITCH, When::Now),
    untested("shadow_grass_shadows", "Grass shadows", "Quality of grass shadows.", 0x5a4, Kind::I32, QUALITY, When::Now),
    untested("shadow_long_shadows", "Long shadows", "Long shadows.", 0x5a8, Kind::Bool, SWITCH, When::Now),
    untested("shadow_particle_shadows", "Particle shadows", "Shadows of particles.", 0x5a9, Kind::Bool, SWITCH, When::Now),
    untested("shadow_soft_shadows", "Soft shadows", "Soft shadows.", 0x5ac, Kind::I32, QUALITY, When::Reset),
    untested("sharpen_intensity", "Sharpening strength (adv.)", "A second sharpening strength, of the advanced part; no reader of it was found.", 0x5b4, Kind::F32, &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)], When::Now),
    untested("ssro_sample_count", "Screen-space samples", "Samples of the screen-space reflection and occlusion.", 0x5b8, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("transfer_queues_enabled", "Transfer queues", "Lets the title use its transfer queues.", 0x5c4, Kind::Bool, SWITCH, When::Now),
    untested("tree_quality", "Tree quality", "Quality of trees.", 0x5c8, Kind::I32, QUALITY, When::Now),
    untested("tree_tessellation_enabled", "Tree tessellation", "Tessellation of trees.", 0x5cc, Kind::Bool, SWITCH, When::Now),
    untested("imposter_quality", "Imposter quality", "Quality of imposters (flat stand-ins for distant objects).", 0x5d0, Kind::I32, QUALITY, When::Now),
    untested("vehicle_lod_bias", "Vehicle detail bias", "Detail bias of vehicles.", 0x5d4, Kind::F32, &[c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("vehicle_max_texture_quality", "Vehicle texture limit", "Highest texture quality of vehicles.", 0x5d8, Kind::I32, QUALITY, When::Now),
    untested("vehicle_hd_count", "High-detail vehicles", "Vehicles in high detail at once.", 0x5dc, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0)], When::Now),
    untested("volumetrics_lighting_quality", "Volumetric lighting quality", "Quality of the lighting of volumetric effects.", 0x5e0, Kind::I32, QUALITY, When::Reset),
    untested("volumetrics_raymarch_resolution_unclamped", "Volumetric full resolution", "Ray marching of volumetric effects at an unclamped resolution.", 0x5e8, Kind::Bool, SWITCH, When::Reset),
    untested("water_lighting_quality", "Water lighting quality", "Quality of the lighting of water.", 0x5ec, Kind::I32, QUALITY, When::Reset),
    untested("water_reflection_res_x", "Water reflection width", "Width of the water reflection.", 0x5f0, Kind::I32, &[c("256", 256.0), c("512", 512.0), c("1024", 1024.0), c("2048", 2048.0)], When::Now),
    untested("water_reflection_res_y", "Water reflection height", "Height of the water reflection.", 0x5f4, Kind::I32, &[c("128", 128.0), c("256", 256.0), c("512", 512.0), c("1024", 1024.0)], When::Now),
    untested("water_reflection_ssr", "Water screen-space reflection", "Screen-space reflections on water.", 0x5f8, Kind::Bool, SWITCH, When::Now),
    untested("water_simulation_quality", "Water simulation quality", "Quality of the water simulation.", 0x604, Kind::I32, QUALITY, When::Reset),
    untested("water_surface_wave_sim_quality", "Water wave simulation", "Quality of the water surface wave simulation.", 0x608, Kind::I32, QUALITY, When::Now),
    untested("water_tessellation_quality", "Water tessellation", "Tessellation of water.", 0x60c, Kind::I32, QUALITY, When::Now),
    untested("weapon_max_texture_quality", "Weapon texture limit", "Highest texture quality of weapons.", 0x610, Kind::I32, QUALITY, When::Now),
    untested("world_height_shadow_quality", "Height-map shadow quality", "Quality of the world height-map shadows.", 0x614, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("map_msaa", "Map multisampling", "Multisampling of the map.", 0x618, Kind::Bool, SWITCH, When::Now),
    untested("vrs_enabled", "Variable-rate shading", "Variable-rate shading.", 0x619, Kind::Bool, SWITCH, When::Now),
    untested("timecycle_quality", "Time-of-day quality", "Quality of the time-of-day effects.", 0x61c, Kind::I32, QUALITY, When::Now),
    Setting {
        key: "manual_mip_bias",
        page: Page::Untested,
        label: "Texture level bias",
        about: "Texture level bias added by hand (below 0 sharper, above 0 blurrier).",
        target: field(0x620, Kind::F32),
        choices: &[c("-2", -2.0), c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)],
        when: When::Now,
        env: Some("BOGDY_MIP_BIAS"),
    },
    // VIctory Bogdy's gamepad remaps (beta.22's VICTORY_PAD_A/B/X/Y, now
    // every button): bogdy_hle::modules::gameinput::padmap reads them through
    // bogdy_core::switches at every change, so they take effect at once.
    Setting {
        key: "pad_reset",
        page: Page::Controls,
        label: "Reset gamepad buttons",
        about: "Puts every gamepad button below back to itself, the default layout.",
        target: Target::PadReset,
        choices: &[c("reset", 1.0)],
        when: When::Now,
        env: None,
    },
    pad("pad_a", "Gamepad A", 0, "VICTORY_PAD_A"),
    pad("pad_b", "Gamepad B", 1, "VICTORY_PAD_B"),
    pad("pad_x", "Gamepad X", 2, "VICTORY_PAD_X"),
    pad("pad_y", "Gamepad Y", 3, "VICTORY_PAD_Y"),
    pad("pad_lb", "Gamepad LB", 4, "VICTORY_PAD_LB"),
    pad("pad_rb", "Gamepad RB", 5, "VICTORY_PAD_RB"),
    pad("pad_ls", "Gamepad left stick click", 6, "VICTORY_PAD_LS"),
    pad("pad_rs", "Gamepad right stick click", 7, "VICTORY_PAD_RS"),
    pad("pad_view", "Gamepad View", 8, "VICTORY_PAD_VIEW"),
    pad("pad_menu", "Gamepad Menu", 9, "VICTORY_PAD_MENU"),
    pad("pad_up", "Gamepad d-pad up", 10, "VICTORY_PAD_UP"),
    pad("pad_down", "Gamepad d-pad down", 11, "VICTORY_PAD_DOWN"),
    pad("pad_left", "Gamepad d-pad left", 12, "VICTORY_PAD_LEFT"),
    pad("pad_right", "Gamepad d-pad right", 13, "VICTORY_PAD_RIGHT"),
];

/// VIctory Bogdy V2.0: the card the rows are offered for ([`offered`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gpu {
    /// AMD, Intel, or not known: [`SETTINGS`] exactly, as before V2.0.
    Other,
    /// An NVIDIA card: whether DLSS frame generation runs natively on it (Ada
    /// and newer) and whether its multi frame generation does (Blackwell).
    Nvidia { dlss_fg: bool, multi_frame: bool },
}

/// NVIDIA's own rows, and the rows that take another form on an NVIDIA card
/// (same key: the file keeps one value whatever the card).
mod nvidia {
    use super::{Page, SWITCH, Setting, Target, When, c};

    pub(super) const UPSCALER: Setting = Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Upscaler",
        about: "What upscales the picture: NVIDIA DLSS (the default where its files are there: the dlss folder or BOGDY_DLSS_PATH), or AMD FSR 3.1, in place of the title's own, which renders at two thirds of the output size (off).",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("dlss", 1.0), c("fsr", 2.0)],
        when: When::Reset,
        env: Some("BOGDY_UPSCALER"),
    };

    pub(super) const UPSCALER_MODE: Setting = Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Upscaler mode",
        about: "Render size while DLSS or FSR upscales, each side as a part of the output's: native 1 (DLAA under DLSS: sharpest, slowest), ultra quality 0.75, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.",
        target: Target::UpscalerScale,
        choices: super::UPSCALER_SCALES,
        when: When::Reset,
        env: Some("BOGDY_UPSCALER_SCALE"),
    };

    pub(super) const DLSS_PRESET: Setting = Setting {
        key: "dlss_preset",
        page: Page::Picture,
        label: "DLSS preset",
        about: "DLSS's model: default, the card's (E, the CNN model, on RTX 20 and 30; M, the transformer, on RTX 40 and 50); auto, Streamline's choice by mode (K for DLAA, quality and balanced, M for performance, L for ultra performance); or one preset for every mode.",
        target: Target::DlssPreset,
        choices: &[c("auto", 0.0), c("E", 5.0), c("J", 10.0), c("K", 11.0), c("L", 12.0), c("M", 13.0)],
        when: When::Start("DLSS's preset is read once, when NGX is made ready"),
        env: Some("BOGDY_DLSS_PRESET"),
    };

    const FG_ABOUT: &str = "Pictures generated between the title's frames: 2x one to each, 3x two, 4x three (DLSS, MVFG), 6x five (DLSS multi frame generation where the driver offers it); FSR makes one. Needs DLSS or FSR upscaling.";

    pub(super) const FRAME_GENERATION_MULTI: Setting = Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Frame generation",
        about: FG_ABOUT,
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0), c("6x", 5.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_GENERATION"),
    };

    pub(super) const FRAME_GENERATOR_DLSS: Setting = Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames: NVIDIA DLSS (the default where the driver offers it, with Reflex), AMD FSR's, MVFG (the layer's own, up to 4x) or Intel XeSS (2x, takes effect at the next start; needs the xess folder's DLLs). DLSS, FSR and MVFG work live.",
        target: Target::FrameGenerator,
        choices: &[c("dlss", 1.0), c("fsr", 2.0), c("mvfg", 3.0), c("xess", 4.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_GENERATOR"),
    };

    /// RTX 20 and 30 (no DLSS frame generation of the driver's): FSR 3's
    /// frame generation runs on DLSS's upscaled frames, which give it the
    /// same depth and motion vectors as FSR's would.
    pub(super) const FRAME_GENERATOR_NO_DLSS: Setting = Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames on this card (no DLSS frame generation of the driver's): AMD FSR 3's (with DLSS or FSR upscaling), MVFG (the layer's own, up to 4x) or Intel XeSS (2x, at the next start; needs the xess folder's DLLs). FSR and MVFG work live.",
        target: Target::FrameGenerator,
        choices: &[c("fsr", 2.0), c("mvfg", 3.0), c("xess", 4.0)],
        when: When::Now,
        env: Some("BOGDY_FRAME_GENERATOR"),
    };

    pub(super) const REFLEX: Setting = Setting {
        key: "reflex",
        page: Page::Picture,
        label: "NVIDIA Reflex",
        about: "NVIDIA's low latency mode: the driver holds the game's tick until the card can take its frame, so input is read late and no frame queues. On (default), on with boost (the card's clock kept high), or off. Works alone and with frame generation.",
        target: Target::Reflex,
        choices: &[c("off", 0.0), c("on", 1.0), c("boost", 2.0)],
        when: When::Now,
        env: None,
    };

    pub(super) const NVAPI_CVV: Setting = Setting {
        key: "nvapi_cvv",
        page: Page::Picture,
        label: "NVIDIA CPU-visible VRAM",
        about: "Card memory the processor writes directly through NVAPI (Resizable BAR, more than 256 MiB) where D3D12's GPU upload heaps are not there. Off by default.",
        target: Target::NvapiCvv,
        choices: SWITCH,
        when: When::Start("NVAPI's card memory is chosen once, at start"),
        env: Some("BOGDY_CVV"),
    };

    /// Rows not offered on an NVIDIA card: the FSR version (FSR 4 is AMD's
    /// only; FSR's runtime picks 3.1 on NVIDIA by itself).
    pub(super) const HIDDEN: &[&str] = &["fsr_version"];

    /// Keys only NVIDIA's rows have: on another card the file may hold them
    /// (written on an NVIDIA card) and they are left alone.
    pub(super) const OWN_KEYS: &[&str] = &["dlss_preset", "reflex", "nvapi_cvv"];
}

/// The upscaler mode's choices.
const UPSCALER_SCALES: &[Choice] = &[
    // 1920x1080 of 2560x1440 (the 1080p-fsr picture mode).
    c("native", 1.0),
    c("ultra quality", 0.75),
    c("quality", 2.0 / 3.0),
    c("balanced", 0.58),
    c("performance", 0.5),
    c("ultra performance", 1.0 / 3.0),
];

/// Whether `key` is one of the NVIDIA-only rows ([`offered`]): left alone in
/// the file on another card.
pub fn nvidia_only_key(key: &str) -> bool {
    nvidia::OWN_KEYS.contains(&key)
}

/// VIctory Bogdy V2.0: the rows of the file and the F1 menu for `gpu`. On
/// any card but NVIDIA's, every row of [`SETTINGS`] in its order, exactly as
/// before. On NVIDIA: the AMD-only rows left out ([`nvidia::HIDDEN`]), the
/// upscaler with DLSS, DLSS's preset after it, the frame generator with DLSS
/// (Ada and newer) or with FSR 3 on DLSS (Turing, Ampere), 6x frame
/// generation on Blackwell, Reflex after the frame generator and the NVAPI
/// card memory switch after the texture detail.
pub fn offered(gpu: Gpu) -> Vec<&'static Setting> {
    let Gpu::Nvidia { dlss_fg, multi_frame } = gpu else {
        return SETTINGS.iter().collect();
    };
    let mut out = Vec::with_capacity(SETTINGS.len() + 3);
    for s in SETTINGS {
        if nvidia::HIDDEN.contains(&s.key) {
            continue;
        }
        match s.key {
            "upscaler" => {
                out.push(&nvidia::UPSCALER);
                out.push(&nvidia::DLSS_PRESET);
            }
            "upscaler_mode" => out.push(&nvidia::UPSCALER_MODE),
            "frame_generation" if multi_frame => out.push(&nvidia::FRAME_GENERATION_MULTI),
            "frame_generator" => {
                out.push(if dlss_fg { &nvidia::FRAME_GENERATOR_DLSS } else { &nvidia::FRAME_GENERATOR_NO_DLSS });
                out.push(&nvidia::REFLEX);
            }
            "texture_detail" => {
                out.push(s);
                out.push(&nvidia::NVAPI_CVV);
            }
            _ => out.push(s),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ui_is_2160_high_and_of_the_outputs_aspect() {
        for (w, h) in [(3840, 2160), (2560, 1440), (1920, 1080), (1664, 936), (1280, 720)] {
            assert_eq!(ui_size_for(w, h), (3840, 2160));
        }
        assert_eq!(ui_size_for(3440, 1440), (5160, 2160));
        assert_eq!(ui_size_for(5120, 1440), (7680, 2160));
        assert_eq!(ui_size_for(2560, 1080), (5120, 2160));
        assert_eq!(ui_size_for(3840, 1600), (5184, 2160));
        assert_eq!(ui_size_for(5120, 2160), (5120, 2160));
    }

    #[test]
    fn should_name_each_pad_option_after_its_button() {
        let pads: Vec<&Setting> = SETTINGS.iter().filter(|s| matches!(s.target, Target::PadButton(_))).collect();
        assert_eq!(pads.len(), PAD_BUTTON_NAMES.len());
        for (i, s) in pads.iter().enumerate() {
            let name = PAD_BUTTON_NAMES[i];
            assert_eq!(s.target, Target::PadButton(i as u8));
            assert_eq!(s.key, format!("pad_{}", name.to_ascii_lowercase()));
            assert_eq!(s.env, Some(format!("VICTORY_PAD_{}", name.to_ascii_uppercase()).as_str()));
            assert_eq!(s.page, Page::Controls);
            assert_eq!(s.target.layer_default(), Some(name));
        }
    }

    #[test]
    fn should_offer_every_picture_mode_in_its_order() {
        let def = SETTINGS.iter().find(|s| s.target == Target::PictureMode).expect("picture_mode");
        let keys: Vec<&str> = def.choices.iter().map(|c| c.text).collect();
        let modes: Vec<&str> = PICTURE_MODES.iter().map(|m| m.key).collect();
        assert_eq!(keys, modes);
        for (i, c) in def.choices.iter().enumerate() {
            assert_eq!(c.value, i as f64);
        }
    }

    #[test]
    fn should_offer_every_button_valued_by_its_index() {
        assert_eq!(PAD_BUTTONS.len(), PAD_BUTTON_NAMES.len());
        for (i, (choice, name)) in PAD_BUTTONS.iter().zip(PAD_BUTTON_NAMES).enumerate() {
            assert_eq!(choice.text, name);
            assert_eq!(choice.value, i as f64);
        }
    }

    #[test]
    fn should_name_only_options_and_values_the_file_takes() {
        for m in PICTURE_MODES {
            assert!(m.console == "series-s" || m.console == "series-x", "{}", m.key);
            for (key, value) in m.sets {
                let s = SETTINGS.iter().find(|s| s.key == *key).unwrap_or_else(|| panic!("{}: {key}", m.key));
                assert_ne!(s.target, Target::PictureMode);
                assert!(
                    *value == "default" || s.choices.iter().any(|c| c.text == *value),
                    "{}: {key} = {value}",
                    m.key
                );
            }
        }
    }

    #[test]
    fn should_keep_every_key_unique() {
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[i + 1..].iter().all(|b| b.key != a.key), "duplicate key {}", a.key);
        }
    }

    #[test]
    fn should_offer_every_row_unchanged_on_amd_and_other_cards() {
        let rows = offered(Gpu::Other);
        assert_eq!(rows.len(), SETTINGS.len());
        for (a, b) in rows.iter().zip(SETTINGS) {
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
        }
    }

    fn keys(gpu: Gpu) -> Vec<&'static str> {
        offered(gpu).iter().map(|s| s.key).collect()
    }

    #[test]
    fn should_offer_dlss_reflex_and_no_fsr_version_on_nvidia() {
        for gpu in [
            Gpu::Nvidia { dlss_fg: false, multi_frame: false },
            Gpu::Nvidia { dlss_fg: true, multi_frame: false },
            Gpu::Nvidia { dlss_fg: true, multi_frame: true },
        ] {
            let rows = offered(gpu);
            let k = keys(gpu);
            assert!(!k.contains(&"fsr_version"));
            for own in ["dlss_preset", "reflex", "nvapi_cvv"] {
                assert_eq!(k.iter().filter(|x| **x == own).count(), 1, "{own}");
                assert!(nvidia_only_key(own));
            }
            for (i, a) in k.iter().enumerate() {
                assert!(k[i + 1..].iter().all(|b| b != a), "duplicate key {a}");
            }
            let upscaler = rows.iter().find(|s| s.key == "upscaler").unwrap();
            assert!(upscaler.choices.iter().any(|c| c.text == "dlss" && c.value == 1.0));
            assert!(upscaler.choices.iter().any(|c| c.text == "fsr" && c.value == 2.0));
            let pos = |key: &str| k.iter().position(|x| *x == key).unwrap();
            assert_eq!(pos("dlss_preset"), pos("upscaler") + 1);
            assert_eq!(pos("reflex"), pos("frame_generator") + 1);
            // Every picture mode's value is still one of the row's.
            for m in PICTURE_MODES {
                for (key, value) in m.sets {
                    let s = rows.iter().find(|s| s.key == *key).unwrap();
                    assert!(*value == "default" || s.choices.iter().any(|c| c.text == *value), "{key} = {value}");
                }
            }
        }
    }

    #[test]
    fn should_offer_dlss_frame_generation_only_where_the_card_runs_it() {
        let generator = |gpu| offered(gpu).into_iter().find(|s| s.key == "frame_generator").unwrap();
        let has_dlss = |s: &Setting| s.choices.iter().any(|c| c.text == "dlss");
        assert!(!has_dlss(generator(Gpu::Nvidia { dlss_fg: false, multi_frame: false })));
        assert!(has_dlss(generator(Gpu::Nvidia { dlss_fg: true, multi_frame: false })));
        assert!(!has_dlss(generator(Gpu::Other)));
        let most = |gpu| {
            offered(gpu)
                .into_iter()
                .find(|s| s.key == "frame_generation")
                .unwrap()
                .choices
                .iter()
                .map(|c| c.value)
                .fold(0.0, f64::max)
        };
        assert_eq!(most(Gpu::Other), 3.0);
        assert_eq!(most(Gpu::Nvidia { dlss_fg: true, multi_frame: false }), 3.0);
        assert_eq!(most(Gpu::Nvidia { dlss_fg: true, multi_frame: true }), 5.0);
    }

    #[test]
    fn should_find_a_mode_by_its_key_in_any_case() {
        assert_eq!(picture_mode(" Series-S-FSR ").map(|m| m.console), Some("series-s"));
        assert_eq!(picture_mode("native-1440p").map(|m| m.console), Some("series-x"));
        assert!(picture_mode("custom").is_none());
    }
}
