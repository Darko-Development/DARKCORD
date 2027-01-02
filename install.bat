@echo off
setlocal enabledelayedexpansion
title DARKCORD - Build ^& Installer
cd /d "%~dp0"

:: Force Administrator elevation (prevents EPERM / access-denied injection errors)
net session >nul 2>&1
if errorlevel 1 (
    echo.
    echo  [INFO] Requesting Administrator permissions...
    if "%~1"=="" (
        powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%~f0' -WorkingDirectory '%~dp0' -Verb RunAs"
    ) else (
        powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%~f0' -ArgumentList '%*' -WorkingDirectory '%~dp0' -Verb RunAs"
    )
    if errorlevel 1 (
        echo  [ERROR] Administrator permission is required to run the installer.
        pause
        exit /b 1
    )
    exit /b 0
)

:: Prefer npm global bin, pnpm, portable Node, and standard Node/Git paths over broken shims
set "PATH=%LOCALAPPDATA%\Darkcord\node;%APPDATA%\npm;%LOCALAPPDATA%\pnpm;%USERPROFILE%\.local\share\pnpm;%ProgramFiles%\nodejs;%ProgramFiles(x86)%\nodejs;%LOCALAPPDATA%\Programs\nodejs;%ProgramFiles%\Git\cmd;%LOCALAPPDATA%\Programs\Git\cmd;%PATH%"

echo.
echo  =============================================
echo   DARKCORD - Build ^& GUI Installer
echo  =============================================
echo.

:: Ensure we are inside the extracted DARKCORD folder (has package.json)
call :ensure_project_root
if errorlevel 1 (
    pause
    exit /b 1
)

:: Check Node.js availability and version (18+) with full auto-install fallbacks
call :ensure_node
if errorlevel 1 (
    pause
    exit /b 1
)

:: Ensure Git is installed (non-fatal, with fallbacks)
call :ensure_git

if /I "%~1"=="--uninstall" goto :uninstall
if /I "%~1"=="-u" goto :uninstall
if /I "%~1"=="--repair" goto :repair
if /I "%~1"=="-r" goto :repair

:: Ensure pnpm is installed and working (with multiple fallbacks for npm 11+ allow-scripts)
call :ensure_pnpm
if errorlevel 1 (
    pause
    exit /b 1
)

echo.
echo  [2/5] Installing dependencies...
call pnpm install --no-frozen-lockfile
if errorlevel 1 (
    echo  [WARN] First pnpm install failed. Retrying with --force...
    call pnpm install --no-frozen-lockfile --force
    if errorlevel 1 (
        echo  [WARN] Retrying via npx pnpm@10...
        call npx --yes pnpm@10 install --no-frozen-lockfile
        if errorlevel 1 (
            echo  [ERROR] pnpm install failed. Check your internet connection and try again.
            pause
            exit /b 1
        )
    )
)

echo.
echo  [3/5] Building DARKCORD...
call pnpm build
if errorlevel 1 (
    echo  [ERROR] Build failed.
    pause
    exit /b 1
)

echo.
echo  [4/5] Closing running Darkcord Installer (leaving Discord open)...
taskkill /F /IM Darkcord-Installer.exe >nul 2>&1
timeout /t 1 /nobreak >nul

