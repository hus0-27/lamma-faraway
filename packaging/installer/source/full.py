"""Step 2: every page and state. python3 full.py  -> local previews;  python3 full.py final -> canvas files"""
import json,sys,re
from pathlib import Path
_a=[a for a in sys.argv[1:] if a=="final"];_s=sys.argv;sys.argv=[_s[0]]
import boards as B;sys.argv=_s
FINAL=bool(_a);U=json.load(open('urls.json')) if FINAL else None
def img(k):
    if U: return U[k]
    return {'icon':'a/icon_512.png','corner':'out/corner.png'}.get(k) or (f'f/{k[2:]}.png' if k.startswith('f/') else f'out/{k}.png')
SANS,MAC,WIN=B.SANS,B.MAC,B.WIN
WOOL,T2,NIGHT='#F2EBDD','#CFC8D8','#0E0D12'
FR='box-shadow:0 0 0 1px #34303C, 0 18px 40px rgba(0,0,0,.45)'
# ---------------- mac
CARD='box-sizing:border-box;position:relative;width:100%;height:58px;border-radius:10px;background:#24212B;border:1px solid #34303C;padding:7px 8px'
face=lambda f,s,e='':f'<img src="{img("f/"+f)}" alt="" style="width:{s}px;height:{s}px;{e}">'
def steps():
    b=B.btn;ln=B.bar
    p1=f'<div style="{CARD};display:flex;flex-direction:column;justify-content:space-between"><div style="display:flex;align-items:center;gap:6px;height:18px"><img src="{img("icon")}" alt="" style="width:18px;height:18px"><div style="display:flex;flex-direction:column;gap:3px">{ln(66)}{ln(46)}</div></div><div style="display:flex;gap:6px">{b("Done",1)}{b("Move to Trash",0)}</div>{face("bear-sus",26,"position:absolute;right:6px;top:1px")}</div>'
    p2=f'<div style="{CARD};display:flex;align-items:flex-end;justify-content:space-between"><svg width="16" height="42" viewBox="0 0 16 42" fill="none" stroke="#CFC8D8" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 4v32M3 31l5 5 5-5"></path></svg><div style="display:flex;flex-direction:column;align-items:flex-end;gap:7px"><div style="display:flex;flex-direction:column;gap:3px;align-self:flex-start">{ln(66)}{ln(46)}</div>{b("Open Anyway",1)}</div>{face("bear-wow",26,"position:absolute;right:6px;top:1px")}</div>'
    p3='<div style="position:relative;width:154px;height:58px;display:flex;align-items:flex-end;gap:0">'+face('bear-happy',52)+face('llama-hype',52)+face('owl-happy',52)+'</div>'
    t=['Open it from Applications. macOS stops it: press Done, not Move to Trash.','In System Settings, Privacy &amp; Security, scroll down. Press Open Anyway, then confirm.','That’s it. It opens normally from then on.']
    return ''.join(f'<li style="width:{(169,198,154)[i]}px;flex:none;display:flex;flex-direction:column;gap:7px">{p}<div style="display:flex;gap:6px;font-size:13px;line-height:17px;color:{WOOL}"><span style="font-weight:600">{i+1}</span><span>{t[i]}</span></div></li>' for i,p in enumerate((p1,p2,p3)))
def bub(side,y,t):
    c='right:298px;border:1px solid #4a4456;background:#24212B;color:#F2EBDD;border-radius:12px 12px 3px 12px' if side=='r' else 'left:180px;background:#F2EBDD;color:#16131C;border-radius:12px 12px 12px 3px'
    return f'<div style="position:absolute;top:{y}px;{c};padding:0 10px;font-size:14px;line-height:25px;font-weight:500;white-space:nowrap">{t}</div>'
def picture():
    return f'''<img src="{img('door_mac')}" alt="A cinema door at night. A bear guards it with a rope, hoofprints cross the carpet towards it" style="position:absolute;left:0;top:0;width:720px;height:544px">
{bub('r',12,'First name?')}{bub('l',41,'Lamma.')}{bub('r',70,'Last name?')}{bub('l',99,'Faraway.')}
<div style="position:absolute;left:28px;top:300px;width:540px"><h2 style="margin:0;font-size:16px;line-height:21px;font-weight:600;color:{WOOL}">Keep this window open. The doorman stops Lamma, once.</h2><p style="margin:0;font-size:13px;line-height:18px;color:{T2}">Lamma has no paid Apple signature, that’s all. Nothing is wrong.</p>
<ol style="margin:8px 0 0;padding:0;list-style:none;display:flex;gap:9px">{steps()}</ol></div>'''
def icons(c):
    return B.icon(104,170,f'<img src="{img("icon")}" alt="Lamma app icon" style="position:absolute;left:0;top:0;width:128px;height:128px">','Lamma Faraway',c)+B.icon(616,170,B.FOLDER,'Applications',c)+B.icon(640,365,B.DOC,'Read me first',c)
