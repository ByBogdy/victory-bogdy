//! Switches of ReVIctory's stand-in (`crate::ambient_rv`) that can change
//! while the title runs: each starts from its `VICTORY_*` variable (read on
//! first use) and is then an atomic the code reads where it acts, which the
//! stand-in's keys set (`VICTORY_AMBIENT_KEYS=1`).
//!
//! From ReTerryDavis/ReVIctory b1d65e8bd3/81a5b56a3c (`live.rs` as it stands
//! at 925ac0a32f; GPL-3.0), cut to what the stand-in reads: ReVIctory's
//! overlay menu, which also sets these and lists the other switches, is not
//! in this fork. And every part ReVIctory has on when its variable is unset
//! is off here until it is set (each one says so below), so that choosing
//! the stand-in (`VICTORY_AMBIENT_RV=1`) changes no more than asked for.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

/// An on/off switch.
pub(crate) struct LiveBool {
    init: fn() -> bool,
    /// 0: not read yet; 1: off; 2: on.
    state: AtomicU8,
    /// 0: not read yet; 1: off; 2: on.
    start: AtomicU8,
}

impl LiveBool {
    pub(crate) const fn new(init: fn() -> bool) -> LiveBool {
        LiveBool {
            init,
            state: AtomicU8::new(0),
            start: AtomicU8::new(0),
        }
    }

    fn begin(&self) -> u8 {
        let at_start = 1 + u8::from((self.init)());
        let _ = self.start.compare_exchange(0, at_start, Relaxed, Relaxed);
        let _ = self.state.compare_exchange(0, at_start, Relaxed, Relaxed);
        self.state.load(Relaxed)
    }

    #[inline]
    pub(crate) fn get(&self) -> bool {
        match self.state.load(Relaxed) {
            0 => self.begin() == 2,
            s => s == 2,
        }
    }

    /// What the run started with.
    pub(crate) fn start(&self) -> bool {
        self.get();
        self.start.load(Relaxed) == 2
    }

    /// Sets it (a key that logs its own line).
    pub(crate) fn store(&self, on: bool) {
        self.get();
        self.state.store(1 + u8::from(on), Relaxed);
    }
}

/// A number.
pub(crate) struct LiveF32 {
    init: fn() -> f32,
    /// The f32's bits; above `u32::MAX`: not read yet.
    bits: AtomicU64,
    start: AtomicU64,
}

const UNREAD: u64 = u64::MAX;

impl LiveF32 {
    pub(crate) const fn new(init: fn() -> f32) -> LiveF32 {
        LiveF32 {
            init,
            bits: AtomicU64::new(UNREAD),
            start: AtomicU64::new(UNREAD),
        }
    }

    fn begin(&self) -> u64 {
        let at_start = u64::from((self.init)().to_bits());
        let _ = self
            .start
            .compare_exchange(UNREAD, at_start, Relaxed, Relaxed);
        let _ = self
            .bits
            .compare_exchange(UNREAD, at_start, Relaxed, Relaxed);
        self.bits.load(Relaxed)
    }

    #[inline]
    pub(crate) fn get(&self) -> f32 {
        let bits = match self.bits.load(Relaxed) {
            UNREAD => self.begin(),
            bits => bits,
        };
        f32::from_bits(bits as u32)
    }

    pub(crate) fn start(&self) -> f32 {
        self.get();
        f32::from_bits(self.start.load(Relaxed) as u32)
    }

    pub(crate) fn store(&self, v: f32) {
        self.get();
        self.bits.store(u64::from(v.to_bits()), Relaxed);
    }
}

fn env_f32(name: &str) -> Option<f32> {
    std::env::var(name)
        .ok()?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

/// An on/off variable that is on only when set to `1` or `on` (ReVIctory's
/// are on unless `0` or `off`).
fn asked(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| matches!(v.trim(), "1" | "on"))
}

/// The stand-in's level for the indirect light: the estimate's share or the
/// constant, whichever `VICTORY_AMBIENT` set.
pub(crate) static AMBIENT_LEVEL: LiveF32 = LiveF32::new(crate::ambient_rv::level_at_start);

/// The least light of a room nothing lights (`VICTORY_AMBIENT_FLOOR`: `low`
/// 0.02, `medium` 0.04, `high` 0.08 or a number; unset, `game` or 0: none;
/// this fork's, not in ReVIctory's set). The F1 menu sets it
/// (`crate::ambient_rv::set_interior_light`).
pub(crate) static AMBIENT_FLOOR: LiveF32 = LiveF32::new(crate::ambient_rv::floor_at_start);

