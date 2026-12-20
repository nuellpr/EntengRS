@echo off
setlocal
set "ROOT=%~dp0.."
set "CLI=%ROOT%\target\release\enteng-cli.exe"
if not exist "%CLI%" (
  echo enteng-cli.exe belum dibangun.
  echo Jalankan dari root proyek: npm --prefix ui run build ^&^& cargo build --release
  exit /b 1
)
"%CLI%" --elevate %*
exit /b %ERRORLEVEL%
