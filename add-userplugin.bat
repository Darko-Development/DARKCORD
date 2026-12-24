@echo off
setlocal enabledelayedexpansion
title DARKCORD - Add User Plugin
cd /d "%~dp0"

set "PLUGINS_DIR=%USERPROFILE%\Documents\Darkcord\userplugins"
if not exist "%PLUGINS_DIR%" mkdir "%PLUGINS_DIR%"

echo.
echo  =============================================
echo   DARKCORD - Custom User Plugins Helper
echo  =============================================
echo.
echo  Your user plugins folder:
echo    %PLUGINS_DIR%
echo.
echo  Supported formats:
echo    - Single files:  .ts, .tsx, .js, .jsx, .css
echo    - Plugin folders containing index.ts or index.tsx
echo.

choice /C 123 /N /M "  [1] Open folder   [2] Create starter plugin + open folder   [3] Rebuild Darkcord now: "
if errorlevel 3 goto :rebuild
if errorlevel 2 goto :template
if errorlevel 1 goto :open

:template
set "SAMPLE=%PLUGINS_DIR%\MyCustomPlugin.tsx"
if not exist "%SAMPLE%" (
    (
        echo import definePlugin from "@utils/types";
        echo.
        echo export default definePlugin^({
        echo     name: "MyCustomPlugin",
        echo     description: "Describe what your plugin does.",
        echo     authors: [{ name: "You", id: 0n }],
        echo     start^(^) {
        echo         console.log^("[MyCustomPlugin] Started!"^);
        echo     },
        echo     stop^(^) {
        echo         console.log^("[MyCustomPlugin] Stopped!"^);
        echo     }
        echo }^);
    ) > "%SAMPLE%"
    echo.
    echo  Created starter plugin: %SAMPLE%
) else (
    echo.
    echo  Starter plugin already exists: %SAMPLE%
)
goto :open

:open
start "" explorer.exe "%PLUGINS_DIR%"
echo.
echo  Drop your plugin files there, then run install.bat (or re-run this helper and press 3).
pause
exit /b 0

:rebuild
call "%~dp0install.bat"
exit /b %errorlevel%
