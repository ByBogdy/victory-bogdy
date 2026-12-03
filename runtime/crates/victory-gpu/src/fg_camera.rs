//! The title's world camera for AMD's ML frame generation (independent work).
//!
//! `VICTORY_FG_ML=1` (off): the frame generation context is asked of the 4.x
//! provider, which wants the real camera in the world with every frame. The
//! pose is decoded from the view constants the ambient passes read anyway
//! (`VICTORY_AMBIENT_CAMERA`), and is given on only when it belongs to the
//! upscaling at hand: noted since the one before it, with the same vertical
//! field of view and near plane as the title gave its upscaler. Nothing is
//! ever made up: a frame without its pose has no generated frame, and after
//! [`GIVE_UP`] such frames in a row the analytical provider takes over until
//! the title is started again.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use crate::ambient_rv::CameraFrame;

/// Frames in a row without a pose after which the analytical provider runs.
const GIVE_UP: u32 = 600;
/// Poses kept between two upscalings.
const KEPT: usize = 16;

static NOTED: Mutex<Vec<CameraFrame>> = Mutex::new(Vec::new());
static MISSING: AtomicU32 = AtomicU32::new(0);
static GIVEN_UP: AtomicBool = AtomicBool::new(false);

/// Whether the ML provider is asked for (and not given up on).
pub(crate) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_FG_ML").is_some_and(|v| v == "1"))
        && !GIVEN_UP.load(Relaxed)
}

/// Whether cameras are worth noting: the ML provider is wanted and the last present wanted
/// generated frames. With frame generation off nothing is read or kept for it.
pub(crate) fn noting() -> bool {
    wanted() && crate::streamline::fsr::generation_wanted()
}

/// Notes the camera of view constants read while a list is recorded.
pub(crate) fn note(bytes: &[u8]) {
    let Some(frame) = crate::ambient_rv::camera_frame_from_view(bytes).filter(is_rigid) else {
        return;
    };
    let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    if noted.len() == KEPT {
        noted.remove(0);
    }
    noted.push(frame);
}

/// The pose of the upscaling recorded now; those noted before it are used up.
pub(crate) fn take(fov_y: f32, near: f32) -> Option<CameraFrame> {
    let noted = std::mem::take(&mut *NOTED.lock().unwrap_or_else(|e| e.into_inner()));
    matching(&noted, fov_y, near)
}

/// Counts a wanted frame with or without its pose; true when the ML provider
/// is given up on now.
pub(crate) fn count(there: bool) -> bool {
    if let Some(missed) = FRAMES.frame(there) {
        tracing::info!(
            "FSR ML frame generation: {missed} of the last {PER_LINE} frames had no camera (no generated frame for those)"
        );
    }
    if there {
        MISSING.store(0, Relaxed);
        return false;
    }
    MISSING.fetch_add(1, Relaxed) + 1 >= GIVE_UP && !GIVEN_UP.swap(true, Relaxed)
}

/// Frames a line of the log counts.
const PER_LINE: u32 = 1000;
static FRAMES: Frames = Frames(AtomicU32::new(0), AtomicU32::new(0));

/// Frames counted since the last line, and those of them without a camera.
struct Frames(AtomicU32, AtomicU32);

impl Frames {
    /// Counts a frame; at every [`PER_LINE`]th how many had no camera. (Called by the presents
    /// alone, one at a time.)
    fn frame(&self, there: bool) -> Option<u32> {
        if !there {
            self.1.fetch_add(1, Relaxed);
        }
        if self.0.fetch_add(1, Relaxed) + 1 < PER_LINE {
            return None;
        }
        self.0.store(0, Relaxed);
        Some(self.1.swap(0, Relaxed))
    }
}

/// Gives up on the ML provider (its context was not made).
pub(crate) fn give_up() {
    GIVEN_UP.store(true, Relaxed);
}

/// A camera at the origin, for the frame generation check without a title.
pub(crate) fn still(camera: &crate::streamline::plan::Camera) -> CameraFrame {
    let tan_y = (camera.fov_y * 0.5).tan();
    CameraFrame {
        pos: [0.0; 3],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        forward: [0.0, 0.0, 1.0],
        tan_x: tan_y * 16.0 / 9.0,
        tan_y,
        near: camera.near,
        far: camera.far,
    }
}

/// The latest camera with the upscaler's field of view and near plane: other
/// views of a frame (shadows, reflections) have their own.
fn matching(noted: &[CameraFrame], fov_y: f32, near: f32) -> Option<CameraFrame> {
    let tan_y = (fov_y * 0.5).tan();
    let close = |a: f32, b: f32| (a - b).abs() <= 0.01 * b.abs().max(1e-4);
    noted
        .iter()
        .rev()
        .find(|c| close(c.tan_y, tan_y) && close(c.near.min(c.far), near))
        .copied()
}

/// Whether the three directions are at right angles.
fn is_rigid(c: &CameraFrame) -> bool {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    [
        dot(c.right, c.up),
        dot(c.right, c.forward),
        dot(c.up, c.forward),
    ]
    .iter()
    .all(|d| d.abs() < 0.01)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(tan_y: f32, near: f32, x: f32) -> CameraFrame {
        CameraFrame {
            pos: [x, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            forward: [0.0, 1.0, 0.0],
            tan_x: tan_y * 16.0 / 9.0,
            tan_y,
            near,
            far: 10000.0,
        }
    }

    #[test]
    fn should_take_the_latest_camera_when_its_view_is_the_upscalers() {
        let fov = 2.0 * 0.45f32.atan();
        let noted = [
            camera(0.45, 0.15, 1.0),
            camera(0.45, 0.15, 2.0),
            camera(1.0, 0.15, 3.0),
            camera(0.45, 5.0, 4.0),
        ];
        assert_eq!(matching(&noted, fov, 0.15).map(|c| c.pos[0]), Some(2.0));
        assert!(matching(&noted[2..], fov, 0.15).is_none());
        assert!(matching(&[], fov, 0.15).is_none());
    }

    #[test]
    fn should_tell_the_frames_without_a_camera_when_a_line_is_due() {
        let frames = Frames(AtomicU32::new(0), AtomicU32::new(0));
        for line in 0..2 {
            for i in 1..PER_LINE {
                assert_eq!(frames.frame(i % 10 != 0), None, "line {line}");
            }
            assert_eq!(frames.frame(true), Some(99), "line {line}");
        }
    }

    #[test]
    fn should_refuse_a_camera_when_its_directions_are_skewed() {
        let mut c = camera(0.45, 0.15, 0.0);
        assert!(is_rigid(&c));
        c.up = [0.3, 0.0, 0.95];
        assert!(!is_rigid(&c));
    }
}