def mac(light):
    bar,tx=('#E9E7EC','#3a3642') if light else ('#24212B',T2)
    return f'''<div style="width:720px;border-radius:11px;overflow:hidden;{FR};background:{bar}">
<div style="height:28px;position:relative;font:600 13px/28px {MAC};color:{tx};text-align:center"><svg width="60" height="28" viewBox="0 0 60 28" aria-hidden="true" style="position:absolute;left:2px;top:0"><circle cx="14" cy="14" r="6" fill="#ff5f57"></circle><circle cx="34" cy="14" r="6" fill="#febc2e"></circle><circle cx="54" cy="14" r="6" fill="#28c840"></circle></svg>Lamma Faraway</div>
<div style="position:relative;width:720px;height:480px;overflow:hidden">{picture()}{icons('#000' if light else '#fff')}</div></div>'''
def macpic():
    def m(x,y,t,ty): return f'<g fill="none" stroke="#2EE6C5" stroke-width="1.5"><rect x="{x-64}" y="{y-64}" width="128" height="128" rx="28" stroke-dasharray="5 5"></rect><path d="M{x-9} {y}h18M{x} {y-9}v18"></path></g><rect x="{x-34}" y="{y+14}" width="68" height="22" rx="6" fill="#0E0D12"></rect><text x="{x}" y="{y+29.5}" text-anchor="middle" font-size="13" font-weight="600" fill="#F2EBDD">{x}, {y}</text>'
    return f'''<div style="position:relative;width:720px;height:544px;overflow:hidden;{FR}">{picture()}<svg width="720" height="544" viewBox="0 0 720 544" role="img" aria-label="Icon centres and the line where the window ends" style="position:absolute;left:0;top:0;font-family:{SANS}">{m(104,170,'Lamma',0)}{m(616,170,'Applications',0)}{m(640,365,'Read me first',0)}<path d="M0 480H720" stroke="#2EE6C5" stroke-width="1.5" stroke-dasharray="5 5"></path><text x="28" y="504" font-size="13" fill="#CFC8D8">The window ends here. 64 more points, just in case, with nothing in them.</text></svg></div>'''
# ---------------- windows
def button(t,right,main=False,w=92):
    c=f'border:1px solid #FFB547;background:#FFB547;color:#16131C;font:600 13px/26px {WIN}' if main else f'border:1px solid #423d4c;background:#24212B;color:{WOOL};font:400 13px/26px {WIN}'
    return f'<button type="button" style="position:absolute;right:{right}px;top:392px;width:{w}px;height:28px;border-radius:5px;{c};padding:0">{t}</button>'
