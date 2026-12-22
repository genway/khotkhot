@echo off
rem Builds dist\KhotKhot.exe with all sounds inside. Needs Rust from https://rustup.rs.
rem "build test" runs the tests instead.
rem "build https://github.com/you/repo/releases/download/v1/" makes a small app in dist\github that brings its sounds
rem from that release, and puts the sounds to attach to it in dist\github\sounds.
setlocal
cd /d "%~dp0"
set PATH=%PATH%;%USERPROFILE%\.cargo\bin
if not defined CARGO_TARGET_DIR set CARGO_TARGET_DIR=%cd%\target
if "%~1"=="test" (
  cargo test
  exit /b
)
set KHOTKHOT_SOUNDS=
set OUT=dist
if not "%~1"=="" (
  set KHOTKHOT_SOUNDS=%~1
  set OUT=dist\github
)
cargo build --release || exit /b 1
if not exist %OUT% mkdir %OUT%
copy /y "%CARGO_TARGET_DIR%\release\khotkhot.exe" %OUT%\KhotKhot.exe >nul || exit /b 1
rem The recordings require these notices when you share the app.
copy /b /y LICENSE+NOTICE.md+THIRD-PARTY.txt+sounds\GPL-2.0.txt+sounds\GPL-3.0.txt %OUT%\LICENSES.txt >nul || exit /b 1
if "%~1"=="" exit /b
if not exist %OUT%\sounds mkdir %OUT%\sounds
copy /y packs\*.zip %OUT%\sounds >nul || exit /b 1
copy /y sounds\*.zip %OUT%\sounds >nul || exit /b 1
