import sys
from pathlib import Path
F=lambda n,x,y,s,extra='':f'<image href="f/{n}.png" x="{x}" y="{y}" width="{s}" height="{s}" {extra}/>'
from PIL import Image
_bb={}
def stand(n,cx,y,h,shadow=True,extra=''):
    if n not in _bb: _bb[n]=Image.open(f'f/{n}.png').getchannel('A').point(lambda v:255 if v>120 else 0).getbbox()
    base=n.split('-')[0]+'-idle'
    if base not in _bb: _bb[base]=Image.open(f'f/{base}.png').getchannel('A').point(lambda v:255 if v>120 else 0).getbbox()
    l,t,r,b=_bb[base];k=h/(b-t);S=256*k
    o=f'<ellipse cx="{cx}" cy="{y}" rx="{(r-l)*k*.42}" ry="{h*.055}" fill="#07050b" opacity=".6" filter="url(#soft2)"/>' if shadow else ''
    return o+F(n,cx-(l+r)/2*k,y-b*k,S,extra)
def house(n,x,y,h,b=.8):
    im=Image.open(f'a/h-{n}.png');w=h*im.width/im.height
    return f'<image href="a/h-{n}.png" x="{x}" y="{y-h}" width="{w}" height="{h}" style="filter:brightness({b}) saturate(.9)"/>'
gid=0
def lg(stops,x2=0,y2=1):
    global gid;gid+=1
    st=''.join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o,c,a in [(s+(1,))[:3] for s in stops])
    return f'g{gid}',f'<linearGradient id="g{gid}" x1="0" y1="0" x2="{x2}" y2="{y2}">{st}</linearGradient>'
def rg(stops,cx=.5,cy=.4,r=.7):
    global gid;gid+=1
    st=''.join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o,c,a in [(s+(1,))[:3] for s in stops])
    return f'g{gid}',f'<radialGradient id="g{gid}" cx="{cx}" cy="{cy}" r="{r}">{st}</radialGradient>'
def G(stops,x2=0,y2=1):
    i,d=lg(stops,x2,y2);return d,f'url(#{i})'
def R(stops,**k):
    i,d=rg(stops,**k);return d,f'url(#{i})'
COMMON='''<defs>
<filter id="paint" x="-5%" y="-5%" width="110%" height="110%"><feGaussianBlur stdDeviation=".22"/></filter>
<filter id="soft" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="5"/></filter>
<filter id="soft2" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="2"/></filter>
<filter id="haze" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="16"/></filter>
<filter id="grain" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".85" numOctaves="2" seed="9"/><feColorMatrix values="0 0 0 0 .5 0 0 0 0 .5 0 0 0 0 .5 0 0 0 .9 -.1"/></filter>
<filter id="wood" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".012 .35" numOctaves="3" seed="3" result="n"/><feColorMatrix values="0 0 0 0 .12 0 0 0 0 .07 0 0 0 0 .08 0 0 0 1.5 -.62" result="g"/><feComposite in="g" in2="SourceGraphic" operator="in" result="gg"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="gg"/></feMerge></filter>
<filter id="felt" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".5" numOctaves="3" seed="6" result="n"/><feColorMatrix values="0 0 0 0 .1 0 0 0 0 .06 0 0 0 0 .1 0 0 0 .7 -.28" result="g"/><feComposite in="g" in2="SourceGraphic" operator="in" result="gg"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="gg"/></feMerge></filter>
</defs>'''
def page(w,h,body):
    return f'''<!doctype html><meta charset=utf8><style>@font-face{{font-family:P;src:url(a/IBMPlexSans-SemiBold.ttf);font-weight:600}}@font-face{{font-family:P;src:url(a/IBMPlexSans-Medium.ttf);font-weight:500}}*{{margin:0}}svg{{display:block}}text{{font-family:P}}</style><svg width="{w}" height="{h}" viewBox="0 0 {w} {h}" xmlns="http://www.w3.org/2000/svg">{COMMON}{body}<rect width="{w}" height="{h}" filter="url(#grain)" opacity=".07" style="mix-blend-mode:overlay"/></svg>'''

