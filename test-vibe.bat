@echo off
setlocal enabledelayedexpansion

REM ================================================================
REM Vibe end-to-end test script
REM Starts the Neon-backed server, exercises the API, launches the
REM desktop GUI, and cleans up both processes on exit.
REM ================================================================

set PROJECT_ROOT=%~dp0
cd /d "%PROJECT_ROOT%"

REM --- Neon credentials (from vibe-server\.env) -------------------
set DATABASE_URL=postgresql://vibe-db_owner:npg_9Z3phbHCXSnc@ep-gentle-block-bg689q43-pooler.c-9.eu-central-1.aws.neon.tech/vibe-db?sslmode=require
set DATABASE_URL_UNPOOLED=postgresql://vibe-db_owner:npg_9Z3phbHCXSnc@ep-gentle-block-bg689q43.c-9.eu-central-1.aws.neon.tech/vibe-db?sslmode=require
set R2_ENDPOINT=https://br-purple-snow-bgkkjwid.storage.c-9.eu-central-1.aws.neon.tech
set R2_REGION=eu-central-1
set R2_ACCESS_KEY_ID=nak_live_d17b17c8d4144c4db8f566f696fc8000
set R2_SECRET_ACCESS_KEY=nsk_live_ac0637e2f46ac56d384fce21c716e26874abe8261cabd449ab0f6f5548597eb8
set R2_BUCKET=vibe-media
set AWS_ENDPOINT_URL_S3=https://br-purple-snow-bgkkjwid.storage.c-9.eu-central-1.aws.neon.tech
set AWS_ACCESS_KEY_ID=nak_live_d17b17c8d4144c4db8f566f696fc8000
set AWS_SECRET_ACCESS_KEY=nsk_live_ac0637e2f46ac56d384fce21c716e26874abe8261cabd449ab0f6f5548597eb8
set AWS_REGION=eu-central-1
set SERVER_PORT=8080
set API_BASE=http://localhost:8080

echo ================================================================
echo 1. Starting vibe-server on %API_BASE%
echo ================================================================

REM Kill any stale server on port 8080
for /f "tokens=5" %%a in ('netstat -ano ^| findstr :8080') do (
    taskkill /PID %%a /F >nul 2>&1
)

REM Start server in background, capture its PID
start /b "" cargo run -p vibe-server > server.log 2>&1
set SERVER_PID=%ERRORLEVEL%

REM Wait for health endpoint (up to 90 seconds)
echo Waiting for server to become healthy...
set /a tries=0
:wait_health
set /a tries+=1
if %tries% GTR 90 (
    echo ERROR: server did not become healthy. See server.log
    goto cleanup
)
curl.exe -sS "%API_BASE%/health" >nul 2>&1
if %ERRORLEVEL% NEQ 0 (
    timeout /t 2 >nul
    goto wait_health
)
echo Server is healthy.

REM ================================================================
REM 2. Exercise the API (PowerShell handles JSON cleanly)
REM ================================================================
echo ================================================================
echo 2. Running API test flow
echo ================================================================

