@echo off
rem The same as workspace_status.sh, for Windows.
setlocal enabledelayedexpansion
for /f %%h in ('git rev-parse --short HEAD') do echo STABLE_COMMIT_HASH %%h
for /f %%t in ('git show -s "--format=%%ct" HEAD') do echo STABLE_COMMIT_TIMESTAMP %%t
set tags=
for /f %%t in ('git tag --points-at HEAD') do set tags=!tags! %%t
echo STABLE_COMMIT_TAGS%tags%
exit /b 0
