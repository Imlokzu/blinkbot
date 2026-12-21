"""Blink • Assistant and system. Only writes to a new headless SSD output."""
from pathlib import Path
import os,sys,math,json,shutil,hashlib
from PIL import Image,ImageFont,ImageDraw,ImageOps
D=Path(__file__).resolve().parent; A=D/'assets'
assert D.is_dir()
os.environ.update(FC_HEADLESS=str(D),TMPDIR='/Volumes/Builds/tmp',PYTHONDONTWRITEBYTECODE='1',XDG_CACHE_HOME=str(D/'.cache'))
sys.path[:0]=['/Volumes/Builds/tmp/fc',str(D)]
import kit,svgelements,xml.etree.ElementTree as ET
kit.FONT='Onest'
from kit import R,E,BOX,I,V,GRAD,IMG,SCREEN,G
W='#FFFFFF'; M='#FFFFFFA6'; S='#FFFFFFCC'; SP='#FFFFFF99'; B='#000000'; L='#BFDDF8'
FONT='/Users/hhh/Library/Fonts/Onest-Variable.ttf'
from functools import lru_cache
@lru_cache(None)
def font(size,weight):
 f=ImageFont.truetype(FONT,size); f.set_variation_by_axes([weight]);return f
fonts={a:font(100,a) for a in (400,500,600,700)}
def T(s,x,y,size,weight=500,color=W,w=None,align='left',ls=None,name=None):
 ls=(-.03*size if size>=95 else -.022*size if size>=40 else -.01*size) if ls==None else ls
 tw=fonts[weight].getlength(s)*size/100+ls*(len(s)-1)
 if w is None:w=math.ceil(tw)+12
 assert size>=18 and tw<=w-2, (s,size,tw,w)
 return kit.T(s,x,y,size,weight,color,width=w,align=align,ls=ls,lh=round(size*1.24),name=name or s)
def C(s,cy,size,weight=500,color=W,x=640,w=1180,name=None):
 return T(s,x-w/2,cy-size*.62,size,weight,color,w,'center',name=name)
def numeral(s,cx,cy,size,w,top='#FFFFFFF7',name='Clock'):
 n=C(s,cy,size,500,W,cx,w,name);p=n['props'];p.pop('fill');p['fills']=[dict(type='linearGradient',**{'from':[.5,0],'to':[.5,1]},stops=[dict(position=a,color=b)for a,b in [(.15,top),(.65,'#FFFFFFB8'),(1,'#FFFFFF19')]])];return n
def pic(name,x=0,y=0,w=1280,h=720,r=0,opacity=1,blur=0):
 n=IMG(str(A/(name+'.jpg')),x,y,w,h,r,name.replace('_',' ').title(),opacity)
 if blur:n['props']['effects']=[dict(type='layerBlur',radius=blur)]
 return n
def fade(y,h,stops,name='Blackout'):
 return GRAD(0,y,1280,h,[dict(position=t,color='#000000'+a) for t,a in stops],(.5,0),(.5,1),name=name)
def light(cx,cy,w,h,c,b):
 return E(cx-w/2,cy-h/2,w,h,c,'Soft ambient light',effects=[dict(type='layerBlur',radius=b)])
def face(cx,cy,state='idle',u=1,col=W,halo=False):
 dims={'idle':(22,48,22),'listening':(26,60,26),'thinking':(20,40,22),'speaking':(24,34,22),'asleep':(26,6,22),'confused':(22,48,22),'mic muted':(18,18,22),'happy':(27,16,20)}
 w,h,g=[v*u for v in dims[state]];kids=[]
 if state=='thinking':cx+=8*u;cy-=10*u
 for i in range(2):
  x=cx-w-g/2 if not i else cx+g/2
  hh=28*u if state=='confused' and i else h
  y=cy-hh/2
  if state=='happy':
   kids.append(V(f'M0 {hh*.85} Q{w/2} {-hh*.85} {w} {hh*.85}',x,y,stroke=col,weight=8*u,name='Happy eye'));continue
  if halo:kids.append(R(x,y,w,hh,'#FFFFFF40',w/2,'Voice response',effects=[dict(type='layerBlur',radius=max(12,8*u))]))
  kids.append(R(x,y,w,hh,col,min(w,hh)/2,'Left eye' if not i else 'Right eye'))
 if state=='mic muted':kids.extend([I('mic',cx+39*u,cy-39*u,28),V('M0 0 L26 26',cx+39*u,cy-39*u,stroke=W,weight=3,name='Mic disabled')])
 return kids
def ice():
 return [pic('icy',-100,-100,1480,920,opacity=.68),fade(0,720,[(0,'64'),(.18,'90'),(.30,'C0'),(.76,'C5'),(1,'FA')])]
def home(banner=False):
 return [*ice(),BOX(564,75,152,96,'Touch • Talk to Blink',face(76,48)),lit_numeral('19:42',640,352,328,1190,'#CDEAFF'),C('Saturday, 12 December',576,36,500,S)]
def night():
 return [*face(640,128,'asleep',2.15,'#828282'),C('02:47',350,304,500,'#7B7B7B',w=1152,name='Night clock'),I('alarm',553,553,32,'#7B7B7B',1.8),T('07:00',601,547,36,500,'#7B7B7B',154)]
def arc(cx,cy,r,p):
 a=2*math.pi*p
 return [E(cx-r-6,cy-r-6,2*r+12,2*r+12,'none','Time elapsed',stroke='#35312C',strokeWeight=12),V(f'M{r} 0 A{r} {r} 0 {int(p>.5)} 1 {r+math.sin(a)*r:.2f} {r-math.cos(a)*r:.2f}',cx-r,cy-r,stroke='#FFBE69',weight=12,name='Time remaining')]
