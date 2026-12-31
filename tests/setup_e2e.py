"""Installs VoiceGG-Setup-x64.exe in a temporary folder, drives it isolated from the user's copy,
and uninstalls it. Never opens a microphone or plays sound.
Defender may flag it, see docs/STATUS.md: do not add exclusions to make it pass. Needs SteelSeries GG for one check.
Usage: python setup_e2e.py <VoiceGG-Setup-x64.exe>
"""
import ctypes, hashlib, json, os, shutil, subprocess, sys, tempfile, time, winreg

INSTANCE = "setup-test"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
DATA = os.path.join(os.environ["LOCALAPPDATA"], "VoiceGG-" + INSTANCE)
LINK = os.path.join(os.environ["APPDATA"], r"Microsoft\Windows\Start Menu\Programs\VoiceGG.lnk")
GG = r"C:\Program Files\SteelSeries\GG\apps\sonar\driver\apoDriverPackage\Sonar.APO.dll"
failed = []


def ok(name, true):
    print("  OK   " if true else "  FALLO", name, flush=True)
    if not true:
        failed.append(name)


def entries():
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as k:
        return dict(winreg.EnumValue(k, i)[:2] for i in range(winreg.QueryInfoKey(k)[1]))


def windows_of(folder):
    """Processes of the window's program that run from this folder."""
    query = "(Get-Process VoiceGG -ErrorAction SilentlyContinue).Path"
    out = subprocess.run(["powershell", "-NoProfile", "-Command", query], capture_output=True, text=True).stdout
    return [p for p in out.splitlines() if p.lower().startswith(folder.lower())]


sha = lambda p: hashlib.sha256(open(p, "rb").read()).hexdigest()
before = entries()
if "VoiceGG" in before or os.path.exists(LINK) or os.path.exists(DATA):
    sys.exit("VoiceGG is installed here, or an earlier test left files: nothing touched")

tmp = tempfile.mkdtemp()
app, home = tmp + r"\con espacios\VoiceGG", tmp + r"\home"
os.makedirs(home)
# An empty home hides the DLL in Documents, so the engine starts without a model.
env = {**os.environ, "VOICEGG_INSTANCE": INSTANCE, "USERPROFILE": home}
env.pop("VOICEGG_MODEL", None)
# The installer finds the Start menu through USERPROFILE, so it keeps the real one.
real = {**env, "USERPROFILE": os.environ["USERPROFILE"]}
session = ctypes.c_ulong()
ctypes.windll.kernel32.ProcessIdToSessionId(os.getpid(), ctypes.byref(session))
PIPE = r"\\.\pipe\VoiceGG-engine-%d-%s" % (session.value, INSTANCE)


def ask(cmd, *value):
    with open(PIPE, "r+b", buffering=0) as f:
        f.write((json.dumps({"cmd": cmd, **({"value": value[0]} if value else {})}) + "\n").encode())
        b = b""
        while not b.endswith(b"\n"):
            b += f.read(65536)
    return json.loads(b)


def wait(test, seconds):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if test():
                return True
        except OSError:
            pass
        time.sleep(0.1)
    return False


status = lambda: ask("status")["value"]
alive = lambda: ask("status")["type"] == "status"
try:
    setup = [os.path.abspath(sys.argv[1]), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER", "/DIR=" + app]
    code = subprocess.run(setup + ["/TASKS=startup"], env=real, timeout=60).returncode
    ok("instala sin permisos de administrador", code == 0 and os.path.isfile(app + r"\VoiceGG.exe"))
    ok("acceso directo", os.path.exists(LINK))
    ok("opcion de inicio con Windows", entries().get("VoiceGG") == f'"{app}\\VoiceGG.exe" --background')
    ok("sin DLL ni modelo en el paquete", not [f for _, _, fs in os.walk(app) for f in fs if f.lower().endswith((".dll", ".onnx"))])

    # What Windows runs when the session starts.
    subprocess.run(entries()["VoiceGG"], env=env, timeout=10)
    ok("arranque: motor vivo", wait(alive, 5))
    ok("arranque: sin ventana", not windows_of(app))
    ok("sin modelo lo dice", wait(lambda: status()["model_missing"], 5) and status()["model"] is None)

    ask("set_start_with_windows", True)
    mine = "VoiceGG-" + INSTANCE
    ok("interruptor: activa", mine in entries() and wait(lambda: status()["settings"]["start_with_windows"], 4))
    ask("set_start_with_windows", False)
    ok("interruptor: desactiva", mine not in entries())

    bad = tmp + r"\mal.dll"
    open(bad, "wb").write(b"MZ" + os.urandom(200_000))
    ok("archivo invalido rechazado", ask("import_model", bad) == {"type": "error", "value": "incompatible"})
    ok("archivo ausente rechazado", ask("import_model", tmp + r"\no.dll").get("value") == "unreadable")
    ok("nada guardado tras el rechazo", not os.path.exists(DATA + r"\model.dll"))
    if os.path.isfile(GG):
        original, t = sha(GG), time.perf_counter()
        r = ask("import_model", None)
        print("   importar de SteelSeries: %.0f ms" % ((time.perf_counter() - t) * 1e3))
        ok("importa de SteelSeries GG", r["type"] == "ok" and sha(DATA + r"\model.dll") == original)
        ok("en uso sin reiniciar", wait(lambda: status()["model"] and not status()["model_missing"], 3))
        ok("un archivo malo no lo rompe", ask("import_model", bad)["type"] == "error" and sha(DATA + r"\model.dll") == original)
        ok("original intacto", sha(GG) == original)
        subprocess.run([app + r"\VoiceGG.exe", "--quit"], env=env, timeout=15)
        subprocess.run([app + r"\VoiceGG.exe", "--background"], env=env, timeout=10)
        ok("sigue tras reiniciar", wait(lambda: status()["model"], 6))
        os.remove(DATA + r"\model.dll")
        r = ask("import_model", GG)
        ok(f"elegir archivo {r}", r["type"] == "ok" and sha(DATA + r"\model.dll") == original)
    ok("nunca abrio un micro", status()["microphone"] is None and status()["state"] == "stopped")

    code = subprocess.run(setup, env=real, timeout=60).returncode
    ok("actualiza cerrando antes el motor", code == 0 and not os.path.exists(PIPE))
    subprocess.run([app + r"\VoiceGG.exe", "--background"], env=env, timeout=10)
    wait(alive, 5)
finally:
    subprocess.run(["powershell", "-NoProfile", "-Command", f"Get-Process voicegg-engine -ErrorAction SilentlyContinue | Where-Object Path -like '{app}*' | Stop-Process -Force"])
    un = app + r"\unins000.exe"
    if os.path.exists(un):
        subprocess.run([un, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"], env=real, timeout=60)
    ok("desinstala: carpeta fuera", wait(lambda: not os.path.exists(app), 15))
    ok("desinstala: motor parado", not os.path.exists(PIPE))
    ok("desinstala: acceso directo fuera", not os.path.exists(LINK))
    ok("inicio con Windows como estaba", entries() == before)
    shutil.rmtree(DATA, ignore_errors=True)
    shutil.rmtree(tmp, ignore_errors=True)
sys.exit(f"FALLOS: {failed}" if failed else print("todo bien"))