/// The stand-in reads the camera's near plane and vertical field of view from
/// each view's constants (`VICTORY_AMBIENT_CAMERA=1`; unset: the fixed 0.1 m
/// and 0.45 as before; ReVIctory: on unless `0` or `off`).
pub(crate) static AMBIENT_CAMERA: LiveBool = LiveBool::new(|| asked("VICTORY_AMBIENT_CAMERA"));

/// The creases' shade is on.
pub(crate) static AMBIENT_SHADED: LiveBool = LiveBool::new(|| true);
/// The creases' shade: strength and radius in metres (`VICTORY_AMBIENT_SHADE`).
pub(crate) static AMBIENT_STRENGTH: LiveF32 = LiveF32::new(|| shade_set()[0]);
pub(crate) static AMBIENT_RADIUS: LiveF32 = LiveF32::new(|| shade_set()[1]);
/// The most the air scatters, as a multiple of the light around (0: what the
/// title has; `VICTORY_AMBIENT_AIR`).
pub(crate) static AMBIENT_AIR: LiveF32 = LiveF32::new(|| {
    env_f32("VICTORY_AMBIENT_AIR")
        .filter(|v| *v > 0.0)
        .unwrap_or(0.0)
});
/// The most the alpha light froxels hold indoors (glass, smoke, particles and
/// haze), as a multiple of the light around (`VICTORY_AMBIENT_ALPHA=<n>`, `on`:
/// 2; unset, `0` or `off`: what the title has; ReVIctory: 2 when unset).
pub(crate) static AMBIENT_ALPHA: LiveF32 = LiveF32::new(crate::ambient_rv::alpha_at_start);
/// How fast the slow mean of the light around follows (time constant in ms;
/// 0: 0.04 of the way a frame) and the factor of a change taken at once
/// (`VICTORY_AMBIENT_SETTLE=<ms>,<jump>`; unset: 0, by the frame; ReVIctory:
/// 250,3 when unset).
pub(crate) static AMBIENT_SETTLE_MS: LiveF32 = LiveF32::new(|| settle_set()[0]);
pub(crate) static AMBIENT_JUMP: LiveF32 = LiveF32::new(|| settle_set()[1]);

/// The reflections' stand-in (`VICTORY_REFLECT_STANDIN`): the estimate's
/// share (0: the title's reflections), the most a pixel reflects as a
/// multiple of it (`VICTORY_REFLECT_STANDIN_MOST`, 2) and the least
/// (`VICTORY_REFLECT_STANDIN_LEAST`, 0). Unset: off (ReVIctory: 1).
pub(crate) static REFLECT_LEVEL: LiveF32 = LiveF32::new(crate::ambient_rv::reflect_at_start);
/// The glass reflections' stand-in (`VICTORY_REFLECT_GLASS`; unset: off,
/// ReVIctory: 1; shares limit, floor and sky-lit test with the opaque one).
pub(crate) static REFLECT_GLASS: LiveF32 = LiveF32::new(crate::ambient_rv::glass_reflect_at_start);
/// The water reflections' stand-in (`VICTORY_REFLECT_WATER`; unset: off,
/// ReVIctory: 1).
pub(crate) static REFLECT_WATER: LiveF32 = LiveF32::new(crate::ambient_rv::water_reflect_at_start);
/// The bound right after `CS_RayMiss` (`VICTORY_REFLECT_RAYMISS`; unset: off,
/// ReVIctory: 1): missed rays at half the picture's size before the
/// denoisers, by each ray's own packed direction.
pub(crate) static REFLECT_RAYMISS: LiveF32 =
    LiveF32::new(crate::ambient_rv::raymiss_reflect_at_start);
