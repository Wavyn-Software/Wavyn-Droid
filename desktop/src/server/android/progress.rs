//! How far opening an app is, and what is left. Each computer takes its own time: the one of each step is remembered for the
//! next time.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::server::settings;

/// The seconds of each step in this computer, in JSON.
const SETTING: &str = "android.times";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Download,
    Prepare,
    Upgrade,
    FirstStart,
    Start,
    Install,
    Open,
}

type Times = BTreeMap<Stage, f64>;

fn times() -> Times {
    settings::get(SETTING)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

impl Stage {
    /// In seconds, until it is known.
    fn usual(self) -> f64 {
        match self {
            Self::Download => 180.0,
            Self::Prepare | Self::Upgrade => 60.0,
            Self::FirstStart => 90.0,
            Self::Start => 30.0,
            Self::Install => 10.0,
            Self::Open => 3.0,
        }
    }
}

/// The steps of opening an app, in order.
pub struct Progress {
    steps: Vec<(Stage, f64)>,
    now: usize,
    since: Instant,
}

/// How much of a step is done when it has taken `elapsed` of the `usual` seconds. It slows down near the end, instead of
/// stopping there, if it takes longer.
fn done(elapsed: f64, usual: f64) -> f64 {
    let part = elapsed / usual.max(0.1);
    if part < 0.8 {
        part
    } else {
        1.0 - 0.2 * (-(part - 0.8) / 0.2).exp()
    }
}

impl Progress {
    pub fn new(stages: &[Stage]) -> Self {
        Self::with(stages, &times())
    }

    fn with(stages: &[Stage], times: &Times) -> Self {
        let seconds = |stage: &Stage| times.get(stage).copied().unwrap_or(stage.usual());
        Self {
            steps: stages.iter().map(|s| (*s, seconds(s))).collect(),
            now: 0,
            since: Instant::now(),
        }
    }

    /// The next step begins: returns how long the previous one took, to remember it. The ones in between weren't needed.
    pub fn enter(&mut self, stage: Stage) -> Option<(Stage, Duration)> {
        let (previous, _) = *self.steps.get(self.now)?;
        if previous == stage {
            return None;
        }
        let took = self.since.elapsed();
        match self.steps[self.now..].iter().position(|s| s.0 == stage) {
            Some(ahead) => self.now += ahead,
            // It wasn't expected
            None => {
                self.now += 1;
                self.steps.insert(self.now, (stage, stage.usual()));
            }
        }
        self.since = Instant::now();
        Some((previous, took))
    }

    /// The app is open: how long the last step took.
    pub fn end(self) -> Option<(Stage, Duration)> {
        let (stage, _) = *self.steps.get(self.now)?;
        Some((stage, self.since.elapsed()))
    }

    /// What is done, from 0 to 1, and the seconds left. `download`: the bytes of the current step, and the total.
    pub fn get(&self, download: Option<(u64, u64)>) -> (f64, u64) {
        self.after(self.since.elapsed().as_secs_f64(), download)
    }

    fn after(&self, elapsed: f64, download: Option<(u64, u64)>) -> (f64, u64) {
        let Some((_, usual)) = self.steps.get(self.now) else {
            return (1.0, 0);
        };
        let (part, left) = match download {
            Some((bytes, total)) if total > 0 => {
                let part = bytes as f64 / total as f64;
                // The speed isn't known at the beginning
                let left = if elapsed > 3.0 && part > 0.0 {
                    elapsed * (1.0 - part) / part
                } else {
                    usual * (1.0 - part)
                };
                (part, left)
            }
            _ => {
                let part = done(elapsed, *usual);
                (part, (usual - elapsed).max(usual * (1.0 - part)))
            }
        };
        let sum = |steps: &[(Stage, f64)]| steps.iter().map(|step| step.1).sum::<f64>();
        let before = sum(&self.steps[..self.now]);
        let later = sum(&self.steps[self.now + 1..]);
        let all = before + usual + later;
        ((before + usual * part) / all, (left + later).ceil() as u64)
    }
}

/// Remembers how long a step took. The mean with the other times: the computer isn't always as busy.
pub fn remember(stage: Stage, took: Duration) {
    let mut times = times();
    let took = took.as_secs_f64();
    let mean = times.get(&stage).map_or(took, |last| (last + took) / 2.0);
    times.insert(stage, (mean * 10.0).round() / 10.0);
    if let Ok(text) = serde_json::to_string(&times) {
        settings::set_logged(SETTING, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_and_never_ends_before_time() {
        let times = Times::from([(Stage::Start, 20.0), (Stage::Open, 5.0)]);
        let mut progress = Progress::with(&[Stage::Start, Stage::Install, Stage::Open], &times);
        assert_eq!(progress.after(10.0, None), (10.0 / 35.0, 25));
        // It takes longer than usual
        let (part, left) = progress.after(60.0, None);
        assert!(part < 20.0 / 35.0 && left >= 15);

        // Already installed: that step is skipped
        assert_eq!(progress.enter(Stage::Open).unwrap().0, Stage::Start);
        assert_eq!(progress.after(0.0, None), (30.0 / 35.0, 5));
        assert!(progress.enter(Stage::Open).is_none());
    }

    #[test]
    fn a_download_goes_by_its_speed() {
        let progress = Progress::with(&[Stage::Download, Stage::Start], &Times::new());
        let (part, left) = progress.after(10.0, Some((25, 100)));
        assert_eq!((part, left), (45.0 / 210.0, 60));
    }

    #[test]
    fn the_times_are_kept_in_json() {
        let text = serde_json::to_string(&Times::from([(Stage::FirstStart, 1.5)])).unwrap();
        assert_eq!(text, r#"{"firstStart":1.5}"#);
        assert!(serde_json::from_str::<Times>(&text).is_ok());
    }
}
