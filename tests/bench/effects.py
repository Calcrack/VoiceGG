import numpy as np,subprocess,pickle,sys,os
from scipy.signal import butter,sosfilt,freqz,lfilter
X="../../target/release/examples/audit.exe";SR=48000
def run(x,low=0,c=0,b=0,cl=0,v=0):
    x.astype("f4").tofile("d.i");e=subprocess.run([X,*map(str,(low,c,b,cl,v)),"d.i","d.o"],check=True,capture_output=True,text=True).stderr;return np.fromfile("d.o","f4"),e.strip()
t=np.arange(SR*2)/SR;tone=lambda f,db:np.sin(2*np.pi*f*t)*10**(db/20)
pk=lambda y:20*np.log10(np.abs(y[SR:]).max()+1e-9)
print("curva compresor, pico entrada->salida dB (500 Hz)");L=[-60,-50,-40,-30,-20,-10,-3]
for c in(1,2,3):print(c,[round(pk(run(tone(500,d),c=c)[0]),1) for d in L])
def thd(y,f):
    s=np.abs(np.fft.rfft(y[SR:]*np.hanning(SR)));k=lambda h:s[int(f*h)-2:int(f*h)+3].max();return 100*np.sqrt(sum(k(h)**2 for h in range(2,12)))/k(1)
print("distorsion %: comp3 a 100/200 Hz -12dB:",[round(thd(run(tone(f,-12),c=3)[0],f),2) for f in(100,200)]," limitador vol+12 a -6dB, 100/200/1000 Hz:",[round(thd(run(tone(f,-6),v=12)[0],f),2) for f in(100,200,1000)])
x=np.concatenate([tone(500,-40)[:SR//2],tone(500,-10)[:SR//2],tone(500,-40)[:SR]]);y=run(x,c=3)[0]
env=lambda z:np.array([np.abs(z[i:i+96]).max() for i in range(0,len(z)-96,96)]);g=20*np.log10(env(y)/env(x))
a=g[250:500];fin=np.median(a[-50:]);print("ataque: sobrepaso inicial %.1f dB; hasta 1 dB del final %d ms"%(a[:3].max()-fin,2*int(np.argmax(np.abs(a-fin)<1))));r=g[500:];fr=np.median(r[-50:]);print("liberacion hasta 1 dB: %d ms"%(2*int(np.argmax(np.abs(r-fr)<1))))
E=[v for k,v,_ in pickle.load(open("escenas.pkl","rb")) if k=="limpia"]
def act(x):
    e=np.array([np.sqrt(np.mean(x[i:i+960]**2)) for i in range(0,len(x)-960,960)]);on=e>e.max()*.1;return 10*np.log10(np.mean(e[on]**2)),10*np.log10(np.mean(np.sort(e)[:len(e)//10]**2)+1e-12)
def fila(n,**k):
    r=[]
    for v in E:
        y,_=run(v,**k);A,B=act(y);a0,b0=act(v);s=sosfilt(butter(4,[5000,9000],"band",fs=SR,output="sos"),y);s0=sosfilt(butter(4,[5000,9000],"band",fs=SR,output="sos"),v);r.append([A-a0,B-b0,(20*np.log10(np.abs(y).max())-A)-(20*np.log10(np.abs(v).max())-a0),np.quantile(np.abs(s),.999)/np.quantile(np.abs(s0),.999)/10**((A-a0)/20)])
    r=np.mean(r,0);print("%-24s voz %+.1f dB  pausas %+.1f dB  pico-medio %+.1f dB  eses x%.2f"%(n,*r))
for n,k in(("comp suave",dict(c=1)),("comp medio",dict(c=2)),("comp fuerte",dict(c=3)),("claridad +6",dict(cl=6)),("cuerpo +6",dict(b=6)),("fuerte + claridad 6",dict(c=3,cl=6)),("corte graves",dict(low=1))):fila(n,**k)
print("coste",run(np.resize(E[0],SR*60),1,3,6,6,6)[1])
os.environ["SS"]="1"
for n,k in(("de-esser",{}),("suave + de-esser",dict(c=1)),("medio + de-esser",dict(c=2)),("fuerte + de-esser",dict(c=3)),("fuerte+pres 4+de-esser",dict(c=3,cl=4))):fila(n,**k)
