@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0nfy-hook.ps1" "%~1"
