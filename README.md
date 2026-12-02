# Vice 6

Vice 6 runs the Xbox Series version of the game natively on a Windows PC from your own dump: the game's x86-64 code runs directly without CPU emulation, Xbox system calls are reimplemented, and GPU shaders are converted to PC DXIL. **No game files, code, or assets are included in this repository or ever accepted.**

**About:** Maintained as a solo-developer build by [Powerkiller69](https://github.com/Powerkiller69). AI tools were actively used throughout its development.

## Where it stands

Playable on Windows 10 and 11 with NVIDIA RTX GPUs. Tested on Windows 11, Ryzen 7 9800X3D, 64 GB RAM, GeForce RTX 5070 12 GB, Xbox Series build v1.0.2.1, Series X profile, 2560x1440 output, and DLSS Quality:

| Metric | Measured result |
| --- | --- |
| Opening rooms (Series X, 1440p DLSS Quality) | Mostly 26-30 fps rendered (33-38 ms/frame) |
| DLSS Frame Generation (2x to 6x) | 2, 4, or 6 frames shown per rendered frame (Streamline count) |
| Open water (first boat ride, RTX 5070) | 30 fps with water light off (25 fps with it on) |
| Series S profile (720p to 1080p DLSS, same rooms) | 15-17 fps rendered |
| Device losses and crashes | None in the measured runs |

**Known limits:**
- **CPU-GPU shared-memory sync is the frame-time wall:** because PC CPU and GPU do not share memory like the console, noticing and moving writes on the submitting thread takes most of each frame ([docs/findings.md](docs/findings.md)).
- **First-run shader and pipeline stutter:** translating shaders and compiling driver pipelines causes stutters until cached ahead of play.
- **No ray tracing by default:** the title's ray tracing is off (`VICE6_BVH_BUILDER=1` or F1 **RAY TRACING** is slow and broken), replaced by estimates for indirect light and reflections; the heat-haze pass is left out and cutscene streaming can hitch.
- **Frame generation limits:** needs VRAM headroom (about 0.5 GB extra at 1440p, or more on a full 12 GB card) and generates frames only while the game window has focus.
- **Restarting from F1:** **SAVE AND RESTART NOW** can leave the old game process behind without a window until closed or restarted.

## Where it is heading

- A stutter-free `vice6 convert` workflow to convert every shader and pipeline once, ahead of play (in progress).
- Cutting the CPU-GPU shared-memory sync cost for higher fps.
- Launcher polish: an app icon and a tools row for DLSS/FSR files and clearing the shader cache.
- Prebuilt releases shipping `vice6.exe`.

## Who it is for

Vice 6 is for people who:
- own the game on an Xbox Series console and have dumped it themselves (Xbox Series build v1.0.2.1, the folder holding `game_scarlett_master.exe`),
- have a Windows 10 or 11 (x64) PC with an AVX2 CPU, 32 GB of RAM or more, an SSD, and a capable GPU,
- are comfortable with an early, unofficial project.

This project is not for piracy: requests for game files are refused.

### GPU requirements and frame generation support

Translated shaders require Direct3D 12 with Shader Model 6.6, directly indexed descriptor heaps, and mesh shaders (`D3D12_OPTIONS7`). GeForce RTX 20 series and later support these; GTX 10 and GTX 16 series cards lack them and cannot run the game.

| Your card | Frame generation | Limits |
| --- | --- | --- |
| GeForce RTX 40 and RTX 50 | **DLSS frame generation** | 2x on RTX 40; more than 2x (up to 6x) needs an RTX 50 |
| GeForce RTX 20 and RTX 30 | **AMD FSR 3 frame generation**, or **DLSS multi frame generation (MFG)** via [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) | FSR 3: **2x at most**. MFG Unlocker is a third-party mod not made or supported by NVIDIA or Vice 6. DLSS upscaling works either way |
| Other cards (no DLSS) | **None** | FSR 3 frame generation needs DLSS upscaling on, on both console profiles |

## Install

There are no prebuilt releases yet. Build `vice6.exe` from source:

- Install [Rust](https://rustup.rs) (the repository pins the toolchain via `rust-toolchain.toml`).
- Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++**.

```powershell
git clone https://github.com/Powerkiller69/Vice-6
cd Vice-6
cargo build --release --locked -p vice6
```

### Runtime SDK helpers

First launch offers to download missing runtime files, or you can fetch them manually (none are included in this repository):

- **NVIDIA DLSS and Frame Generation (~70 MB):** run `.\Get-NVIDIA-DLSS.cmd` (or `target\release\vice6.exe get-dlss`). Fetches NVIDIA's files from [NVIDIA-RTX/Streamline](https://github.com/NVIDIA-RTX/Streamline) into `nvidia-sdk\` under NVIDIA's licenses. Without them, the game uses its own upscaling with no frame generation.
- **AMD FSR 3 Frame Generation (~30 MB):** run `.\Get-AMD-FSR.cmd` (or `target\release\vice6.exe get-fsr`) on cards without DLSS Frame Generation, or if you pick FSR 3 in F1. Fetches AMD's FidelityFX DLLs from AMD's GitHub (`amd_fidelityfx_loader_dx12.dll` and `amd_fidelityfx_framegeneration_dx12.dll`), verified against AMD's signature.
- **Windows 10 Direct3D 12 runtime (~22 MB):** run `.\Get-D3D12.cmd` (or `target\release\vice6.exe get-d3d12`) on Windows 10, where the OS runtime stops at Shader Model 6.5 and translated shaders need 6.6. Places Microsoft's `D3D12Core.dll` into `D3D12\` beside `vice6.exe`. Windows 11 uses its own runtime.

## Use

### Launcher

1. Double-click `target\release\vice6.exe` (if Windows warns that the binary is unsigned, pick **More info → Run anyway**).
2. Click **ADD GAME** and select the folder holding your `game_scarlett_master.exe` (if `vice6.exe` sits beside `game_scarlett_master.exe`, it runs directly).
3. Configure per-game options and presets, then click **PLAY**.
4. On the first run of a build or driver, the preload loading screen translates shaders and warms known pipelines before the game opens (press **Skip** or **Esc** to start immediately).

### Command line

- `vice6 play` — launch the title with your saved settings.
- `vice6 play --pick-game` — choose the `game_scarlett_master.exe` folder again.
- `vice6 preload [--all]` — translate shaders and warm pipelines (`--all` warms every known pipeline even when a used-pipeline list exists).
- `vice6 convert` — *(coming soon)* convert every shader and known pipeline ahead of play and print a coverage summary. Until then, use `vice6 preload --all`.
- `vice6 clear-shaders` — delete cached shaders and pipelines while keeping settings, saves, and logs.

For script-based launches and PC checks, see `scripts\play-nvidia.ps1` and `scripts\play-rig.ps1` ([docs/rig-launcher.md](docs/rig-launcher.md)). If using `vice6.toml`, copy `vice6.example.toml` to `vice6.toml` and point `game_dir` outside the repository.

### Where data lives

Settings (`vice6-settings.txt`), caches, downloaded runtime files, and logs are stored under `%LOCALAPPDATA%\vice6`:

- **Play logs:** `%LOCALAPPDATA%\vice6\logs\vice6-nvidia-play-<date>-<time>-<number>.log` (printed as `Log: ...` at startup).
- **Crash logs:** `%LOCALAPPDATA%\Vice6\data\7952987A\crashes.log` and `%LOCALAPPDATA%\Vice6\data\7952987A\temp\`.
- **Another drive:** set `VICE6_HOME` to an absolute path outside the repository:
  ```powershell
  setx VICE6_HOME "E:\Vice6 Data"
  ```
  Open a new terminal and run `.\vice6.exe config` to confirm `cache_dir` and `data_dir`. `VICE6_CACHE_DIR` and `VICE6_DATA_DIR` override individual paths.

## Choosing a GPU

On a PC with multiple GPUs, set `VICE6_ADAPTER` to a distinctive, case-insensitive part of your GPU's name before launching:

```powershell
$env:VICE6_ADAPTER = 'RTX 5070 Ti'
.\target\release\vice6.exe
```

Verify the chosen GPU in the `adapter` field on the `host device on the card` line of the play log.

## Frame generation notes

- At each start, the top of the screen (for 30 seconds) and the console report which frame generation mode is active.
- In **F1**, **FRAME GEN TYPE** selects `AUTO`, `DLSS`, or `FSR 3`; **FRAME GENERATION** toggles it. FSR 3 requires DLSS upscaling on.
- On RTX 40 and 50, DLSS Frame Generation requires Windows **Hardware-accelerated GPU scheduling**.
- On RTX 20 and 30, **F1 > MFG UNLOCKER > ON** (followed by a restart, or `vice6.exe get-mfg`) downloads and loads the third-party [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) mod (v1.7.2, ~5 MB, SHA-256 checked) when DLSS is on and Frame Generation is 2X+. [DLSS Enabler](https://www.nexusmods.com/site/mods/757) is an alternative third-party mod. See [docs/dlss.md](docs/dlss.md) for setup, limits, and `vice6 upscaler-check`.

## In-game controls and menus

- **F1** opens the settings menu (arrow keys/Enter, mouse, or controller with `VICE6_MENU_PAD=menu`, or `=1` for `L3+R3`): configure DLSS, frame generation, frame rate cap, console profile, **WATER LIGHT**, **PRELOAD SHADERS**, **CLEAR SHADER CACHE**, and **CONTROLS** (`Auto`, `Keyboard`, `Gamepad`, or `DualSense (Native)`).
- **F3** toggles the stats panel (fps, frame time, generated fps, draws, GPU/CPU busy time, RAM/VRAM).
- **F8** toggles vehicle camera auto-center bypass (`VICE6_VEHICLE_AUTO_CENTER=1` re-enables it). **F9** toggles mouse capture; **`[`** / **`]`** step sensitivity by 15%.
- **Native 1:1 mouse and keyboard** (`VICE6_NATIVE_MOUSE=1`, `VICE6_MENU_MOUSE=1` by default): raw mouse aiming, automatic cursor release in Pause/Map/Shop/F1 overlays, 1:1 map panning and zoom (`LMB`/`MMB`/wheel), hover menu navigation, radial wheel mouse selection, and `WASD` on-foot/driving bindings. Tuning variables include `VICE6_MOUSE_SENS` and `VICE6_MOUSE_INVERT_Y`.
- **Gamepads:** supports Xbox (XInput), PlayStation 4/5 (DualSense/DualShock HID), and generic HID pads. Run `vice6.exe pads` to read generic button numbers for `VICE6_PAD_BUTTONS`, or set `VICE6_GENERIC_PADS=0` / `VICE6_DUALSENSE=0`. For controllers that rely on Steam Input (such as Stadia), add `vice6.exe` as a Non-Steam Game with `play "<path>\game_scarlett_master.exe"` in Launch Options and turn **MOUSE AND KEYBOARD** (`VICE6_MNK=1`) off in F1.

## Troubleshooting

Check [docs/troubleshooting.md](docs/troubleshooting.md) first for startup errors, Windows 10 Shader Model 6.6 setup, Defender false positives, and normal log lines.

- **Crashes during scene load (32 GB RAM / 8 GB VRAM):** check Windows commit limits, paging, and Series S profiles in [docs/windows-memory.md](docs/windows-memory.md).
- **Known crash addresses (`+0x...`):** match `crashes.log` offsets in [docs/crash-addresses.md](docs/crash-addresses.md).
- **Reporting a problem:** attach **both** the play log (`%LOCALAPPDATA%\vice6\logs\`) and crash log (`%LOCALAPPDATA%\Vice6\data\7952987A\crashes.log` and `temp\`), and state your GPU, Windows version, and build. Never attach game files.

## Documentation

- [docs/architecture.md](docs/architecture.md) — loader, HLE, D3D12.X, and shader translator overview
- [docs/findings.md](docs/findings.md) — frame-time measurements and bottlenecks
- [docs/dlss.md](docs/dlss.md) — DLSS Super Resolution, Frame Generation, and third-party mods
- [docs/troubleshooting.md](docs/troubleshooting.md) — common errors and fixes
- [docs/windows-memory.md](docs/windows-memory.md) — commit limits, paging, and low-VRAM profiles
- [docs/crash-addresses.md](docs/crash-addresses.md) — known stop addresses in `crashes.log`
- [docs/rig-launcher.md](docs/rig-launcher.md) — `scripts\play-rig.ps1`
- [docs/fork-ray-tracing.md](docs/fork-ray-tracing.md) — ray tracing and light-estimate notes
- [docs/unified-memory-classes.md](docs/unified-memory-classes.md) — memory-class copy-back switches
- [docs/linux-proton.md](docs/linux-proton.md) — experimental Linux build and Proton notes
- [docs/asset-policy.md](docs/asset-policy.md) — strict no-game-assets repository policy

## License

Vice 6 is a modified version of an existing GPL-3.0 open-source project, maintained as a solo-developer build by Powerkiller69 since December 2026. Licensed GPL-3.0-or-later; see [LICENSE](LICENSE). The one file that is not covered (`crates/vice6-formats/src/bcpack-tables.bin`) is named in [docs/asset-policy.md](docs/asset-policy.md).
