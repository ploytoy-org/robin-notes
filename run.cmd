@echo off
app-scripts --app-scripts "%~dp0app_scripts.toml" run %*
exit /b %errorlevel%