# ---------- idea 1: the crossing ----------
def boat(cx,y,w,h,base,dark,light,back=True,label=False):
    """a rowing boat seen from its side: back rim, then the hull"""
    d1,hull=G([(0,light),(.22,base),(.72,base),(1,dark)])
    d2,ins=G([(0,'#1b1418'),(1,'#3a2a2a')])
    l,r=cx-w/2,cx+w/2;k=w*.13
    p=f'M{l},{y-h*.10} Q{cx},{y+h*.16} {r},{y-h*.10} Q{r-k*.35},{y+h*.75} {r-k*1.35},{y+h} L{l+k*1.35},{y+h} Q{l+k*.35},{y+h*.75} {l},{y-h*.10} Z'
    b=f'<path d="M{l+3},{y-h*.08} Q{cx},{y-h*.30} {r-3},{y-h*.08} Q{cx},{y+h*.2} {l+3},{y-h*.08}Z" fill="{ins}"/>'
    rim=f'<path d="M{l-2},{y-h*.12} Q{cx},{y+h*.15} {r+2},{y-h*.12}" fill="none" stroke="{light}" stroke-width="{max(2,h*.085)}" stroke-linecap="round"/>'
    line=f'<path d="M{l+k*.55},{y+h*.74} Q{cx},{y+h*.86} {r-k*.55},{y+h*.74}" fill="none" stroke="{dark}" stroke-width="1.1" opacity=".55"/>'
    sh=f'<ellipse cx="{cx}" cy="{y+h}" rx="{w*.46}" ry="{h*.16}" fill="#05060c" opacity=".55" filter="url(#soft2)"/>'
    front=f'<g filter="url(#paint)"><path d="{p}" fill="{hull}" filter="url(#wood)"/>{line}{rim}</g>'
    rip=f'<path d="M{l+k*.7},{y+h+1.5} Q{cx},{y+h+6} {r-k*.7},{y+h+1.5}" stroke="#A9B4D6" stroke-width="1.3" fill="none" opacity=".45" stroke-linecap="round"/><path d="M{l+k*1.8},{y+h+7} Q{cx},{y+h+10} {r-k*1.8},{y+h+7}" stroke="#A9B4D6" stroke-width="1" fill="none" opacity=".25" stroke-linecap="round"/>'
    return f'<defs>{d1}{d2}</defs>'+sh+'<g filter="url(#paint)">'+b+'</g>','%s'%(front+rip)
W=('#9A7962','#4b3630','#B98F70')
def sea_mac():
    b='<image href="a/sea_mac.png" width="720" height="544"/>'
    # friend saying goodbye, friend waiting
    b+=stand('bear-happy',106,217,38)
    # jetty
    d,wd=G([(0,'#A98468'),(.25,'#9C7B64'),(1,'#8c6d58')]);d2,tp=G([(0,'#6d5347'),(1,'#A98468')]);d3,pst=G([(0,'#5d463c'),(1,'#1d1a26')])
    b+=f'<defs>{d}{d2}{d3}</defs>'
    b+='<path d="M446 279 H630 V286 Q540 296 446 288Z" fill="#05060c" opacity=".5" filter="url(#soft)"/>'
    for x in (446,500,556,612): b+=f'<rect x="{x}" y="262" width="9" height="30" rx="2" fill="{pst}" filter="url(#paint)"/>'
    b+=f'<g filter="url(#paint)"><path d="M446 230 H620 L640 241 H428Z" fill="{tp}" filter="url(#wood)"/><rect x="427" y="240" width="214" height="31" rx="3" fill="{wd}" filter="url(#wood)"/><path d="M428 241 H640" stroke="#C79F7E" stroke-width="1.6"/></g>'
    for x in (446,612): b+=f'<ellipse cx="{x+4}" cy="293" rx="12" ry="2" fill="none" stroke="#A9B4D6" opacity=".35"/>'
    b+=stand('sheep-hype',611,236,37)
    b+=stand('penguin-hype',455,237,42)
    # rope: slack at the boat, tight in the penguin's hands
    b+='<path d="M275 238 C320 262 380 256 440 221" fill="none" stroke="#1a1218" stroke-width="4.6" opacity=".45" transform="translate(0,2)"/><path d="M275 238 C320 262 380 256 440 221" fill="none" stroke="#D9C4A0" stroke-width="3.2"/><path d="M275 238 C320 262 380 256 440 221" fill="none" stroke="#8b7350" stroke-width="3.2" stroke-dasharray="1.6 3.4" opacity=".8"/>'
    bk,fr=boat(190,240,212,46,*W);b+=bk+fr+'<circle cx="277" cy="240" r="4" fill="#4b3630"/><circle cx="277" cy="240" r="2" fill="#D9C4A0"/>'
    # wake ahead of the boat: the way to go
    for i,x in enumerate((318,350,384)):
        s=7+i*2.4;b+=f'<path d="M{x-s} {276-s*.75} Q{x+s*.35} {276-s*.42} {x+s} 276 Q{x+s*.35} {276+s*.42} {x-s} {276+s*.75}" fill="none" stroke="#F2EBDD" stroke-width="{2.4+i*.3}" stroke-linecap="round" opacity="{.45+i*.25}"/>'
    # float for Read me first
    b+='<ellipse cx="640" cy="457" rx="66" ry="6" fill="#05060c" opacity=".6" filter="url(#soft2)"/>'
    b+=f'<g filter="url(#paint)"><path d="M586 415 H694 L704 424 H576Z" fill="{tp}" filter="url(#wood)"/><rect x="575" y="423" width="130" height="32" rx="4" fill="{wd}" filter="url(#wood)"/><path d="M577 424 H703" stroke="#C79F7E" stroke-width="1.4"/></g><path d="M582 459 Q640 466 698 459" stroke="#A9B4D6" fill="none" opacity=".35" stroke-width="1.2"/>'
    return page(720,544,b)
