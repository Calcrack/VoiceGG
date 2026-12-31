import numpy as np,soundfile as sf,glob,pickle
from scipy.signal import resample_poly,butter,sosfilt,fftconvolve
SR=48000;r=np.random.default_rng(29)
def load(p):
    x,sr=sf.read(p,dtype="float32");x=x if x.ndim==1 else x.mean(1);return x if sr==SR else resample_poly(x,SR//np.gcd(SR,sr),sr//np.gcd(SR,sr)).astype("f4")
rms=lambda x:float(np.sqrt(np.mean(x**2)+1e-12))
def act(x):
    e=np.array([rms(x[i:i+960]) for i in range(0,len(x)-960,960)]);return float(np.sqrt(np.mean(e[e>e.max()*.1]**2)))
def corta(x,s=6.5):
    a=np.abs(x);i=int(np.argmax(a>a.max()*.05));i=max(0,i-14400);return x[i:i+int(s*SR)]
bp=lambda lo,hi,x:sosfilt(butter(2,[lo,hi],"band",fs=SR,output="sos"),x)
def ventilador(n):
    t=np.arange(n)/SR;w=r.standard_normal(n);y=bp(60,1200,w)+.25*bp(1200,7000,w)+.15*sum(np.sin(2*np.pi*f*t)/k for k,f in enumerate((120,240,360),1));return y*(1+.05*np.sin(2*np.pi*.7*t))
def musica(n):
    t=np.arange(n)/SR;y=np.zeros(n);b=.5
    for k in range(int(n/SR/b)+1):
        ch=[(220,262,330),(175,220,262),(131,330,392),(196,247,294)][k//4%4];i=int(k*b*SR);m=min(n-i,int(b*SR*1.5))
        if m<=0:break
        u=np.arange(m)/SR
        for f in ch:y[i:i+m]+=sum(np.sin(2*np.pi*f*h*u)/h for h in(1,2,3,4,6))*np.exp(-u*3)*.3
        y[i:i+m]+=np.sin(2*np.pi*(50*u-8*np.exp(-u*30)))*np.exp(-u*9)*1.2
        if k%2:y[i:i+m]+=r.standard_normal(m)*np.exp(-u*18)*.5
        for q in(0,.25):
            j=i+int(q*SR);l=min(n-j,4000)
            if l>0:y[j:j+l]+=np.diff(r.standard_normal(l+1))*np.exp(-np.arange(l)/600)*.15
    return y
def sala(x,t60,drr):
    n=int(t60*SR);h=r.standard_normal(n)*10**(-3*np.arange(n)/n);h[:240]=0;h/=np.sqrt((h**2).sum());h*=10**(-drr/20);h[0]=1;return fftconvolve(x,h)[:len(x)].astype("f4")
def ruido(c):
    f=sorted(glob.glob(f"banco/ruido/{c}__*"));return [load(p) for p in f]
O=[]
def add(k,v,n=None,snr=None,ref=None,n_abs=None):
    m=v.copy()
    if n is not None:
        n=np.resize(n,len(v)).astype("f4");g=(n_abs/rms(n)) if n_abs else act(v)/rms(n)*10**(-snr/20);m=v+n*g
    p=max(1,np.abs(m).max()/.97);O.append((k,(v/p).astype("f4"),(m/p).astype("f4")))
T=ruido("keyboard_typing");N=10**(-26/20)
for s,p in enumerate(("p002","p003","p010","p014")):
    L=lambda w:load(f"banco/voz/en_{p}_{w}.wav");g=N/act(corta(L("rainbow_06_regular")))
    for k,w in(("grave","rainbow_03_lowpitch"),("aguda","rainbow_02_highpitch"),("canta","melodic"),("susurro","rainbow_01_whisper"),("grito","rainbow_04_loud"),("risa","nonverbal_laughter"),("expresiva","emo_amusement_sentences"),("enfado","emo_anger_sentences"),("rapida","rainbow_05_fast")):
        add(k,corta(L(w))*g,T[s%3],n_abs=N*10**(-12/20))
V=[]
for p in sorted(glob.glob("banco/voz/es_*_0.wav")):
    x=corta(load(p));V.append(x*N/act(x))
V=V[:9:1];V=[V[i] for i in(0,1,3,4,6,7)];otras=[corta(load(p)) for p in sorted(glob.glob("banco/voz/es_*_1.wav"))]
esc=lambda c,i:ruido(c)[i%3]
for i,v in enumerate(V):
    n=len(v);o=lambda j:np.resize(otras[(i+j)%len(otras)],n)/act(otras[(i+j)%len(otras)])
    add("teclado",v,esc("keyboard_typing",i),5);add("raton",v,esc("mouse_click",i),5);add("ventilador",v,ventilador(n),8)
    add("lavadora",v,esc("washing_machine",i),5);add("musica",v,musica(n),8);add("tele",v,o(3)+.5*musica(n)/rms(musica(n)),10);add("personas",v,o(2)+o(4)+o(5),8)
    add("repentino",v,np.concatenate([np.zeros(48000*2),esc("door_wood_knock",i)[:72000],esc(("glass_breaking","clapping")[i%2],i)[:96000],np.zeros(48000)]),0)
    add("eco",sala(v,.5,3));add("lejos",sala(v,.4,0)*.25,ventilador(n),8);add("bajito",v*10**(-22/20),esc("keyboard_typing",i),12);add("limpia",v)
pickle.dump(O,open("escenas.pkl","wb"));print(len(O),"escenas",sum(len(v) for _,v,_ in O)/SR/60,"min")
