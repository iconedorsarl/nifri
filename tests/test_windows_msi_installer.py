"""What a Windows user sees after installing the MSI (public #920, #925).

The v0.2.0 MSI had no setup screens and no Start menu entry: it copied files
to Program Files and added bin\\ to PATH, so to a new user it looked like
nothing happened. The installer now shows the license, its progress and a
last page that names the install folder; the Start menu entry "Nifri" opens
the app (bin\\nifri-app.exe, which starts the bundled brain itself), a second
entry "Nifri (terminal)" starts the brain and asks for tasks through a cmd
launcher; and Apps and features lists Nifri. The CI and release msi jobs install the built MSI,
check all of that and remove it (check-msi.ps1). These tests read the files;
the MSI is built and installed on Windows in CI.

The installer and the terminal launcher speak French: WixUI's own fr-FR pages
(-culture fr-FR), French text where Nifri.wxs and nifri.cmd write their own.
The license stays the English LICENSE, the legal text.
"""

import ctypes
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
PKG = ROOT / "clients/windows/packaging"
WXS_TEXT = (PKG / "Nifri.wxs").read_text(encoding="utf-8")
SCRIPT = (PKG / "build-msi.ps1").read_text(encoding="utf-8")
START_BYTES = (PKG / "nifri.cmd").read_bytes()
START = START_BYTES.decode("utf-8")
CHECK = (PKG / "check-msi.ps1").read_text(encoding="utf-8")
WORKFLOWS = {
    name: (ROOT / ".github/workflows" / name).read_text(encoding="utf-8") for name in ("ci.yml", "release.yml")
}
W = "{http://wixtoolset.org/schemas/v4/wxs}"
UI = "{http://wixtoolset.org/schemas/v4/wxs/ui}"


def wxs() -> ET.Element:
    return ET.fromstring(WXS_TEXT)


def test_the_package_keeps_its_identity():
    pkg = wxs().find(f"{W}Package")
    # The same upgrade code, so a new MSI upgrades the v0.2.0 one in place.
    assert pkg.get("UpgradeCode") == "8CE23E8A-4ACA-422D-93C7-FC73103F1D20"
    assert pkg.get("Scope") == "perMachine" and pkg.get("Name") == pkg.get("Manufacturer") == "Nifri"
    assert pkg.find(f"{W}MajorUpgrade") is not None


def test_the_package_is_french():
    pkg = wxs().find(f"{W}Package")
    # ProductLanguage 1036 (French, France); codepage 1252 holds the accents
    # of the French strings in the MSI database, as WixUI's fr-FR strings do.
    assert pkg.get("Language") == "1036" and pkg.get("Codepage") == "1252"
    assert pkg.find(f"{W}MajorUpgrade").get("DowngradeErrorMessage") == (
        "Une version plus récente de Nifri est déjà installée."
    )
    # The pages come from the UI extension's fr-FR strings.
    build = re.search(r"& \$Wix build [^\n]*", SCRIPT).group(0)
    assert "-culture fr-FR" in build and "-ext $UiExt" in build


def test_the_start_menu_opens_the_app_and_keeps_the_terminal_launcher():
    pkg = wxs().find(f"{W}Package")
    menu = [d for d in pkg.findall(f"{W}StandardDirectory") if d.get("Id") == "ProgramMenuFolder"]
    assert len(menu) == 1
    (comp,) = menu[0].findall(f"{W}Component")
    links = {link.get("Name"): link for link in comp.findall(f"{W}Shortcut")}
    assert set(links) == {"Nifri", "Nifri (terminal)"}
    # The app sits in bin\ next to nifri-windows.exe: that is where it finds the brain.
    assert links["Nifri"].get("Target") == "[INSTALLFOLDER]bin\\nifri-app.exe"
    assert links["Nifri (terminal)"].get("Target") == "[INSTALLFOLDER]nifri.cmd"
    for link in links.values():
        assert link.get("WorkingDirectory") == "INSTALLFOLDER"
    assert links["Nifri"].get("Description") == "Demandez à Nifri de faire quelque chose sur votre PC"
    assert links["Nifri (terminal)"].get("Description") == (
        "Lancer le cerveau de Nifri et lui donner des tâches dans une console"
    )
    key = comp.find(f"{W}RegistryValue")
    assert key.get("KeyPath") == "yes" and key.get("Root") == "HKCU"  # ICE43
    feature = pkg.find(f"{W}Feature")
    assert comp.get("Id") in {r.get("Id") for r in feature.findall(f"{W}ComponentRef")}