def rower(n,cx,y,s,w,h,cols,oar=None):
    bk,fr=boat(cx,y,w,h,*cols)
    o='' 
    if oar: 
        a=oar;o=f'<path d="M{cx+a*w*.2},{y-h*.25} L{cx+a*w*.56},{y+h*1.05}" stroke="#C79F7E" stroke-width="3" stroke-linecap="round"/><path d="M{cx+a*w*.51},{y+h*.8} L{cx+a*w*.61},{y+h*1.3}" stroke="#D9B08C" stroke-width="6.5" stroke-linecap="round"/>'
    return bk+F(n,cx-s/2,y-s*.80,s)+fr+o
def sea_win():
    b='<image href="a/sea_win.png" width="596" height="432"/>'
    b+=F('moon-shy',247,62,102)
    # the sheet on its raft
    d,sh=G([(0,'#fff3dc'),(1,'#d8c4b4')])
    b+=f'<defs>{d}<clipPath id="scr"><path d="M205 188 Q298 194 391 188 L388 279 Q298 285 208 279Z"/></clipPath></defs>'
    b+='<path d="M196 292 L400 292 L446 330 L150 330Z" fill="#ffcf9a" opacity=".10" filter="url(#soft)"/>'
    b+='<ellipse cx="298" cy="300" rx="112" ry="6" fill="#05060c" opacity=".6" filter="url(#soft2)"/>'
    b+='<g filter="url(#paint)"><path d="M200 178 V294 M396 178 V294" stroke="#6b5043" stroke-width="5" stroke-linecap="round"/><path d="M200 183 Q298 191 396 183" stroke="#D9C4A0" stroke-width="1.6" fill="none"/><rect x="188" y="290" width="220" height="10" rx="3" fill="#7a5c4b" filter="url(#wood)"/></g>'
    b+=f'<path d="M202 186 Q298 193 394 186 L391 281 Q298 288 205 281Z" fill="{sh}"/><g clip-path="url(#scr)"><image href="a/still.png" x="196" y="180" width="204" height="114" preserveAspectRatio="xMidYMid slice"/></g>'
    b+=rower('sheep-idle',96,316,54,92,22,('#7b5a78','#3b2740','#a27c9f'),-1)
    b+=rower('penguin-happy',206,334,58,98,24,('#4d7a78','#20383d','#74a5a0'))
    b+=rower('cactus-happy',334,338,60,100,24,W)
    b+=rower('cat-laugh',472,318,56,96,23,('#8a4f57','#40222c','#b87a7e'),1)
    d,f=G([(0,'#0E0D12',0),(1,'#0E0D12',.86)]);b+=f'<defs>{d}</defs><rect y="352" width="596" height="80" fill="{f}"/>'
    d,f=G([(0,'#0E0D12',.55),(1,'#0E0D12',0)]);b+=f'<defs>{d}</defs><rect width="596" height="70" fill="{f}"/>'
    return page(596,432,b)

