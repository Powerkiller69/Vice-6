//! The first start's setup: where the player's game files are.
//!
//! `vice6` started with no title named and none beside it used to stop with
//! a line of text in a console window that closed at once on a double click.
//! Now it greets the player and opens Windows' own folder picker, for the
//! folder of their game files, the one that holds `game_scarlett_master.exe`.
//! A folder that does not hold it is refused with a box that says so and
//! offers to pick again; one whose only subfolder with the game in it is one
//! level down is taken too (a dump unpacked into a folder of its own).
//!
//! The choice is kept in `game-folder.txt` beside the settings
//! (`%LOCALAPPDATA%\vice6`), so it is asked once. A kept folder that no longer
//! holds the game is asked for again, and `vice6 play --pick-game` asks
//! again on purpose (the game moved to another drive, say).
//!
//! Nothing is written into the game's folder, and the picker reads nothing
//! in it but the one file name it looks for.

use std::path::{Path, PathBuf};

/// The file in the settings folder that names the game folder chosen.
const KEPT: &str = "game-folder.txt";

/// The title's executable in `folder`, or in one of its folders one level
/// down (the first by name, so the answer does not change from run to run).
pub(crate) fn title_in(folder: &Path, game: &str) -> Option<PathBuf> {
    let direct = folder.join(game);
    if direct.is_file() {
        return Some(direct);
    }
    let mut below: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path().join(game))
        .filter(|p| p.is_file())
        .collect();
    below.sort();
    below.into_iter().next()
}

/// The game folder kept from an earlier start, if it still holds the title.
pub(crate) fn kept(home: &Path, game: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(home.join(KEPT)).ok()?;
    let folder = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    title_in(Path::new(folder), game)
}

/// Keeps `folder` as the game folder for the next start. A failure only
/// means the next start asks again, so it is said and not returned.
fn keep(home: &Path, folder: &Path) {
    let _ = std::fs::create_dir_all(home);
    if let Err(e) = std::fs::write(home.join(KEPT), format!("{}\r\n", folder.display())) {
        eprintln!("the game folder could not be kept in {}: {e}", home.join(KEPT).display());
    }
}

/// The title's executable: the kept game folder's (unless `again`), else
/// the one the player picks. `None` when the player cancels.
pub(crate) fn title(home: &Path, game: &str, again: bool) -> Option<PathBuf> {
    if !again && let Some(exe) = kept(home, game) {
        return Some(exe);
    }
    if !gui::welcome(game) {
        return None;
    }
    let exe = choose(game)?;
    keep(home, exe.parent().unwrap_or(&exe));
    Some(exe)
}

/// The title's executable in a folder the player picks, asked again while
/// the folder picked does not hold it. `None` when the player cancels.
/// (The launcher's ADD GAME, and the first start's picker.)
pub(crate) fn choose(game: &str) -> Option<PathBuf> {
    loop {
        let folder = gui::pick_folder(game)?;
        if let Some(exe) = title_in(&folder, game) {
            return Some(exe);
        }
        if !gui::wrong_folder(&folder, game) {
            return None;
        }
    }
}

#[cfg(windows)]
mod gui {
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::HSTRING;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDOK, IDRETRY, MB_ICONINFORMATION, MB_ICONWARNING, MB_OKCANCEL, MB_RETRYCANCEL, MB_SETFOREGROUND, MB_TOPMOST,
        MessageBoxW,
    };

    const CAPTION: &str = "Vice 6";
    /// `HRESULT_FROM_WIN32(ERROR_CANCELLED)`: the picker was closed unchosen.
    const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn message(text: &str, style: u32) -> i32 {
        let (text, caption) = (wide(text), wide(CAPTION));
        // SAFETY: both strings are NUL-terminated and live across the call; a
        // null owner window is allowed (the box stands on its own).
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), style | MB_SETFOREGROUND | MB_TOPMOST) }
    }

    pub(super) fn welcome(game: &str) -> bool {
        message(
            &format!(
                "Welcome to Vice 6.\n\n\
                 Vice 6 plays your own copy of the game. Choose the folder of your \
                 game files next: the folder that holds {game}.\n\n\
                 This is asked once; Vice 6 remembers the folder. To choose another \
                 later, start it with --pick-game."
            ),
            MB_OKCANCEL | MB_ICONINFORMATION,
        ) == IDOK
    }

    pub(super) fn wrong_folder(folder: &Path, game: &str) -> bool {
        message(
            &format!(
                "{game} is not in\n{}\nnor in a folder inside it.\n\n\
                 Choose the folder of your game files: the one that holds {game}.",
                folder.display()
            ),
            MB_RETRYCANCEL | MB_ICONWARNING,
        ) == IDRETRY
    }

    pub(super) fn pick_folder(game: &str) -> Option<PathBuf> {
        // SAFETY: COM is set up on this thread for the dialog's lifetime and
        // torn down only if this call set it up; the dialog and the item are
        // COM references released on drop; the path's buffer comes from the
        // dialog and is freed once, after it is copied.
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let picked = (|| -> windows::core::Result<Option<PathBuf>> {
                let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                let options = dialog.GetOptions()?;
                dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
                dialog.SetTitle(&HSTRING::from(format!("Vice 6: choose the folder that holds {game}")))?;
                dialog.SetOkButtonLabel(&HSTRING::from("Use this folder"))?;
                match dialog.Show(None) {
                    Err(e) if e.code().0 == CANCELLED => return Ok(None),
                    other => other?,
                }
                let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let text = path.to_string();
                CoTaskMemFree(Some(path.0 as *const _));
                Ok(Some(PathBuf::from(text.map_err(|_| windows::core::Error::empty())?)))
            })();
            if init.is_ok() {
                CoUninitialize();
            }
            picked.unwrap_or_else(|e| {
                eprintln!("the folder picker could not be shown: {e}");
                None
            })
        }
    }
}

/// shortcut: no picker off Windows (where the title does not run anyway);
/// the title is named on the command line there.
#[cfg(not(windows))]
mod gui {
    use std::path::{Path, PathBuf};

    pub(super) fn welcome(_: &str) -> bool {
        false
    }
    pub(super) fn wrong_folder(_: &Path, _: &str) -> bool {
        false
    }
    pub(super) fn pick_folder(_: &str) -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "game.exe";

    #[test]
    fn the_title_is_found_in_the_folder_or_one_level_down() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(title_in(dir.path(), GAME), None);
        std::fs::create_dir_all(dir.path().join("b")).unwrap();
        std::fs::create_dir_all(dir.path().join("a")).unwrap();
        std::fs::write(dir.path().join("b").join(GAME), b"").unwrap();
        std::fs::write(dir.path().join("a").join(GAME), b"").unwrap();
        assert_eq!(title_in(dir.path(), GAME), Some(dir.path().join("a").join(GAME)));
        std::fs::write(dir.path().join(GAME), b"").unwrap();
        assert_eq!(title_in(dir.path(), GAME), Some(dir.path().join(GAME)));
    }

    #[test]
    fn a_kept_folder_counts_only_while_it_holds_the_title() {
        let home = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        assert_eq!(kept(home.path(), GAME), None);
        keep(home.path(), game.path());
        assert_eq!(kept(home.path(), GAME), None);
        std::fs::write(game.path().join(GAME), b"").unwrap();
        assert_eq!(kept(home.path(), GAME), Some(game.path().join(GAME)));
    }
}
