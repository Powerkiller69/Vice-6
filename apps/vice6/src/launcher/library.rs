//! The launcher's library: the games the player added, what each is
//! called and pictured as, and the options each is started with.
//!
//! Kept in `library.toml` beside the settings (`%LOCALAPPDATA%\vice6`). A
//! game is its folder; its name and pictures are read from that folder's own
//! `MicrosoftGame.Config` each time the launcher opens, so nothing of the
//! game is copied anywhere (docs/asset-policy.md). The options are the
//! `vice6 play` flags, so a start from the launcher is the same start as one
//! from a shortcut or the old `PLAY_FRAMEGEN.cmd` menu.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The library file in the settings folder.
const FILE: &str = "library.toml";
/// The game folder `pick.rs` keeps from a first start before the launcher.
const KEPT: &str = "game-folder.txt";

/// How a game is started: the flags of `vice6 play`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    pub series_s: bool,
    /// `1440`, `1080to1440` or `4k`.
    pub res: String,
    /// `off`, `dlaa`, `quality`, `balanced`, `performance` or `ultraperformance`.
    pub dlss: String,
    /// Frames shown for each rendered: 0 is off, else 2 to 6.
    pub framegen: u32,
    /// `auto`, `dlss`, `fsr` or `fsr4`.
    pub fg_type: String,
    /// The frame rate cap; 1000 is none.
    pub fps: u32,
    /// Every shader made before the game starts.
    pub preload: bool,
    /// The worker pools sized for this PC's processor and the placed order
    /// (`play-vice6-framegen.ps1`'s tuning; off is its `VICE6_NO_TUNE=1`).
    pub tune: bool,
    /// The EXTREME modes: bigger pools on 24 or more threads, and the game at
    /// High priority (the launcher raises it).
    pub extreme: bool,
    /// Faces drawn with their mesh relocation kept (`PLAY_FACES_FIX.cmd`):
    /// only the heat haze program is left out.
    pub faces_fix: bool,
}

impl Default for Options {
    fn default() -> Self {
        PRESETS[0].1.clone()
    }
}

impl Options {
    /// The `vice6 play` arguments after the title's path, on this PC.
    pub(crate) fn args(&self) -> Vec<String> {
        self.args_for(std::thread::available_parallelism().map_or(8, |n| n.get()))
    }

    /// [`Self::args`] on a PC of `cpus` logical processors.
    pub(crate) fn args_for(&self, cpus: usize) -> Vec<String> {
        let mut args = vec![
            "--res".to_owned(),
            self.res.clone(),
            "--dlss".to_owned(),
            self.dlss.clone(),
            "--fg-type".to_owned(),
            self.fg_type.clone(),
            "--fps".to_owned(),
            self.fps.clamp(1, 1000).to_string(),
        ];
        if self.series_s {
            args.push("--series-s".to_owned());
        }
        if (2..=6).contains(&self.framegen) {
            args.extend(["--framegen".to_owned(), self.framegen.to_string()]);
        }
        if self.preload {
            args.push("--preload".to_owned());
        }
        for (name, value) in self.switches(cpus) {
            args.extend(["--set".to_owned(), format!("{name}={value}")]);
        }
        args
    }

    /// The switches `play-vice6-framegen.ps1` adds, by the same rules.
    fn switches(&self, cpus: usize) -> Vec<(&'static str, &'static str)> {
        let mut s = Vec::new();
        if self.tune {
            s.push(("VICE6_PLACED_ORDER", "1"));
            if cpus >= 16 {
                let land = match (cpus >= 24, self.extreme) {
                    (true, true) => "12",
                    (true, false) => "8",
                    (false, _) => "6",
                };
                s.extend([("VICE6_THIN_THREADS", "12"), ("VICE6_UNDER_THREADS", "8"), ("VICE6_LAND_THREADS", land)]);
                if cpus >= 24 && self.extreme {
                    s.push(("VICE6_PIPELINE_WORKERS", "4"));
                }
            }
        }
        if self.faces_fix {
            // The heat haze program; the face mesh relocation one (02384a60fda6f2d0) is kept.
            s.push(("VICE6_LEAVE_OUT", "731a39171b568298"));
        }
        s
    }
}