# ---------- idea 2: one row, everyone's own chair ----------
def chair(kind,cx,base,s):
    """returns (behind, in front) for a chair whose feet stand on `base`; s = width"""
    u=s/100;X=lambda v:cx+v*u;Y=lambda v:base-v*u
    def rr(x,y,w,h,r,f,e=''): return f'<rect x="{X(x)}" y="{Y(y)}" width="{w*u}" height="{h*u}" rx="{r*u}" fill="{f}" {e}/>'
    D=''
    def g(*st):
        nonlocal D;d,i=G(list(st));D+=d;return i
    sh=f'<ellipse cx="{cx}" cy="{base}" rx="{54*u}" ry="{6*u}" fill="#07060b" opacity=".55" filter="url(#soft2)"/>'
    if kind in('arm','cinema'):
        a,m,z=('#7C9A74','#54704f','#2c3d2c') if kind=='arm' else ('#C0606E','#8f3f50','#4a1d2b')
        bk=rr(-38,112,76,90,24,g((0,a),(.5,m),(1,z)))
        for x in((-14,14) if kind=='arm' else ()): bk+=f'<circle cx="{X(x)}" cy="{Y(88)}" r="{2.2*u}" fill="{z}"/>'
        fr=rr(-34,42,68,18,8,g((0,a),(1,m)))+rr(-36,27,72,17,5,g((0,m),(1,z)))
        for x in(-50,30): fr+=rr(x,60,20,50,10,g((0,a),(.35,m),(1,z)))
        for x in(-44,36): fr+=rr(x,10,8,10,2,'#2a1c1c')
        fl='felt'
    elif kind=='plastic':   # the white garden chair everyone's uncle owns
        w1,w2,w3='#EDE6E4','#C9BECB','#8d819a'
        bk=f'<path d="M{X(-34)},{Y(108)} Q{cx},{Y(118)} {X(34)},{Y(108)} L{X(30)},{Y(40)} H{X(-30)}Z" fill="{g((0,w1),(1,w2))}"/>'
        for x in(-20,-7,6,19): bk+=rr(x-2.5,100,5,50,2.5,'#574b66','opacity=".55"')
        fr=rr(-38,42,76,10,5,g((0,w1),(1,w2)))
        for q in(-1,1): fr+=f'<path d="M{X(q*33)},{Y(64)} Q{X(q*47)},{Y(68)} {X(q*46)},{Y(56)} L{X(q*42)},{Y(0)}" fill="none" stroke="{w2}" stroke-width="{7*u}" stroke-linecap="round" stroke-linejoin="round"/>'
        fr+=f'<path d="M{X(-34)},{Y(33)} Q{cx},{Y(20)} {X(34)},{Y(33)}" fill="none" stroke="{w3}" stroke-width="{4*u}"/>'
        fl='paint'
    elif kind=='bean':
        bk=f'<path d="M{X(-46)},{Y(6)} C{X(-58)},{Y(50)} {X(-34)},{Y(104)} {X(0)},{Y(106)} C{X(34)},{Y(104)} {X(58)},{Y(50)} {X(46)},{Y(6)}Z" fill="{g((0,"#D9924E"),(.6,"#a8602f"),(1,"#5a2f1d"))}"/>'
        fr=f'<path d="M{X(-52)},{Y(12)} C{X(-56)},{Y(40)} {X(-34)},{Y(46)} {cx},{Y(38)} C{X(34)},{Y(46)} {X(56)},{Y(40)} {X(52)},{Y(12)} Q{X(46)},{Y(-1)} {cx},{Y(-1)} Q{X(-46)},{Y(-1)} {X(-52)},{Y(12)}Z" fill="{g((0,"#D08746"),(.55,"#a8602f"),(1,"#5a2f1d"))}"/><path d="M{X(-22)},{Y(30)} Q{X(-10)},{Y(14)} {X(-16)},{Y(4)} M{X(24)},{Y(32)} Q{X(14)},{Y(18)} {X(20)},{Y(6)}" stroke="#5a2f1d" stroke-width="{1.6*u}" fill="none" opacity=".5"/>'
        fl='felt'
    elif kind=='stool':
        w='#A98468','#7a5c4b','#3d2c28'
        bk=''
        for x in(-24,18): bk+=rr(x,112,6,72,2,g((0,w[0]),(1,w[1])))
        for y in(106,86,66): bk+=rr(-24,y,48,8,3,g((0,w[0]),(1,w[1])))
        fr=rr(-34,42,68,11,5,'#5b4a86')+rr(-32,33,64,7,2,g((0,w[0]),(1,w[1])))
        for q in(-1,1): fr+=f'<path d="M{X(q*26)},{Y(28)} L{X(q*32)},{Y(0)}" stroke="{w[1]}" stroke-width="{6*u}" stroke-linecap="round"/>'
        fr+=rr(-28,15,56,4,2,w[2]);fl='paint'
    elif kind=='bed':       # didn't get up
        bk=rr(-58,96,116,90,14,g((0,'#8f82b8'),(1,'#4a3f70')))+rr(-36,88,72,40,16,g((0,'#F2EBDD'),(1,'#b9adc4')))
        fr=f'<path d="M{X(-60)},{Y(44)} Q{X(-30)},{Y(54)} {cx},{Y(44)} Q{X(34)},{Y(36)} {X(60)},{Y(46)} V{Y(8)} Q{X(60)},{Y(0)} {X(52)},{Y(0)} H{X(-52)} Q{X(-60)},{Y(0)} {X(-60)},{Y(8)}Z" fill="{g((0,"#6fa3a8"),(.6,"#41707a"),(1,"#1f3a46"))}"/><path d="M{X(-60)},{Y(40)} Q{X(-30)},{Y(50)} {cx},{Y(40)} Q{X(34)},{Y(32)} {X(60)},{Y(42)}" stroke="#a7cfcf" stroke-width="{4*u}" fill="none" opacity=".55"/>'
        fl='felt'
    return f'<defs>{D}</defs>'+sh+f'<g filter="url(#{fl})">{bk}</g>',f'<g filter="url(#{fl})">{fr}</g>'
def wall(i,x,w,h,c1,c2,pat,pc):
    d,f=G([(0,c1),(1,c2)]);o=f'<defs>{d}<clipPath id="w{i}"><rect x="{x}" width="{w}" height="{h}"/></clipPath></defs><g clip-path="url(#w{i})"><rect x="{x}" width="{w}" height="{h}" fill="{f}"/>'
    if pat=='stripe':
        for k in range(0,int(w),16): o+=f'<rect x="{x+k+5}" width="6" height="{h}" fill="{pc}" opacity=".35"/>'
    if pat=='dot':
        for r in range(0,int(h/18)+1):
            for k in range(0,int(w/18)+2): o+=f'<circle cx="{x+k*18+(r%2)*9}" cy="{r*18+8}" r="2.6" fill="{pc}" opacity=".45"/>'
    if pat=='leaf':
        for r in range(0,int(h/24)+1):
            for k in range(0,int(w/24)+2): 
                a,b=x+k*24+(r%2)*12,r*24+8;o+=f'<path d="M{a},{b-7} Q{a+7},{b} {a},{b+7} Q{a-7},{b} {a},{b-7}" fill="{pc}" opacity=".4"/>'
    if pat=='tile':
        for r in range(0,int(h/16)+1): o+=f'<path d="M{x} {r*16} H{x+w}" stroke="{pc}" opacity=".45"/>'
        for r in range(0,int(h/16)+1):
            for k in range(0,int(w/32)+2): o+=f'<path d="M{x+k*32+(r%2)*16} {r*16} v16" stroke="{pc}" opacity=".45"/>'
    return o+f'<rect x="{x}" width="10" height="{h}" fill="#000" opacity=".22"/></g>'
