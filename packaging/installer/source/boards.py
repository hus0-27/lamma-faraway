"""Small parts shared by the pages: icons, buttons, bars."""
import json,sys
from pathlib import Path
SANS="'IBM Plex Sans',system-ui,sans-serif"
MAC="-apple-system,BlinkMacSystemFont,'SF Pro Text','Helvetica Neue',sans-serif"
WIN="'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif"
U=None
def img(k): return U[k] if U else {'icon':'a/icon_512.png','mark':'a/mark_256.png'}.get(k) or (f'f/{k[2:]}.png' if k.startswith('f/') else f'out/{k}.png')
FOLDER='''<svg width="128" height="128" viewBox="0 0 128 128" role="img" aria-label="Applications folder, shown for the mockup" style="position:absolute;left:0;top:0"><path d="M13 34a8 8 0 0 1 8-8h27c3 0 5 1 7 3l5 5h47a8 8 0 0 1 8 8v10H13z" fill="#3f9fd6"></path><rect x="13" y="41" width="102" height="66" rx="8" fill="#6cc3f0"></rect><path d="M13 49a8 8 0 0 1 8-8h86a8 8 0 0 1 8 8v2a8 8 0 0 0-8-8H21a8 8 0 0 0-8 8z" fill="#a5defa"></path><g stroke="#3f9fd6" stroke-width="5" stroke-linecap="round" fill="none"><path d="M67 57 52 85M61 57l16 28M47 77h34"></path></g></svg>'''
DOC='''<svg width="128" height="128" viewBox="0 0 128 128" role="img" aria-label="Text file, shown for the mockup" style="position:absolute;left:0;top:0"><path d="M27 14a5 5 0 0 1 5-5h45l24 24v80a5 5 0 0 1-5 5H32a5 5 0 0 1-5-5z" fill="#f4f3f6"></path><path d="M77 9l24 24H82a5 5 0 0 1-5-5z" fill="#cfccd6"></path><g stroke="#a7a3b2" stroke-width="3.5" stroke-linecap="round"><path d="M40 48h46M40 60h48M40 72h42M40 84h48M40 96h28"></path></g></svg>'''
def icon(cx,cy,inner,name,color):
    return f'<div style="position:absolute;left:{cx-64}px;top:{cy-64}px;width:128px;height:128px">{inner}<div style="position:absolute;left:-26px;top:66px;margin-top:62px;width:180px;text-align:center;font:400 13px/18px {MAC};color:{color}">{name}</div></div>'
def btn(t,main): 
    c='background:#FFB547;color:#16131C;font-weight:600' if main else 'background:#34303C;color:#CFC8D8'
    return f'<span style="box-sizing:border-box;height:22px;padding:0 7px;border-radius:6px;font-size:13px;line-height:22px;white-space:nowrap;{c}">{t}</span>'
bar=lambda w:f'<span style="display:block;width:{w}px;height:4px;border-radius:2px;background:#5a5466"></span>'
def picts(k):
    card='box-sizing:border-box;position:relative;width:100%;height:58px;border-radius:10px;background:#24212B;border:1px solid #34303C;padding:7px 8px'
    p1=f'<div style="{card};display:flex;flex-direction:column;justify-content:space-between"><div style="display:flex;align-items:center;gap:6px"><img src="{img("icon")}" alt="" style="width:18px;height:18px"><div style="display:flex;flex-direction:column;gap:3px">{bar(74)}{bar(52)}</div></div><div style="display:flex;gap:6px">{btn("Done",1)}{btn("Move to Trash",0)}</div></div>'
    p2=f'<div style="{card};display:flex;align-items:flex-end;justify-content:space-between"><svg width="16" height="42" viewBox="0 0 16 42" fill="none" stroke="#CFC8D8" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 4v32M3 31l5 5 5-5"></path></svg><div style="display:flex;flex-direction:column;align-items:flex-end;gap:7px"><div style="display:flex;flex-direction:column;gap:3px;align-self:flex-start">{bar(86)}{bar(60)}</div>{btn("Open Anyway",1)}</div></div>'
    faces={'sea':['penguin-laugh','llama-hype','sheep-happy'],'row':['cat-happy','llama-happy','popcorn-laugh'],'door':['bear-happy','llama-hype','owl-happy']}[k]
    p3='<div style="position:relative;width:154px;height:58px;display:flex;align-items:flex-end;gap:0">'+''.join(f'<img src="{img("f/"+f)}" alt="" style="width:54px;height:54px">' for f in faces)+'</div>'
    return p1,p2,p3
