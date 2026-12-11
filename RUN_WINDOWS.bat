@echo off
cd /d "%~dp0"
where node >nul 2>&1 || (echo Install Node.js LTS first: https://nodejs.org/ & pause & exit /b 1)
where cargo >nul 2>&1 || (echo Install Rust using rustup: https://rustup.rs/ & pause & exit /b 1)
if not exist node_modules\.bin\tauri.cmd call npm install
if errorlevel 1 goto fail
call npm run dev
if errorlevel 1 goto fail
exit /b 0
:fail
echo Build or startup failed. Check prerequisites in README.md.
pause
exit /b 1