echo.
echo  [5/5] Building ^& launching Darkcord-Installer.exe...
if not exist "release\installer" mkdir "release\installer"
pushd installer-src
if errorlevel 1 (
    echo  [ERROR] installer-src folder not found.
    pause
    exit /b 1
)
if not exist "node_modules" (
    echo  Installing installer dependencies...
    call npm install --legacy-peer-deps --no-audit --no-fund
    if errorlevel 1 (
        echo  [WARN] Retrying installer npm install with --force...
        call npm install --legacy-peer-deps --force --no-audit --no-fund
        if errorlevel 1 (
            echo  [ERROR] Installer npm install failed.
            popd
            pause
            exit /b 1
        )
    )
)
call npm run compile
if errorlevel 1 (
    echo  [ERROR] Installer webpack compile failed.
    popd
    pause
    exit /b 1
)
if exist "..\release\installer\win-unpacked" (
    rmdir /S /Q "..\release\installer\win-unpacked" >nul 2>&1
)
set "CSC_IDENTITY_AUTO_DISCOVERY=false"
call npx --yes electron-builder --win -p never
if errorlevel 1 (
    echo  [WARN] electron-builder failed. Retrying without executable signing/editing...
    call npx --yes electron-builder --win -p never -c.win.signAndEditExecutable=false
    if errorlevel 1 (
        echo  [ERROR] electron-builder failed.
        popd
        pause
        exit /b 1
    )
)
popd

if not exist "release\installer\Darkcord-Installer.exe" (
    echo  [ERROR] release\installer\Darkcord-Installer.exe was not generated.
    pause
    exit /b 1
)

set "DARKCORD_DIST_DIR=%CD%\dist\desktop"
if exist "%CD%\dist\desktop\patcher.js" (
    echo  [INFO] Syncing freshly built Darkcord files to LocalAppData...
    if exist "%LOCALAPPDATA%\Darkcord\dist" rmdir /S /Q "%LOCALAPPDATA%\Darkcord\dist" >nul 2>&1
    mkdir "%LOCALAPPDATA%\Darkcord\dist" >nul 2>&1
    xcopy /E /I /Y /Q "%CD%\dist\desktop\*" "%LOCALAPPDATA%\Darkcord\dist\" >nul
    if exist "%CD%\release\installer\dist" rmdir /S /Q "%CD%\release\installer\dist" >nul 2>&1
    mkdir "%CD%\release\installer\dist" >nul 2>&1
    xcopy /E /I /Y /Q "%CD%\dist\desktop\*" "%CD%\release\installer\dist\" >nul
) else (
    echo  [WARN] dist\desktop\patcher.js not found after build!
)
echo.
echo  [DONE] Launching Darkcord-Installer.exe as Administrator...
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath '%CD%\release\installer\Darkcord-Installer.exe' -WorkingDirectory '%CD%' -Verb RunAs"
exit /b 0

:: ============================================================================
:: Subroutines
:: ============================================================================

:ensure_project_root
if exist "package.json" exit /b 0

:: Check if there is a nested folder containing package.json (common after double-extract)
for /d %%D in (*) do (
    if exist "%%D\package.json" if exist "%%D\src" (
        echo  [INFO] Found project inside "%%D". Switching directory...
        cd /d "%%D"
        exit /b 0
    )
)

echo  [ERROR] No package.json found in:
echo          %CD%
echo.
echo  It looks like install.bat was run directly from inside a .zip file
echo  without extracting it first!
echo.
echo  How to fix:
echo    1. Close this window.
echo    2. Right-click the DARKCORD .zip file and select "Extract All..."
echo    3. Open the extracted folder.
echo    4. Run install.bat from inside that extracted folder.
echo.
exit /b 1

:refresh_path
for /f "usebackq tokens=*" %%P in (`powershell -NoProfile -ExecutionPolicy Bypass -Command "[Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')" 2^>nul`) do (
    set "PATH=%LOCALAPPDATA%\Darkcord\node;%APPDATA%\npm;%LOCALAPPDATA%\pnpm;%USERPROFILE%\.local\share\pnpm;%ProgramFiles%\nodejs;%ProgramFiles(x86)%\nodejs;%LOCALAPPDATA%\Programs\nodejs;%ProgramFiles%\Git\cmd;%LOCALAPPDATA%\Programs\Git\cmd;%%P"
)
exit /b 0

:check_node18
set "NODE_OK=0"
where node >nul 2>&1
if not errorlevel 1 (
    for /f "tokens=1 delims=." %%v in ('node -p "process.versions.node.split('.')[0]" 2^>nul') do (
        if %%v GEQ 18 set "NODE_OK=1"
    )
)
if "!NODE_OK!"=="1" exit /b 0
exit /b 1