def window(x,y,w,h,kind):
    sky={'night':[(0,'#0d1130'),(1,'#2a2350')],'day':[(0,'#7fb3cf'),(1,'#d9c9ae')],'dusk':[(0,'#4a3a70'),(1,'#d07c62')],'rain':[(0,'#1e2f3b'),(1,'#35525a')]}[kind]
    d,f=G(sky);o=f'<defs>{d}</defs><rect x="{x-4}" y="{y-4}" width="{w+8}" height="{h+8}" rx="3" fill="#4a3832"/><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{f}"/>'
    if kind=='night':
        for a,b in((.2,.3),(.7,.2),(.5,.6),(.85,.7),(.15,.8)): o+=f'<circle cx="{x+w*a}" cy="{y+h*b}" r=".9" fill="#F2EBDD"/>'
        o+=f'<circle cx="{x+w*.75}" cy="{y+h*.4}" r="3.4" fill="#F2EBDD"/>'
    if kind=='day': o+=f'<circle cx="{x+w*.3}" cy="{y+h*.4}" r="4.5" fill="#fff1c9"/>'
    if kind=='rain':
        for k in range(7): o+=f'<path d="M{x+3+k*w/7} {y+4+(k*7)%h*.6} l-2 6" stroke="#b9d3da" stroke-width=".9" opacity=".8"/>'
    return f'<g filter="url(#paint)">{o}<path d="M{x+w/2} {y} V{y+h} M{x} {y+h/2} H{x+w}" stroke="#4a3832" stroke-width="2.4"/></g>'
def kernel(x,y,s,a):
    return f'<g transform="translate({x},{y}) rotate({a}) scale({s})"><circle r="4" fill="#fff4d8"/><circle cx="4" cy="2" r="3.4" fill="#f4e2b8"/><circle cx="-3" cy="3" r="3.2" fill="#fbeccb"/><circle cx="1" cy="4" r="2" fill="#d9a85c"/></g>'
