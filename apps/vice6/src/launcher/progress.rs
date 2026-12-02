//! How far a preload is, from the lines `vice6 preload` prints, for the
//! launcher's loading screen. The same lines `scripts\preload-window.ps1`
//! reads for the PowerShell launcher's window:
//!
//! 1. shaders translated into the cache (`translate.rs`, `precompile`):
//!    `N shaders in the cache, file F of T (P %, B % of bytes), S s`, and at
//!    the end `N shaders in the cache, X do not translate, S s`;
//! 2. the pipelines of earlier runs made (`warm.rs`, `run`):
//!    `… pipelines known, …; M to make, …`, then `C of M, S s`, then
//!    `M made in S s …`;
//! 3. those put into the pipeline library (`warm.rs`, `into_library`):
//!    `into the pipeline library: M pipelines …`, `C of M in the library, S s`,
//!    `C of M in the pipeline library in S s`.
//!
//! The preload's end is said by `play.rs` (`finish_preload`): `Shaders
//! preloaded in …`, `The preload stopped …` or `The preload did not start …`,
//! each ending `Starting the game.`

use std::time::{Duration, Instant};

/// A step of the preload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Shaders,
    Pipelines,
    Library,
    /// The preload is over and the game is starting.
    Starting,
}

impl Step {
    pub(crate) fn number(self) -> usize {
        match self {
            Step::Shaders => 1,
            Step::Pipelines => 2,
            Step::Library => 3,
            Step::Starting => 3,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Step::Shaders => "TRANSLATING SHADERS",
            Step::Pipelines => "BUILDING PIPELINES",
            Step::Library => "STORING PIPELINES",
            Step::Starting => "STARTING THE GAME",
        }
    }

    /// Where the step starts and ends on the whole bar: translating takes
    /// most of a first preload.
    fn span(self) -> (f32, f32) {
        match self {
            Step::Shaders => (0.0, 0.6),
            Step::Pipelines => (0.6, 0.93),
            Step::Library => (0.93, 1.0),
            Step::Starting => (1.0, 1.0),
        }
    }
}

/// What the preload's lines said so far.
#[derive(Clone, Debug)]
pub(crate) struct Preload {
    pub step: Step,
    /// How far the step is, 0 to 1, when it says.
    pub fraction: Option<f32>,
    /// Shaders in the cache, the last count printed.
    pub shaders: usize,
    /// `done of total` of the step, when it counts.
    pub count: Option<(usize, usize)>,
    /// The preload's own last word: how it ended.
    pub ended: Option<String>,
    step_began: Instant,
}

/// The leading number of `text` and the rest after it.
fn number(text: &str) -> Option<(usize, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}

impl Preload {
    /// A preload whose first line was `line`; `None` for a line no preload
    /// prints first.
    pub(crate) fn begin(line: &str) -> Option<Preload> {
        let mut p = Preload { step: Step::Shaders, fraction: None, shaders: 0, count: None, ended: None, step_began: Instant::now() };
        p.feed(line).then_some(p)
    }

    fn enter(&mut self, step: Step) {
        if self.step != step {
            self.step = step;
            self.fraction = None;
            self.count = None;
            self.step_began = Instant::now();
        }
    }

    /// Takes in one line; whether it was one of the preload's.
    pub(crate) fn feed(&mut self, line: &str) -> bool {
        let t = line.trim();
        if t.starts_with("Convert:") {
            return false;
        }
        if let Some((n, rest)) = number(t) {
            if let Some(rest) = rest.strip_prefix(" shaders in the cache, ") {
                self.enter(Step::Shaders);
                self.shaders = n;
                if rest.contains(" do not translate") {
                    self.fraction = Some(1.0);
                } else if let Some(at) = rest.find(" % of bytes)")
                    && let Some(open) = rest[..at].rfind(", ")
                    && let Ok(percent) = rest[open + 2..at].parse::<f32>()
                {
                    self.fraction = Some(percent / 100.0);
                }
                return true;
            }
            if let Some(rest) = rest.strip_prefix(" pipelines known, ") {
                let to_make = rest.split("; ").last().and_then(number).map(|(m, _)| m);
                self.enter(Step::Pipelines);
                self.count = to_make.map(|m| (0, m));
                self.fraction = Some(if to_make == Some(0) { 1.0 } else { 0.0 });
                return true;
            }
            if let Some(rest) = rest.strip_prefix(" of ")
                && let Some((total, tail)) = number(rest)
            {
                let step = if tail.starts_with(" in the library, ") || tail.starts_with(" in the pipeline library in ") {
                    Step::Library
                } else if tail.starts_with(", ") && tail.ends_with(" s") {
                    Step::Pipelines
                } else {
                    return false;
                };
                self.enter(step);
                let done = if tail.starts_with(" in the pipeline library in ") { total } else { n };
                self.count = Some((done, total));
                self.fraction = Some(done as f32 / total.max(1) as f32);
                return true;
            }
            if rest.starts_with(" made in ") {
                self.enter(Step::Pipelines);
                self.fraction = Some(1.0);
                return true;
            }
        }
        if let Some(rest) = t.strip_prefix("into the pipeline library: ")
            && let Some((m, _)) = number(rest)
        {
            self.enter(Step::Library);
            self.count = Some((0, m));
            self.fraction = Some(if m == 0 { 1.0 } else { 0.0 });
            return true;
        }
        if t.ends_with("Starting the game.")
            && (t.starts_with("Shaders preloaded") || t.starts_with("The preload stopped") || t.starts_with("The preload did not start"))
        {
            self.enter(Step::Starting);
            self.fraction = Some(1.0);
            self.ended = Some(t.trim_end_matches("Starting the game.").trim().to_owned());
            return true;
        }
        false
    }

