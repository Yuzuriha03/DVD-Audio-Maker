@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "ROOT=%~dp0..\.."
call "%~dp0rust-dev-env.cmd"
if errorlevel 1 exit /b 1
set "MANIFEST=%ROOT%\rust\Cargo.toml"
set "TARGET=x86_64-pc-windows-msvc"
if not defined DVDA_PACKAGE_TARGET set "DVDA_PACKAGE_TARGET=x86_64-pc-windows-msvc"
if not exist "%MANIFEST%" (
  echo [ERROR] Rust workspace not found: %MANIFEST%
  exit /b 2
)
if "%~1"=="" goto default_gui_release
rem Custom package arguments are forwarded unchanged.
cargo run --target %TARGET% --manifest-path "%MANIFEST%" --release --offline -p dvda-toolchain -- package --repo "%ROOT%" --target "%DVDA_PACKAGE_TARGET%" --single-exe %*
exit /b %ERRORLEVEL%

:default_gui_release
if not defined DVDA_PACKAGE_VERSION (
  for /f "tokens=2" %%V in ('findstr /b /c:"version:" "%ROOT%\apps\android\pubspec.yaml"') do set "DVDA_PACKAGE_VERSION=%%V"
)
if not defined DVDA_PACKAGE_VERSION (
  echo [ERROR] Cannot read the product version from apps\android\pubspec.yaml.
  exit /b 2
)
for /f "delims=+" %%V in ("%DVDA_PACKAGE_VERSION%") do set "DVDA_PACKAGE_VERSION=%%V"
if /i not "%DVDA_PACKAGE_VERSION:~0,1%"=="v" set "DVDA_PACKAGE_VERSION=v%DVDA_PACKAGE_VERSION%"
cargo build --target %TARGET% --manifest-path "%MANIFEST%" --release --offline -p dvda-toolchain
if errorlevel 1 exit /b 1
cargo run --target %TARGET% --manifest-path "%MANIFEST%" --release --offline -p dvda-toolchain -- package --repo "%ROOT%" --output "%ROOT%\build\gui-only-release\x64" --version "%DVDA_PACKAGE_VERSION%" --target x86_64-pc-windows-msvc --media-runtime "%ROOT%\build\msvc-native\ffmpeg-static\install" --image-author "%ROOT%\build\gui-only-author-v1.1\x64" --prebuilt "%ROOT%\build\gui-only-author-v1.1\x64" --source "%ROOT%\build\gui-only-author-v1.1\x64\data" --single-exe
if errorlevel 1 exit /b 1
cargo run --target %TARGET% --manifest-path "%MANIFEST%" --release --offline -p dvda-toolchain -- package --repo "%ROOT%" --output "%ROOT%\build\gui-only-release\arm64" --version "%DVDA_PACKAGE_VERSION%" --target aarch64-pc-windows-msvc --media-runtime "%ROOT%\build\msvc-native\ffmpeg-arm64\install" --image-author "%ROOT%\build\gui-only-author-v1.2\arm64" --prebuilt "%ROOT%\build\gui-only-author-v1.2\arm64" --source "%ROOT%\build\gui-only-author-v1.2\arm64\data" --single-exe
if errorlevel 1 exit /b 1
echo [OK] GUI-only single EXE packages: %ROOT%\build\gui-only-release
exit /b 0