def test_the_installer_has_pages_and_says_where_nifri_went():
    pkg = wxs().find(f"{W}Package")
    assert pkg.find(f"{UI}WixUI").get("Id") == "WixUI_Minimal"
    rtf = [v for v in pkg.findall(f"{W}WixVariable") if v.get("Id") == "WixUILicenseRtf"]
    assert rtf and rtf[0].get("Value") == "$(var.LicenseRtf)"
    (last,) = [p for p in pkg.findall(f"{W}SetProperty") if p.get("Id") == "WIXUI_EXITDIALOGOPTIONALTEXT"]
    # Set at run time in the UI sequence, so [INSTALLFOLDER] is the real folder.
    assert last.get("Sequence") == "ui" and last.get("After") == "CostFinalize"
    assert last.get("Value") == "Nifri est installé dans [INSTALLFOLDER]. Lancez-le depuis le menu Démarrer : Nifri."
    assert len(last.get("Value")) <= 120, "the last page has room for about three short lines"


def test_apps_and_features_lists_it_with_links_and_no_modify():
    pkg = wxs().find(f"{W}Package")
    props = {p.get("Id"): p.get("Value") for p in pkg.findall(f"{W}Property")}
    assert props["ARPURLINFOABOUT"].startswith("https://github.com/")
    assert props["ARPHELPLINK"].startswith("https://github.com/")
    # No Modify button: WixUI_Minimal sets ARPNOMODIFY=1 (and so must not be
    # set here, see below); check-msi.ps1 sees the result on Windows.
    assert pkg.find(f"{UI}WixUI").get("Id") == "WixUI_Minimal"
    assert "ARPNOMODIFY" in WIXUI_MINIMAL_502["Property"]


# What <ui:WixUI Id="WixUI_Minimal"/> links in from the WiX 5.0.2 UI extension
# (wixtoolset/wix tag v5.0.2, src/ext/UI/wixlib: WixUI_Minimal.wxs, Common.wxs,
# Common_Platform.wxi for x64, and the dialogs they reference). A symbol defined
# both there and in Nifri.wxs fails the link: public msi job on 3008523,
# "WIX0091: Duplicate Property with identifier ARPNOMODIFY". Taken from the
# sources by following UIRef, DialogRef, Publish and Show references; update it
# when build-msi.ps1 moves to another WiX version.
WIXUI_MINIMAL_VERSION = "5.0.2"
WIXUI_MINIMAL_502 = {
    "Property": {
        "ARPNOMODIFY",
        "BURNMSIMODIFY",
        "BURNMSIREPAIR",
        "BURNMSIUNINSTALL",
        "DefaultUIFont",
        "ErrorDialog",
        "WixUIRMOption",
    },
    "Dialog": {
        "CancelDlg",
        "ErrorDlg",
        "ExitDialog",
        "FatalError",
        "FilesInUse",
        "MaintenanceTypeDlg",
        "MaintenanceWelcomeDlg",
        "MsiRMFilesInUse",
        "OutOfDiskDlg",
        "OutOfRbDiskDlg",
        "PrepareDlg",
        "ProgressDlg",
        "ResumeDlg",
        "UserExit",
        "VerifyReadyDlg",
        "WaitForCostingDlg",
        "WelcomeDlg",
        "WelcomeEulaDlg",
    },
    "TextStyle": {"WixUI_Font_Bigger", "WixUI_Font_Normal", "WixUI_Font_Title"},
    "Binary": {
        "WixUI_Bmp_Banner",
        "WixUI_Bmp_Dialog",
        "WixUI_Bmp_New",
        "WixUI_Bmp_Up",
        "WixUI_Ico_Exclam",
        "WixUI_Ico_Info",
        "WixUiCa_X64",
    },
    "CustomAction": {"WixUIPrintEula_X64"},
    "UI": {"WixUI_Common", "WixUI_Minimal", "WixUI_Minimal_X64"},
}