def shot(d,node,i,key,out):
 fid=d.build(node,(i%3)*1400,(i//3)*840);p=out/(key+'.png');assert d.shot([fid],str(p),scale=1)
 im=Image.open(p);assert im.size==(1280,720),im.size
 print('Rendered',p.name,flush=True)
 return fid
def trees(n):
 yield n
 for child in n.get('children',[]):yield from trees(child)

DIM='#FFFFFFA6'; G5='#5EE39A'

def btn(label,cx,cy,w=None,icon=None,color=W):
    tw=fonts[600].getlength(label)*.34; w=w or max(180,math.ceil(tw)+72+(48 if icon else 0))
    kids=[]
    if icon: kids=[I(icon,(w-tw-48)/2,32,32,color),T(label,(w-tw-48)/2+48,27,34,600,color)]
    else: kids=[C(label,48,34,600,color,w/2,w-8)]
    return BOX(cx-w/2,cy-48,w,96,'Touch • '+label,kids)
def pill(label,cx,cy,w=None):
    tw=fonts[700].getlength(label)*.28; w=w or math.ceil(tw)+108
    return BOX(cx-w/2,cy-48,w,96,'Touch • '+label,[R(0,12,w,72,W,36,'Primary pill'),C(label,48,28,700,B,w/2,w-8)])
def glyph(kind,cx,cy,s=44,w=128,weight=2.4):
    return BOX(cx-w/2,cy-48,w,96,'Touch • '+kind,[I(kind,w/2-s/2,48-s/2,s,W,weight)])
def avatar(n,x,y,s): return pic(n,x,y,s,s,s/2)
def shade(x,y,w,h,stops,name='Shade',frm=(.5,0),to=(.5,1)):
    return GRAD(x,y,w,h,[dict(position=t,color='#000000'+a) for t,a in stops],frm,to,name=name)
def item(big,small,x,y,on=True,w=500,size=53):
    return BOX(x,y,w,124,'Touch • '+big,[T(big,0,6,size,600,W if on else DIM,w),T(small,2,76,30,500,M if on else DIM,w)])


def veil(end=.48,amount='C4'):
    return shade(0,0,1280,720,[(0,amount),(end,amount),(min(1,end+.21),'00')],'Reading shade',(0,.5),(1,.5))
def grad(x,y,w,h,colors,name,across=False,r=0):
    return GRAD(x,y,w,h,[dict(position=t,color=c) for t,c in colors],(0,.5) if across else (.5,0),(1,.5) if across else (.5,1),r,name)
def wall(w,h,amount,neutral=False,n=25):
    """The original volume optic. Keep each rib and the level edge individually editable."""
    lit=round(n*amount)
    assert abs(lit/n-amount)<1e-8 and lit>1
    step=w/n; edge=w*amount
    k=[]
    for i in range(n):
        x=i*step
        if i<lit:
            z=i/(lit-1)
            def tint(scale):
                c=(255,255,255) if neutral else (255,156+z*38,66+z*55)
                return '#%02X%02X%02X'%tuple(int(v*scale) for v in c)
            k.append(grad(x,0,step+.05,h,[(0,tint(.19)),(.35,tint(.35+.19*z)),(.93,tint(.68+.32*z)),(1,tint(.99))],'Flute • lit %02d'%(i+1),True))
        else:
            k.append(grad(x,0,step+.05,h,[(0,'#000000'),(1,'#181818')],'Flute • remaining',True))
    return [*k,shade(0,0,w,h,[(0,'F9'),(.22,'96'),(.50,'00'),(.78,'96'),(1,'F9')],'Blackout'),
            shade(0,0,edge,h,[(0,'AE'),(1,'00')],'Level falloff',(0,.5),(1,.5)),
            R(edge-4,h*100/720,4,h*520/720,W if neutral else '#FFF5D9',2,'Current level',effects=[dict(type='layerBlur',radius=3)]),
            shade(0,0,w,h,[(0,'FF'),(.33,'00'),(.68,'00'),(1,'FF')],'Blackout')]
def volume():
    return [*wall(1280,720,.64),I('volume',995,214,72,W),C('64%',377,161,500,W,1031,404),
            BOX(0,0,1280,720,'Swipe • Change volume')]
def backlight(name,cx,cy,spread,rise,peak,colour=(1,.945,.86),side=0):
    """Dither a feathered low source. Rapid falloff below the emitter keeps the base black."""
    import numpy as np
    x,y=grid(cx,cy)
    def source(x,y,s,r):
        width=s*(1+np.clip(-y/r,0,2)*.24)
        broad=np.exp(-(x/width)**2-(y/np.where(y<0,r,.5*r))**2)
        rim=np.exp(-(x/(s*.73))**2-(y/(.24*r))**2)
        return (.64*broad+.36*rim)
    lightmap=source(x,y,spread,rise)
    if side:
        lightmap+=side*(source(x-398,y,146,rise)+source(x+398,y,146,rise))
    v=lightmap*peak
    v+=np.random.default_rng(16).normal(0,1.05,v.shape)*np.minimum(v/6,1)
    path=A/(name+'.png')
    Image.fromarray((v[:,:,None]*np.array(colour)).clip(0,255).astype('uint8')).save(path)
    return IMG(str(path),0,0,1280,720,name=name)
def turn(cx,cy,size):
    from xml.etree import ElementTree
    root=ElementTree.parse(A/'turn-kiln.svg').getroot()
    path=root[0].attrib
    scale=size/96
    # FigCraft scales the path about its ink bounds, retaining the native 8,15 origin.
    return V(path['d'],cx-size/2+8*(scale-1),cy-size/2+15*(scale-1),80*scale,66*scale,
             stroke='none',weight=0,fill=path['fill'],name='Turn • Kiln')
def start():
    return [backlight('Boot light',640,438,248,153,119,(1,.78,.62)),turn(640,360,192)]
def lit_numeral(*args,**kwargs):
    n=numeral(*args,**kwargs)
    n['props']['fills'][0]['stops'][1].update(position=.73,color='#FFFFFFCA')
    return n
def update():
    k=[turn(534,80,65),T('Updating',591,52,44,600)]
    for x in (454,702):
        h,w,y=300,124,170
        f=h*.58
        k.extend([
          BOX(x,y,w,h,'Blink eye • 42 percent',[
           R(0,0,w,f,'#1C1C1C',name='Waiting'),
           R(0,f,w,h-f,W,name='Installed'),
           R(0,f,w,3,W,name='Waterline')],r=62,clip=True)])
    return k+[C('42%',553,84,500),C('About 3 minutes left. Keep me plugged in.',643,34,500,S)]
def alarms():
    time=numeral('07:00',397,270,258,706,'#FFFFFF','Next alarm')
    time['props']['fills'][0]['stops'][1].update(position=.72,color='#FFFFFFC5')
    return [pic('g_dawn'),shade(0,0,1280,720,[(0,'00'),(.5,'00'),(.68,'CF'),(1,'F7')],'Agenda shade',(0,.5),(1,.5)),
        fade(0,450,[(0,'62'),(.74,'7C'),(.89,'00'),(1,'00')]),
        T('Alarms',64,46,46,700),time,
        T('Tomorrow',64,498,52,600),T('Rings in 11 h 18 min',65,569,34,500,S),
        item('08:30','Weekdays',872,134,w=344,size=61),item('10:00','Saturdays, off',872,313,False,w=344,size=61),
        btn('New alarm',999,562,270,'plus')]
def set_alarm():
    k=[pic('g_hour'),fade(0,720,[(0,'71'),(.7,'A8'),(.88,'37'),(1,'68')])]
    for cx,vals in ((238,['05','06','07','08','09']),(600,['50','55','00','05','10'])):
        for i,value in enumerate(vals):
            dist=abs(i-2)
            if not dist:k.append(numeral(value,cx,351,231,336,name='Selected'));continue
            n=C(value,[54,156,0,543,645][i],70 if dist==2 else 105,500,'#FFFFFF58' if dist==2 else '#FFFFFFAD',cx,300)
            n['props']['effects']=[dict(type='layerBlur',radius=6 if dist==2 else 1.5)]
            k.append(n)
        k.append(BOX(cx-163,16,326,650,'Swipe • '+('Hours' if cx==238 else 'Minutes')))
    return [*k,C(':',327,178,500,S,419,84),T('Tomorrow',884,169,50,700),T('In 11 h 18 min',885,242,35,500,S),
            pill('Save',1000,373,232),btn('Cancel',1000,490,232)]
def segment(cx,cy,a,start,end,color,width,name):
    x,y=math.sin(math.radians(a)),-math.cos(math.radians(a))
    return V(f'M{x*start:.2f} {y*start:.2f} L{x*end:.2f} {y*end:.2f}',cx,cy,stroke=color,weight=width,name=name)
def set_timer():
    cx,cy,r=275,360,411
    k=[E(cx-390,cy-390,780,780,'none','Dial',stroke='#FFFFFF1E',strokeWeight=2)]
    for i in range(120):
        a=3*i;q=i%10==0;active=i<=20
        k.append(segment(cx,cy,a,r-(65 if q else (40 if i%2==0 else 26)),r,'#FFB459' if active else (S if q else '#FFFFFF55'),7 if q else 3,'Minute scale'))
    a=math.radians(60)
    k+=[E(cx+r*math.sin(a)-15,cy-r*math.cos(a)-15,30,30,'#FFF5D4','Ten minutes'),
        lit_numeral('10',cx,313,308,448,name='Minutes'),C('minutes',487,42,500,S,cx,360),BOX(0,0,720,720,'Swipe • Set minutes')]
    for i,n in enumerate([5,10,20]):
        k.append(BOX(828,113+115*i,380,100,('Current • ' if i==1 else 'Touch • ')+str(n)+' minutes',[T(f'{n} minutes',0,17,54 if i==1 else 47,700 if i==1 else 500,W if i==1 else M)]))
    return k+[pill('Start',942,552,228)]
def stopwatch():
    cx=640;cy=360
    k=[]
    for i in range(120):
        q=i%10==0
        delta=(29.2-i)%120
        t=max(0,1-delta/36)
        ink=('#%02X%02X%02X'%((int(89+166*t),)*3)) if t else (S if q else '#FFFFFF46')
        k.append(segment(cx,cy,3*i,288 if q else 307,325,ink,7 if q else 3,'Seconds'))
    k+=[segment(cx,cy,87.6,277,339,W,6,'Sweep hand'),
        E(957,338,16,16,W,'Sweep tip'),lit_numeral('02:14.6',640,343,148,540,name='Elapsed')]
    for i,(a,b) in enumerate([('Lap 2','1:08.2'),('Lap 1','1:06.4')]):
        x=169 if i else 1111
        k+=[C(a,320,31,500,M,x,208),C(b,384,54,600,W,x,208)]
    return k+[btn('Lap',556,506,139),glyph('pause',724,506,46,139,4)]
def muted():
    coral='#FF9D8F'
    return [R(350,136,135,135,coral,67.5,'Left eye'),R(572,136,135,135,coral,67.5,'Right eye'),
        I('mic',772,124,158,coral,1.9),V('M0 0 L132 132',784,137,stroke=B,weight=38,name='Slash clearance'),
        V('M0 0 L132 132',784,137,stroke=coral,weight=13,name='Microphone disabled'),
        C('Microphone off',399,116,600),C('Press the top button so I can hear you.',531,46,500,S)]
def reply():
    return [pic('lea_evening'),veil(.49,'CB'),T('Lea',64,63,32,600,S),
        T('See you at half past eight?',64,109,39,500),
        T('Perfect, I’ll leave',64,240,94,600),T('at eight.',64,346,94,600),
        pill('Send',166,602,204),btn('Say it again',441,602,302,'mic')]
def photo():
    return [pic('dock'),shade(0,410,1280,310,[(0,'00'),(.65,'D0'),(1,'EB')],'Clock shade'),
        T('19:42',64,538,99,500)]
def picture():
    return [pic('fox_final'),shade(0,0,1280,720,[(0,'00'),(.55,'00'),(.81,'C2'),(1,'E0')],'Choice shade',(.65,0),(.30,1)),
        pill('Save',166,616,204),btn('Try another',432,616,284)]
def field(name,values,colors):
    import numpy as np
    # Linear light profiles with a small deterministic dither for the dark gradients.
    ramp=np.linspace(0,1,len(colors))
    data=np.stack([np.interp(values,ramp,c) for c in zip(*colors)],axis=2)
    data+=np.random.default_rng(42).normal(0,.68,(*values.shape,1))*np.clip(100*values,0,1)[:,:,None]
    path=A/(name+'.png')
    Image.fromarray(np.uint8(data.clip(0,255))).save(path)
    return IMG(str(path),0,0,1280,720,name=name.title())
def grid(cx,cy):
    import numpy as np
    y,x=np.ogrid[:720,:1280]
    return (x-cx).astype('f'),(y-cy).astype('f')
def calc():
    width=1152; part=width*.18
    k=[C('18% of 240',90,50,500,S),lit_numeral('43.2',640,276,320,1014,name='Result')]
    # One continuous measure. Keep the two fills flush at the exact fraction.
    k.extend([BOX(64,457,width,56,'Whole • 240',[
        R(0,0,width,56,'#242424',name='Remainder'),
        R(0,0,part,56,W,name='18 percent • 43.2')],
        clip=True,r=28),C('240 − 43.2 = 196.8',614,38,500,S)])
    return k
def keyboard():
    k=[I('wifi',64,54,44,W),T('Studio',126,48,45,700)]
    for i in range(7):k.append(E(66+i*39,175,21,21,W,'Masked character'))
    k.extend([T('e',339,143,64,500),R(386,153,4,64,W,2,'Caret')])
    def key(x,y,w,s,icon=None,main=False):
        pressed=s=='e'
        fill=W if main else ('#5A5C60' if pressed else '#1B1C1F')
        inset=2 if pressed else 0
        kids=[R(inset,inset,w-2*inset,96-2*inset,fill,18,'Pressed key' if pressed else 'Key')]
        kids+=[I(icon,w/2-20,28,40,W,2)] if icon else [C(s,48,30 if len(s)>1 else 40,700 if main else 500,B if main else W,w/2,w-4)]
        return BOX(x,y,w,96,'Touch • '+s,kids)
    for i,row in enumerate(('qwertyuiop','asdfghjkl','zxcvbnm')):
        x=64+58*(10-len(row))
        for j,ch in enumerate(row):k.append(key(x+116*j,264+106*i,108,ch))
    return k+[key(64,476,166,'Shift','chevron_up'),key(1050,476,166,'Delete','backspace'),
        key(64,582,166,'123'),key(238,582,754,'space'),key(1000,582,216,'Join',main=True)]
def ux2():
    k=[BOX(0,0,1280,720,'Set alarm',set_alarm()),R(0,0,1280,720,'#00000038',name='UX shade')]
    for x,y,w,h,s in [(75,16,326,650,'Hours'),(437,16,326,650,'Minutes'),(884,325,232,96,'Save'),(884,442,232,96,'Cancel')]:
        k.append(R(x,y,w,h,'#5EE39A1F',14,'Hit area • '+s,stroke=G5,strokeWeight=2,strokeAlign='inside'))
        t=f'{w} × {h} px · {w/11.56:.1f} × {h/11.56:.1f} mm'
        if h>100:k.append(C(t,691,20,600,G5,x+w/2,360))
        else:
            width=232 if s=='Save' else 120
            k.append(R(1000-width/2,y+(12 if s=='Save' else 24),width,72 if s=='Save' else 48,'none',1,'Visual bounds',stroke=W,strokeWeight=1))
            k.append(C(t,301 if s=='Save' else 571,20,600,G5,1000,376))
    return k

def missed():
    return [
        *face(640,212,'confused',4.2),
        C('I didn’t catch that.',419,87,600),pill('Say it again',640,570)]
def hot():
    # An almost closed gaze. Both lids have dropped to the same point.
    k=[]
    for x in (387,692):
        k.append(BOX(x,79,201,246,'Resting eye',[
            R(0,0,201,246,'#311F15',name='Lowered lid'),
            R(0,156,201,90,'#FFAA66',name='Warm eye')],r=102,clip=True))
    return [*k,C('I’m too warm.',434,109,600),C('I’ll slow down for a few minutes to cool off.',564,44,500,S)]
def done():
    cx,cy,r=910,356,258
    return [
            E(cx-r-6,cy-r-6,2*r+12,2*r+12,'none','Timer • complete',stroke='#FFBE69',strokeWeight=12),
            E(cx-12,cy-r-12,24,24,'#FFF9DF','Both ends meet'),
            *face(cx,cy,'happy',4.15,'#FFF4DC'),T('Pasta is',64,139,116,600),T('ready.',64,257,116,600),
            pill('Stop',166,514,204),btn('+1 min',393,514,196)]
def calendar():
    k=[
        T('Today',64,52,46,700),btn('Tomorrow',1084,81,264,'calendar'),
        T('Dinner with Lea',64,206,77,600),
        lit_numeral('20:30',953,251,179,530,'#FFE5B9','Dinner')]
    # One cut of light per minute. All 48 cuts fit between the two times.
    for i in range(48):
        u=i/47; h=24+143*u**3
        c='#%02X%02X%02X'%(int(99+156*u),int(69+147*u),int(35+112*u))
        k.append(R(65+i*23.9,459-h/2,7,h,c,3.5,'Minute • '+str(i+1)))
    return k+[T('19:42 now',64,554,36,500,S),T('In 48 minutes',903,554,36,600,'#FFDCAC',313,'right')]
def tomorrow():
    xs=[218,546,1062]
    k=[
       T('Tomorrow',64,52,46,700),btn('Today',1114,81,204,'calendar'),
       R(0,362,1280,6,'#A9CFE4A8',name='Daylight')]
    for cx,time,title,w in zip(xs,['09:00','12:30','18:00'],['Return the books','Lunch with Mum','Swimming'],[300,350,300]):
        k.append(BOX(cx-w/2,173,w,360,'Touch • '+title,[
            C(time,79,89,500,W,w/2,w),E(w/2-19,173,38,38,W,'Event'),
            C(title,294,34,600,W,w/2,w)]))
    return k
def reminder():
    return [
        T('Reminder',64,52,46,700),T('Pick up the parcel',64,162,100,600),
        T('The post office closes at 18:00.',66,296,40,500,S),
        R(64,401,1152,8,'#2C251E',4,'Three hours'),
        R(64,399,768,12,'#FFBF71',6,'Two hours left'),
        E(819,392,26,26,'#FFF0D0','Now'),*face(1079,226,'thinking',3.1),
        pill('Done',166,565,204),btn('In an hour',408,565,238),T('2 hours left',959,537,45,500,'#FFD9A2',257,'right')]
def focus(seconds=1458):
    f=seconds/1500;half=544*f
    return [
        C('Focus',89,46,700),
        *[E(589+30*i,148,12,12,W if i<2 else '#FFFFFF55','Session') for i in range(4)],
        lit_numeral(f'{seconds//60:02}:{seconds%60:02}',640,317,292,1092,name='Time left'),
        R(96,464,1088,18,'#333333',9,'Full session'),
        R(640-half,464,half*2,18,W,9,'Remaining time'),glyph('pause',558,606,50,128,4),btn('End',728,606,146)]
def breathe():
    import numpy as np
    # Matte ceramic, broad diffuse key, reflected table light and contact shadow.
    x,y=grid(640,285);x=x/218;y=y/218
    r=np.hypot(x,y); z=np.sqrt(np.clip(1-r*r,0,1))
    incidence=-.48*x-.71*y+.52*z
    diffuse=np.clip((incidence+.38)/1.38,0,1)
    stone=.14+.81*diffuse**.79+.08*z+.065*y**4
    stone+=np.random.default_rng(216).normal(0,.008,stone.shape)
    base=.25*np.exp(-(x/1.26)**2-((y-1.01)/.112)**2)
    base*=1-.99*np.exp(-(x/.76)**2-((y-1)/.077)**2)
    cover=np.clip((1.006-r)*87,0,1)
    v=base+cover*(stone-base)
    orb=field('Porcelain',v,[(0,0,0),(47,45,42),(105,102,94),(179,174,161),(224,220,207),(255,254,248)])
    return [orb,*face(625,266,'asleep',2.45,'#282622'),C('Breathe in',615,59,600)]
def translate():
    return [
        T('EN',64,85,36,600,M,86,'center'),T('Where is the station?',192,74,53,400,S),
        R(161,193,7,271,'#BEEFFF',4.5,'Active language'),
        T('DE',64,314,36,700,W,86,'center'),
        T('Wo ist der',188,169,135,600),T('Bahnhof?',188,305,135,600),
        btn('Play again',304,607,264,'volume'),btn('Answer in German',662,607,397,'mic')]
def goodnight():
    import numpy as np
    x,y=grid(640,284)
    level=y-.00021*x*x
    v=np.exp(-(x/470)**2)*(.72*np.exp(-(level/122)**2)+.25*np.exp(-(level/19)**2))*np.clip(1-level/2,0,1)
    return [field('Last light',v,[(0,0,0),(17,26,34),(55,78,100),(132,168,200)]),
        *face(640,238,'asleep',3.65,'#DBEDFC'),
        C('Good night.',394,104,600),C('Alarm at 07:00. Messages stay quiet until then.',500,36,500,S),
        btn('Change alarm',640,610,314)]
def empty():
    return [R(708,146,136,338,W,68,'Glance • far'),R(939,131,175,368,W,87.5,'Glance • near'),
        T('Nothing',64,129,124,600),T('found.',64,257,124,600),pill('Try another search',250,539,372)]
def service():
    return [
        R(151,196,110,287,W,55,'Request'),R(367,196,110,287,'#191919',55,'No response',stroke='#393939',strokeWeight=3),
        T('The service',588,159,74,600),T('isn’t responding.',588,245,74,600),pill('Try again',708,454,240)]
def wrong():
    return [
        *[R(cx-35+dx,132,70,136,c,35,'Shake trail') for cx in (541,739) for dx,c in [(-54,'#4B382A'),(54,'#4B382A'),(-29,'#906749'),(29,'#906749')]],
        *[R(cx-35,132,70,136,'#FFF0DD',35,'Shake') for cx in (541,739)],
        C('Wrong Wi-Fi password.',387,84,600),C('Studio',482,40,500,S),pill('Edit password',640,604,316)]
def storage():
    return [*wall(1280,720,60/64,n=32),shade(0,0,906,720,[(0,'DA'),(.62,'AE'),(1,'00')],'Reading shade',(0,.5),(1,.5)),
        T('Storage is',64,137,93,600),T('almost full.',64,238,93,600),T('60 of 64 GB used',66,385,43,500,'#FFDCAC'),
        pill('Manage storage',236,539,344)]
CLOCKS=('Flip','Sunset','Columns','Analog','Giant','Orbit','Eyes','Words')
def clock_art(kind,w,h):
    cx=w/2;cy=h/2
    k=[]
    if kind=='Sunset':
        k=[grad(0,0,w,h,[(0,'#090605'),(.31,'#1C0D09'),(.57,'#6F2C13'),(.73,'#ED7C34'),(.737,'#36190D'),(1,'#0E0907')],'Last light'),
           BOX(0,0,w,h*.734,'Solar disc',[E(cx-h*.153,h*.597,h*.306,h*.306,'#FFE3A5','Sun')],clip=True),
           C('19:42',h*.332,h*.448,500,'#FFEDCD',cx,w)]
        for i in range(7):
            a=h*(.12-.014*i)
            k.append(R(cx-a,h*(.751+.023*i),2*a,h*.007,'#FFB15888',2,'Reflection'))
    elif kind=='Columns':
        for i in range(20):
            c=['#18446D','#76CBFF'] if i<14 else ['#09121A','#1D303F']
            k.append(grad(i*w/20,0,w/20+.15,h,[(0,c[0]),(1,c[1])],'Three minutes • '+str(i+1),True))
        k+=[shade(0,0,w,h,[(0,'FF'),(.21,'AB'),(.49,'CB'),(.68,'93'),(.83,'33'),(1,'F7')],'Minute light'),
            C('19:42',cy-.082*h,h*.49,600,W,cx,w)]
    elif kind=='Flip':
        for i,num in enumerate(['19','42']):
            x=cx+(.018 if i else -.768)*h
            k+=[grad(x,.086*h,.75*h,.828*h,[(0,'#414141'),(.495,'#242424'),(.5,'#161616'),(1,'#363636')],'Flap',False,h*.071),
                C(num,cy,.593*h,600,W,x+.375*h,.75*h)]
        k=k[::2]+[R(cx-.77*h,cy-h*.006,1.54*h,.012*h,'#0000009E',name='Hinge')]+k[1::2]
    elif kind=='Analog':
        for i in range(60):
            q=i%5==0
            k.append(segment(cx,cy,6*i,(.365 if q else .422)*h,.444*h,W if q else M,h*(.018 if q else .006),'Index'))
        k.extend([segment(cx,cy,231,-.03*h,.234*h,W,h*.043,'Hour hand'),segment(cx,cy,252,-.03*h,.35*h,W,h*.024,'Minute hand'),
          segment(cx,cy,31,-.095*h,.411*h,'#FFAE59',h*.01,'Second hand'),E(cx-h*.028,cy-h*.028,h*.056,h*.056,'#FFAE59','Pivot')])
    elif kind=='Giant':
        k=[C('19',cy,.98*h,700,W,cx-.255*h,1.1*h),C('42',cy-.179*h,.408*h,600,'#FF9E6C',cx+.52*h,.55*h),
           C('SAT',cy+.20*h,.223*h,600,W,cx+.52*h,.56*h)]
    elif kind=='Orbit':
        k=[E(cx-.441*h,cy-.441*h,.882*h,.882*h,'none','Minute track',stroke='#3D4145',strokeWeight=h*.023),
            V(f'M0 {-.441*h} A{.441*h} {.441*h} 0 1 1 {-.41942*h} {.13628*h}',cx,cy,stroke='#A8DBC7',weight=.023*h,name='42 minutes'),
            E(cx-.465*h,cy+.09*h,.092*h,.092*h,W,'Minute marker'),C('19',cy,.509*h,500,W,cx,h*.75)]
    elif kind=='Eyes':
        k=[*face(cx,.265*h,'idle',.0053*h,'#F9D7A7'),C('19:42',.665*h,h*.421,500,W,cx,w)]
    elif kind=='Words':
        k=[C('seven',.32*h,h*.352,600,W,cx,w),C('forty-two',.68*h,h*.343,600,'#EFB28B',cx,w)]
    return k
def clock(kind,x,y,w,h,mode):
    return BOX(x,y,w,h,mode+' • '+kind,clock_art(kind,w,h),fill='#090909',r=.082*h,clip=True)
def selected(name,cx,bottom,w,h,colour):
    import numpy as np
    x,y=grid(cx,bottom)
    # Crop the light to the selected footprint before the next tile begins.
    q=x/(w*.57)
    spread=np.maximum(0,1-q*q)**2
    height=np.where(y<0,h*.27,min(h*.24,(718-bottom)/2.75))
    v=spread*(.64*np.exp(-(y/height)**2)+.36*np.exp(-(y/(h*.055))**2))
    return field(name,v,[(0,0,0),colour])
def browse(i):
    kind=CLOCKS[i]
    colour=(241,127,54) if i==1 else (101,184,255)
    k=[selected('Selected '+kind,640,493,640,360,colour),C(kind,68,48,600)]
    for j,x in [(-1,-182),(1,1014)]:
        k+=[clock(CLOCKS[i+j],x,187,448,252,'Neighbour'),R(x,187,448,252,'#0000006B',name='Peripheral shade')]
    k += [clock(kind,320,133,640,360,'Selected'),BOX(0,116,1280,405,'Swipe • Choose clock'),
          btn('All clocks',244,616,256),pill('Use clock',640,616,260),btn('Customise',1036,616,256)]
    return k
def gallery(page):
    k=[T('All clocks',64,36,46,700),T(f'{page+1} of 2',1007,42,36,500,S,209,'right')]
    for j in range(4):
        x=64+j%2*592;y=119+(j//2)*281
        kind=CLOCKS[page*4+j];w=560;h=254
        k.append(clock(kind,x,y,w,h,'Touch'))
        if kind=='Columns':
            k.append(R(x,y,w,h,'none',21,'Current',stroke='#BEE5FF',strokeWeight=4,strokeAlign='inside'))
    return k+[E(615+i*34,683,16,16,W if i==page else '#484848','Page') for i in range(2)]
def customise():
    k=[T('Customise',64,48,46,700),clock('Columns',64,153,686,386,'Preview'),T('Colour',829,119,38,600)]
    for i,(name,c) in enumerate(zip(['Blue','Amber','White','Mint','Rose','Lilac'],['#8DCEFF','#FFE0A6','#FAFAF9','#98DFCA','#F8A297','#D0B6EF'])):
        k.append(BOX(818+i%3*137,180+i//3*113,104,104,'Touch • '+name,
            [E(20,20,64,64,c,'Swatch')]+([E(7,7,90,90,'none','Chosen',stroke=W,strokeWeight=3)] if i==0 else [])))
    return k+[T('Style',829,451,38,600),BOX(814,516,176,96,'Touch • Regular',[C('Regular',48,39,400,M,88,176)]),
        BOX(1045,516,148,96,'Touch • Bold',[C('Bold',48,42,700,W,74,148),R(45,88,58,5,'#8DCEFF',2.5,'Chosen')]),C('Columns',617,39,500,S,407,640)]
everyday=[('00-startup','Start-up',start),('01-alarms','Alarms',alarms),('02-set-alarm','Set alarm',set_alarm),('03-set-timer','Set timer',set_timer),('04-stopwatch','Stopwatch',stopwatch),('05-timer-done','Timer finished',done),('06-volume','Volume knob',volume),
('07-mic-off','Microphone off',muted),('08-calendar','Calendar',calendar),('08b-tomorrow','Calendar · Tomorrow',tomorrow),('09-reminder','Reminder',reminder),('10-reply','Reply by voice',reply),('11-photo','Photo frame',photo),('12-picture','Generated picture',picture),
('13a1-sunset','Browse · Sunset',lambda:browse(1)),('13a2-columns','Browse · Columns',lambda:browse(2)),
('13b1-all','All clocks · 1',lambda:gallery(0)),('13b2-all','All clocks · 2',lambda:gallery(1)),('13c-customise','Customise',customise),('14-focus','Focus',focus),('15-breathe','Breathe',breathe),('16-calculation','Calculation',calc),('17-translate','Translate',translate),('18-good-night','Good night',goodnight),
('19-wifi-password','Wi-Fi password',keyboard),('20-update','Update',update),('21-targets','Set alarm · Touch targets',ux2),
('22-missed','Didn’t catch that',missed),('23-empty','Nothing found',empty),('24-service','Service not answering',service),
('25-wrong-password','Wrong Wi-Fi password',wrong),('26-heat','Too hot',hot),('27-storage','Low storage',storage)]


svgs=json.loads((A/'svgs.json').read_text())
def app(key,x,y,size):
 # Original 48-unit project SVGs turned into native gradient, ellipse, path and rectangle layers.
 src=ET.fromstring(svgs[key]);scale=size/48; arr=[]
 stops=[(float(a.get('offset')),a.get('stop-color')) for a in src.iter() if a.tag.endswith('stop')]
 arr.append(grad(0,0,size,size,stops,'App colour',False,size/2))
 for el in list(src)[2:]:
  a=el.attrib; kind=el.tag.split('}')[-1]; g=lambda k:float(a.get(k,0))*scale
  fill=a.get('fill','none').replace('#fff','#FFFFFF') if a.get('fill')=='#fff' else a.get('fill','none')
  stroke=a.get('stroke','none');stroke=W if stroke=='#fff' else stroke
  weight=g('stroke-width')
  if kind=='path':
   p=svgelements.Path(a['d']);p*=svgelements.Matrix.scale(scale);p.reify()
   n=V(p.d(),0,0,stroke=stroke,weight=weight,fill=fill,name='Glyph')
  elif kind=='circle':
   r=g('r');n=E(g('cx')-r,g('cy')-r,2*r,2*r,fill,'Glyph',stroke=stroke,strokeWeight=weight)
  elif kind=='rect':
   n=R(g('x'),g('y'),g('width'),g('height'),fill,g('rx'),'Glyph')
  else:raise ValueError(kind)
  if 'fill-opacity' in a:n['props']['opacity']=float(a['fill-opacity'])
  arr.append(n)
 return BOX(x,y,size,size,'App disc / '+key,arr)

# Shared primitives for the assistant and the installed apps.
AMBER='#FFBB68'
def heading(text):
    return T(text,64,48,46,700)
def pages(which,count=2):
    k=[]; x=640-(26+22*(count-1))/2
    for i in range(count):
        w=26 if which==i else 12
        k.append(R(x,674,w,12,W if which==i else '#555555',6,'Page position'));x+=w+10
    return k
def slider(label,icon,level,cy,pressed=False):
    height=154 if pressed else 132
    track=[R(0,0,1152*level,height,'#FAFAFB',name='Fill • '+label),I(icon,39,(height-60)/2,60,B,2.1),
        T(label,125,height/2-30,47,600,B),T(str(round(100*level))+'%',887,height/2-38,60,600,W,216,'right')]
    return BOX(64,cy-81,1152,162,'Touch • '+label+' drag',[
        BOX(0,81-height/2,1152,height,label+' track',track,fill='#28282B',r=height/2,clip=True)])
def listening():
    return [light(640,244,490,243,'#A9D7FD68',112),*face(640,238,'listening',3.65,halo=True),
        C('When will the rain stop?',446,67,600),btn('Cancel',640,601)]
def thinking():
    return [*face(640,274,'thinking',4.1),C('When will the rain stop?',413,61,500,S),
        C('Checking the forecast',538,37,600),
        *[R(512+i*38,605,28,8,W if i in (2,3,4) else '#343434',4,'Checking') for i in range(7)]]
def spoken():
    return [*face(640,120,'speaking',2),C('In about',231,44,500,S),lit_numeral('20',440,399,309,491,'#C9E6FC','Minutes'),
            T('minutes.',674,356,89,600),C('The rain should stop by 20:00.',611,40,500,S)]
def rich():
    return [pic('c_rain2'),veil(.41,'D5'),fade(0,720,[(0,'00'),(.27,'60'),(.72,'AD'),(1,'DC')]),
        *face(115,120,'speaking',1.45),T('It should clear',64,202,79,600),T('up by 20:00.',64,293,79,600),
        T('Light rain until then.',66,423,38,500,S),pill('Hourly forecast',239,575,350),
        lit_numeral('+8°',952,318,247,511,'#D6EDFF','Temperature'),C('Light rain',485,42,500,W,960,470)]
def quick(pressed=False):
    return [heading('Quick controls'),T('19:42',927,50,42,500,S,171,'right'),*face(1170,78,'idle',.85),
        slider('Volume','volume',.64,222,pressed),slider('Brightness','screen',.42,405),
        BOX(64,527,553,134,'Touch • Wi-Fi',[I('wifi',8,37,48),T('Wi-Fi',82,7,40,600),T('Studio',83,64,33,500,S)]),
        BOX(662,527,554,134,'Touch • Do not disturb',[I('dnd',8,37,48),T('Do not disturb',82,7,40,600),T('Off',83,64,33,500,S)])]
def alarm():
    return [pic('g_hour'),fade(0,720,[(0,'7A'),(.54,'98'),(.83,'C6'),(1,'DF')]),*face(640,122,'happy',2.45),
        lit_numeral('07:00',640,332,305,1136,'#FFE4BA','Alarm ringing'),
        BOX(116,520,584,108,'Swipe • Stop at 82% travel',[R(0,0,584,108,'#252526',54,'Dismiss track'),R(6,6,96,96,W,48,'Drag handle'),
        I('chevron',34,34,40,B,2),C('Slide to stop',54,34,600,W,326,390)]),btn('Snooze 9 min',965,574,376)]
def timer(multi):
    cx=360 if multi else 640;cy=300
    k=[*arc(cx,cy,235,462/600),lit_numeral('07:42',cx,cy-15,137,436,name='Pasta time'),C('Pasta',cy+86,40,500,S,cx,330)]
    for i,kind in enumerate(('pause','+1 min','stop')):
        k.append(BOX(cx-254+i*172,562,164,96,'Touch • '+kind,[C(kind,48,32,600,W,82,160)] if i==1 else [I(kind,58,24,48,W,4 if i==0 else 2.8)]))
    if multi:
        for i,(time,food) in enumerate([('12:15','Garlic bread'),('24:30','Roast tomatoes')]):
            y=123+232*i;k+=[T(time,729,y,98,500,W if not i else S),T(food,734,y+125,39,500,S)]
    return k
def day():
    return [heading('Saturday, 12 December'),*face(1167,78,'idle',1),
        BOX(64,157,510,488,'Current weather',[pic('c_rain2',-180,0,870,490),shade(0,0,510,490,[(0,'11'),(.42,'98'),(1,'F9')]),
            lit_numeral('+8°',255,226,217,482,'#CEE7FF','Current temperature'),C('Rain until 20:00',399,38,500,W,255,488)],r=36,clip=True),
        T('20:30',647,175,45,600,AMBER),T('Dinner with Lea',645,242,62,600),
        T('Tomorrow, 09:00',647,409,40,500,S),T('Return the books',645,474,60,600)]
def message():
    return [pic('lea_evening'),veil(.46,'CF'),T('19:42',64,49,66,500),T('Saturday, 12 December',65,138,33,500,S),
        T('Lea',64,254,36,600,S),T('See you at half',64,308,90,600),T('past eight?',64,403,90,600),
        btn('Reply',151,604,174,'mic')]
def offline():
    return [R(108,192,109,270,'#272727',54,'Offline'),R(308,192,109,270,'#272727',54,'Offline'),
        T('You’re offline',508,146,101,600),T('Alarms, timers and saved',512,305,45,500,S),T('music still work.',512,363,45,500,S),
        pill('Try again',628,518,240),btn('Wi-Fi settings',948,518,317,'wifi')]
def welcome():
    return [*face(640,184,'idle',4.4),C('Hi, I’m Blink.',379,96,600),C('Let’s connect your phone.',473,41,500,S),pill('Get started',640,588),*pages(0,3)]
def pair():
    return [*face(116,160,'idle',1.55),T('Pair your phone',64,242,75,600),T('Scan this code in the Blink app.',67,354,37,500,S),
        pill('Enter code instead',257,515,386),IMG(str(A/'pairing.png'),746,109,470,470,r=34,name='QR • non-live fixture'),*pages(1,3)]
def ready():
    return [*face(640,191,'happy',4.6),C('You’re connected.',352,92,600),C('Try saying “Blink, set a timer for five minutes.”',462,39,500,S),pill('Done',640,583,220),*pages(2,3)]
def faces():
    k=[heading('Face states')]
    for i,mode in enumerate(('idle','listening','thinking','speaking','happy','confused','mic muted','asleep')):
        cx=201+i%4*289;cy=237+i//4*263
        k.extend([*face(cx,cy,mode,2.1,'#939393' if mode=='asleep' else W),C(mode.capitalize(),cy+105,32,500,S,cx,262)])
    return k
def timer_map():
 kids=[BOX(0,-29,1280,720,'Timer • shifted 29 px up for annotations',timer(False)),R(0,0,1280,720,'#00000033',name='UX dim')]
 green='#5EE39A'
 for i,kind in enumerate(('Pause','Add a minute','Stop')):
  cx=640+(i-1)*172
  kids.extend([R(cx-82,533,164,96,'#5EE39A1F',16,'Hit area • '+kind,stroke=green,strokeWeight=2,strokeAlign='inside'),C('164 × 96 px',650,18,600,green,cx,168),C('14.1 × 8.3 mm',675,18,500,green,cx,168)])
  if i!=1:kids.append(R(cx-24,557,48,48,'#00000000',0,'Glyph grid',stroke=W,strokeWeight=1))
 kids.extend([T('Touch targets',64,68,35,700,w=325),T('1 mm = 11.6 px',64,125,24,500,M),T('Hit area',943,72,26,600,green),T('Icon grid · 48 px',943,116,24,500,S)])
 return kids
system_fns=[home,listening,thinking,spoken,rich,quick,alarm,lambda:timer(False),lambda:timer(True),night,day,message,offline,welcome,pair,ready,faces,timer_map]
system_names=['Home','Listening','Thinking','Spoken answer','Rich answer','Quick controls','Alarm ringing','Timer','Multiple timers','Night clock','Day overview','Incoming message','Offline','Welcome','Pair phone','Ready','Face states','Timer · Touch targets']

# Apps and weather
def drawer(page=0,map_view=False):
    items=[[('note','Music'),('play','YouTube'),('clock','Clock'),('bag','Store')],[('checklist','Shopping'),('convert','Converter'),('calc','Calculator'),('gear','Settings')]][page]
    k=[heading('Apps')]; marks=[]
    for i,(icon,name) in enumerate(items):
        cx=207+i*288; size=216 if i==1 else 170
        kids=[app(icon,143-size/2,135-size/2,size),C(name,316,41 if i==1 else 36,600 if i==1 else 500,W if i==1 else S,143,284)]
        if i==1:kids.append(E(26,18,234,234,'none','Focus ring',stroke=W,strokeWeight=4))
        k.append(BOX(cx-143,182,286,348,'Touch • '+name,kids))
        if map_view:
            marks.extend([R(cx-143,182,286,348,'#5EE39A1F',14,'Hit area',stroke=G5,strokeWeight=2,strokeAlign='inside'),
                R(cx-size/2,317-size/2,size,size,'none',2,'Icon bounds',stroke=W,strokeWeight=1),
                C('286 × 348 px',557,22,600,G5,cx,280),C('24.7 × 30.0 mm',591,22,500,G5,cx,280),C(f'Icon {size} × {size}',627,20,500,S,cx,280)])
    k+=pages(page)
    if map_view:k+=[R(0,0,1280,720,'#00000033',name='UX shade'),T('Touch targets',64,114,26,600,G5),T('5-inch display  ·  11.6 px/mm',677,115,23,500,G5,539,'right'),*marks]
    return k
def pendulum(cx,cy,r):
    k=[]
    for i in range(-10,11):
        k.append(segment(cx,cy,i*4,r-(34 if i%5==0 else 17),r,AMBER if i==5 else '#AAA49A',6 if i%5==0 else 3,'Tempo index'))
    return k+[segment(cx,cy,20,-16,r-4,W,10,'Arm'),E(cx-18,cy-18,36,36,W,'Pivot'),segment(cx,cy,20,r*.48,r*.6,AMBER,44,'Weight')]
def store_screen():
    k=[heading('Store'),BOX(64,132,1152,321,'Touch • Review Metronome',[
        T('Metronome',0,9,90,600),T('Keep time from 40 to 208 BPM.',2,128,36,500,S),
        I('plus',0,240,38),T('Get',55,235,38,600),*pendulum(863,275,255)])]
    for i,(ic,name,desc) in enumerate([('petals','Breathe','Guided breathing'),('tomato','Pomodoro','Focus timer'),('checklist','Daily checklist','Offline tasks')]):
        k.append(BOX(64+392*i,508,368,141,'Touch • '+name,[app(ic,0,26,90),T(name,112,23,34,600),T(desc,112,77,25,500,S)]))
    return k
def detail():
    return [app('metronome',64,56,112),T('Metronome',203,59,48,700),T('7.2 KiB  ·  Version 2.0.0',204,126,28,500,S),
        T('Keep the beat',64,245,65,600),T('Set a tempo or tap it out.',65,343,39,500,S),
        T('Works offline. Saves your tempo here.',65,425,30,500,S),T('Plays clicks without using the mic.',65,470,30,500,S),pill('Install',177,601,226),
        lit_numeral('100',954,289,235,531,'#FFE2B5','Tempo'),C('BPM  ·  Andante',446,37,500,W,954,480),
        *[E(852+i*60,530,28,28,AMBER if not i else '#3A342E','Beat') for i in range(4)]]
def shopping():
    k=[heading('Shopping list'),lit_numeral('3',275,310,309,400,name='Remaining items'),C('left',467,52,500,S,275,410),
        btn('Add by voice',275,602,333,'mic')]
    for i,(s,qty) in enumerate([('Eggs','6'),('Tomatoes','500 g'),('Oat milk','1 L'),('Sourdough','1 loaf')]):
        done=i==3
        kids=[E(2,36,44,44,W if done else 'none','Check',stroke='none' if done else '#B2B2B2',strokeWeight=3),
            T(s,79,22,54,500,M if done else W),T(qty,510,37,33,500,S,140,'right')]
        if done:kids.append(I('check',7,41,34,B,2.4))
        k.append(BOX(566,116+i*140,650,118,'Touch • '+s,kids))
    return k
def converter():
    k=[heading('Unit converter'),BOX(64,149,436,108,'Touch • Change source unit',[T('Kilograms',0,12,39,500,S)]),
        T('2.5',61,207,122,500),glyph('convert',555,343,54),BOX(64,376,410,96,'Touch • Change destination unit',[T('Pounds',0,7,39,500,S)]),
        T('5.51',55,423,182,600,'#C6EEE8')]
    for i,key in enumerate(['7','8','9','4','5','6','1','2','3','.','0','delete']):
        k.append(BOX(700+i%3*176,132+i//3*133,164,119,'Touch • '+key,
            [I('backspace',60,38,44)] if key=='delete' else [C(key,59,56,500,W,82,160)],fill='#171719',r=20))
    return k
def weather(evening=False):
    k=[pic('c_sunset') if evening else pic('c_rain2',-95,-165,1470,887),
        fade(0,720,[(0,'41'),(.3,'8B'),(.68,'AA'),(1,'E8')])]
    if evening:k.append(fade(0,406,[(0,'00'),(.45,'3C'),(1,'00')],'Sun shade'))
    if not evening:k+=[IMG(str(A/'rain-light.png'),0,0,1280,720,name='Rain',opacity=.19)]
    k.extend([lit_numeral('+24°' if evening else '+8°',640,324,413,1260,'#FFD08C' if evening else '#C1D5F3','Temperature'),
        C('Clear' if evening else 'Light rain',567,49,600),BOX(204,93,872,440,'Touch • Refresh weather')])
    if evening:k.append(C('Sunset at 20:41',635,30,500,S))
    return k
def forecast(week=False):
    k=[pic('c_rain2',-448,-60,2176,1224),fade(0,720,[(0,'92'),(.34,'92'),(.72,'CE'),(1,'FC')]),
        heading('This week' if week else 'Hourly'),T('Warmer by Sunday' if week else 'Rain ends at 20:00',64,135,86,600)]
    rows=[('Today','rain',10,4),('Fri','cloud',9,3),('Sat','sun',12,2),('Sun','sun',14,5),('Mon','rain',11,6),('Tue','cloud',9,4),('Wed','cloud',7,1)] if week else [('14:00','rain',8,'80%'),('15:00','rain',8,'75%'),('16:00','rain',9,'65%'),('17:00','rain',8,'55%'),('18:00','rain',7,'45%'),('19:00','rain',6,'30%'),('20:00','moon',5,'0%')]
    for i,(label,ic,high,low) in enumerate(rows):
        cx=148+i*164
        k.extend([C(label,343,33,600 if not i else 500,W if not i else S,cx,160),I(ic,cx-27,394,54,'#B6D8F7' if ic=='rain' else W,1.8),
            C(str(high)+'°',520,65,600 if not i else 500,W,cx,160)])
        if low:k.append(C(str(low)+'°' if week else low,600,34,500,S,cx,160))
    return k+pages(int(week))+[BOX(64,278,1152,382,'Swipe • Change forecast')]

# Settings. Keep the preview in the same visual language as its destination.
def top_settings(page=0):
    options=[('Wi-Fi','Studio'),('Sound','60%'),('Display','Automatic'),('Voice','Ukrainian')] if not page else [('Privacy','Mic on'),('Accounts','Olena'),('Video','Auto · 720p'),('About','Blink')]
    k=[heading('Settings')]
    if page:
        k.extend([pic('press',64,181,483,272,24),T('The first pull',64,482,46,600),T('Platen Room',64,551,30,500,S)])
    else:
        k.insert(0,BOX(0,41,588,624,'Sound preview',wall(588,624,.6,n=15),clip=True))
        k.extend([C('60%',372,89,500,W,470,220),I('volume',444,243,52,W)])
    for i,(label,val) in enumerate(options):
        active=i==1+page
        k.append(BOX(608,133+i*126,608,114,'Touch • '+label,[T(label,0,14 if active else 27,64 if active else 46,600 if active else 500,W if active else S),
            T(val,357,37,32,500,W if active else M,251,'right')]))
    return k+pages(page)
def choices(rows,x=658,top=148,step=158):
    return [BOX(x,top+i*step,1216-x,124,'Touch • '+label,[T(label,0,0,48,600),T(value,1,69,32,500,S)]) for i,(label,value) in enumerate(rows)]
def bottom_choices(rows):
    return [BOX(64+i*391,503,370,148,'Touch • '+label,[T(label,0,10,40,600,w=370),T(value,1,78,30,500,S,w=368)]) for i,(label,value) in enumerate(rows)]
def wifi():
    k=[heading('Wi-Fi')]
    for j in range(3):
        r=96+66*j
        k.append(V(f'M{-r*.766} {-r*.643} A{r} {r} 0 0 1 {r*.766} {-r*.643}',293,386,stroke='#A2D8F5',weight=32,name='Strong signal'))
    k.extend([E(267,360,52,52,'#A2D8F5','Connected'),T('Studio',567,153,131,600),T('Connected  ·  Strong signal',572,341,42,500,S),BOX(64,133,1152,321,'Touch • Connected network')])
    return k+bottom_choices([('Home','Saved'),('Other network','Enter a network name'),('Turn Wi-Fi off','Disconnect from Studio')])
def sound():
    return [BOX(0,0,1280,498,'Touch • Volume',[
            *wall(1280,536,.60),heading('Sound'),C('Volume',189,39,600,S,1008,406),C('60%',306,159,500,W,1008,418)]),
        *bottom_choices([('Night volume','25% after 22:00'),('Alarm sound','Sunrise chimes'),('Touch sounds','Off')])]
def display():
    return [BOX(0,0,1280,498,'Touch • Brightness',[
            *wall(1280,536,.80,True),heading('Display'),C('Brightness',213,31,600,S,1133,205),C('80%',300,84,500,W,1133,212)]),
        *bottom_choices([('Auto brightness','On'),('Night clock','22:00 to 07:00'),('Reduce motion','Off')])]
def voice():
    return [heading('Voice'),BOX(64,141,1152,295,'Touch • Wake word',[
        *face(196,143,'speaking',4.85),T('Wake word',500,14,39,500,S),T('“Blink”',479,65,161,600)]),
        *bottom_choices([('Voice','Oksana · Ukrainian'),('Show answers','On'),('Follow-up listening','8 seconds')])]
def privacy():
    # Physical top button, shown in profile. The drawing is deliberately passive.
    k=[heading('Privacy'),R(248,142,130,38,'#C9C9C9',16,'Physical microphone button'),
        R(77,165,472,280,'#262628',50,'Speaker shell'),R(101,187,424,236,B,34,'Front glass'),*face(313,305,'idle',2.45),
        T('Mic on',64,471,74,600),T('Use the top button to mute.',65,574,34,500,S)]
    return k+choices([('Voice history','Keep for 7 days'),('Saved memories','Review what Blink remembers'),('Delete my data','Review before deleting')],641)
def accounts():
    k=[heading('Accounts'),avatar('b',138,151,319),C('Olena',536,72,600,W,298,459),C('Linked accounts',613,33,500,S,298,459)]
    for i,(name,status) in enumerate([('YouTube','Connected'),('Music','Connected'),('Telegram','Not connected'),('Calendar','2 calendars')]):
        k.append(BOX(587,125+i*133,629,119,'Touch • '+name,[T(name,0,23,48,600),T(status,284,37,31,500,S,345,'right')]))
    return k
def video_settings():
    return [heading('Video'),pic('press',64,160,554,312,29),T('The first pull',64,506,51,600),T('Platen Room',65,586,32,500,S),
        *choices([('Quality','Auto · up to 720p'),('Captions','English'),('Skip sponsors','On'),('Autoplay','Off')],689,107,135)]
def about():
    return [heading('About'),turn(168,256,246),T('5-inch display · 1280 × 720',64,390,35,500,S),
        T('60 of 64 GB used',64,507,38,600),R(64,588,512,12,'#38383A',6,'Capacity'),R(64,588,480,12,W,6,'Used capacity'),
        *choices([('Software','Version 0.5.0'),('Network','blink.local'),('Restart','Confirm on the next screen')],664)]
app_fns=[drawer,lambda:drawer(1),store_screen,detail,shopping,converter,weather,lambda:weather(True),forecast,lambda:forecast(True),
    top_settings,lambda:top_settings(1),wifi,sound,display,voice,privacy,accounts,video_settings,about,lambda:drawer(0,True)]
app_names=['Apps','Apps · Tools','Store','Metronome','Shopping list','Unit converter','Weather · Now','Weather · Clear','Hourly','This week','Settings','Settings · More','Wi-Fi','Sound','Display','Voice','Privacy','Accounts','Video','About','Drawer · Touch targets']
def legacy(area,names,functions):
    keys=sorted(p.stem.split('-',1)[1] for p in (D.parent/'shots').glob(area+'-*.png'))
    assert len(keys)==len(names)==len(functions)
    return list(zip(keys,names,functions))
areas={'system':legacy('system',system_names,system_fns),'everyday':everyday,'apps':legacy('apps',app_names,app_fns)}
areas['system'].insert(6,('06b-quick-controls-pressed','Quick controls · Pressed',lambda:quick(True)))
frames=[(area+'-'+key,title,fn) for area,rows in areas.items() for key,title,fn in rows]
def code(key):
    area,tag,_=key.split('-',2)
    return area[0].upper()+tag
glow={'A11','A14','A15','E27','E00','S02','E06','E13a1','E13a2','E18'}
def build(rev):
    assert rev.isalnum()
    out=D/rev;out.mkdir(exist_ok=True)
    loc=D if rev=='shots' else out
    dest=loc/'system-4-r2.figcraft'
    assert not dest.exists()
    d=kit.Doc();d.f.tool('run_command',{'command':'file.new'})
    manifest=[]
    for area,rows in areas.items():
        d.page(area.title())
        for i,(short,title,fn) in enumerate(rows):
            key=area+'-'+short;tag=code(key)
            node=SCREEN(f'{tag} · {title}',fn())
            fid=shot(d,node,i,key,out)
            manifest.append(dict(code=tag,key=key,area=area,name=title,frame_id=fid,glow=tag in glow))
            im=Image.open(out/(key+'.png')).convert('RGB');im.thumbnail((800,450));im.save(D/'look'/(tag+'.jpg'),quality=96)
    d.page('System')
    d.f.tool('save_file',{'path':str(dest)});d.f.p.stdin.close();d.f.p.wait(timeout=15)
    (out/'manifest.json').write_text(json.dumps(manifest,indent=2))
    sheets(out,manifest,loc)

def sheets(out,manifest,loc):
    from PIL import ImageChops
    def thumb(board,name):
        a=board.copy();a.thumbnail((990,990));a.save(D/'look'/(name+'.jpg'),quality=94)
    def paste(board,p,x,y,w):
        im=Image.open(p).convert('RGB');board.paste(im.resize((w,w*9//16),Image.Resampling.LANCZOS),(x,y))
    def contact(items,name,cols,width,audit=False):
        dx=width+24;dy=width*9//16+69
        board=Image.new('RGB',(cols*dx+24,math.ceil(len(items)/cols)*dy+24),'#17171A')
        dr=ImageDraw.Draw(board)
        for i,row in enumerate(items):
            x=24+i%cols*dx;y=24+i//cols*dy;active=audit and row['glow']
            dr.text((x,y),row['code']+'   '+row['name'],font=font(22,600),fill=AMBER if active else W)
            if active:
                dr.text((x+width,y),'GLOW',anchor='ra',font=font(22,700),fill=AMBER)
                dr.rectangle((x-5,y+35,x+width+4,y+44+width*9//16),outline=AMBER,width=4)
            paste(board,out/(row['key']+'.png'),x,y+40,width)
        board.save(loc/(name+'.png'));thumb(board,name)
    for area in areas:contact([r for r in manifest if r['area']==area],area+'-contact',3,576)
    contact(manifest,'contact',6,464)
    # Browse states A and B are alternatives. Each row of twelve is a reading sequence.
    sequence="""E00 S14 S15 S16 S01 S02 S03 S04 S05 S17 E22 S13
E01 E02 E21 S07 E18 S10 E03 S08 S09 S18 E05 E04
S06 S06b E06 E07 E19 E25 E20 E26 E27 E23 E24 S11 E08
E08b E09 S12 E10 E11 E12 E13a1 E13b1 E13b2 E13a2 E13c E14
E15 E16 E17 A01 A02 A21 A03 A04 A05 A06 A07 A08
A09 A10 A11 A13 A14 A12 A15 A16 A17 A18 A19 A20""".split()
    bycode={r['code']:r for r in manifest}
    assert sorted(sequence)==sorted(bycode)
    assert not any(a in glow and b in glow for a,b in zip(sequence,sequence[1:]))
    contact([bycode[t] for t in sequence],'glow-audit',6,464,True)
    changes=[]
    for row in manifest:
        prev=D.parent/'shots'/('system-06-quick-controls.png' if row['code']=='S06b' else row['key']+'.png')
        now=out/(row['key']+'.png')
        if ImageChops.difference(Image.open(prev).convert('RGB'),Image.open(now).convert('RGB')).getbbox():
            changes.append((row,prev,now))
    print(len(changes),'changes')
    (out/'changes.json').write_text(json.dumps([r['code'] for r,_,_ in changes]))
    w=1024;h=w*9//16;dy=h+71
    board=Image.new('RGB',(2*w+72,len(changes)*dy+16),'#18181B')
    dr=ImageDraw.Draw(board)
    for i,(r,old,new) in enumerate(changes):
        y=16+i*dy
        for j,p in enumerate([old,new]):
            u=24+j*(w+24)
            label=('S06   Quick controls' if r['code']=='S06b' and not j else r['code']+'   '+r['name'])
            dr.text((u,y),label+'    /    '+('System 4' if not j else 'R2'),font=font(25,600),fill='#BDBDBD' if not j else W)
            paste(board,p,u,y+41,w)
    board.save(loc/'changed.png');thumb(board,'changed')
    for i in range(0,len(changes),3):
        thumb(board.crop((0,i*dy,board.width,min(board.height,(i+3)*dy))),f'paired{i//3}')
if __name__=='__main__':build(sys.argv[1] if len(sys.argv)>1 else 'shots')
