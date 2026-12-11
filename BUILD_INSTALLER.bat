@echo off
cd /d "%~dp0"
where node >nul 2>&1 || (echo Install Node.js LTS first. & pause & exit /b 1)
where cargo >nul 2>&1 || (echo Install Rust first. & pause & exit /b 1)
if not exist node_modules\.bin\tauri.cmd call npm install
if errorlevel 1 goto fail
call npm run build
if errorlevel 1 goto fail
echo Installer output: src-tauri\target\release\bundle\nsis
pause
exit /b 0
:fail
echo Build failed. Check README.md.
pause
exit /b 1
