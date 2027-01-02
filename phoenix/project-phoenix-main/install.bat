@echo off
setlocal EnableExtensions
title DARKCORD - Build ^& Installer
cd /d "%~dp0"

set "INSTALL_DIR=%LOCALAPPDATA%\DARKCORD"
set "LOG_FILE=%TEMP%\darkcord-install.log"
set "EXTRA_PATH=%USERPROFILE%\.cargo\bin;%ProgramFiles%\Git\cmd;%LOCALAPPDATA%\Programs\Git\cmd;%ProgramFiles%\NASM;%LOCALAPPDATA%\bin\NASM"
set "PATH=%EXTRA_PATH%;%PATH%"

echo.
echo  =============================================
echo   DARKCORD - Build ^& Installer
echo  =============================================
echo.

if /I "%~1"=="--uninstall" goto :uninstall
if /I "%~1"=="-u" goto :uninstall

REM =============================================
REM  [1/5] Locate project root
REM =============================================
if exist "Cargo.toml" if exist "crates\phoenix-darkcord\Cargo.toml" goto :root_ok

for /d %%D in (*) do (
    if exist "%%D\Cargo.toml" if exist "%%D\crates\phoenix-darkcord\Cargo.toml" (
        echo  [INFO] Found project inside %%D. Switching directory...
        cd /d "%%D"
        goto :root_ok
    )
)

echo  [ERROR] Could not find Cargo.toml and crates\phoenix-darkcord\Cargo.toml
echo  Current folder: "%CD%"
echo  Please extract the full darkcord-phoenix-src.zip and run install.bat from inside it.
echo.
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:root_ok
echo  [1/5] Project root: "%CD%"

REM Mirror into a stable short source folder when launched from %TEMP% so Cargo
REM reuses compiled dependencies across portable installer runs instead of
REM recompiling all 350+ crates from scratch every time!
set "CACHE_SRC=%SystemDrive%\dp-src"
if /I not "%CD%"=="%CACHE_SRC%" (
    echo  [INFO] Syncing source to build cache "%CACHE_SRC%"...
    if not exist "%CACHE_SRC%" mkdir "%CACHE_SRC%" 2>nul
    if exist "%CACHE_SRC%" (
        robocopy "%CD%" "%CACHE_SRC%" /E /FFT /R:1 /W:1 /XD target dist .git /NFL /NDL /NJH /NJS /NC /NS >nul
        if errorlevel 8 (
            echo  [WARN] Cache sync failed; building in place.
        ) else (
            cd /d "%CACHE_SRC%"
            echo  [INFO] Building from cached workspace: "%CD%"
        )
    )
)

set "CARGO_BUILD_JOBS=%NUMBER_OF_PROCESSORS%"
set "CARGO_INCREMENTAL=1"

REM Use a short non-TEMP Cargo target dir to avoid Windows MAX_PATH (FTK1011)
REM and MSBuild MSB8029 errors when running from the portable installer temp folder.
if not defined CARGO_TARGET_DIR (
    set "CARGO_TARGET_DIR=%SystemDrive%\dp-t"
    if not exist "%SystemDrive%\dp-t" mkdir "%SystemDrive%\dp-t" 2>nul
    if not exist "%SystemDrive%\dp-t" (
        set "CARGO_TARGET_DIR=%LOCALAPPDATA%\dp-t"
        if not exist "%LOCALAPPDATA%\dp-t" mkdir "%LOCALAPPDATA%\dp-t" 2>nul
    )
)
echo  [INFO] Build target dir: "%CARGO_TARGET_DIR%"

REM =============================================
REM  [2/5] Ensure Git
REM =============================================
where git >nul 2>nul
if not errorlevel 1 goto :git_ok

echo  [2/5] Git not found. Attempting automatic install...
where winget >nul 2>nul
if not errorlevel 1 (
    winget install --id Git.Git -e --source winget --accept-source-agreements --accept-package-agreements
    goto :git_refresh
)
where choco >nul 2>nul
if not errorlevel 1 (
    choco install git -y
    goto :git_refresh
)
where scoop >nul 2>nul
if not errorlevel 1 (
    scoop install git
    goto :git_refresh
)
echo  [WARN] No package manager found for Git.
echo  [WARN] If Cargo fails fetching git dependencies, install Git from https://git-scm.com/download/win
goto :git_done

