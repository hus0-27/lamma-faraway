from art import *
def fade(y,h,a0,a1,c='#0E0D12'):
    d,f=G([(0,c,a0),(1,c,a1)]);return f'<defs>{d}</defs><rect y="{y}" width="596" height="{h}" fill="{f}"/>'
def ext(sc,oy,guests,open_,bear,left):
    """the cinema front, same street as on the Mac"""
    ox=596-720*sc;g=oy+230*sc
    d,f=G([(0,'#0E0D12'),(.5,'#2a2042'),(1,'#6a4263')]);b=f'<defs>{d}</defs><rect width="596" height="432" fill="#121016"/><rect width="596" height="{g}" fill="{f}"/>'
    import random;r=random.Random(3)
    pts=[p for p in((r.uniform(0,480),r.uniform(6,oy+62)) for _ in range(90)) if not(p[0]<350 and p[1]<74) and not(p[0]>330 and p[1]>60)][:34]
    for px,py in pts: b+=f'<circle cx="{px:.0f}" cy="{py:.0f}" r="{r.choice([.6,.8,1.1])}" fill="#F2EBDD" opacity="{r.uniform(.25,.8):.2f}"/>'
    b+=f'<g transform="translate({ox},{oy}) scale({sc})">'
    if ox>0: b+=f'<rect x="-80" y="206" width="90" height="30" fill="#1b1524"/>'
    body=street(False,open_,bear,guests,prints=False)
    # its own sky and backdrop are drawn above, wider
    i=body.index('<path d="M0 206');body=body[i:].replace('M0 206 Q200 186','M-90 208 Q200 186').replace('V250 H0Z','V250 H-90Z').replace('M-10 230 H730 V270 H-10Z','M-100 230 H730 V270 H-100Z').replace('M-2 233.500 H722 M-2 266.500 H722','M-100 233.500 H722 M-100 266.500 H722').replace('<rect y="230" width="720" height="314"','<rect x="-100" y="230" width="830" height="314"').replace('M0 272 H720 V280 H0Z','M-100 272 H720 V280 H-100Z')
    return b+body+'</g>'
def ready():
    b=ext(.76,70,[('llama-idle',418,262,58)],False,'bear-idle',True)
    b+=fade(277,30,0,.9)+'<rect y="306.500" width="596" height="126" fill="#0E0D12" opacity=".9"/>'
    return page(596,432,b)
def c1():
    b=ext(.92,70,[('owl-happy',300,262,56),('cat-happy',372,262,54),('sheep-happy',226,262,54),('llama-hype',590,256,62),('popcorn-happy',664,254,48)],True,'bear-happy',True)
    b+=fade(326,40,0,.8)+'<rect y="365.500" width="596" height="70" fill="#0E0D12" opacity=".8"/>'
    return page(596,432,b)
def row(seats,light=0,extra='',bar=True):
    H=286;b='<rect width="596" height="432" fill="#16131C"/>';xs=[0,119,238,358,477,596]
    ws=[('#1d3337','#31504f','leaf','#122529'),('#43222f','#663741','stripe','#2e1521'),('#26223c','#3d3659','dot','#19162b'),('#4c3722','#6d5030','tile','#2f2013'),('#1f2b42','#334563','stripe','#141c2d')]
    for i,(a,c,p,pc) in enumerate(ws): b+=wall(20+i,xs[i],xs[i+1]-xs[i],H,a,c,p,pc)
    for x in xs[1:-1]: b+=f'<rect x="{x-2}" width="4" height="{H}" fill="#0E0D12" opacity=".8"/>'
    d,f=G([(0,'#4b3640'),(.3,'#231b25'),(1,'#0E0D12')]);b+=f'<defs>{d}</defs><rect y="{H}" width="596" height="150" fill="{f}"/><rect y="{H-6}" width="596" height="6" fill="#1b1520"/>'
    for x,k in zip((38,158,277,397,516),('day','dusk','night','rain','night')): b+=window(x,88,42,44,k)
    K=[('bed',60,74),('arm',178,86),('plastic',298,88),('bean',417,86),('cinema',537,84)];L=[]
    for (kind,cx,s),n in zip(K,seats):
        bk,fr=chair(kind,cx,314,104);L.append((bk,(F(n,cx-s/2,272-s*.78,s) if n and not n.startswith('ticket') else ''),fr))
        if n and n.startswith('ticket'): L[-1]=(bk,'',fr+f'<g transform="translate({cx},250) rotate(-7)"><image href="f/{n}.png" x="-27" y="-27" width="54" height="54"/></g>')
    b+=''.join(x+y+z for x,y,z in L)
    # one long shade from the top, so the words sit calm and no edge shows
    d,f=G([(0,'#0E0D12',.90),(.22,'#0E0D12',.50+.22*light),(.6,'#0E0D12',.10+.40*light),(1,'#0E0D12',.04*light)]);b+=f'<defs>{d}</defs><rect width="596" height="330" fill="{f}"/>'
    if light: b+='<path d="M40 346 H556 L600 226 H-4Z" fill="#ffd9a0" opacity=".30" filter="url(#haze)" style="mix-blend-mode:soft-light"/><path d="M60 350 H536 L560 296 H36Z" fill="#ffd9a0" opacity=".16" filter="url(#haze)"/>'
    b+=extra+fade(318,60,0,.95)+'<rect y="378" width="596" height="54" fill="#0E0D12" opacity=".95"/>'
    return page(596,432,b)