/// The secondary views' stand-in (`VICTORY_AMBIENT_SECONDARY`; unset: off,
/// ReVIctory: 1): pause menu, wardrobe and mirrors (`CS_ApplyProbeIrradiance`).
pub(crate) static AMBIENT_SECONDARY: LiveF32 = LiveF32::new(crate::ambient_rv::secondary_at_start);
/// Off-screen local lights in the estimate (`VICTORY_AMBIENT_LIGHTS`; unset:
/// off, ReVIctory: 1): lamps and signs behind the camera from the title's
/// uploaded light list.
pub(crate) static AMBIENT_LIGHTS: LiveF32 = LiveF32::new(crate::ambient_rv::lights_at_start);
/// Depth-buffer ray march for laser sights (`VICTORY_LASER_DEPTH=1`; unset:
/// off, ReVIctory: on).
pub(crate) static LASER_DEPTH: LiveBool = LiveBool::new(|| asked("VICTORY_LASER_DEPTH"));
/// Depth-buffer collision stand-in for GPU particles
/// (`VICTORY_PARTICLE_DEPTH=1`; unset: off, ReVIctory: on).
pub(crate) static PARTICLE_DEPTH: LiveBool = LiveBool::new(|| asked("VICTORY_PARTICLE_DEPTH"));
pub(crate) static REFLECT_MOST: LiveF32 = LiveF32::new(|| {
    env_f32("VICTORY_REFLECT_STANDIN_MOST")
        .filter(|v| *v >= 0.0)
        .unwrap_or(2.0)
});
pub(crate) static REFLECT_LEAST: LiveF32 = LiveF32::new(|| {
    env_f32("VICTORY_REFLECT_STANDIN_LEAST")
        .filter(|v| *v >= 0.0)
        .unwrap_or(0.0)
});
/// The reflections' stand-in counts a view as out of doors (where the
/// title's reflections stay) only where the title's own diffuse light is
/// the sky's, a fair part of what its sky probe gives
/// (`VICTORY_REFLECT_SKYLIT`; on, as ReVIctory has it: it only refines the
/// reflections' stand-in, which is off until asked for; `0` or `off`: by sky
/// in the view or the title's light against the screen's alone).
pub(crate) static REFLECT_SKYLIT: LiveBool = LiveBool::new(|| {
    std::env::var("VICTORY_REFLECT_SKYLIT").map_or(true, |v| !matches!(v.trim(), "0" | "off"))
});
/// Reflections and alpha froxels evaluate the outdoors/sky-lit gate per place
/// from the smoothed local title diffuse light (`VICTORY_AMBIENT_LOCAL_GATE=1`;
/// unset: the whole view's median; ReVIctory: on unless `0` or `off`).
pub(crate) static AMBIENT_LOCAL_GATE: LiveBool =
    LiveBool::new(|| asked("VICTORY_AMBIENT_LOCAL_GATE"));
/// A view of the title's CPU occlusion image that would be a stand-in or null
/// while its texture waits shows a far depth instead (`crate::descriptor::host`
/// `neutral_for`; `VICTORY_OCCLUSION_FAR=1`; unset: off, ReVIctory cac3d3c7:
/// on; from VIda: most of the scene gone for a frame).
pub(crate) static OCCLUSION_FAR: LiveBool = LiveBool::new(|| asked("VICTORY_OCCLUSION_FAR"));
/// Tables with unordered access views are copied when the draw or dispatch
/// is recorded, not read from the title's slots when the card runs it
/// (`crate::draw` `State::tables`; `VICTORY_SNAPSHOT_UAV_TABLES=1`; unset:
/// off, ReVIctory cac3d3c7: on; from VIda: trees vanishing for a frame).
pub(crate) static SNAPSHOT_UAV_TABLES: LiveBool =
    LiveBool::new(|| asked("VICTORY_SNAPSHOT_UAV_TABLES"));

fn shade_set() -> [f32; 2] {
    // With real camera distances (near 0.05 m in play instead of the old fixed
    // 0.1 m), 0.3 m in real metres matches the reach 0.6 m had before.
    let default_radius = if AMBIENT_CAMERA.start() { 0.3 } else { 0.6 };
    let mut shade = [1.0, default_radius];
    let set = std::env::var("VICTORY_AMBIENT_SHADE").unwrap_or_default();
    for (to, v) in shade.iter_mut().zip(set.split(',')) {
        if let Ok(v) = v.trim().parse() {
            *to = v;
        }
    }
    shade
}

fn settle_set() -> [f32; 2] {
    // ReVIctory: "250,3" when unset.
    let set = std::env::var("VICTORY_AMBIENT_SETTLE").unwrap_or_default();
    let mut parts = set.split(',').map(|p| p.trim().parse::<f32>().ok());
    let ms = parts
        .next()
        .flatten()
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.0);
    let jump = parts
        .next()
        .flatten()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(3.0);
    [ms, jump]
}