def test_nifri_wxs_defines_nothing_wixui_minimal_defines():
    assert f'[string] $WixVersion = "{WIXUI_MINIMAL_VERSION}"' in SCRIPT, "re-read the UI wixlib for the new WiX"
    ours = {kind: set() for kind in WIXUI_MINIMAL_502}
    for el in wxs().iter():
        kind = el.tag.removeprefix(W)
        if kind in ours and el.get("Id"):
            ours[kind].add(el.get("Id").split()[-1])
    # SetProperty is a custom action named Set<Id>; the property it sets is not defined.
    clashes = {kind: ours[kind] & WIXUI_MINIMAL_502[kind] for kind in ours}
    assert not any(clashes.values()), clashes
    assert ours["Property"] == {"ARPURLINFOABOUT", "ARPHELPLINK", "ARPPRODUCTICON"}, "the check sees our properties"


def test_the_build_pins_the_ui_extension_and_passes_the_license():
    assert '$UiExt = "WixToolset.UI.wixext/$WixVersion"' in SCRIPT
    assert "& $Wix extension add $UiExt" in SCRIPT and "-ext $UiExt" in SCRIPT
    assert '-d "LicenseRtf=$LicenseRtf"' in SCRIPT
    assert "{\\rtf1\\ansi" in SCRIPT and ".Replace('{', '\\{').Replace('}', '\\}')" in SCRIPT


def test_the_build_ships_the_client_and_the_app_and_the_launchers():
    # The programs the build copies in: the client and the app; cmd.exe runs the launchers.
    copied = re.findall(r"Copy-Item -LiteralPath \(Join-Path [^)]*\"([^\"]+\.exe)\"\)", SCRIPT)
    assert copied == ["clients\\target\\release\\nifri-windows.exe", "clients\\target\\release\\nifri-app.exe"]
    assert "-p nifri-windows --bin nifri-windows --bin nifri-app" in SCRIPT
    assert 'foreach ($Launcher in @("nifri.cmd", "nifri-brain.cmd", "bin\\nifri-brain.cmd"))' in SCRIPT
    assert '$Text = $Text -replace "`r?`n", "`r`n"' in SCRIPT, "launchers are written with CRLF"
    assert "[IO.File]::WriteAllText((Join-Path $Stage $Launcher), $Text, $Utf8)" in SCRIPT
    # UTF-8 with no BOM (cmd.exe would not see @echo off), invalid bytes refused.
    assert "New-Object System.Text.UTF8Encoding($false, $true)" in SCRIPT
    assert 'throw "$Launcher must not start with a UTF-8 BOM"' in SCRIPT
    assert '$Launcher -ne "nifri.cmd" -and -not (Test-Ascii $Text)' in SCRIPT, "the brain launchers stay ASCII"