def c2(): return row(['penguin-sleepy','bear-happy','','cat-happy','ticket-shy'],0)
def c3():
    e='<g fill="none" stroke="#F2EBDD" stroke-width="3" stroke-linecap="round" stroke-dasharray=".1 8.4"><path d="M8 196 C24 146 58 148 70 190"/><path d="M90 192 C106 142 148 142 170 172"/></g>'
    e+='<g transform="rotate(14 238 172)">'+F('llama-shook',190,118,98)+'</g>'
    for k in((214,238,.9,10),(246,232,.8,60),(268,222,.75,-30),(280,300,.8,20),(196,302,.7,50),(330,306,.8,0)): e+=kernel(*k)
    return row(['penguin-sleepy','bear-sus','','cat-sus','popcorn-shook'],0,e)
def c4(): return row(['penguin-wow','bear-wow','llama-wow','cat-wow','popcorn-wow'],1)
def hall(front,ghost=True,still=.93,cover=(318,.75,.96),pre=''):
    b='<rect width="596" height="432" fill="#120d16"/>';h=400;w=h*2400/1018
    b+=f'<image href="a/cinema.png" x="{298-w/2}" y="46" width="{w}" height="{h}"/>'
    d,f=G([(0,'#120d16'),(.40,'#120d16',1),(1,'#120d16',0)]);b+=f'<defs>{d}</defs><rect width="596" height="120" fill="{f}"/>'
    sx,sy=298-w/2+487/1500*w,46+87/636*h;sw,sh=(1016-487)/1500*w,(978-723)/636*h
    if still: b+=f'<defs><clipPath id="sc"><rect x="{sx+1}" y="{sy+1}" width="{sw-2}" height="{sh-2}" rx="2"/></clipPath></defs><g clip-path="url(#sc)"><image href="a/still.png" x="{sx}" y="{sy-8}" width="{sw}" height="{sh+16}" preserveAspectRatio="xMidYMid slice" opacity="{still}"/></g>'
    b+=pre
    for n,x,y,s in front: b+=stand(n,x,y,s)
    if ghost:
        b+='<defs><linearGradient id="gm" x1="0" y1="0" x2="1" y2="0"><stop offset=".42" stop-color="#fff"/><stop offset=".72" stop-color="#fff" stop-opacity=".10"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><mask id="gg"><rect x="478" y="150" width="110" height="130" fill="url(#gm)"/></mask></defs><g mask="url(#gg)">'+F('ghost-smirk',482,158,102)+'</g>'
        for q in(1,1.32,1.64): b+=f'<ellipse cx="549" cy="212" rx="{17*q}" ry="{50*q}" fill="none" stroke="#cfc8d8" stroke-width="1.3" opacity="{.42/q**2:.2f}"/>'
    y0,a,z=cover;d,f=G([(0,'#120d16',0),(.5,'#120d16',a),(1,'#120d16',z)]);b+=f'<defs>{d}</defs><rect y="{y0}" width="596" height="{432-y0}" fill="{f}"/>'
    return b,(sx,sy,sw,sh)
def c5(): 
    b,_=hall([('sheep-laugh',150,300,58),('cat-happy',452,300,56),('bear-happy',88,330,72),('penguin-happy',210,326,68),('llama-laugh',300,326,76),('popcorn-happy',384,328,70)])
    return page(596,432,b)