def check(t,y): return f'<label style="position:absolute;left:24px;top:{y}px;display:flex;align-items:center;gap:9px;font-size:14px;line-height:20px;color:{WOOL}"><input type="checkbox" checked style="appearance:none;-webkit-appearance:none;margin:0;width:18px;height:18px;border-radius:4px;border:1px solid #F2EBDD;background:#F2EBDD url(&quot;data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 18 18\' fill=\'none\' stroke=\'%2316131C\' stroke-width=\'2\' stroke-linecap=\'round\' stroke-linejoin=\'round\'%3E%3Cpath d=\'M4.500 9.300l3 3 6-6.300\'/%3E%3C/svg%3E&quot;)">{t}</label>'
def check(t,y): return f'<div style="position:absolute;left:24px;top:{y}px;display:flex;align-items:center;gap:9px;font-size:14px;line-height:20px;color:{WOOL}"><svg width="18" height="18" viewBox="0 0 18 18" role="img" aria-label="Ticked" fill="none"><rect x=".5" y=".5" width="17" height="17" rx="4" fill="#F2EBDD"></rect><path d="M4.500 9.300l3 3 6-6.300" stroke="#16131C" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"></path></svg><span>{t}</span></div>'
def progress(p): return f'<div style="position:absolute;left:24px;top:372px;width:548px;height:5px;border-radius:3px;background:#34303C;overflow:hidden"><div style="width:{p};height:5px;border-radius:3px;background:{WOOL}"></div></div>'
def win(pic,title,line,body):
    return f'''<div style="width:596px;border-radius:8px;overflow:hidden;{FR};background:{NIGHT};font-family:{WIN}">
<div style="height:32px;display:flex;align-items:center;gap:8px;padding:0 0 0 10px;font-size:12px;color:{T2}"><img src="{img('icon')}" alt="" style="width:18px;height:18px"><span style="flex:1">Set up Lamma Faraway</span><svg width="138" height="32" viewBox="0 0 138 32" fill="none" stroke="{T2}" aria-hidden="true"><path d="M18 16h10"></path><rect x="64.500" y="11.500" width="9" height="9" rx="1" opacity=".4"></rect><path d="M110 11l10 10M120 11l-10 10"></path></svg></div>
<div style="position:relative;width:596px;height:432px;overflow:hidden">{pic if pic.startswith('<') else f'<img src="{img(pic)}" alt="" style="position:absolute;left:0;top:0;width:596px;height:432px">'}
<h2 style="position:absolute;left:24px;top:16px;margin:0;font-size:20px;line-height:26px;font-weight:600;color:{WOOL}">{title}</h2>
<p style="position:absolute;left:24px;top:44px;margin:0;font-size:14px;line-height:20px;color:{T2}">{line}</p>
<img src="{img('corner')}" alt="Lamma logo" style="position:absolute;right:20px;top:14px;width:58px;height:58px">
{body}</div></div>'''
C=button('Cancel',24)
READY=win('w_ready','Ready when you are','One click, and the bear lets everyone in.',f'''<div style="position:absolute;left:24px;top:286px;font-size:13px;line-height:18px;color:{T2}">Lamma will live here</div>
<div style="position:absolute;left:24px;top:307px;width:548px;display:flex;gap:8px"><div style="box-sizing:border-box;flex:1;height:28px;border:1px solid #423d4c;border-radius:5px;background:#16131C;color:{WOOL};font-size:13px;line-height:26px;padding:0 9px;white-space:nowrap">C:\\Users\\you\\AppData\\Local\\Programs\\Lamma Faraway</div><button type="button" style="width:92px;height:28px;border-radius:5px;border:1px solid #423d4c;background:#24212B;color:{WOOL};font:400 13px/26px {WIN};padding:0">Change</button></div>'''+check('Create a desktop shortcut',348)+button('Install',124,True)+C)
FILM=[('w_c1','Doors are open','Everyone’s on the list. Even the popcorn.',8),
      ('w_c2','Finding everyone a seat','Bring your own chair.',25),
      ('w_c3','The llama is late','Sorry. Excuse me. Sorry.',42),
      ('w_c4','Everyone’s watching','Don’t tell them it’s only a progress bar.',58),
      ('w_c5','Nearly full','The ghost didn’t use the door.',76),
      ('w_c6','Lights down','Phones away, please. Android can stay.',94)]