fn preset(series_s: bool, dlss: &str, framegen: u32) -> Options {
    Options {
        series_s,
        res: "1440".to_owned(),
        dlss: dlss.to_owned(),
        framegen,
        fg_type: "auto".to_owned(),
        fps: 1000,
        preload: false,
        tune: true,
        extreme: false,
        faces_fix: false,
    }
}

/// The modes of `PLAY_FRAMEGEN.cmd` (`scripts\play-vice6-framegen.ps1`),
/// by the names its menu gives them, and `PLAY_FACES_FIX.cmd`'s. The first
/// is the recommended one and the default.
static PRESETS: std::sync::LazyLock<Vec<(&'static str, Options)>> = std::sync::LazyLock::new(|| {
    vec![
        ("RECOMMENDED", preset(false, "quality", 2)),
        ("NO FRAME GEN", preset(false, "quality", 0)),
        ("SERIES S", preset(true, "quality", 2)),
        ("PERFORMANCE", preset(false, "performance", 2)),
        ("EXTREME S", Options { extreme: true, ..preset(true, "performance", 2) }),
        ("EXTREME X", Options { extreme: true, ..preset(false, "performance", 2) }),
        ("FACES FIX", Options { faces_fix: true, ..preset(false, "quality", 2) }),
    ]
});

/// The presets, by name.
pub(crate) fn presets() -> &'static [(&'static str, Options)] {
    &PRESETS
}

/// One game of the library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Game {
    /// The folder that holds the title's executable.
    pub folder: PathBuf,
    #[serde(default)]
    pub options: Options,
}

/// What a game folder says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Looks {
    pub name: Option<String>,
    /// The 16:9 splash screen picture.
    pub splash: Option<PathBuf>,
    /// The square 480x480 logo.
    pub logo: Option<PathBuf>,
}

/// The value of `attribute` in `xml` (the first one), entities undone.
fn attribute(xml: &str, attribute: &str) -> Option<String> {
    let start = xml.find(&format!(" {attribute}=\""))? + attribute.len() + 3;
    let len = xml[start..].find('"')?;
    let value = xml[start..start + len]
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    Some(value).filter(|v| !v.trim().is_empty())
}

/// The name and pictures `folder`'s `MicrosoftGame.Config` names, those
/// pictures that are there.
pub(crate) fn looks(folder: &Path) -> Looks {
    let Ok(xml) = std::fs::read_to_string(folder.join("MicrosoftGame.Config")) else {
        return Looks::default();
    };
    let picture = |name: &str| attribute(&xml, name).map(|file| folder.join(file)).filter(|p| p.is_file());
    Looks {
        name: attribute(&xml, "OverrideDisplayName").or_else(|| attribute(&xml, "DefaultDisplayName")),
        splash: picture("SplashScreenImage"),
        logo: picture("Square480x480Logo").or_else(|| picture("Square150x150Logo")),
    }
}

/// The library as kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Library {
    #[serde(default, rename = "game")]
    pub games: Vec<Game>,
    /// The folder of the game picked last, shown first.
    #[serde(default)]
    pub last: Option<PathBuf>,
}

impl Library {
    /// The library in `home`; a first one holds the folder `pick.rs` kept.
    pub(crate) fn load(home: &Path) -> Library {
        let mut library: Library = std::fs::read_to_string(home.join(FILE))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        if library.games.is_empty()
            && let Ok(kept) = std::fs::read_to_string(home.join(KEPT))
            && let Some(folder) = kept.lines().map(str::trim).find(|l| !l.is_empty())
        {
            library.add(PathBuf::from(folder));
        }
        library
    }

    /// Writes the library to `home`.
    pub(crate) fn save(&self, home: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(home)?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(home.join(FILE), text)
    }

    /// Adds `folder` (once) and makes it the one picked; its index.
    pub(crate) fn add(&mut self, folder: PathBuf) -> usize {
        let at = match self.games.iter().position(|g| g.folder == folder) {
            Some(at) => at,
            None => {
                self.games.push(Game { folder: folder.clone(), options: Options::default() });
                self.games.len() - 1
            }
        };
        self.last = Some(folder);
        at
    }