:git_refresh
set "PATH=%ProgramFiles%\Git\cmd;%LOCALAPPDATA%\Programs\Git\cmd;%PATH%"

:git_ok
echo  [2/5] Git ready.

:git_done
REM =============================================
REM  [3/5] Ensure Rust toolchain (rustup + cargo)
REM =============================================
where cargo >nul 2>nul
if not errorlevel 1 goto :rust_ok

echo  [3/5] Rust/Cargo not found. Installing automatically...
where winget >nul 2>nul
if errorlevel 1 goto :rust_try_choco
winget install --id Rustlang.Rustup -e --source winget --accept-source-agreements --accept-package-agreements
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if not errorlevel 1 goto :rust_ok

:rust_try_choco
where choco >nul 2>nul
if errorlevel 1 goto :rust_try_download
choco install rustup.install -y
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if not errorlevel 1 goto :rust_ok

:rust_try_download
echo  [INFO] Downloading official rustup-init.exe...
where curl.exe >nul 2>nul
if not errorlevel 1 curl.exe -sSLo "%TEMP%\rustup-init.exe" "https://win.rustup.rs/x86_64"
if not exist "%TEMP%\rustup-init.exe" powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri 'https://win.rustup.rs/x86_64' -OutFile '%TEMP%\rustup-init.exe'"
if exist "%TEMP%\rustup-init.exe" goto :rust_run_init

echo  [ERROR] Failed to download rustup-init.exe. Check your internet connection.
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:rust_run_init
"%TEMP%\rustup-init.exe" -y --default-toolchain stable --profile default
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if not errorlevel 1 goto :rust_ok

echo  [ERROR] Rust installed, but cargo is not in PATH yet.
echo  Close this window, reopen it, and run install.bat again.
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:rust_ok
where rustup >nul 2>nul
if not errorlevel 1 rustup default stable >nul 2>nul
echo  [3/5] Rust/Cargo ready.

REM =============================================
REM  [3b/5] Ensure MSVC C++ Build Tools
REM =============================================
set "CARGO_INCREMENTAL=1"
where cl >nul 2>nul
if not errorlevel 1 goto :msvc_ok

REM =============================================
REM  [3c/5] Ensure NASM (needed by btls-sys / BoringSSL)
REM =============================================
where nasm >nul 2>nul
if not errorlevel 1 goto :nasm_ok

echo  [INFO] NASM assembler not found (needed for BoringSSL). Installing automatically...
where winget >nul 2>nul
if errorlevel 1 goto :nasm_try_choco
winget install --id NASM.NASM -e --source winget --accept-source-agreements --accept-package-agreements
set "PATH=%ProgramFiles%\NASM;%LOCALAPPDATA%\bin\NASM;%PATH%"
where nasm >nul 2>nul
if not errorlevel 1 goto :nasm_ok

:nasm_try_choco
where choco >nul 2>nul
if errorlevel 1 goto :nasm_try_scoop
choco install nasm -y
set "PATH=%ProgramFiles%\NASM;%LOCALAPPDATA%\bin\NASM;%PATH%"
where nasm >nul 2>nul
if not errorlevel 1 goto :nasm_ok

:nasm_try_scoop
where scoop >nul 2>nul
if errorlevel 1 goto :nasm_warn
scoop install nasm
where nasm >nul 2>nul
if not errorlevel 1 goto :nasm_ok

:nasm_warn
echo  [WARN] NASM not detected in PATH.
echo  [WARN] If btls-sys fails with "Didn't find assembler", install NASM from https://www.nasm.us/


:nasm_ok
echo  [INFO] NASM ready.

REM =============================================
REM  [3d/5] Ensure LLVM / libclang (needed by bindgen)
REM =============================================
if defined LIBCLANG_PATH if exist "%LIBCLANG_PATH%\libclang.dll" goto :llvm_ok
if exist "%ProgramFiles%\LLVM\bin\libclang.dll" goto :llvm_set_pf
if exist "%LOCALAPPDATA%\Programs\LLVM\bin\libclang.dll" goto :llvm_set_local
if defined VS_PATH if exist "%VS_PATH%\VC\Tools\Llvm\x64\bin\libclang.dll" goto :llvm_set_vs

