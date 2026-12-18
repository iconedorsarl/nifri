@echo off
rem Nifri (the Start menu entry): start the bundled brain in its own window
rem unless one already answers, then ask for tasks and run each one with the
rem Windows client in its default mode, dry-run: nothing is clicked or typed.
rem No program of its own: cmd.exe runs this, and the brain runs through
rem nifri-brain.cmd (python.exe -I -B).
setlocal EnableExtensions DisableDelayedExpansion
title Nifri
set "HERE=%~dp0"
set "CLIENT=%HERE%bin\nifri-windows.exe"

rem What it says is in French, with accents, and this file is UTF-8 (no BOM).
rem cmd.exe reads each line of a batch file in the console's code page, so
rem the messages are set in UTF-8 (65001) below, and the user's own code page
rem comes back before anything else runs: what they type is read as before.
rem Every other line stays ASCII. chcp prints the page as its last word
rem ("Active code page: 437." or "Page de codes active : 850").
set "CP="
for /f "tokens=*" %%a in ('chcp') do for %%b in (%%a) do set "CP=%%b"
if defined CP set "CP=%CP:.=%"
if defined CP chcp 65001 >nul
set "MSG_PREVIEW=Aperçu Windows : Nifri prépare chaque tâche et montre ce qu'il ferait."
set "MSG_NO_ACTION=Pour l'instant, il ne clique et ne tape rien."
set "MSG_STARTING=Lancement du cerveau de Nifri dans sa propre fenêtre..."
set "MSG_SLOW_1=Le cerveau n'a pas répondu en une minute. Ouvrez la fenêtre"
set "MSG_SLOW_2="Nifri brain" dans la barre des tâches pour voir pourquoi."
set "MSG_OTHER_1=Nifri est déjà ouvert : son cerveau ne sert que le Nifri qui l'a lancé."
set "MSG_OTHER_2=Fermez la fenêtre "Nifri brain" dans la barre des tâches (et l'autre"
set "MSG_OTHER_3=fenêtre de Nifri), puis relancez Nifri."
set "MSG_NO_TOKEN=Nifri ne peut pas lancer son cerveau : le Python fourni n'a pas créé de jeton :"
set "MSG_NO_CLIENT=Nifri ne peut pas démarrer : le client Windows est introuvable :"
set "MSG_CLIENT_FAILED=Nifri ne peut pas démarrer : le client Windows s'est arrêté avec le code"
set "MSG_CLIENT_FAILED_HINT=Lancez ce fichier dans un terminal pour voir l'erreur, ou réinstallez Nifri."
set "MSG_MISSING=Nifri ne peut pas lancer son cerveau : ce fichier est introuvable :"
set "MSG_REINSTALL=Réinstallez Nifri pour le remettre en place."
set "MSG_READY=Nifri est prêt. Appuyez deux fois sur Échap pour arrêter une tâche."
set "MSG_READY_BRAIN=Le cerveau reste ouvert dans sa propre fenêtre : fermez-la pour l'arrêter."
if defined CP chcp %CP% >nul

echo %MSG_PREVIEW%
echo %MSG_NO_ACTION%
echo.

rem Is a brain answering? --fake: fake backends, so the check installs no
rem input hooks and captures nothing from the screen; without --text it only
rem connects, and exits 0 when the brain answers and 1 when none does. Any
rem other code (2, 4 and up, or negative when Windows cannot load or stops the
rem client) means the client itself failed: stop and say so, never "ready".
rem An ERRORLEVEL variable in the environment would hide the real code.
set "ERRORLEVEL="
rem The owner token of the brain this launcher starts (below). One left in
rem the environment from elsewhere would make the client refuse every brain.
set "NIFRI_OWNER_TOKEN="
set "NIFRI_OWNER_BRAIN="
if not exist "%CLIENT%" goto no_client
"%CLIENT%" --fake >nul 2>&1
set "CODE=%errorlevel%"
if "%CODE%"=="0" goto ready
rem 3: another Nifri's brain answers and serves only the Nifri that
rem started it. A second brain could not get the port: say so instead.
if "%CODE%"=="3" goto other_nifri
if not "%CODE%"=="1" goto client_failed
rem No brain answers: start one, but only when its files are there. A brain
rem that already answers needs none of them.
set "MISSING=%HERE%nifri-brain.cmd"
if not exist "%MISSING%" goto missing
set "MISSING=%HERE%brain\python\python.exe"
if not exist "%MISSING%" goto missing
rem A fresh 32-byte owner token for the brain started here. The brain reads
rem it once (NIFRI_OWNER_TOKEN) and every client run below proves it holds
rem the same token and checks the brain's answer before anything is sent, so
rem a program that only holds the port gets nothing (same handshake as the
rem Mac app). The check below waits for that proof, not for any reply.
for /f "delims=" %%t in ('call "%MISSING%" -I -B -c "import secrets; print(secrets.token_hex(32))"') do set "NIFRI_OWNER_TOKEN=%%t"
if not defined NIFRI_OWNER_TOKEN goto no_token
set "NIFRI_OWNER_BRAIN=ws://127.0.0.1:8765/v1/session"
echo %MSG_STARTING%
rem --only-named-hosted: a key in the environment alone never picks a hosted
rem safety checker or speech-to-text (as the client's own brain start).
start "Nifri brain" /min "%HERE%nifri-brain.cmd" --only-named-hosted
for /l %%i in (1,1,60) do (
  timeout /t 1 /nobreak >nul
  "%CLIENT%" --fake >nul 2>&1 && goto ready
)
echo %MSG_SLOW_1%
echo %MSG_SLOW_2%
pause
exit /b 1

:other_nifri
echo %MSG_OTHER_1%
echo %MSG_OTHER_2%
echo %MSG_OTHER_3%
goto stop

:no_token
echo %MSG_NO_TOKEN%
echo   "%MISSING%"
echo %MSG_REINSTALL%
goto stop

:no_client
echo %MSG_NO_CLIENT%
echo   "%CLIENT%"
echo %MSG_REINSTALL%
goto stop

:client_failed
echo %MSG_CLIENT_FAILED% %CODE% :
echo   "%CLIENT%"
echo %MSG_CLIENT_FAILED_HINT%
goto stop

:missing
echo %MSG_MISSING%
echo   "%MISSING%"
echo %MSG_REINSTALL%
goto stop

:stop
pause
exit /b 1

:ready
echo %MSG_READY%
echo %MSG_READY_BRAIN%
echo.

:ask
set "TASK="
set /p "TASK=Que doit faire Nifri ? "
if not defined TASK goto ask
rem Delayed expansion keeps & | < > ^ in the task as text; quotes are dropped
rem so the task stays one argument.
setlocal EnableDelayedExpansion
set "TASK=!TASK:"=!"
"!CLIENT!" --text "!TASK!"
endlocal
echo.
goto ask