def c6():
    """lights down: seen from the last row, everybody a shadow against the film"""
    b,(sx,sy,sw,sh)=hall([],False,1,(330,.6,.96))
    b+=f'<path fill-rule="evenodd" d="M0 0 H596 V432 H0Z M{sx} {sy} h{sw} v{sh} h{-sw}Z" fill="#0b0812" opacity=".74"/>'
    b+=f'<path d="M{sx-6} {sy+sh+6} H{sx+sw+6} L{sx+sw+90} 372 H{sx-90}Z" fill="#ffb27a" opacity=".16" filter="url(#haze)"/>'
    b+='<defs><filter id="sil" color-interpolation-filters="sRGB" x="-20%" y="-20%" width="140%" height="140%"><feColorMatrix in="SourceAlpha" values="0 0 0 0 .055 0 0 0 0 .038 0 0 0 0 .075 0 0 0 1 0" result="k"/><feColorMatrix in="SourceAlpha" values="0 0 0 0 .96 0 0 0 0 .66 0 0 0 0 .47 0 0 0 1 0" result="w"/><feOffset in="w" dy="-1.4" result="wo"/><feGaussianBlur in="wo" stdDeviation=".5" result="wb"/><feMerge><feMergeNode in="wb"/><feMergeNode in="k"/></feMerge></filter></defs>'
    for n,x,y,h in(('bear-blank',66,392,104),('cat-blank',176,398,96),('llama-blank',292,400,132),('penguin-blank',404,396,104),('sheep-blank',524,392,104)): b+=f'<g filter="url(#sil)">{stand(n,x,y,h,False)}</g>'
    # one phone is allowed
    b+='<g transform="translate(446,318) rotate(9)"><rect x="-11" y="-20" width="22" height="40" rx="4" fill="#0e0a14" stroke="#f5a878" stroke-width=".8"/><clipPath id="ph"><rect x="-9" y="-17" width="18" height="34" rx="2"/></clipPath><image href="a/still.png" x="-34" y="-17" width="68" height="34" preserveAspectRatio="xMidYMid slice" clip-path="url(#ph)"/></g>'
    b+=fade(352,24,0,.9,'#0b0812')+'<rect y="375.500" width="596" height="57" fill="#0b0812" opacity=".95"/>'
    return page(596,432,b)
def done():
    bk,fr=chair('cinema',298,318,112);tk='<g transform="translate(298,250) rotate(-7)"><image href="f/ticket-love.png" x="-30" y="-30" width="60" height="60"/></g>'
    b,_=hall([('sheep-laugh',146,296,56),('cactus-hype',452,298,60),('bear-happy',84,322,68),('penguin-happy',196,318,64),('cat-happy',398,318,62),('owl-happy',512,322,64)],False,.93,(312,.86,.98))
    i=b.rindex('<defs>');b=b[:i]+bk+fr+tk+b[i:]
    return page(596,432,b)
def oops():
    b='<rect width="596" height="432" fill="#16131C"/>';H=268
    b+=wall(40,330,266,H,'#26223c','#3d3659','dot','#1b182d')
    d,f=G([(0,'#16131C',1),(1,'#16131C',0)],1,0);b+=f'<defs>{d}</defs><rect x="330" width="110" height="{H}" fill="{f}"/>'
    d,f=G([(0,'#4b3640'),(.35,'#231b25'),(1,'#16131C')]);b+=f'<defs>{d}</defs><rect x="330" y="{H}" width="266" height="164" fill="{f}"/><rect x="330" y="{H-6}" width="266" height="6" fill="#1b1520"/>'
    d,f=G([(0,'#16131C',1),(1,'#16131C',0)],1,0);b+=f'<defs>{d}</defs><rect x="330" y="{H-6}" width="130" height="170" fill="{f}"/>'
    # stool with the television on it, face off
    bs,fs=chair('stool',506,306,96);b+=fs+f'<ellipse cx="506" cy="266" rx="30" ry="4" fill="#07060b" opacity=".5"/>'+stand('tv-sleepy',506,268,86,False)
    # socket, and the plug that is no longer in it
    b+='<rect x="560" y="196" width="24" height="24" rx="5" fill="#d9d0d6"/><circle cx="568" cy="208" r="2" fill="#4a4257"/><circle cx="576" cy="208" r="2" fill="#4a4257"/>'
    b+='<path d="M538 256 C566 262 566 300 540 318 C508 338 470 306 446 324" fill="none" stroke="#0a0810" stroke-width="6" opacity=".5" transform="translate(0,3)"/><path d="M538 256 C566 262 566 300 540 318 C508 338 470 306 446 324" fill="none" stroke="#cfc3b4" stroke-width="3.4" stroke-linecap="round"/>'
    b+='<g transform="translate(440,327) rotate(152)"><rect x="-2" y="-7" width="17" height="14" rx="4" fill="#e6dccb"/><rect x="14" y="-5" width="8" height="2.600" rx="1" fill="#a79d8f"/><rect x="14" y="2.400" width="8" height="2.600" rx="1" fill="#a79d8f"/></g>'
    b+=stand('llama-sad',408,316,92)
    b+=fade(340,40,0,.9)+'<rect y="379.500" width="596" height="53" fill="#0E0D12" opacity=".9"/>'
    return page(596,432,b)
def corner():
    # 320 x 320; the simple llama, because stripes blur at 58
    return f'''<!doctype html><meta charset=utf8><style>*{{margin:0}}</style><img src="a/mark-small.svg" style="display:block;width:320px;height:320px">'''
S=dict(ready=ready,c1=c1,c2=c2,c3=c3,c4=c4,c5=c5,c6=c6,done=done,oops=oops)
if __name__=='__main__':
    import sys
    for n in(sys.argv[1:] or S): Path(f'w_{n}.html').write_text(S[n]())
