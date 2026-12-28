# Test helper: controls the test PC in QEMU (keys, clicks, screenshots). SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import socket
import subprocess
import sys
import time

s = socket.socket(socket.AF_UNIX)
s.connect('qmp.sock')
f = s.makefile('rw')
f.readline()
def c(e,**a):
    f.write(json.dumps({"execute":e,"arguments":a})+"\n");f.flush()
    while True:
        r=json.loads(f.readline())
        if 'return' in r or 'error' in r:return r
c('qmp_capabilities')
def key(k):c('send-key',keys=[{"type":"qcode","data":x} for x in k.split('-')]);time.sleep(.25)
M={' ':'spc','.':'dot','/':'slash','\n':'ret','-':'minus','=':'equal',';':'semicolon',"'":'apostrophe',',':'comma','|':'shift-backslash','>':'shift-dot','"':'shift-apostrophe','_':'shift-minus','*':'shift-8','&':'shift-7',':':'shift-semicolon','$':'shift-4','(':'shift-9',')':'shift-0'}
i=1
while i<len(sys.argv):
    a=sys.argv[i];v=sys.argv[i+1];i+=2
    if a=='rclick':
        x,y=map(int,v.split(','));to=[{"type":"abs","data":{"axis":"x","value":x*32767//1280}},{"type":"abs","data":{"axis":"y","value":y*32767//800}}]
        c('input-send-event',events=to);time.sleep(.5)
        for d in(True,False):c('input-send-event',events=[{"type":"btn","data":{"down":d,"button":"right"}}]);time.sleep(.2)
    elif a=='hold':  # alt-tab 3 FILE: holds the first key, presses the second as often, takes a picture, lets go
        k,n,to=v.split(':');one,two=k.split('-');ev=lambda x,d:c('input-send-event',events=[{"type":"key","data":{"down":d,"key":{"type":"qcode","data":x}}}])
        ev(one,True);time.sleep(.1)
        for _ in range(int(n)):ev(two,True);time.sleep(.05);ev(two,False);time.sleep(.4)
        c('screendump',filename='h.ppm');time.sleep(1);ev(one,False);subprocess.run(['convert','h.ppm',to])
    elif a=='key':[key(k) for k in v.split()]
    elif a=='type':
        for ch in v: key(M.get(ch) or ('shift-'+ch.lower() if ch.isupper() else ch))
    elif a=='click':
        x,y=map(int,v.split(','));y+=int(open('offset').read()) if os.path.exists('offset') else 0;w,h=1280,800
        c('input-send-event',events=[{"type":"abs","data":{"axis":"x","value":x*32767//w}},{"type":"abs","data":{"axis":"y","value":y*32767//h}}]);time.sleep(.5)
        for d in(True,False):c('input-send-event',events=[{"type":"btn","data":{"down":d,"button":"left"}}]);time.sleep(.2)
    elif a=='drag':  # x1,y1 x2,y2
        p=[tuple(map(int,q.split(','))) for q in (v,sys.argv[i])];i+=1
        to=lambda x,y:c('input-send-event',events=[{"type":"abs","data":{"axis":"x","value":x*32767//1280}},{"type":"abs","data":{"axis":"y","value":y*32767//800}}])
        to(*p[0]);time.sleep(.4);c('input-send-event',events=[{"type":"btn","data":{"down":True,"button":"left"}}])
        for n in range(1,9):to(*(a0+(b0-a0)*n//8 for a0,b0 in zip(*p)));time.sleep(.1)
        c('input-send-event',events=[{"type":"btn","data":{"down":False,"button":"left"}}])
    elif a=='sleep':time.sleep(float(v))
    elif a=='shot':
        c('screendump',filename='s.ppm');both=['s.ppm']
        if os.environ.get('SECOND'):c('screendump',filename='t.ppm',device='second');both.append('t.ppm')   # two monitors side by side
        time.sleep(1);subprocess.run(['convert',*both,'+append',v])
    elif a=='window':  # moves later clicks: the installer opens before or after the taskbar, so higher or lower
        c('screendump',filename='s.ppm');time.sleep(1)
        with open('s.ppm','rb') as g:
            g.readline();w=int(g.readline().split()[0]);g.readline();px=g.read()
        rows=[y for y in range(100,400) if (lambda r:r[0]>200 and 90<r[1]<170 and r[2]<80)(px[(y*w+135)*3:(y*w+135)*3+3])]
        if not rows:sys.exit('the installer window was not found')
        open('offset','w').write(str(rows[0]-182));print('installer window offset',rows[0]-182)
    elif a=='installer':  # "find": where the installer is, by its orange button Next. Later clicks with "in" count from its corner
        for _ in range(12):
            c('screendump',filename='s.ppm');time.sleep(1)
            with open('s.ppm','rb') as g:
                g.readline();w,h=map(int,g.readline().split());g.readline();px=g.read()
            orange=[(x,y) for y in range(h//2,h-56,2) for x in range(w//2,w,2) if (lambda r:r[0]>225 and 105<r[1]<160 and r[2]<70)(px[(y*w+x)*3:(y*w+x)*3+3])]
            if len(orange)>200:break
            time.sleep(5)
        else:sys.exit('the button Next was not found')
        xs=sorted(x for x,_ in orange);ys=sorted(y for _,y in orange);x,y=(xs[len(xs)//50]+xs[-len(xs)//50])//2,(ys[len(ys)//50]+ys[-len(ys)//50])//2
        open('corner','w').write(f'{x-988},{y-667}');print('installer at',x-988,y-667,'Next at',x,y)
    elif a=='in':
        x,y=map(int,v.split(','));dx,dy=map(int,open('corner').read().split(','));x+=dx;y+=dy
        c('input-send-event',events=[{"type":"abs","data":{"axis":"x","value":x*32767//1280}},{"type":"abs","data":{"axis":"y","value":y*32767//800}}]);time.sleep(.5)
        for d in(True,False):c('input-send-event',events=[{"type":"btn","data":{"down":d,"button":"left"}}]);time.sleep(.2)
    elif a=='cmd':print(c(v))