def row_mac():
    H=248;b='<rect width="720" height="544" fill="#16131C"/>'
    b+=wall(1,0,196,H,'#241d30','#3b2c3f','','')
    b+=wall(2,196,110,H,'#274347','#3a5f60','leaf','#142b30')
    b+=wall(3,306,108,H,'#5b2f42','#7d4552','stripe','#3c1c2c')
    b+=wall(4,414,110,H,'#6a4c2e','#8c683f','dot','#3f2b1b')
    b+=wall(5,524,196,H,'#2b2744','#443c66','stripe','#1c1930')
    # floor, one long one under every home
    d,f=G([(0,'#4b3640'),(.10,'#2a2029'),(.35,'#16131C'),(1,'#100f15')]);b+=f'<defs>{d}</defs><rect y="{H}" width="720" height="300" fill="{f}"/>'
    for x in(196,306,414,524): b+=f'<rect x="{x-2}" width="4" height="{H}" fill="#0E0D12" opacity=".75"/>'
    b+=f'<rect y="{H-7}" width="720" height="7" fill="#1b1520"/>'
    # the door it came in by
    d,f=G([(0,'#ffdca0'),(1,'#e6985c')]);b+=f'<defs>{d}</defs><g filter="url(#paint)"><rect x="30" y="52" width="148" height="{H-52}" rx="4" fill="#5b4238"/><rect x="40" y="62" width="128" height="{H-62}" fill="{f}"/></g>'
    b+=f'<path d="M40 {H} H168 L236 330 H-10Z" fill="#ffc98a" opacity=".13" filter="url(#soft)"/>'
    # step under Lamma
    d,f=G([(0,'#947461'),(1,'#86695A')]);b+=f'<defs>{d}</defs><g filter="url(#paint)"><path d="M36 224 H172 L182 233 H26Z" fill="#B08A6C" filter="url(#wood)"/><rect x="26" y="232" width="156" height="28" rx="2" fill="{f}" filter="url(#wood)"/></g><ellipse cx="104" cy="263" rx="86" ry="5" fill="#05060c" opacity=".55" filter="url(#soft2)"/>'
    b+=window(236,14,32,34,'day')+window(345,14,32,34,'night')+window(454,14,32,34,'rain')
    base=262
    for kind,cx,n,s in(('arm',251,'bear-sus',78),('plastic',360,'popcorn-shook',78),('bean',469,'cat-sus',78)):
        bk,fr=chair(kind,cx,base,96);b+=bk+F(n,cx-s/2,base-40-s*.78,s)+fr
    # the free seat: a big soft one, folder goes here
    D='';
    d,a=G([(0,'#8f80b8'),(1,'#5b4f86')]);D+=d;d,m=G([(0,'#857CA0'),(1,'#7A7194')]);D+=d;d,z=G([(0,'#9488b8'),(.4,'#6d6199'),(1,'#3a3260')]);D+=d
    b+=f'<defs>{D}</defs><ellipse cx="616" cy="276" rx="104" ry="7" fill="#05060c" opacity=".6" filter="url(#soft2)"/><g filter="url(#felt)"><rect x="538" y="72" width="156" height="180" rx="34" fill="{a}"/></g><path d="M556 100 q60 -14 120 0" stroke="#b4a8d6" stroke-width="2" fill="none" opacity=".5"/><g><rect x="546" y="222" width="140" height="42" rx="11" fill="{m}"/><path d="M552 228 Q616 222 680 228" stroke="#c3b9dd" stroke-width="2" fill="none" opacity=".55" stroke-linecap="round"/><path d="M552 262 Q616 266 680 262" stroke="#3a3260" stroke-width="2" fill="none" opacity=".7"/></g><g filter="url(#felt)"><rect x="520" y="168" width="32" height="104" rx="15" fill="{z}"/><rect x="680" y="168" width="32" height="104" rx="15" fill="{z}"/></g>'
    # spilled popcorn
    for k in((318,112,.95,10),(398,98,.8,60),(388,146,.75,-30),(322,160,.7,20),(410,132,.6,80),(306,276,.9,0),(338,284,.8,50),(420,280,.9,20),(400,290,.7,-20)): b+=kernel(*k)
    # hops
    hop='M156 104 Q196 44 251 104 M251 104 Q305 40 360 98 M360 98 Q414 40 469 104 M469 104 Q506 58 548 106'
    b+=f'<path d="M150 112 Q198 30 250 118" fill="none"/>'
    b+='<g fill="none" stroke="#F2EBDD" stroke-width="3" stroke-linecap="round" stroke-dasharray=".1 8.4"><path d="M160 120 C172 74 226 74 238 116"/><path d="M262 116 C276 70 334 70 346 108"/><path d="M374 108 C388 70 444 70 456 116"/><path d="M482 116 C496 62 546 58 560 104"/></g><path d="M551 100 L561.500 111 L566 97" fill="none" stroke="#F2EBDD" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>'
    # pouf for read me
    d,f=G([(0,'#8E84AA'),(.35,'#7F769A'),(.8,'#7A7194'),(1,'#4a4267')]);b+=f'<defs>{d}</defs><ellipse cx="640" cy="464" rx="70" ry="6" fill="#05060c" opacity=".7" filter="url(#soft2)"/><path d="M576 434 Q576 422 592 421 H688 Q704 422 704 434 V448 Q704 463 686 463 H594 Q576 463 576 448Z" fill="{f}"/><path d="M584 427 Q640 419 696 427" stroke="#b4a8d6" stroke-width="1.6" fill="none" opacity=".6"/>'
    return page(720,544,b)
def row_win():
    H=286;b='<rect width="596" height="432" fill="#16131C"/>'
    xs=[0,119,238,358,477,596]
    ws=[('#1d3337','#31504f','leaf','#122529'),('#43222f','#663741','stripe','#2e1521'),('#26223c','#3d3659','dot','#19162b'),('#4c3722','#6d5030','tile','#2f2013'),('#1f2b42','#334563','stripe','#141c2d')]
    for i,(a,c,p,pc) in enumerate(ws): b+=wall(20+i,xs[i],xs[i+1]-xs[i],H,a,c,p,pc)
    for x in xs[1:-1]: b+=f'<rect x="{x-2}" width="4" height="{H}" fill="#0E0D12" opacity=".8"/>'
    d,f=G([(0,'#4b3640'),(.3,'#231b25'),(1,'#0E0D12')]);b+=f'<defs>{d}</defs><rect y="{H}" width="596" height="150" fill="{f}"/><rect y="{H-6}" width="596" height="6" fill="#1b1520"/>'
    b+=window(38,88,42,44,'day')+window(158,88,42,44,'dusk')+window(277,88,42,44,'night')+window(397,88,42,44,'rain')+window(516,88,42,44,'night')
    base=314
    for kind,cx,n,s in(('bed',60,'penguin-sleepy',74),('arm',178,'bear-wow',86),('plastic',298,'llama-wow',90),('bean',417,'cat-wow',86)):
        bk,fr=chair(kind,cx,base,104);b+=bk+F(n,cx-s/2,base-42-s*.78,s)+fr
    bk,fr=chair('cinema',537,base,104);b+=bk+fr
    b+=f'<g transform="translate(537,250) rotate(-7)"><image href="f/ticket-shy.png" x="-27" y="-27" width="54" height="54"/></g>'
    # light from the bar, from below; the rest of the evening goes dark
    d,f=G([(0,'#0E0D12',.90),(.24,'#0E0D12',.42),(.62,'#0E0D12',.12),(1,'#0E0D12',.0)]);b+=f'<defs>{d}</defs><rect width="596" height="330" fill="{f}"/>'
    d,f=G([(0,'#0E0D12',0),(1,'#0E0D12',.95)]);b+=f'<defs>{d}</defs><rect y="318" width="596" height="60" fill="{f}"/><rect y="378" width="596" height="54" fill="#0E0D12" opacity=".95"/>'
    b+='<path d="M60 344 H536 L590 250 H6Z" fill="#ffd9a0" opacity=".12" filter="url(#haze)"/>'
    return page(596,432,b)