echo  [INFO] LLVM/libclang not found (needed for bindgen). Installing automatically...
where winget >nul 2>nul
if errorlevel 1 goto :llvm_try_choco
winget install --id LLVM.LLVM -e --source winget --accept-source-agreements --accept-package-agreements
if exist "%ProgramFiles%\LLVM\bin\libclang.dll" goto :llvm_set_pf

:llvm_try_choco
where choco >nul 2>nul
if errorlevel 1 goto :llvm_try_scoop
choco install llvm -y
if exist "%ProgramFiles%\LLVM\bin\libclang.dll" goto :llvm_set_pf

:llvm_try_scoop
where scoop >nul 2>nul
if errorlevel 1 goto :llvm_warn
scoop install llvm
if exist "%USERPROFILE%\scoop\apps\llvm\current\bin\libclang.dll" goto :llvm_set_scoop

:llvm_warn
echo  [WARN] libclang.dll not found automatically.
echo  [WARN] If bindgen panics, install LLVM from https://github.com/llvm/llvm-project/releases and set LIBCLANG_PATH.
goto :llvm_done

:llvm_set_pf
set "LIBCLANG_PATH=%ProgramFiles%\LLVM\bin"
goto :llvm_add_path

:llvm_set_local
set "LIBCLANG_PATH=%LOCALAPPDATA%\Programs\LLVM\bin"
goto :llvm_add_path

:llvm_set_vs
set "LIBCLANG_PATH=%VS_PATH%\VC\Tools\Llvm\x64\bin"
goto :llvm_add_path

:llvm_set_scoop
set "LIBCLANG_PATH=%USERPROFILE%\scoop\apps\llvm\current\bin"
goto :llvm_add_path

:llvm_add_path
set "PATH=%LIBCLANG_PATH%;%PATH%"

:llvm_ok
echo  [INFO] libclang ready: "%LIBCLANG_PATH%"

:llvm_done

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" (
    for /f "usebackq tokens=*" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS_PATH=%%I"
    if defined VS_PATH if exist "%VS_PATH%\VC\Auxiliary\Build\vcvars64.bat" (
        call "%VS_PATH%\VC\Auxiliary\Build\vcvars64.bat" >nul
        where cl >nul 2>nul && goto :msvc_ok
    )
)
for %%P in (
    "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles%\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles%\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles(x86)%\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) do (
    if exist %%P (
        call %%P >nul
        where cl >nul 2>nul && goto :msvc_ok
    )
)
:msvc_install
echo  [INFO] Visual Studio C++ Build Tools (VCTools workload) not found.
echo  [INFO] Downloading official Visual Studio 2022 Build Tools installer...
set "VS_BOOT=%TEMP%\vs_buildtools.exe"
where curl.exe >nul 2>nul
if not errorlevel 1 curl.exe -sSLo "%VS_BOOT%" "https://aka.ms/vs/17/release/vs_buildtools.exe"
if not exist "%VS_BOOT%" powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri 'https://aka.ms/vs/17/release/vs_buildtools.exe' -OutFile '%VS_BOOT%'"
if not exist "%VS_BOOT%" goto :msvc_try_winget

echo  [INFO] Installing Desktop development with C++ (this takes a few minutes)...
"%VS_BOOT%" --passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended
goto :msvc_reload

:msvc_try_winget
where winget >nul 2>nul
if errorlevel 1 goto :msvc_warn
echo  [INFO] Falling back to winget (--force) for Visual Studio 2022 Build Tools...
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --force --accept-source-agreements --accept-package-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

:msvc_reload
set "VS_PATH="
if exist "%VSWHERE%" for /f "usebackq tokens=*" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS_PATH=%%I"
if defined VS_PATH if exist "%VS_PATH%\VC\Auxiliary\Build\vcvars64.bat" call "%VS_PATH%\VC\Auxiliary\Build\vcvars64.bat" >nul
where cl >nul 2>nul
if not errorlevel 1 goto :msvc_ok

:msvc_warn
echo  [WARN] MSVC Build Tools not detected in PATH after install attempt.
echo  [WARN] If linking fails, run vs_buildtools.exe and select "Desktop development with C++":
echo  [WARN]   https://aka.ms/vs/17/release/vs_buildtools.exe

:msvc_ok