def mac(k,P,head,joke,color='#fff'):
    ps=picts(k)
    t=['Open it from Applications. macOS stops it: press Done, not Move to Trash.','Open System Settings, Privacy &amp; Security. Scroll down, press Open Anyway.','That’s it. It opens normally from then on.']
    steps=''.join(f'<li style="width:{(166,190,154)[i]}px;flex:none;display:flex;flex-direction:column;gap:7px">{ps[i]}<div style="display:flex;gap:6px;font-size:13px;line-height:17px;color:#F2EBDD"><span style="font-weight:600">{i+1}</span><span>{t[i]}</span></div></li>' for i in range(3))
    (lx,ly),(ax,ay),(rx,ry)=P
    return f'''<div style="width:720px;border-radius:11px;overflow:hidden;box-shadow:0 0 0 1px #34303C, 0 18px 40px rgba(0,0,0,.45);background:#24212B">
<div style="height:28px;position:relative;font:600 13px/28px {MAC};color:#CFC8D8;text-align:center"><svg width="60" height="28" viewBox="0 0 60 28" aria-hidden="true" style="position:absolute;left:2px;top:0"><circle cx="14" cy="14" r="6" fill="#ff5f57"></circle><circle cx="34" cy="14" r="6" fill="#febc2e"></circle><circle cx="54" cy="14" r="6" fill="#28c840"></circle></svg>Lamma Faraway</div>
<div style="position:relative;width:720px;height:480px;overflow:hidden"><img src="{img(k+'_mac')}" alt="" style="position:absolute;left:0;top:0;width:720px;height:544px">
{joke}
<div style="position:absolute;left:28px;top:300px;width:540px"><h2 style="margin:0;font-size:16px;line-height:21px;font-weight:600;color:#F2EBDD">{head}</h2><p style="margin:0;font-size:13px;line-height:18px;color:#CFC8D8">Lamma has no paid Apple signature, that’s all. Nothing is wrong.</p>
<ol style="margin:8px 0 0;padding:0;list-style:none;display:flex;gap:14px">{steps}</ol></div>
{icon(lx,ly,f'<img src="{img("icon")}" alt="Lamma app icon" style="position:absolute;left:0;top:0;width:128px;height:128px">','Lamma Faraway',color)}
{icon(ax,ay,FOLDER,'Applications',color)}
{icon(rx,ry,DOC,'Read me first',color)}
</div></div>'''
def win(k,title,line,pct):
    return f'''<div style="width:596px;border-radius:8px;overflow:hidden;box-shadow:0 0 0 1px #34303C, 0 18px 40px rgba(0,0,0,.45);background:#0E0D12;font-family:{WIN}">
<div style="height:32px;display:flex;align-items:center;gap:8px;padding:0 0 0 10px;font-size:12px;color:#CFC8D8"><img src="{img('icon')}" alt="" style="width:18px;height:18px"><span style="flex:1">Set up Lamma Faraway</span><svg width="138" height="32" viewBox="0 0 138 32" fill="none" stroke="#CFC8D8" aria-hidden="true"><path d="M18 16h10"></path><rect x="64.500" y="11.500" width="9" height="9" rx="1" opacity=".4"></rect><path d="M110 11l10 10M120 11l-10 10"></path></svg></div>
<div style="position:relative;width:596px;height:432px;overflow:hidden"><img src="{img(k+'_win')}" alt="" style="position:absolute;left:0;top:0;width:596px;height:432px">
<h2 style="position:absolute;left:24px;top:16px;margin:0;font-size:20px;line-height:26px;font-weight:600;color:#F2EBDD">{title}</h2>
<p style="position:absolute;left:24px;top:44px;margin:0;font-size:14px;line-height:20px;color:#CFC8D8">{line}</p>
<div style="position:absolute;right:20px;top:14px;width:58px;height:58px"><img src="{img('mark')}" alt="Lamma logo" style="position:absolute;left:2px;top:2px;width:54px;height:54px"></div>
<div style="position:absolute;left:24px;top:372px;width:548px;height:5px;border-radius:3px;background:#34303C"><div style="width:{pct}%;height:5px;border-radius:3px;background:#F2EBDD"></div></div>
<button type="button" style="position:absolute;right:24px;top:392px;width:90px;height:28px;border-radius:5px;border:1px solid #34303C;background:#24212B;color:#F2EBDD;font:400 13px/26px {WIN};padding:0">Cancel</button>
</div></div>'''