    /// Takes the game at `at` out of the library (its folder is not touched).
    pub(crate) fn remove(&mut self, at: usize) {
        if at < self.games.len() {
            let gone = self.games.remove(at);
            if self.last.as_ref() == Some(&gone.folder) {
                self.last = self.games.first().map(|g| g.folder.clone());
            }
        }
    }

    /// The index of the game picked last.
    pub(crate) fn picked(&self) -> Option<usize> {
        let last = self.last.as_ref();
        self.games.iter().position(|g| Some(&g.folder) == last).or((!self.games.is_empty()).then_some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recommended_preset_is_the_default_and_starts_with_frame_generation() {
        let o = Options::default();
        assert_eq!(presets()[0].0, "RECOMMENDED");
        assert_eq!(
            o.args_for(8),
            [
                "--res", "1440", "--dlss", "quality", "--fg-type", "auto", "--fps", "1000", "--framegen", "2",
                "--set", "VICE6_PLACED_ORDER=1",
            ]
        );
    }

    #[test]
    fn the_pools_follow_the_scripts_rules() {
        let set = |o: &Options, cpus| -> Vec<String> {
            o.args_for(cpus).windows(2).filter(|w| w[0] == "--set").map(|w| w[1].clone()).collect()
        };
        let plain = Options::default();
        assert!(set(&plain, 16).contains(&"VICE6_LAND_THREADS=6".to_owned()));
        assert!(set(&plain, 24).contains(&"VICE6_LAND_THREADS=8".to_owned()));
        let extreme = &presets().iter().find(|(name, _)| *name == "EXTREME X").unwrap().1;
        let s = set(extreme, 32);
        assert!(s.contains(&"VICE6_LAND_THREADS=12".to_owned()) && s.contains(&"VICE6_PIPELINE_WORKERS=4".to_owned()));
        assert!(set(&Options { tune: false, ..Options::default() }, 32).is_empty());
        let faces = Options { faces_fix: true, tune: false, ..Options::default() };
        assert_eq!(set(&faces, 8), ["VICE6_LEAVE_OUT=731a39171b568298"]);
    }

    #[test]
    fn frame_generation_off_and_series_s_and_preload_become_their_flags() {
        let o = Options { framegen: 0, series_s: true, preload: true, fps: 60, ..Options::default() };
        let args = o.args();
        assert!(!args.contains(&"--framegen".to_owned()));
        assert!(args.contains(&"--series-s".to_owned()) && args.contains(&"--preload".to_owned()));
        assert!(args.windows(2).any(|w| w == ["--fps", "60"]));
    }

    #[test]
    fn a_game_folder_names_itself_and_its_pictures() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("MicrosoftGame.Config"),
            r#"<Game><ShellVisuals DefaultDisplayName="Tom &amp; Jerry" Square480x480Logo="big.png"
               Square150x150Logo="small.png" SplashScreenImage="splash.png" /></Game>"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("small.png"), b"").unwrap();
        std::fs::write(dir.path().join("splash.png"), b"").unwrap();
        let l = looks(dir.path());
        assert_eq!(l.name.as_deref(), Some("Tom & Jerry"));
        assert_eq!(l.splash, Some(dir.path().join("splash.png")));
        // The 480 logo is not there: the 150 one stands in.
        assert_eq!(l.logo, Some(dir.path().join("small.png")));
        assert_eq!(looks(&dir.path().join("nothing")), Looks::default());
    }

    #[test]
    fn the_library_keeps_its_games_and_starts_from_a_kept_first_start() {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(KEPT), "D:\\dump\r\n").unwrap();
        let mut library = Library::load(home.path());
        assert_eq!(library.games.len(), 1);
        assert_eq!(library.picked(), Some(0));
        let second = library.add(PathBuf::from("E:\\other"));
        assert_eq!((second, library.add(PathBuf::from("E:\\other"))), (1, 1));
        library.games[1].options.framegen = 4;
        library.save(home.path()).unwrap();
        let again = Library::load(home.path());
        assert_eq!(again, library);
        assert_eq!(again.picked(), Some(1));
        let mut fewer = again;
        fewer.remove(1);
        assert_eq!((fewer.games.len(), fewer.picked()), (1, Some(0)));
    }
}