REM =============================================
REM  [4/5] Test ^& Build DARKCORD (release)
REM =============================================
if /I not "%~1"=="--with-tests" goto :do_build
echo.
echo  [4/5] Running phoenix-darkcord plugin tests...
cargo test -p phoenix-darkcord
if errorlevel 1 echo  [WARN] Some tests failed; continuing to release build...

:do_build
echo.
echo  [4/5] Building DARKCORD (release)... first build takes several minutes.
cargo build --release -p phoenix-app
if not errorlevel 1 goto :build_ok

echo.
echo  [ERROR] Cargo build failed. Review the error output above.
echo  Common fixes:
echo    - Install Visual Studio 2022 Build Tools with "Desktop development with C++"
echo    - Make sure Git is installed and reachable in PATH
echo    - Re-run install.bat after restarting your PC/terminal
echo.
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:build_ok
set "BUILT_EXE=%CARGO_TARGET_DIR%\release\discord-phoenix.exe"
if not exist "%BUILT_EXE%" set "BUILT_EXE=target\release\discord-phoenix.exe"
if not exist "%BUILT_EXE%" goto :missing_exe
if /I not "%BUILT_EXE%"=="target\release\discord-phoenix.exe" (
    if not exist "target\release" mkdir "target\release" 2>nul
    copy /Y "%BUILT_EXE%" "target\release\discord-phoenix.exe" >nul 2>nul
)

REM =============================================
REM  [4b/5] Ensure & bundle FFmpeg (for screenshare / video)
REM =============================================
echo.
echo  [INFO] Checking FFmpeg for screenshare and video...
set "FFMPEG_SRC="
if exist "target\release\ffmpeg.exe" set "FFMPEG_SRC=target\release\ffmpeg.exe"
if not defined FFMPEG_SRC (
    for /f "delims=" %%F in ('where ffmpeg 2^>nul') do if not defined FFMPEG_SRC set "FFMPEG_SRC=%%F"
)
if not defined FFMPEG_SRC if exist "%LOCALAPPDATA%\DARKCORD\ffmpeg.exe" set "FFMPEG_SRC=%LOCALAPPDATA%\DARKCORD\ffmpeg.exe"
if not defined FFMPEG_SRC if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links\ffmpeg.exe" set "FFMPEG_SRC=%LOCALAPPDATA%\Microsoft\WinGet\Links\ffmpeg.exe"
if defined FFMPEG_SRC goto :ffmpeg_stage

if not defined FFMPEG_SRC (
    for /f "delims=" %%F in ('dir /b /s "%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg*\ffmpeg.exe" 2^>nul') do if not defined FFMPEG_SRC set "FFMPEG_SRC=%%F"
)
if defined FFMPEG_SRC goto :ffmpeg_stage

echo  [INFO] FFmpeg not found. Installing automatically...
where winget >nul 2>nul && (
    winget install --id Gyan.FFmpeg -e --source winget --silent --accept-package-agreements --accept-source-agreements
)
if exist "%LOCALAPPDATA%\Microsoft\WinGet\Links\ffmpeg.exe" set "FFMPEG_SRC=%LOCALAPPDATA%\Microsoft\WinGet\Links\ffmpeg.exe"
if not defined FFMPEG_SRC (
    for /f "delims=" %%F in ('where ffmpeg 2^>nul') do if not defined FFMPEG_SRC set "FFMPEG_SRC=%%F"
)
if not defined FFMPEG_SRC (
    echo  [INFO] Downloading portable FFmpeg essentials build...
    powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $z=Join-Path $env:TEMP 'ffmpeg-dc.zip'; $d=Join-Path $env:TEMP 'ffmpeg-dc'; if(Test-Path $d){Remove-Item $d -Recurse -Force}; Invoke-WebRequest -UseBasicParsing -Uri 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip' -OutFile $z; Expand-Archive -Path $z -DestinationPath $d -Force; $exe=Get-ChildItem -Path $d -Filter 'ffmpeg.exe' -Recurse | Select-Object -First 1; if($exe){Copy-Item $exe.FullName -Destination 'target\release\ffmpeg.exe' -Force}; Remove-Item $z -Force -ErrorAction SilentlyContinue" >nul 2>nul
    if exist "target\release\ffmpeg.exe" set "FFMPEG_SRC=target\release\ffmpeg.exe"
)