def test_nifri_brain_cmd_works_by_name_from_path():
    """Public #1105: in a new CMD window, `nifri-brain.cmd` was "not
    recognized". The installer puts only bin\\ on PATH, and the brain launcher
    sits one folder up. bin\\nifri-brain.cmd runs it, and the install check
    finds both commands on the new PATH and starts the brain by name."""
    envs = [e for e in wxs().iter(f"{W}Environment") if e.get("Name") == "PATH"]
    assert [e.get("Value") for e in envs] == ["[INSTALLFOLDER]bin"], "PATH gets bin\\ and nothing else"
    # The machine PATH, taken away on uninstall (public #1131).
    assert envs[0].get("System") == "yes" and envs[0].get("Permanent") == "no"
    shim = (PKG / "bin" / "nifri-brain.cmd").read_text(encoding="utf-8")
    assert shim.isascii()
    code = [ln.strip() for ln in shim.splitlines() if ln.strip() and not ln.strip().lower().startswith("rem")]
    # The real launcher, one folder up, with every argument (--port and the like).
    assert code == ["@echo off", '"%~dp0..\\nifri-brain.cmd" %*']
    brain = (PKG / "nifri-brain.cmd").read_text(encoding="utf-8")
    assert '"%~dp0brain\\python\\python.exe" -I -B -m' in brain, (
        "resolves from its own folder, wherever it is called from"
    )
    for needle in (
        '"bin\\nifri-brain.cmd"',
        '[Environment]::GetEnvironmentVariable("Path", "Machine")',
        "& where.exe $Name",
        '@("nifri-brain.cmd", "nifri-windows.exe")',
        'cmd.exe /d /c "nifri-brain.cmd --help"',
        "$env:Path = $OldPath",
        # Public #1131: bin\ is on the machine PATH and gone after uninstall;
        # by name, from a folder with no launcher, the installed copy answers.
        "machine PATH is missing $BinDir",
        "machine PATH still has $BinDir after uninstall",
        "Push-Location -LiteralPath $env:TEMP",
        "Pop-Location",
        "$Want = Join-Path $BinDir $Name",
    ):
        assert needle in CHECK, needle


def test_the_launcher_reads_its_french_messages_under_utf8_only():
    """nifri.cmd speaks French. cmd.exe reads each line in the console's code
    page, so the accented lines are read under 65001 and the user's own code
    page comes back before anything runs: a task they type is read as before."""
    assert not START_BYTES.startswith(b"\xef\xbb\xbf"), "a BOM would hide @echo off"
    assert b"\r\n" in START_BYTES and b"\n" not in START_BYTES.replace(b"\r\n", b""), "CRLF only"
    lines = START.splitlines()
    begin = lines.index("if defined CP chcp 65001 >nul")
    end = lines.index("if defined CP chcp %CP% >nul")
    assert lines.index('for /f "tokens=*" %%a in (\'chcp\') do for %%b in (%%a) do set "CP=%%b"') < begin < end
    for n, line in enumerate(lines):
        if not line.isascii():
            assert begin < n < end and line.startswith('set "MSG_'), (n, line)
    assert lines[begin + 1 : end] and all(ln.startswith('set "MSG_') for ln in lines[begin + 1 : end])
    # Every message set is printed, and only after the code page is back.
    names = re.findall(r'^set "(MSG_\w+)=', START, re.M)
    for name in names:
        uses = [n for n, ln in enumerate(lines) if f"%{name}%" in ln]
        assert uses and min(uses) > end, name
    # Messages are printed with %...%: none may hold a character cmd would run.
    for line in lines[begin + 1 : end]:
        assert not set(line.split("=", 1)[1][:-1]) & set("&|<>^%!"), line
    assert 'set /p "TASK=Que doit faire Nifri ? "' in START