DONE=win('w_done','All set','We saved you a seat. Bring someone along.',check('Open Lamma Faraway',352)+button('Finish',24,True))
li=lambda n,t:f'<div style="display:flex;gap:9px"><span style="font-weight:600;width:9px;flex:none">{n}</span><span>{t}</span></div>'
OOPS=win('w_oops','That didn’t work','The llama tripped on a cable. Nothing was installed.',f'''<div style="position:absolute;left:24px;top:98px;width:318px;display:flex;flex-direction:column;gap:14px;font-size:14px;line-height:20px;color:{WOOL}"><div>Windows didn’t let Lamma write to the folder you chose.</div>
<div style="display:flex;flex-direction:column;gap:5px">{li(1,'Press Back.')}{li(2,'Pick another folder, or keep the one we suggest.')}{li(3,'Press Install again.')}</div>
<div style="color:{T2}">Still stuck? Write to contact@hesoken.com.</div></div>'''+button('Back',124,True)+button('Close',24))
def msg(title,head,text,btns):
    return f'''<div style="width:400px;border-radius:8px;overflow:hidden;{FR};background:#16131C;font-family:{WIN};color:{WOOL}"><div style="height:32px;display:flex;align-items:center;gap:8px;padding-left:10px;font-size:12px;color:{T2};background:{NIGHT}"><img src="{img('icon')}" alt="" style="width:18px;height:18px">{title}</div>
<div style="padding:18px 20px 20px;display:flex;flex-direction:column;gap:6px"><h2 style="margin:0;font-size:17px;line-height:24px;font-weight:600">{head}</h2><p style="margin:0;font-size:14px;line-height:20px;color:{T2}">{text}</p></div><div style="padding:0 20px 18px;display:flex;gap:8px;{'flex-direction:column' if len(btns)>2 else 'justify-content:flex-end'}">'''+''.join(f'<button type="button" style="box-sizing:border-box;height:32px;{"text-align:left;padding:0 12px" if len(btns)>2 else "width:92px;padding:0"};border-radius:5px;border:1px solid {"#FFB547" if m else "#423d4c"};background:{"#FFB547" if m else "#24212B"};color:{"#16131C" if m else WOOL};font:{600 if m else 400} 13px/20px {WIN}">{t}</button>' for t,m in btns)+'</div></div>'
MSGS=f'''<div style="display:flex;gap:40px;align-items:flex-start">{msg('Set up Lamma Faraway','Leave before the film?','Lamma isn’t installed yet. You can start again any time.',[('Yes',0),('No',1)])}
{msg('Set up Lamma Faraway','One file wouldn’t copy','An antivirus may be holding it. Wait a moment, then try again.',[('Try again',1),('Skip this file (not recommended)',0),('Stop installing',0)])}
<div style="width:356px;display:flex;flex-direction:column;gap:16px;font-size:14px;line-height:20px;color:{WOOL}"><h2 style="margin:0;font-size:17px;line-height:24px;font-weight:600">“That didn’t work”, two other reasons</h2><div>There isn’t enough room on this disk. Free some space, or press Back and pick another disk.</div><div>Lamma is still open. Close it, press Back, then Install.</div></div></div>'''
CORNER=f'''<div style="display:flex;gap:40px;align-items:flex-end"><img src="{img('corner')}" alt="Corner picture at 320" style="width:320px;height:320px;background:#16131C"><div style="display:flex;flex-direction:column;gap:12px;align-items:flex-start"><img src="{img('corner')}" alt="Corner picture at 58" style="width:58px;height:58px;background:#16131C"><span style="font-size:14px;line-height:20px;color:{T2}">Real size, 58</span></div></div>'''
PAD=40
def play():
    pics=''.join(f'<img src="{img(k)}" alt="" style="position:absolute;left:0;top:0;width:596px;height:432px;opacity:{{{{o{i}}}}}">' for i,k in enumerate([f[0] for f in FILM]+['w_done']))
    w=win(pics,'{{title}}','{{line}}','<sc-if value="{{copying}}" hint-placeholder-val="{{ true }}">'+progress('{{pct}}')+C+'</sc-if><sc-if value="{{finished}}" hint-placeholder-val="{{ false }}">'+check('Open Lamma Faraway',352)+button('Finish',24,True)+'</sc-if>')
    b=lambda t,f:f'<button type="button" onClick="{{{{{f}}}}}" style="height:44px;padding:0 18px;border-radius:14px;border:0;background:#24212B;color:{WOOL};font:500 15px/44px {SANS};cursor:pointer">{t}</button>'
    return f'<div style="display:flex;flex-direction:column;gap:20px">{w}<div style="display:flex;align-items:center;gap:10px"><span style="font-size:15px;color:{T2};margin-right:6px">Try an install of</span>{b("3 seconds","a")}{b("20 seconds","b")}{b("1 minute","c")}</div></div>'