:ffmpeg_stage
if defined FFMPEG_SRC (
    if not exist "target\release" mkdir "target\release" 2>nul
    if /I not "%FFMPEG_SRC%"=="target\release\ffmpeg.exe" copy /Y "%FFMPEG_SRC%" "target\release\ffmpeg.exe" >nul 2>nul
    echo  [INFO] FFmpeg ready and staged next to discord-phoenix.exe.
) else (
    echo  [WARN] Could not auto-download FFmpeg. Install Gyan.FFmpeg manually if screenshare needs video.
)

REM =============================================
REM  [5/5] Build DARKCORD-Setup.exe ^& install
REM =============================================
echo.
echo  [5/5] Packaging DARKCORD-Setup.exe installer...
set "ISCC="
where ISCC >nul 2>nul
if not errorlevel 1 set "ISCC=ISCC"
if not defined ISCC if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if defined ISCC goto :iscc_ready

echo  [INFO] Inno Setup 6 not found. Installing via winget/choco...
where winget >nul 2>nul
if not errorlevel 1 winget install --id JRSoftware.InnoSetup -e --source winget --accept-source-agreements --accept-package-agreements
if not exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" goto :try_choco_iscc
set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
goto :iscc_ready

:try_choco_iscc
where choco >nul 2>nul
if not errorlevel 1 choco install innosetup -y
if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if exist "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"

:iscc_ready
if not defined ISCC goto :fallback_direct_install
if not exist "installer\DARKCORD.iss" goto :fallback_direct_install
if not exist "dist" mkdir "dist"
"%ISCC%" "installer\DARKCORD.iss"
if errorlevel 1 goto :fallback_direct_install
echo.
echo  =============================================
echo   Installer built!
echo   "dist\DARKCORD-Setup.exe"
echo  =============================================
if /I "%~1"=="--no-run" goto :done_no_run
echo  Launching DARKCORD-Setup.exe...
start "" /D "%CD%\dist" "%CD%\dist\DARKCORD-Setup.exe"
exit /b 0

:fallback_direct_install
echo  [WARN] Could not build DARKCORD-Setup.exe with Inno Setup; falling back to direct install.
echo.
echo  [5/5] Installing to "%INSTALL_DIR%"...
if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
copy /Y "%BUILT_EXE%" "%INSTALL_DIR%\discord-phoenix.exe" >nul
if not errorlevel 1 goto :copy_ok

echo  [ERROR] Could not copy discord-phoenix.exe to "%INSTALL_DIR%".
echo  Make sure DARKCORD is not currently running and try again.
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:copy_ok
if exist "target\release\ffmpeg.exe" copy /Y "target\release\ffmpeg.exe" "%INSTALL_DIR%\ffmpeg.exe" >nul 2>nul
powershell -NoProfile -ExecutionPolicy Bypass -Command "$s=(New-Object -COM WScript.Shell).CreateShortcut('%USERPROFILE%\Desktop\DARKCORD.lnk'); $s.TargetPath='%INSTALL_DIR%\discord-phoenix.exe'; $s.WorkingDirectory='%INSTALL_DIR%'; $s.Save()" >nul 2>nul

echo.
echo  =============================================
echo   Done! DARKCORD installed to:
echo   "%INSTALL_DIR%\discord-phoenix.exe"
echo   Plugin config:
echo   "%APPDATA%\discord-phoenix\darkcord-plugins.json"
echo  =============================================
echo.

if /I "%~1"=="--no-run" goto :done_no_run
echo  Launching DARKCORD...
start "" /D "%INSTALL_DIR%" "%INSTALL_DIR%\discord-phoenix.exe"
exit /b 0

:done_no_run
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 0

:missing_exe
echo  [ERROR] Build finished but discord-phoenix.exe was not found in "%CARGO_TARGET_DIR%\release" or "target\release".
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 1

:uninstall
echo  [INFO] Removing "%INSTALL_DIR%"...
if exist "%INSTALL_DIR%" rmdir /s /q "%INSTALL_DIR%"
if exist "%USERPROFILE%\Desktop\DARKCORD.lnk" del /q "%USERPROFILE%\Desktop\DARKCORD.lnk"
echo  [INFO] Uninstalled. Plugin settings remain at "%APPDATA%\discord-phoenix\darkcord-plugins.json"
if not defined DARKCORD_GUI_INSTALLER pause
exit /b 0
