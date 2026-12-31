"""Drives real engine builds through the pipe on this PC. Never opens a physical microphone.

Needs numpy, sounddevice and the "SteelSeries Sonar - Stream" loopback device.
Usage: python engine_e2e.py <folder with normal.exe and prueba.exe (built with test-provider)>
"""
import json,os,subprocess,sys,time,shutil
import numpy as np,sounddevice as sd
B=sys.argv[1]
def run(exe,inst,prov):
    env={**os.environ,"VOICEGG_INSTANCE":inst};d=os.path.join(os.environ["LOCALAPPDATA"],"VoiceGG-"+inst)
    p=subprocess.Popen([exe],env=env,stderr=subprocess.PIPE);time.sleep(.6)
    f=open(r"\\.\pipe\VoiceGG-engine-%d-%s"%(sess,inst),"r+b",buffering=0)
    def c(cmd,*v):
        f.write((json.dumps({"cmd":cmd,**({"value":v[0]} if v else {})})+"\n").encode());b=b""
        while not b.endswith(b"\n"):b+=f.read(65536)
        return json.loads(b)
    st=lambda:c("status")["value"]
    ok=lambda n,t:print("  ","OK  " if t else "FALLO",n)
    s=st();ok("arranca parado y sin abrir micro",s["state"]=="stopped" and s["microphone"] is None)
    q=subprocess.run([exe],env=env,capture_output=True,timeout=10);ok("segunda instancia rechazada",q.returncode!=0)
    ds=c("devices")["value"]
    if not prov:
        for x in ds:print("     ","VIRTUAL" if x["is_virtual"] else "fisico ","*" if x["default"] else " ",x["name"].encode("ascii","replace").decode())
    dev=next(x for x in ds if "Sonar - Stream" in x["name"])
    c("set_microphone",dev["id"]);t=time.perf_counter();c("set_enabled",True)
    while st()["state"] in("stopped","initializing","ready") and time.perf_counter()-t<4:time.sleep(.01)
    print("   activar -> audio: %.0f ms"%((time.perf_counter()-t)*1e3))
    o=next(i for i,x in enumerate(sd.query_devices()) if "Sonar - Stream" in x["name"] and x["max_output_channels"] and "WASAPI" in sd.query_hostapis(x["hostapi"])["name"])
    n=(.1*np.sin(np.arange(48000*9)*.13)).astype(np.float32);sd.play(np.repeat(n[:,None],2,1),48000,device=o,extra_settings=sd.WasapiSettings(auto_convert=True));time.sleep(1)
    s=st();print("   ",s["state"],"modelo:",s["model"],"in %.3f out %.3f"%(s["level_in"],s["level_out"]))
    if prov:ok("procesa con proveedor de prueba identificado",s["state"]=="processing" and s["model_test_only"] and abs(s["level_out"]-.1)<.02)
    else:ok("sin modelo: entra audio y sale silencio",s["state"]=="model_unavailable" and s["level_in"]>.05 and s["level_out"]==0)
    c("set_suppression",False);time.sleep(.3);s=st();ok("bypass explicito deja pasar",s["state"]=="bypass" and s["level_out"]>.05)
    c("set_muted",True);time.sleep(.3);s=st();ok("silenciar",s["state"]=="muted" and s["level_out"]==0);c("set_muted",False)
    c("set_suppression",True);c("set_intensity",60);ok("intensidad invalida rechazada",c("set_intensity",200)["type"]=="error")
    a=ps(p.pid);time.sleep(4);b=ps(p.pid);print("   CPU total del equipo %.3f %%  RAM privada %.1f MB  proceso %.4f ms"%((b[0]-a[0])/4/16*100,b[1],st()["process_ms"]))
    s=st();print("   discontinuidades",s["discontinuities"],"descartadas",s["dropped_samples"])
    c("set_microphone","{0.0.1.00000000}.{00000000-0000-0000-0000-000000000000}");time.sleep(.4);s=st();ok("micro ausente: reconecta y calla",s["state"]=="reconnecting" and s["level_out"]==0)
    c("set_microphone",dev["id"]);time.sleep(.7);ok("vuelve al reaparecer",st()["state"] in("processing","model_unavailable"))
    c("quit");ok("sale limpio",p.wait(8)==0);sd.stop()
    j=json.load(open(d+r"\settings.json"));ok("ajustes guardados",j["intensity"]==60);shutil.rmtree(d)
def ps(pid):
    o=subprocess.check_output(["powershell","-NoProfile","-Command",f"$p=Get-Process -Id {pid};[string]::Format([cultureinfo]::InvariantCulture,'{{0}} {{1}}',$p.TotalProcessorTime.TotalSeconds,$p.PrivateMemorySize64/1MB)"],text=True).split();return float(o[0]),float(o[1])
import ctypes;x=ctypes.c_ulong();ctypes.windll.kernel32.ProcessIdToSessionId(os.getpid(),ctypes.byref(x));sess=x.value
for e,i,v in(("normal","t1",0),("prueba","t2",1)):print("==",e);run(B+"/"+e+".exe",i,v)