JS='''class Component extends DCLogic {
constructor(p) { super(p); this.state = { i: 0, pct: 0, done: false }; }
componentWillUnmount() { clearInterval(this.timer); }
run(seconds) {
  clearInterval(this.timer);
  const start = Date.now(); let i = 0, shown = start;
  this.setState({ i: 0, pct: 0, done: false });
  this.timer = setInterval(() => {
    const now = Date.now(), p = Math.min(1, (now - start) / 1000 / seconds);
    const want = Math.min(5, Math.floor(p * 6));
    if (want > i && now - shown >= 1200) { i = want; shown = now; }
    if (p >= 1) clearInterval(this.timer);
    this.setState({ i, pct: p, done: p >= 1 });
  }, 100);
}
renderVals() {
  const words = WORDS;
  const s = this.state, n = s.done ? 6 : s.i, v = { title: words[n][0], line: words[n][1], pct: Math.round(s.pct * 100) + '%', copying: !s.done, finished: s.done, a: () => this.run(3), b: () => this.run(20), c: () => this.run(60) };
  for (let k = 0; k < 7; k++) v['o' + k] = k === n ? 1 : 0;
  return v;
}
}'''.replace('WORDS',json.dumps([[f[1],f[2]] for f in FILM]+[['All set','We saved you a seat. Bring someone along.']],ensure_ascii=False))
EMPTY='class Component extends DCLogic {\nrenderVals() {\nreturn {};\n}\n}'
# name: (title, inner, w, h, js)
MW,MH,WW,WH=720+80,508+80,596+80,464+80
Bd={'mac-white-names':('Mac, white names',mac(False),MW,MH),'mac-black-names':('Mac, black names',mac(True),MW,MH),'mac-picture':('Mac, the whole picture and icon centres',macpic(),MW,544+80),
 'win-ready':('Ready',READY,WW,WH),'win-done':('Done',DONE,WW,WH),'win-something-went-wrong':('Something went wrong',OOPS,WW,WH),
 **{f'win-copying-{i+1}':(f'Copying {i+1}',win(k,t,l,progress(f'{p}%')+C),WW,WH) for i,(k,t,l,p) in enumerate(FILM)},
 'win-copying-play':('Copying, play it',play(),WW,WH+64),
 'win-messages':('Small messages',MSGS,1316,360),'win-corner':('Corner picture',CORNER,560,400)}
if __name__=='__main__':
    P=Path('canvas/project') if FINAL else Path('prev');P.mkdir(parents=True,exist_ok=True)
    for n,(t,inner,w,h) in Bd.items():
        body=f'<div style="width:{w}px;height:{h}px;box-sizing:border-box;padding:{PAD}px;background:#121017;font-family:{SANS};color:{WOOL}">\n{inner}\n</div>'
        js=JS if n.endswith('play') else EMPTY
        if FINAL:
            (P/f'{n}.dc.html').write_text(f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{t}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@400;500;600&amp;display=swap">
<style>
body{{margin:0}}
</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
{js}
</script>
</body>
</html>''')
        else:
            if n.endswith('play'): 
                body=re.sub(r'<sc-if value="\{\{finished.*?</sc-if>','',body).replace('{{title}}',FILM[0][1]).replace('{{line}}',FILM[0][2]).replace('{{pct}}','40%').replace('{{o0}}','1');body=re.sub(r'\{\{o\d\}\}','0',body)
            (P/f'{n}.html').write_text('<!doctype html><meta charset=utf8><base href="file:///home/claude/work/"><style>'+''.join(f"@font-face{{font-family:'IBM Plex Sans';font-weight:{a};src:url(a/IBMPlexSans-{f}.ttf)}}" for a,f in((400,'Regular'),(500,'Medium'),(600,'SemiBold')))+'body{margin:0}</style>'+body)
    # layout
    y=0;boards={};order=[];notes={}
    def line(names,y):
        x=0
        for n in names:
            t,_,w,h=Bd[n];boards[n+'.dc.html']={'x':x,'y':y,'w':w,'h':h,'title':t,'page':'full'};order.append(n+'.dc.html')
            if n.endswith('play'): boards[n+'.dc.html']['is_interactive']=True
            x+=w+80
        return y+max(Bd[n][3] for n in names)
    def head(i,t,y): notes[i]={'x':0,'y':y,'text':t,'kind':'title1','maxW':2400,'page':'full'};return y+230
    y=line(['mac-white-names','mac-black-names','mac-picture'],head('t1','Mac',0))
    y=line(['win-ready','win-copying-play','win-done','win-something-went-wrong'],head('t2','Windows, start to finish',y+180))
    y=line([f'win-copying-{i}' for i in(1,2,3)],head('t3','Windows, the six pictures while it copies',y+180))
    y=line([f'win-copying-{i}' for i in(4,5,6)],y+120)
    y=line(['win-messages','win-corner'],head('t4','Windows, the small things',y+180))
    json.dump(dict(boards=boards,order=order,notes=notes),open('layout.json','w'))
