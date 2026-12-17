@echo off
rem Builds AV1Vault Express with the MSVC toolchain (needs Rust and Visual Studio 2022 Build Tools with C++).
rem Usage: build.cmd build --release    or    build.cmd test --release
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSDIR=%%i"
if not defined VSDIR for %%e in (BuildTools Community Professional Enterprise) do (
  for %%r in ("%ProgramFiles(x86)%" "%ProgramFiles%") do (
    if exist "%%~r\Microsoft Visual Studio\2022\%%e\VC\Auxiliary\Build\vcvars64.bat" set "VSDIR=%%~r\Microsoft Visual Studio\2022\%%e"
  )
)
if not defined VSDIR (echo Visual Studio C++ Build Tools not found & exit /b 1)
call "%VSDIR%\VC\Auxiliary\Build\vcvars64.bat" >nul
cd /d %~dp0
cargo %*
