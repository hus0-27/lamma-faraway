"""Makes every final picture from the scenes. Run from this folder: python3 final.py [out]
Needs: pip install playwright pillow imagequant, and Chrome."""
import sys,os,shutil
from pathlib import Path
from PIL import Image
import imagequant
from playwright.sync_api import sync_playwright
_out=sys.argv[1] if len(sys.argv)>1 else 'final';sys.argv=sys.argv[:1]   # full.py reads its own words from argv
import art,win,full
HERE=Path(__file__).resolve().parent;OUT=Path(_out).resolve()
(OUT/'mac').mkdir(parents=True,exist_ok=True);(OUT/'windows').mkdir(exist_ok=True);TMP=HERE/'_tmp';TMP.mkdir(exist_ok=True)
FONT="<style>"+''.join(f"@font-face{{font-family:'IBM Plex Sans';font-weight:{a};src:url(a/IBMPlexSans-{f}.ttf)}}" for a,f in((400,'Regular'),(500,'Medium'),(600,'SemiBold')))+'*{margin:0}</style>'
NAMES=dict(ready='back-ready',c1='back-copying-1',c2='back-copying-2',c3='back-copying-3',c4='back-copying-4',c5='back-copying-5',c6='back-copying-6',done='back-done',oops='back-error')
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=shutil.which('google-chrome') or shutil.which('chromium'),args=['--allow-file-access-from-files'])
    def shot(html,w,h,dsf,out,clear=False):
        f=HERE/'_page.html';f.write_text(html);pg=b.new_page(viewport={'width':w,'height':h},device_scale_factor=dsf);pg.goto(f.as_uri());pg.evaluate('document.fonts.ready');pg.wait_for_timeout(500);pg.screenshot(path=str(out),omit_background=clear);pg.close();f.unlink()
    # the scene behind the Mac words, then the whole Mac picture, words and all, no icons
    (HERE/'out').mkdir(exist_ok=True);shot(art.door_mac(),720,544,2,HERE/'out/door_mac.png')
    page='<!doctype html><meta charset=utf8>'+FONT+f'<div style="position:relative;width:720px;height:544px;overflow:hidden;font-family:{full.SANS}">{full.picture()}</div>'
    shot(page,720,544,2,TMP/'m2.png');shot(page,720,544,1,TMP/'m1.png')
    Image.open(TMP/'m2.png').convert('RGB').save(OUT/'mac/mac-background@2x.png',dpi=(144,144),optimize=True)
    Image.open(TMP/'m1.png').convert('RGB').save(OUT/'mac/mac-background.png',dpi=(72,72),optimize=True)
    for k,n in NAMES.items():
        shot(win.S[k](),596,432,1988/596,TMP/'w.png');im=Image.open(TMP/'w.png').convert('RGB').crop((0,0,1988,1440))
        for s,sz in(('',(1988,1440)),('-994',(994,720))):
            i=im if not s else im.resize(sz,Image.LANCZOS)
            q=imagequant.quantize_pil_image(i.convert('RGBA'),dithering_level=1.0,max_colors=256,min_quality=0,max_quality=100)
            raw=q.getpalette('RGB');q=Image.frombytes('P',q.size,q.tobytes());q.putpalette(raw)   # plain palette, no alpha
            q.save(OUT/f'windows/{n}{s}.png',optimize=True)
        im.save(TMP/f'{n}-full.png')
    svg=win.corner().replace('a/mark-small.svg',(HERE/'a/mark-small.svg').as_uri());shot(svg,320,320,1,OUT/'windows/corner.png',True)
