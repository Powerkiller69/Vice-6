@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" if /i not "%~1"=="pareto-residency" (
  echo Usage: Play-Vice 6.cmd pareto-residency 1>&2
  exit /b 2
)
if not defined VICE6_GAME_DIR set "VICE6_GAME_DIR=%~dp0.."
if not exist "%VICE6_GAME_DIR%\game_scarlett_master.exe" (
  echo Set VICE6_GAME_DIR to your own dump folder containing game_scarlett_master.exe. 1>&2
  exit /b 2
)
set "runner=%~dp0vice6-3d-rtx-pareto-residency.exe"
if not exist "%runner%" set "runner=%~dp0target\release\vice6.exe"
if not exist "%runner%" (
  echo Extract the Windows release or run cargo build --release --locked -p vice6. 1>&2
  exit /b 2
)
if not defined VICE6_AMBIENT_AIR set "VICE6_AMBIENT_AIR=1.5"
if not defined VICE6_CACHE_DIR if defined VICE6_HOME set "VICE6_CACHE_DIR=%VICE6_HOME%\cache-pareto"
if not defined VICE6_CACHE_DIR set "VICE6_CACHE_DIR=%LOCALAPPDATA%\Vice6\cache-pareto"
if not defined VICE6_TEXTURE_NO_WAIT set "VICE6_TEXTURE_NO_WAIT=1"
if not defined VICE6_RELAY set "VICE6_RELAY=2"
if not defined VICE6_WIDE_BACK set "VICE6_WIDE_BACK=1"
if not defined VICE6_CARD_REHASH_RUNS set "VICE6_CARD_REHASH_RUNS=1"
if not defined VICE6_JOIN_COPIES set "VICE6_JOIN_COPIES=1"
if not defined VICE6_INDIRECT_WINDOW set "VICE6_INDIRECT_WINDOW=1"
if not defined VICE6_RELAY_COPY set "VICE6_RELAY_COPY=1"
if not defined VICE6_CARD_STEPS set "VICE6_CARD_STEPS=2"
if not defined VICE6_INDIRECT_BATCH set "VICE6_INDIRECT_BATCH=2"
if not defined VICE6_MAP_THREADS set "VICE6_MAP_THREADS=1"
if not defined VICE6_CARD_AWAKE set "VICE6_CARD_AWAKE=0"
if not defined VICE6_SHOW_AFTER set "VICE6_SHOW_AFTER=1"
if not defined VICE6_AMBIENT set "VICE6_AMBIENT=0.8"
if not defined VICE6_THIN set "VICE6_THIN=1"
if not defined VICE6_JOIN_PARTS set "VICE6_JOIN_PARTS=8"
if not defined VICE6_UPLOAD_AHEAD set "VICE6_UPLOAD_AHEAD=1"
if not defined VICE6_LEVELS_ON_DEMAND set "VICE6_LEVELS_ON_DEMAND=1"
if not defined VICE6_CARD_BUFFERS_MIN_KB set "VICE6_CARD_BUFFERS_MIN_KB=64"
if not defined VICE6_LOG if not defined RUST_LOG set "VICE6_LOG=warn"
"%runner%" run "%VICE6_GAME_DIR%\game_scarlett_master.exe" --console series-s --execute
exit /b %errorlevel%