def test_the_launcher_starts_the_brain_once_and_runs_tasks_in_dry_run():
    lines = [ln.strip() for ln in START.splitlines() if not ln.strip().lower().startswith(("rem", "echo"))]
    body = "\n".join(lines)
    # Start the brain only when no brain answers the connection check. The
    # check runs on fake backends: no input hooks, no screen frame, and no
    # sharing notice the user would never see (output goes to nul). Only exit
    # 0 is ready and only 1 starts a brain; any other code, negative ones
    # included, stops (see the cmd.exe run below).
    assert '"%CLIENT%" --fake >nul 2>&1\nset "CODE=%errorlevel%"\nif "%CODE%"=="0" goto ready' in body
    assert 'if not "%CODE%"=="1" goto client_failed' in body
    assert "if not errorlevel 1 goto ready" not in body, "a negative code is not ready"
    assert '"%CLIENT%" --fake >nul 2>&1 && goto ready' in body
    probes = re.findall(r'"%CLIENT%"[^\n]*>nul', body)
    assert len(probes) == 2 and all("--fake" in p for p in probes), probes
    # Says plainly, before anything, that the Windows preview does not act yet.
    assert "Pour l'instant, il ne clique et ne tape rien." in START
    assert "Nifri prépare chaque tâche et montre ce qu'il ferait." in START
    notice = START.index("echo %MSG_NO_ACTION%")
    assert START.index("echo %MSG_PREVIEW%") < notice < START.index('"%CLIENT%"')
    assert 'start "Nifri brain" /min "%HERE%nifri-brain.cmd" --only-named-hosted' in body
    # A typed task stays text: delayed expansion, quotes dropped, one argument.
    assert "setlocal EnableDelayedExpansion" in body and 'set "TASK=!TASK:"=!"' in body
    assert '"!CLIENT!" --text "!TASK!"' in body
    assert "--mode" not in body, "the Start menu entry runs in the client's default mode, dry-run"


_FAKE_CLIENT = r"""@echo off
setlocal
for /f "tokens=*" %%a in ('chcp') do >"%~dp0cp.txt" echo %%a
set /a n=0
if exist "%~dp0count.txt" set /p n=<"%~dp0count.txt"
set /a n+=1
>"%~dp0count.txt" echo %n%
set "c="
if exist "%~dp0code%n%.txt" set /p c=<"%~dp0code%n%.txt"
if not defined c set /p c=<"%~dp0default.txt"
exit /b %c%
"""