:ensure_node
call :check_node18
if not errorlevel 1 exit /b 0

echo  [INFO] Node.js 18+ not found. Installing Node.js LTS automatically...

:: Detect architecture (x64 vs arm64)
set "NODE_ARCH=x64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "NODE_ARCH=arm64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "NODE_ARCH=arm64"
set "NODE_VER=v20.18.1"

:: Fallback 1: winget
where winget >nul 2>&1
if not errorlevel 1 (
    echo  [INFO] Trying winget...
    winget install -e --id OpenJS.NodeJS.LTS --accept-package-agreements --accept-source-agreements --silent
    call :refresh_path
    call :check_node18
    if not errorlevel 1 exit /b 0
)

:: Fallback 2: Scoop
where scoop >nul 2>&1
if not errorlevel 1 (
    echo  [INFO] Trying Scoop...
    call scoop install nodejs-lts
    call :refresh_path
    call :check_node18
    if not errorlevel 1 exit /b 0
)

:: Fallback 3: Chocolatey
where choco >nul 2>&1
if not errorlevel 1 (
    echo  [INFO] Trying Chocolatey...
    call choco install nodejs-lts -y
    call :refresh_path
    call :check_node18
    if not errorlevel 1 exit /b 0
)

:: Fallback 4: Official Node.js LTS MSI installer (PowerShell, then curl.exe)
set "NODE_MSI=%TEMP%\nodejs-lts-setup.msi"
set "NODE_MSI_URL=https://nodejs.org/dist/%NODE_VER%/node-%NODE_VER%-%NODE_ARCH%.msi"
echo  [INFO] Downloading official Node.js LTS installer (%NODE_ARCH%)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '%NODE_MSI_URL%' -OutFile '%NODE_MSI%' -UseBasicParsing" >nul 2>&1
if not exist "%NODE_MSI%" (
    where curl.exe >nul 2>&1
    if not errorlevel 1 (
        curl.exe -fsSL "%NODE_MSI_URL%" -o "%NODE_MSI%" >nul 2>&1
    )
)
if exist "%NODE_MSI%" (
    echo  [INFO] Running Node.js MSI installer...
    msiexec /i "%NODE_MSI%" /passive /norestart
    del /f /q "%NODE_MSI%" >nul 2>&1
    call :refresh_path
    call :check_node18
    if not errorlevel 1 exit /b 0
)

:: Fallback 5: Portable Node.js ZIP (works without admin rights or msiexec)
set "NODE_ZIP=%TEMP%\nodejs-portable.zip"
set "NODE_PORTABLE_DIR=%LOCALAPPDATA%\Darkcord\node"
set "NODE_ZIP_URL=https://nodejs.org/dist/%NODE_VER%/node-%NODE_VER%-win-%NODE_ARCH%.zip"
echo  [INFO] Trying portable Node.js (no admin rights required)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '%NODE_ZIP_URL%' -OutFile '%NODE_ZIP%' -UseBasicParsing" >nul 2>&1
if not exist "%NODE_ZIP%" (
    where curl.exe >nul 2>&1
    if not errorlevel 1 (
        curl.exe -fsSL "%NODE_ZIP_URL%" -o "%NODE_ZIP%" >nul 2>&1
    )
)
if exist "%NODE_ZIP%" (
    if exist "%NODE_PORTABLE_DIR%" rmdir /S /Q "%NODE_PORTABLE_DIR%" >nul 2>&1
    mkdir "%LOCALAPPDATA%\Darkcord" >nul 2>&1
    powershell -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -Path '%NODE_ZIP%' -DestinationPath '%LOCALAPPDATA%\Darkcord\_node_tmp' -Force; $sub = Get-ChildItem '%LOCALAPPDATA%\Darkcord\_node_tmp' | Select-Object -First 1; if ($sub) { Move-Item $sub.FullName '%NODE_PORTABLE_DIR%' -Force }; Remove-Item '%LOCALAPPDATA%\Darkcord\_node_tmp' -Recurse -Force -ErrorAction SilentlyContinue" >nul 2>&1
    del /f /q "%NODE_ZIP%" >nul 2>&1
    set "PATH=%NODE_PORTABLE_DIR%;%PATH%"
    call :check_node18
    if not errorlevel 1 (
        echo  [INFO] Portable Node.js installed successfully.
        exit /b 0
    )
)