    /// How far the whole preload is, 0 to 1, when the step says.
    pub(crate) fn overall(&self) -> Option<f32> {
        let (from, to) = self.step.span();
        self.fraction.map(|f| from + (to - from) * f.clamp(0.0, 1.0))
    }

    /// About how long the step has left, from how fast it went so far.
    pub(crate) fn left(&self) -> Option<Duration> {
        let f = self.fraction?;
        let spent = self.step_began.elapsed().as_secs_f32();
        (f > 0.02 && f < 1.0 && spent > 5.0).then(|| Duration::from_secs_f32(spent * (1.0 - f) / f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_preload_goes_through_its_three_steps() {
        let mut p = Preload::begin("25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s").unwrap();
        assert_eq!((p.step, p.shaders, p.fraction), (Step::Shaders, 25000, Some(0.41)));
        assert!((p.overall().unwrap() - 0.246).abs() < 1e-3);
        assert!(p.feed("31000 shaders in the cache, 12 do not translate, 300 s"));
        assert_eq!(p.overall(), Some(0.6));
        assert!(p.feed(
            "60672 pipelines known, 5000 to warm, named in 1.2 s (3 have no host pipeline here); \
             10 made before by what is in them (x, on y), 2 the same as another, 0 bad; 4000 to make, 16 processes"
        ));
        assert_eq!((p.step, p.count), (Step::Pipelines, Some((0, 4000))));
        assert!(p.feed("1000 of 4000, 20 s"));
        assert_eq!(p.fraction, Some(0.25));
        assert!(p.feed("4000 made in 80 s (0 have no host pipeline, 0 ended their process); ms each: median 1.0"));
        assert!(p.feed("into the pipeline library: 900 pipelines (loading and slow ones), 16 threads"));
        assert_eq!((p.step, p.count), (Step::Library, Some((0, 900))));
        assert!(p.feed("450 of 900 in the library, 3 s"));
        assert_eq!(p.fraction, Some(0.5));
        assert!(p.feed("900 of 900 in the pipeline library in 6 s"));
        assert_eq!(p.overall(), Some(1.0));
        assert!(p.feed("Shaders preloaded in 7.5 min. Starting the game."));
        assert_eq!((p.step, p.ended.as_deref()), (Step::Starting, Some("Shaders preloaded in 7.5 min.")));
    }

    #[test]
    fn other_lines_are_not_the_preloads() {
        assert!(Preload::begin("Log: C:\\logs\\x.log").is_none());
        assert!(Preload::begin("2026-12-02T14:01:11Z INFO vice6_loader: imports bound").is_none());
        let mut p = Preload::begin("1 shaders in the cache, file 1 of 9 (11 %, 0 % of bytes), 0 s").unwrap();
        assert!(!p.feed("pipeline 12 abc: no host pipeline"));
        assert!(!p.feed("3 of 4 things"));
    }

    #[test]
    fn convert_transcript_reaches_done_and_ignores_convert_summary_lines() {
        let mut p = Preload::begin("25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s").unwrap();
        assert!(p.feed("31000 shaders in the cache, 12 do not translate, 300 s"));
        assert!(!p.feed("Pipeline warm-up: every known pipeline (--all)"));
        assert!(p.feed(
            "60672 pipelines known, 60672 to warm, named in 1.2 s (3 have no host pipeline here); \
             10 made before by what is in them (x, on y), 2 the same as another, 0 bad; 4000 to make, 16 processes"
        ));
        assert!(p.feed("4000 made in 80 s (3 have no host pipeline, 0 ended their process); ms each: median 1.0"));
        assert!(p.feed("into the pipeline library: 900 pipelines (loading and slow ones), 16 threads"));
        assert!(p.feed("900 of 900 in the pipeline library in 6 s"));
        assert!(!p.feed("Convert: 31000 shaders in the cache"));
        assert!(!p.feed(
            "Convert: 60672 pipelines known, 60669 warmed, 900 in the pipeline library, 0 bad, 3 have no host pipeline, 0 not covered"
        ));
        assert_eq!((p.step, p.count, p.overall()), (Step::Library, Some((900, 900)), Some(1.0)));
        assert!(p.feed("Shaders preloaded in 7.5 min. Starting the game."));
        assert_eq!((p.step, p.overall(), p.ended.as_deref()), (Step::Starting, Some(1.0), Some("Shaders preloaded in 7.5 min.")));
    }
}