@pytest.mark.skipif(sys.platform != "win32", reason="runs the launcher in cmd.exe")
def test_the_launcher_stops_when_the_client_fails_and_never_says_ready(tmp_path):
    """A missing client, exit 2 or a negative code (Windows could not load or
    stopped it) used to start the brain and print ready, or wait out every
    probe; a missing brain file did too. The launcher runs in cmd.exe from a
    folder with spaces, parentheses and &, with a .cmd stand-in for the client
    (called with call) that exits with the codes given, and the brain start
    and task prompt replaced, so nothing waits, opens or listens."""
    script = START.replace(r"bin\nifri-windows.exe", r"bin\nifri-windows.cmd")
    script = script.replace('"%CLIENT%" --fake', 'call "%CLIENT%" --fake')
    script = script.replace('start "Nifri brain" /min "%HERE%', 'call "%HERE%')
    script = script.replace('set /p "TASK=Que doit faire Nifri ? "', "echo TASK-PROMPT& exit /b 0")
    # The owner token comes from the bundled Python; the stand-in prints a fixed one.
    token_call = 'call "%MISSING%" -I -B -c "import secrets; print(secrets.token_hex(32))"'
    assert token_call in script
    script = script.replace(token_call, "echo 0000000000000000000000000000000000000000000000000000000000000000")
    assert script.count('call "%CLIENT%" --fake') == 2 and "TASK-PROMPT" in script and 'start "' not in script

    def run(codes, default=0, *, client=True, brain=True, python=True, env=None):
        here = tmp_path / f"case {len(list(tmp_path.iterdir()))}" / "My Apps (x86) & co"
        (here / "bin").mkdir(parents=True)
        (here / "nifri.cmd").write_bytes(script.replace("\n", "\r\n").encode("utf-8"))
        if client:
            (here / "bin/nifri-windows.cmd").write_text(_FAKE_CLIENT, encoding="ascii")
        for i, code in enumerate(codes, 1):
            (here / f"bin/code{i}.txt").write_text(f"{code}\n", encoding="ascii")
        (here / "bin/default.txt").write_text(f"{default}\n", encoding="ascii")
        if brain:
            # The brain records the owner token it was started with.
            brain_cmd = '@echo off\n>"%~dp0started.txt" echo %NIFRI_OWNER_TOKEN% %NIFRI_OWNER_BRAIN%\n'
            (here / "nifri-brain.cmd").write_text(brain_cmd, encoding="ascii")
        if python:
            (here / "brain/python").mkdir(parents=True)
            (here / "brain/python/python.exe").write_bytes(b"MZ")
        # stdin from nul: timeout and pause return at once. A console of its
        # own, with no window: chcp needs one, and its code page is the
        # system's OEM one, in which cmd writes what it echoes to the pipe.
        done = subprocess.run(
            ["cmd.exe", "/d", "/c", "call", str(here / "nifri.cmd")],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            encoding="oem",
            errors="replace",
            timeout=120,
            env=None if env is None else {**os.environ, **env},
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        # The client (and so the task prompt) runs in the user's code page, not 65001.
        seen = here / "bin/cp.txt"
        if seen.exists():
            assert seen.read_text().split()[-1].rstrip(".") == str(ctypes.windll.kernel32.GetOEMCP())
        count = here / "bin/count.txt"
        probes = int(count.read_text().strip()) if count.exists() else 0
        started = here / "started.txt"
        if started.exists():
            assert started.read_text().split() == ["0" * 64, "ws://127.0.0.1:8765/v1/session"]
        return done.returncode, done.stdout, probes, started.exists()

    def stopped(result, *named):
        code, out, _, started = result
        assert code == 1 and "Nifri est prêt" not in out and "TASK-PROMPT" not in out and not started, out
        for text in named:
            assert text in out, (text, out)

    client = "My Apps (x86) & co\\bin\\nifri-windows.cmd"
    reinstall = "Réinstallez Nifri pour le remettre en place."
    stopped(run([], client=False), "le client Windows est introuvable :", client, reinstall)
    stopped(run([2]), "s'est arrêté avec le code 2 :", client, "réinstallez Nifri")
    stopped(run([-1073741515]), "code -1073741515 :", client)
    # Another Nifri's brain answers and serves only its own Nifri (exit 3):
    # say so at once instead of starting a brain that cannot get the port.
    stopped(run([3]), "Nifri est déjà ouvert", 'Fermez la fenêtre "Nifri brain" dans la barre des tâches')
    # An ERRORLEVEL variable in the environment must not stand in for the code.
    stopped(run([2], env={"ERRORLEVEL": "0"}), "code 2 :", client)
    # A token left in the environment is cleared: only the fresh one reaches the brain.
    code, _, _, started = run([1, 0], env={"NIFRI_OWNER_TOKEN": "stale" * 8})
    assert code == 0 and started
    stopped(run([1], brain=False), "ce fichier est introuvable :", "My Apps (x86) & co\\nifri-brain.cmd", reinstall)
    stopped(run([1], python=False), "My Apps (x86) & co\\brain\\python\\python.exe")
    # Unchanged: a brain that answers is reused without its files; one that
    # starts is waited for, through a crash on a retry; 61 probes then stop.
    code, out, probes, started = run([0], brain=False, python=False)
    assert code == 0 and "Nifri est prêt. Appuyez deux fois sur Échap" in out and "TASK-PROMPT" in out
    assert probes == 1 and not started and "Aperçu Windows" in out
    code, out, probes, started = run([1, -1073741819])
    assert code == 0 and "Lancement du cerveau de Nifri" in out and "Nifri est prêt" in out and probes == 3 and started
    code, out, probes, started = run([], default=1)
    assert code == 1 and "répondu en une minute" in out and "Nifri est prêt" not in out and probes == 61 and started


def test_ci_and_release_install_check_and_remove_the_msi():
    for name, text in WORKFLOWS.items():
        job = re.search(r"(?ms)^  msi:\n(.*?)(?=^  [\w-]+:\n|\Z)", text).group(1)
        assert job.index("build-msi.ps1") < job.index("check-msi.ps1"), name
    for needle in (
        'DisplayName -ceq "Nifri"',
        "Start Menu\\Programs\\Nifri.lnk",
        "Start Menu\\Programs\\Nifri (terminal).lnk",
        'Join-Path $InstallDir "bin\\nifri-app.exe"',
        'Join-Path $InstallDir "nifri.cmd"',
        '"bin\\nifri-app.exe", "brain\\python\\python.exe"',
        "foreach ($Lnk in @($Shortcut, $TerminalShortcut))",
        "/qn",
        "/l*v",
        "-notin @(0, 3010, 1641)",
        "still lists Nifri after uninstall",
        "is still there after uninstall",
        "import nifri.cli, pywintypes, win32api, win32con, win32job, mcp.os.win32.utilities",
    ):
        assert needle in CHECK, needle


def test_only_what_the_brain_runs_is_shipped():
    for name in ('"setuptools"', '"_distutils_hack"', '"distutils-precedence.pth"', '"pythonwin"', '"win32comext"'):
        assert name in SCRIPT, name
    assert '$Win32Keep = @("win32api.pyd", "win32job.pyd", "_win32sysloader.pyd")' in SCRIPT
    # The build proves the pruned pywin32 still loads what mcp imports.
    assert "import pywintypes, win32api, win32con, win32job, mcp.os.win32.utilities" in SCRIPT
    prune = SCRIPT.index("$Win32Keep")
    assert prune < SCRIPT.index("import pywintypes, win32api") and prune < SCRIPT.index("-m compileall")


def test_mcp_needs_no_more_of_pywin32_than_is_kept():
    import mcp

    utilities = Path(mcp.__file__).parent / "os" / "win32" / "utilities.py"
    imported = set(re.findall(r"^\s*import (\w+)", utilities.read_text(encoding="utf-8"), re.M))
    pywin32 = {m for m in imported if m.startswith(("win32", "pywin", "pythoncom"))}
    assert pywin32 == {"pywintypes", "win32api", "win32con", "win32job"}


def test_the_lock_tool_reads_and_writes_utf8():
    # The Windows build runs check-lock and check-report, where the default
    # encoding is the ANSI code page.
    tool = (ROOT / "scripts/dmg_brain.py").read_text(encoding="utf-8")
    calls = re.findall(r"\.(?:read|write)_text\((.*)", tool)
    assert len(calls) >= 8
    for call in calls:
        assert 'encoding="utf-8"' in call, call


def test_the_app_exe_gets_the_brand_icon():
    # nifri-app.exe carries the Nifri mark as its own file icon (Explorer, the
    # taskbar, a Desktop or Start-menu shortcut), embedded at build time by
    # clients/windows/build.rs, and Apps and features shows the same icon.
    win = ROOT / "clients/windows"
    ico = (win / "resources/nifri.ico").read_bytes()
    assert ico[:4] == b"\x00\x00\x01\x00", "not an ICO file"
    count = int.from_bytes(ico[4:6], "little")
    assert count >= 5, f"too few icon sizes ({count}); want 16-256 px"

    rc = (win / "resources/app.rc").read_text(encoding="utf-8")
    assert re.search(r'^\s*1\s+ICON\s+"nifri\.ico"', rc, re.M), rc

    build = (win / "build.rs").read_text(encoding="utf-8")
    # Only the GUI app, and only when the build host is Windows.
    assert 'compile_for("resources/app.rc", ["nifri-app"]' in build
    assert "#[cfg(windows)]" in build

    cargo = (win / "Cargo.toml").read_text(encoding="utf-8")
    assert "[target.'cfg(windows)'.build-dependencies]" in cargo
    assert 'embed-resource = "=' in cargo

    icon = wxs().find(f"{W}Package/{W}Icon")
    assert icon is not None and icon.get("SourceFile") == "$(var.IconFile)"
    arp = [p for p in wxs().iter(f"{W}Property") if p.get("Id") == "ARPPRODUCTICON"]
    assert arp and arp[0].get("Value") == icon.get("Id")
    # build-msi.ps1 passes the icon as an absolute path (wix build runs in out\).
    assert 'Join-Path $Here "..\\resources\\nifri.ico"' in SCRIPT
    assert '-d "IconFile=$IconFile"' in SCRIPT