# ---------- idea 3: the door ----------
def street(mac=True,open_=False,bear='bear-sus',guests=(),prints=True):
    d,f=G([(0,'#0E0D12'),(.5,'#2a2042'),(1,'#6a4263')]);b=f'<defs>{d}</defs><rect width="720" height="544" fill="#16131C"/><rect width="720" height="240" fill="{f}"/>'
    import random;r=random.Random(7)
    for _ in range(46): b+=f'<circle cx="{r.uniform(0,430):.0f}" cy="{r.uniform(4,130):.0f}" r="{r.choice([.6,.8,1.1])}" fill="#F2EBDD" opacity="{r.uniform(.3,.9):.2f}"/>'
    # the street: friends' homes
    b+='<path d="M0 206 Q200 186 440 204 V250 H0Z" fill="#1b1524"/>'
    b+=house('kyoto',-8,228,84,.72)+house('constantine',168,229,74,.85)+house('kl',252,229,104,.85)+house('oslo',300,229,72,.82)+house('saopaulo',372,229,84,.85)
    # cinema front
    D='';d,wa=G([(0,'#3a2036'),(1,'#5c3046')]);D+=d;d,inn=G([(0,'#ffe3ae'),(1,'#e79a62')]);D+=d;d,sig=G([(0,'#fff3d8'),(1,'#f3d6a4')]);D+=d;d,cu=G([(0,'#8f3f50'),(1,'#4a1d2b')]);D+=d
    b+=f'<defs>{D}<clipPath id="fa"><path d="M440 18 H720 V236 H440Z"/></clipPath></defs><g clip-path="url(#fa)"><rect x="440" y="18" width="280" height="220" fill="{wa}"/>'
    for y in range(18,240,12):
        b+=f'<path d="M440 {y} H720" stroke="#24111f" opacity=".5"/>'
        for x in range(440+(y//12%2)*13,720,26): b+=f'<path d="M{x} {y} v12" stroke="#24111f" opacity=".5"/>'
    b+='</g><rect x="432" y="12" width="288" height="9" rx="2" fill="#24141f"/>'
    b+=f'<g filter="url(#paint)"><rect x="528" y="92" width="176" height="144" fill="#2a1522"/><rect x="538" y="98" width="156" height="138" fill="{inn}"/><path d="M538 98 H572 Q566 170 552 236 H538Z M694 98 H660 Q666 170 680 236 H694Z" fill="{cu}"/></g>'
    # marquee
    b+=f'<path d="M444 88 H720 V98 H452Z" fill="#0b0710" opacity=".55" filter="url(#soft2)"/><g filter="url(#paint)"><rect x="440" y="36" width="284" height="50" rx="5" fill="#6b2738"/><rect x="450" y="44" width="280" height="34" rx="2" fill="{sig}"/></g>'
    b+='<text x="583" y="67.500" text-anchor="middle" font-size="20" font-weight="600" fill="#2a1522">so what we watching</text>'
    for x in range(447,720,13): b+=f'<circle cx="{x}" cy="40" r="1.9" fill="#ffe2a6"/><circle cx="{x}" cy="82" r="1.9" fill="#ffe2a6"/>'
    # ground + carpet
    d,f=G([(0,'#2c2130'),(.2,'#1c1722'),(1,'#111016')]);d2,cp=G([(0,'#A9656F'),(.5,'#A3636E'),(1,'#955863')]);b+=f'<defs>{d}{d2}</defs><rect y="230" width="720" height="314" fill="{f}"/>'
    b+='<path d="M0 272 H720 V280 H0Z" fill="#05060c" opacity=".5" filter="url(#soft2)"/>'
    b+=f'<g filter="url(#felt)"><path d="M-10 230 H730 V270 H-10Z" fill="{cp}"/></g><path d="M-2 233.500 H722 M-2 266.500 H722" stroke="#d9a49c" stroke-width="1.6" opacity=".55"/>'
    b+='<path d="M538 230 H694 L720 262 H500Z" fill="#ffd9a0" opacity=".10" filter="url(#soft)"/>'
    for n,x,y,h in guests:
        if x>535: b+=stand(n,x,y,h)
    # hoofprints: the way to go
    for i,x in enumerate(range(196,434,34) if prints else ()):
        y=244 if i%2 else 255
        o=.5+.5*i/7
        b+=f'<g transform="translate({x},{y}) rotate(90)" fill="#F2EBDD" opacity="{o:.2f}"><path d="M-5 5 Q-6.500 -4 -1.400 -8 Q-.8 0 -1.200 5.500 Q-3 7 -5 5Z"/><path d="M5 5 Q6.500 -4 1.400 -8 Q.8 0 1.200 5.500 Q3 7 5 5Z"/></g>'
    # rope posts + doorman
    br='#C99A5B'
    for x in(452,520): b+=f'<g filter="url(#paint)"><rect x="{x-2}" y="202" width="4.500" height="33" rx="2" fill="{br}"/><circle cx="{x}" cy="200" r="4.500" fill="#e8c386"/><ellipse cx="{x}" cy="235" rx="9" ry="3" fill="#8b6638"/></g>'
    b+='<ellipse cx="486" cy="236" rx="22" ry="4" fill="#05060c" opacity=".5" filter="url(#soft2)"/>'
    b+=stand(bear,486,234,62,False)
    if open_: b+='<path d="M520 206 q7 14 1 27" fill="none" stroke="#5c1f30" stroke-width="6" stroke-linecap="round"/><path d="M520 205 q7 14 1 27" fill="none" stroke="#a8465a" stroke-width="3.6" stroke-linecap="round"/>'
    else: b+='<path d="M452 206 Q486 248 520 206" fill="none" stroke="#5c1f30" stroke-width="7" stroke-linecap="round"/><path d="M452 205 Q486 246 520 205" fill="none" stroke="#a8465a" stroke-width="4" stroke-linecap="round"/>'
    for n,x,y,h in guests:
        if x<=535: b+=stand(n,x,y,h)
    if not mac: return b
    # kerb stone for read me
    d,f=G([(0,'#84798e'),(1,'#766c82')]);b+=f'<defs>{d}</defs><ellipse cx="640" cy="459" rx="72" ry="5" fill="#05060c" opacity=".7" filter="url(#soft2)"/><g filter="url(#paint)"><path d="M582 415 H698 L707 424 H573Z" fill="#a397ae"/><rect x="573" y="423" width="134" height="34" rx="3" fill="{f}"/></g>'
    return page(720,544,b)
def door_mac(): return street()
def door_win():
    b='<rect width="596" height="432" fill="#120d16"/>'
    # cinema painting, screen centred
    h=400;w=h*2400/1018;b+=f'<image href="a/cinema.png" x="{298-w/2}" y="46" width="{w}" height="{h}"/>'
    d,f=G([(0,'#120d16'),(.40,'#120d16',1),(1,'#120d16',0)]);b+=f'<defs>{d}</defs><rect width="596" height="120" fill="{f}"/>'
    sx,sy=298-w/2+487/1500*w,46+87/636*h;sw,sh=(1016-487)/1500*w,(978-723)/636*h
    b+=f'<defs><clipPath id="sc"><rect x="{sx+1}" y="{sy+1}" width="{sw-2}" height="{sh-2}" rx="2"/></clipPath></defs><g clip-path="url(#sc)"><image href="a/still.png" x="{sx}" y="{sy-8}" width="{sw}" height="{sh+16}" preserveAspectRatio="xMidYMid slice" opacity=".93"/></g>'
    for n,x,y,s in(('sheep-laugh',150,300,58),('cactus-hype',432,302,64),('bear-happy',88,330,72),('penguin-happy',252,322,70),('owl-happy',344,328,70)): b+=stand(n,x,y,s)
    # the ghost skips the door
    b+='<defs><linearGradient id="gm" x1="0" y1="0" x2="1" y2="0"><stop offset=".42" stop-color="#fff"/><stop offset=".72" stop-color="#fff" stop-opacity=".10"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><mask id="gg"><rect x="478" y="150" width="110" height="130" fill="url(#gm)"/></mask></defs>'
    b+='<g mask="url(#gg)">'+F('ghost-smirk',482,158,102)+'</g>'
    for q in(1,1.32,1.64): b+=f'<ellipse cx="549" cy="212" rx="{17*q}" ry="{50*q}" fill="none" stroke="#cfc8d8" stroke-width="1.3" opacity="{.42/q**2:.2f}"/>'
    d,f=G([(0,'#120d16',0),(.5,'#120d16',.75),(1,'#120d16',.96)]);b+=f'<defs>{d}</defs><rect y="318" width="596" height="114" fill="{f}"/>'
    return page(596,432,b)
if __name__=='__main__':
    for n,fn in dict(sea_mac=sea_mac,sea_win=sea_win,row_mac=row_mac,row_win=row_win,door_mac=door_mac,door_win=door_win).items(): Path(n+'.html').write_text(fn())
