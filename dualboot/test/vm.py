# Test helper: controls the test PC in QEMU (keys, clicks, screenshots). SPDX-License-Identifier: GPL-3.0-or-later
import json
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
    if a=='key':[key(k) for k in v.split()]
    elif a=='type':
        for ch in v: key(M.get(ch) or ('shift-'+ch.lower() if ch.isupper() else ch))
    elif a=='click':
        x,y=map(int,v.split(','));w,h=1280,800
        c('input-send-event',events=[{"type":"abs","data":{"axis":"x","value":x*32767//w}},{"type":"abs","data":{"axis":"y","value":y*32767//h}}]);time.sleep(.5)
        for d in(True,False):c('input-send-event',events=[{"type":"btn","data":{"down":d,"button":"left"}}]);time.sleep(.2)
    elif a=='sleep':time.sleep(float(v))
    elif a=='shot':
        c('screendump',filename='s.ppm');time.sleep(1);subprocess.run(['convert','s.ppm',''+v])
    elif a=='cmd':print(c(v))