echo  [ERROR] Automatic Node.js 18+ installation failed.
echo  Download Node.js LTS from https://nodejs.org and re-run install.bat.
exit /b 1

:ensure_git
where git >nul 2>&1
if not errorlevel 1 exit /b 0
echo  [INFO] Git not detected. Attempting automatic install...
where winget >nul 2>&1
if not errorlevel 1 (
    winget install -e --id Git.Git --accept-package-agreements --accept-source-agreements --silent >nul 2>&1
) else (
    where scoop >nul 2>&1
    if not errorlevel 1 (
        call scoop install git >nul 2>&1
    ) else (
        where choco >nul 2>&1
        if not errorlevel 1 (
            call choco install git -y >nul 2>&1
        )
    )
)
call :refresh_path
exit /b 0

:check_pnpm
call pnpm --version >nul 2>&1
if not errorlevel 1 exit /b 0
exit /b 1

:ensure_pnpm
call :check_pnpm
if not errorlevel 1 (
    echo  [1/5] pnpm detected.
    exit /b 0
)

echo  [1/5] Installing pnpm...

:: Fallback 1: npm with --allow-scripts=pnpm (needed for npm 11+/12+) pinned to pnpm@10
call npm install -g --allow-scripts=pnpm pnpm@10 >nul 2>&1
call :refresh_path
call :check_pnpm
if not errorlevel 1 (
    echo  [1/5] pnpm installed successfully.
    exit /b 0
)

:: Fallback 2: older npm without --allow-scripts flag
call npm install -g pnpm@10 >nul 2>&1
call :refresh_path
call :check_pnpm
if not errorlevel 1 (
    echo  [1/5] pnpm installed successfully.
    exit /b 0
)

:: Fallback 3: latest pnpm with --allow-scripts=pnpm
call npm install -g --allow-scripts=pnpm pnpm >nul 2>&1
call :refresh_path
call :check_pnpm
if not errorlevel 1 (
    echo  [1/5] pnpm installed successfully.
    exit /b 0
)

:: Fallback 4: Corepack (bundled with Node.js)
where corepack >nul 2>&1
if not errorlevel 1 (
    echo  [INFO] Trying Corepack...
    call corepack enable >nul 2>&1
    call corepack prepare pnpm@10 --activate >nul 2>&1
    call :refresh_path
    call :check_pnpm
    if not errorlevel 1 (
        echo  [1/5] pnpm enabled via Corepack.
        exit /b 0
    )
)

:: Fallback 5: Official standalone pnpm PowerShell installer
echo  [INFO] Trying standalone pnpm installer...
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://get.pnpm.io/install.ps1 | iex" >nul 2>&1
call :refresh_path
call :check_pnpm
if not errorlevel 1 (
    echo  [1/5] pnpm installed via standalone installer.
    exit /b 0
)

echo  [ERROR] Failed to install pnpm automatically.
echo  Check your internet connection or install Node.js LTS from https://nodejs.org.
exit /b 1

:uninstall
echo  Closing running Discord processes...
taskkill /F /IM Discord.exe /IM DiscordPTB.exe /IM DiscordCanary.exe /IM DiscordDevelopment.exe >nul 2>&1
timeout /t 2 /nobreak >nul
call node scripts/uninject.mjs --force
if errorlevel 1 (
    echo  [ERROR] Uninstall failed.
    pause
    exit /b 1
)
echo  [DONE] DARKCORD has been removed from Discord.
pause
exit /b 0
