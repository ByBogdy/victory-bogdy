//! Renderer-independent performance policy. No GPU timings or FPS are fabricated.

#[derive(Debug, Clone, Copy)]
pub struct FrameSummary {
    pub real_fps: f64,
    /// Reciprocal of the mean of the slowest ceil(1%) frame times.
    pub low_1_percent: f64,
    pub low_01_percent: f64,
}

pub fn summarize(real_frame_times_ms: &[f64]) -> Option<FrameSummary> {
    if real_frame_times_ms.is_empty()
        || real_frame_times_ms
            .iter()
            .any(|t| !t.is_finite() || *t <= 0.0)
    {
        return None;
    }
    let mut times = real_frame_times_ms.to_vec();
    let total = times.iter().sum::<f64>();
    if !total.is_finite() {
        return None;
    }
    times.sort_by(|a, b| b.total_cmp(a));
    let low = |fraction: f64| {
        let count = ((times.len() as f64 * fraction).ceil() as usize).max(1);
        1000.0 / (times[..count].iter().sum::<f64>() / count as f64)
    };
    Some(FrameSummary {
        real_fps: 1000.0 / (total / times.len() as f64),
        low_1_percent: low(0.01),
        low_01_percent: low(0.001),
    })
}

#[derive(Debug)]
pub struct ResolutionController {
    scale: f64,
    minimum: f64,
    gpu_ema_ms: Option<f64>,
    cooldown: u8,
}

impl ResolutionController {
    pub fn new(minimum: f64, initial: f64) -> Option<Self> {
        if !minimum.is_finite()
            || !(0.25..=1.0).contains(&minimum)
            || !initial.is_finite()
            || !(minimum..=1.0).contains(&initial)
        {
            return None;
        }
        Some(Self {
            scale: initial,
            minimum,
            gpu_ema_ms: None,
            cooldown: 0,
        })
    }

    /// Supply real GPU timestamp durations, not presentation intervals.
    /// Invalid or CPU-bound samples do not lower the resolution.
    pub fn sample(&mut self, cpu_ms: f64, gpu_ms: f64) -> f64 {
        if !cpu_ms.is_finite() || !gpu_ms.is_finite() || cpu_ms < 0.0 || gpu_ms <= 0.0 {
            return self.scale;
        }
        let gpu = self
            .gpu_ema_ms
            .map_or(gpu_ms, |previous| previous * 0.9 + gpu_ms * 0.1);
        self.gpu_ema_ms = Some(gpu);
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return self.scale;
        }
        if cpu_ms >= 33.333 && cpu_ms >= gpu_ms {
            return self.scale;
        }
        let next = if gpu > 34.0 {
            self.scale - 0.02
        } else if gpu < 28.0 {
            self.scale + 0.02
        } else {
            self.scale
        };
        self.scale = next.clamp(self.minimum, 1.0);
        if next != self.scale || (28.0..=34.0).contains(&gpu) {
            return self.scale;
        }
        self.cooldown = 8;
        self.scale
    }

    pub fn internal_1080p(&self) -> (u32, u32) {
        let aligned = |size: f64| ((size * self.scale / 8.0).floor() as u32).max(1) * 8;
        (aligned(1920.0), aligned(1080.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenario {
    pub workload: String,
    pub output: (u32, u32),
    pub internal: (u32, u32),
    pub backend: String,
    pub settings: String,
    /// Local opaque environment label; not an automatically collected identifier.
    pub environment: String,
    pub cache_is_warm: bool,
    pub generated_frames_enabled: bool,
    pub seconds: u32,
}

pub fn may_promote(
    baseline_scenario: &Scenario,
    candidate_scenario: &Scenario,
    baseline: &[FrameSummary],
    candidate: &[FrameSummary],
) -> bool {
    if baseline_scenario != candidate_scenario
        || baseline_scenario.seconds < 60
        || baseline.len() < 3
        || candidate.len() < 3
    {
        return false;
    }
    let valid = |trials: &[FrameSummary]| {
        trials.iter().all(|t| {
            [t.real_fps, t.low_1_percent, t.low_01_percent]
                .iter()
                .all(|x| x.is_finite() && *x > 0.0)
                && t.low_01_percent <= t.low_1_percent
                && t.low_1_percent <= t.real_fps
        })
    };
    if !valid(baseline) || !valid(candidate) {
        return false;
    }
    let median = |values: Vec<f64>| {
        let mut values = values;
        values.sort_by(f64::total_cmp);
        let n = values.len();
        if n.is_multiple_of(2) {
            (values[n / 2 - 1] + values[n / 2]) / 2.0
        } else {
            values[n / 2]
        }
    };
    let measure = |values: &[FrameSummary], low: bool| {
        median(
            values
                .iter()
                .map(|v| if low { v.low_1_percent } else { v.real_fps })
                .collect(),
        )
    };
    measure(candidate, false) >= measure(baseline, false) * 1.05
        && measure(candidate, true) >= measure(baseline, true) * 0.98
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scenario {
        Scenario {
            workload: "synthetic-test-only".into(),
            output: (1920, 1080),
            internal: (1280, 720),
            backend: "test".into(),
            settings: "same".into(),
            environment: "local-test".into(),
            cache_is_warm: true,
            generated_frames_enabled: false,
            seconds: 60,
        }
    }
    fn trial(fps: f64, low: f64) -> FrameSummary {
        FrameSummary {
            real_fps: fps,
            low_1_percent: low,
            low_01_percent: low * 0.9,
        }
    }
    #[test]
    fn frame_statistics_use_duration_not_mean_instantaneous_fps() {
        let s = summarize(&[10.0, 30.0]).unwrap();
        assert_eq!(s.real_fps, 50.0);
        assert!((s.low_1_percent - 1000.0 / 30.0).abs() < 1e-9);
    }
    #[test]
    fn invalid_frames_are_rejected() {
        for frames in [&[][..], &[0.0], &[-1.0], &[f64::NAN], &[f64::INFINITY]] {
            assert!(summarize(frames).is_none());
        }
    }
    #[test]
    fn cpu_bottleneck_preserves_resolution() {
        let mut c = ResolutionController::new(0.5, 1.0).unwrap();
        for _ in 0..100 {
            assert_eq!(c.sample(50.0, 40.0), 1.0);
        }
    }
    #[test]
    fn gpu_pressure_is_bounded_and_does_not_oscillate_at_target() {
        let mut c = ResolutionController::new(0.5, 1.0).unwrap();
        for _ in 0..1000 {
            c.sample(10.0, 50.0);
        }
        assert_eq!(c.scale, 0.5);
        let (w, h) = c.internal_1080p();
        assert_eq!(w % 8, 0);
        assert_eq!(h % 8, 0);
        let mut steady = ResolutionController::new(0.5, 0.8).unwrap();
        for i in 0..100 {
            assert_eq!(
                steady.sample(10.0, if i % 2 == 0 { 32.0 } else { 33.5 }),
                0.8
            );
        }
    }
    #[test]
    fn promotion_rejects_incomparable_generated_frames_and_regressions() {
        let base = vec![trial(30.0, 25.0); 3];
        let faster = vec![trial(33.0, 25.0); 3];
        assert!(may_promote(&scene(), &scene(), &base, &faster));
        let mut different = scene();
        different.generated_frames_enabled = true;
        assert!(!may_promote(&scene(), &different, &base, &faster));
        assert!(!may_promote(
            &scene(),
            &scene(),
            &base,
            &[trial(40.0, 20.0); 3]
        ));
        assert!(!may_promote(&scene(), &scene(), &base, &faster[..2]));
    }
}
