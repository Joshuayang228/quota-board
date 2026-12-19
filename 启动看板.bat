@echo off
cd /d "%~dp0"
where python >nul 2>nul
if %errorlevel%==0 (
  python server.py
) else (
  where py >nul 2>nul
  if %errorlevel%==0 (
    py -3 server.py
  ) else (
    echo Python 3 not found. Please install Python 3.9+ and try again.
    pause
    exit /b 1
  )
)
if errorlevel 1 pause
