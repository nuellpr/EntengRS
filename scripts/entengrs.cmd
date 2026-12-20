@echo off
setlocal
set "LOCAL_PS1=%~dp0entengrs.ps1"
if exist "%LOCAL_PS1%" (
  powershell -NoProfile -ExecutionPolicy Bypass -File "%LOCAL_PS1%"
  exit /b %ERRORLEVEL%
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm 'https://raw.githubusercontent.com/nuellpr/EntengRS/main/scripts/entengrs.ps1' | iex"
exit /b %ERRORLEVEL%
