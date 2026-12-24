"""Opens every page of the website at phone sizes: nothing may stick out, every bar entry is visible and jumps right.
Usage: check_mobile.py <site folder> <prefix for pictures in /tmp>"""
import sys,http.server,threading,functools
from playwright.sync_api import sync_playwright
root=sys.argv[1]; tag=sys.argv[2]
H=functools.partial(http.server.SimpleHTTPRequestHandler,directory=root); H.log_message=lambda *a:None
class Q(http.server.SimpleHTTPRequestHandler):
    def __init__(s,*a,**k): super().__init__(*a,directory=root,**k)
    def log_message(s,*a): pass
srv=http.server.ThreadingHTTPServer(('127.0.0.1',8790),Q); threading.Thread(target=srv.serve_forever,daemon=True).start()
JS='''()=>{const W=innerWidth,o=[];
if(document.documentElement.scrollWidth>W)o.push('page wider: '+document.documentElement.scrollWidth);
for(const e of document.querySelectorAll('body *')){const r=e.getBoundingClientRect();if(!r.width||getComputedStyle(e).visibility=='hidden')continue;
 let p=e,clip=false;while(p=p.parentElement){if(/auto|scroll|hidden/.test(getComputedStyle(p).overflowX)&&p!==document.body&&p!==document.documentElement){clip=p.className||p.tagName;break}}
 if(r.right>W+1||r.left<-1)o.push((clip?'cut in '+clip+': ':'OUT: ')+e.tagName+'.'+e.className+' '+Math.round(r.left)+'..'+Math.round(r.right)+' '+(e.textContent||'').trim().slice(0,30));}
for(const e of document.querySelectorAll('a,button,summary')){const r=e.getBoundingClientRect();if(!r.width)continue;const inline=getComputedStyle(e).display=='inline';if(!inline&&(r.height<40||r.width<40)&&!e.matches('.version'))o.push('small target '+Math.round(r.width)+'x'+Math.round(r.height)+' '+(e.textContent.trim()||e.getAttribute('aria-label')))}
const n=document.querySelector('.taskbar');if(n)for(const e of n.children){const r=e.getBoundingClientRect(),b=n.getBoundingClientRect();if(r.width&&r.top>=b.bottom-4)o.push('NOT VISIBLE in the bar: '+e.textContent)}
return o}'''
with sync_playwright() as p:
    b=p.chromium.launch()
    for w in (320,360,390,412,600,768):
        c=b.new_context(viewport={'width':w,'height':780},device_scale_factor=2,is_mobile=True,has_touch=True); g=c.new_page()
        for path in ('/','/changelog/','/datenschutz/','/404.html'):
            g.goto('http://127.0.0.1:8790'+path); g.wait_for_timeout(200)
            for x in g.evaluate(JS): print(w,path,x)
            if w in(320,360,412): g.screenshot(path=f'/tmp/{tag}{w}{path.strip("/").replace(".html","") or "home"}.png')
            if path=='/' and w==360:
                g.screenshot(path=f'/tmp/{tag}full.png',full_page=True)
                for a in g.eval_on_selector_all('.taskbar a[href^="#"]','e=>e.filter(x=>x.offsetWidth).map(x=>x.getAttribute("href"))'):
                    g.evaluate('scrollTo(0,0)'); g.locator(f'.taskbar a[href="{a}"]').first.tap(); g.wait_for_timeout(900)
                    print('tap',a,'heading top at',g.evaluate('h=>{const e=document.querySelector(h.slice(h.indexOf("#")));const t=e.querySelector("h2")||e;return Math.round(t.getBoundingClientRect().top)+" bar "+Math.round(document.querySelector(".taskbar").getBoundingClientRect().bottom)}',a))
    b.close()
