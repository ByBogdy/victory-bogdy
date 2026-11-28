// SPDX-License-Identifier: GPL-3.0-or-later
// VIctory Bogdy original integration; input is explicit, not inferred gameplay.
use std::path::Path;

use anyhow::{Context, Result, ensure};

fn parse(text: &str) -> Result<bogdy_performance::FrameSummary> {
    let times = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.trim()
                .parse::<f64>()
                .context("expected one frame duration in ms per line")
        })
        .collect::<Result<Vec<_>>>()?;
    bogdy_performance::summarize(&times).context("empty or invalid rendered-frame durations")
}

pub fn run(path: &Path) -> Result<()> {
    let text = std::fs::read_to_string(path).context("reading frame-duration input")?;
    let summary = parse(&text)?;
    ensure!(summary.real_fps.is_finite(), "invalid FPS result");
    println!(
        "Input must contain rendered frames only; generated frames are excluded by the operator."
    );
    println!("real_fps={:.3}", summary.real_fps);
    println!("low_1_percent={:.3}", summary.low_1_percent);
    println!("low_01_percent={:.3}", summary.low_01_percent);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duration_input_is_measured_without_a_simulated_render_loop() {
        assert_eq!(parse("10\n30\n").unwrap().real_fps, 50.0);
        for input in ["", "invalid", "NaN", "0", "-1"] {
            assert!(parse(input).is_err());
        }
    }
}