powershell -NoProfile -Command ^
    $ErrorActionPreference='Stop'; ^
    $base="%API_BASE%"; ^
    $h=@{Authorization="Bearer placeholder"}; ^

    Write-Host "--- register alice ---"; ^
    $r1=Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/register" -ContentType "application/json" -Body '{ "username": "alice", "password": "secret123" }' 2>$null; ^
    if ($r1) { Write-Host ("register: " + ($r1 | ConvertTo-Json -Depth 2)) } else { Write-Host "alice already registered (conflict is OK)" } ^

    Write-Host "--- register bob ---"; ^
    $r2=Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/register" -ContentType "application/json" -Body '{ "username": "bob", "password": "secret123" }' 2>$null; ^
    if ($r2) { Write-Host ("register: " + ($r2 | ConvertTo-Json -Depth 2)) } else { Write-Host "bob already registered (conflict is OK)" } ^

    Write-Host "--- login alice ---"; ^
    $alice=Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/login" -ContentType "application/json" -Body '{ "identifier": "alice", "password": "secret123" }'; ^
    Write-Host ("login: access_token=" + $alice.access_token.Substring(0,20) + "... user_id=" + $alice.user_id); ^
    $tokA=$alice.access_token; $uidA=$alice.user_id; ^

    Write-Host "--- login bob ---"; ^
    $bob=Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/login" -ContentType "application/json" -Body '{ "identifier": "bob", "password": "secret123" }'; ^
    Write-Host ("login: access_token=" + $bob.access_token.Substring(0,20) + "... user_id=" + $bob.user_id); ^
    $tokB=$bob.access_token; $uidB=$bob.user_id; ^

    Write-Host "--- alice /users/me ---"; ^
    Invoke-RestMethod -Method Get -Uri "$base/api/v1/users/me" -Headers @{Authorization="Bearer $tokA"} | ConvertTo-Json -Depth 2 ^

    Write-Host "--- alice creates DM with bob ---"; ^
    $chat=Invoke-RestMethod -Method Post -Uri "$base/api/v1/chats" -ContentType "application/json" -Body ('{ "type": "dm", "members": ["' + $uidB + '"] }') -Headers @{Authorization="Bearer $tokA"}; ^
    Write-Host ("chat id: " + $chat.id + " peer: " + $chat.peer.username); ^
    $chatId=$chat.id; ^

    Write-Host "--- alice lists chats ---"; ^
    Invoke-RestMethod -Method Get -Uri "$base/api/v1/chats" -Headers @{Authorization="Bearer $tokA"} | ConvertTo-Json -Depth 3 ^

    Write-Host "--- alice sends text message ---"; ^
    $m=Invoke-RestMethod -Method Post -Uri ("$base/api/v1/chats/" + $chatId + "/messages") -ContentType "application/json" -Body '{ "content_type": "text", "content": "hello bob from test script" }' -Headers @{Authorization="Bearer $tokA"}; ^
    Write-Host ("message id: " + $m.id + " content: " + $m.content); ^

    Write-Host "--- alice lists messages ---"; ^
    $msgs=Invoke-RestMethod -Method Get -Uri ("$base/api/v1/chats/" + $chatId + "/messages?limit=50") -Headers @{Authorization="Bearer $tokA"}; ^
    Write-Host ("message count: " + $msgs.items.Count); ^

    Write-Host "--- presign PUT + PUT object + presign GET ---"; ^
    $p=Invoke-RestMethod -Method Post -Uri "$base/api/v1/media/presign" -ContentType "application/json" -Body '{ "key": "chats/' + $chatId + '/test-hello.txt", "op": "put", "content_type": "text/plain" }' -Headers @{Authorization="Bearer $tokA"}; ^
    Write-Host ("presign PUT url obtained, ttl=" + $p.ttl_secs + "s"); ^
    Invoke-RestMethod -Method Put -Uri $p.url -Body "hello via presigned url from test script" -ContentType "text/plain" 2>$null | Out-Null; ^
    Write-Host "PUT to Neon Object Storage accepted"; ^
    $g=Invoke-RestMethod -Method Post -Uri "$base/api/v1/media/presign" -ContentType "application/json" -Body ('{ "key": "chats/' + $chatId + '/test-hello.txt", "op": "get" }') -Headers @{Authorization="Bearer $tokA"}; ^
    $body=Invoke-RestMethod -Method Get -Uri $g.url; ^
    Write-Host ("GET returned: " + $body); ^

    Write-Host "--- PATCH theme=dark ---"; ^
    Invoke-RestMethod -Method Patch -Uri "$base/api/v1/settings" -ContentType "application/json" -Body '{ "theme": "dark" }' -Headers @{Authorization="Bearer $tokA"} | Select-Object theme ^

    Write-Host "=== API test flow complete ===";

echo.
echo ================================================================
echo 3. Launching vibe-desktop GUI
echo ================================================================
echo The desktop window will open. Close it to shut down the server.
echo ================================================================

start /b "" cargo run -p vibe-desktop > desktop.log 2>&1
set DESKTOP_PID=%ERRORLEVEL%

echo Desktop launched. Waiting for it to close...

REM Wait for the desktop process to exit
:wait_desktop
tasklist /FI "IMAGENAME eq vibe-desktop.exe" 2>nul | findstr /i "vibe-desktop" >nul
if %ERRORLEVEL% EQU 0 (
    timeout /t 2 >nul
    goto wait_desktop
)
echo Desktop closed.

:cleanup
echo.
echo Cleaning up server process...
taskkill /F /IM cargo.exe >nul 2>&1
taskkill /F /IM vibe-server.exe >nul 2>&1
echo Done.

endlocal
