# Voces y ruidos del banco (ver docs/MODEL_COMPARISON.md). Solo para medir: EARS y ESC-50 no permiten uso comercial.
import io,zipfile,urllib.request as U,sys,json,re,concurrent.futures as F
H={"User-Agent":"generic-client"}
class R(io.RawIOBase):
    def __init__(s,u):
        r=U.urlopen(U.Request(u,headers=H,method="HEAD"),timeout=30);s.u=r.url;s.n=int(r.headers["Content-Length"]);s.p=0
    def seekable(s):return True
    def readable(s):return True
    def tell(s):return s.p
    def seek(s,o,w=0):s.p=[o,s.p+o,s.n+o][w];return s.p
    def readinto(s,b):
        n=min(len(b),s.n-s.p)
        if n<=0:return 0
        d=U.urlopen(U.Request(s.u,headers={**H,"Range":f"bytes={s.p}-{s.p+n-1}"}),timeout=60).read();b[:len(d)]=d;s.p+=len(d);return len(d)
def z(u):return zipfile.ZipFile(io.BufferedReader(R(u),1<<18))
def ears(p):
    Z=z(f"https://github.com/facebookresearch/ears_dataset/releases/download/dataset/{p}.zip");N=Z.namelist()
    for w in("rainbow_01_whisper","rainbow_02_highpitch","rainbow_03_lowpitch","rainbow_04_loud","rainbow_05_fast","rainbow_06_regular","nonverbal_laughter","interjection_laughter","emo_amusement_sentences","emo_ecstasy_sentences","emo_anger_sentences","melodic"):
        for n in[n for n in N if w in n][:1]:open(f"banco/voz/en_{p}_{w}.wav","wb").write(Z.read(n))
    return p,len(N),[n for n in N if "laugh" in n or "melod" in n][:5]
def slr(g,pais,num):
    Z=z(f"https://www.openslr.org/resources/{num}/es_{pais}_{g}.zip");N=[n for n in Z.namelist() if n.endswith(".wav")];sp={}
    for n in N:sp.setdefault(n.split("_")[1],[]).append(n)
    for k in list(sp)[:3]:
        for n in sp[k][:2]:open(f"banco/voz/es_{pais}_{g}_{k}_{sp[k].index(n)}.wav","wb").write(Z.read(n))
    return g,pais,len(N),len(sp)
def esc():
    rows=[l.split(",") for l in open(sys.argv[1]+"/dl/esc50.csv").read().split("\n")[1:] if l]
    for c in("keyboard_typing","mouse_click","vacuum_cleaner","washing_machine","dog","door_wood_knock","glass_breaking","clapping","siren","coughing"):
        for r in[r for r in rows if r[3]==c][9:12]:open(f"banco/ruido/{c}__{r[0]}","wb").write(U.urlopen(U.Request("https://raw.githubusercontent.com/karolpiczak/ESC-50/master/audio/"+r[0],headers=H),timeout=30).read())
    return "esc"
def musica():
    q="https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrnamespace=6&gsrlimit=30&gsrsearch="+U.quote(sys.argv[2])+"&prop=imageinfo&iiprop=url|size|extmetadata"
    out=[]
    for p in json.load(U.urlopen(U.Request(q,headers=H),timeout=30))["query"]["pages"].values():
        i=p["imageinfo"][0];lic=i["extmetadata"].get("LicenseShortName",{}).get("value","")
        if 5e5<i["size"]<9e6 and i["url"].lower().endswith((".ogg",".flac",".wav",".oga",".mp3")):
            k=len(out);out.append((p["title"],lic))
            if k<4:open(f"banco/ruido/musica__{k}."+i["url"].split(".")[-1],"wb").write(U.urlopen(U.Request(i["url"],headers=H),timeout=60).read())
    return out[:4]
with F.ThreadPoolExecutor(10) as X:
    for f in[X.submit(ears,p) for p in("p002","p003","p010","p014")]+[X.submit(slr,*a) for a in(("female","co",72),("male","co",72),("male","cl",71))]+[X.submit(esc),X.submit(musica)]:
        try:print(f.result(80))
        except Exception as e:print("FALLO",repr(e)[:200])
