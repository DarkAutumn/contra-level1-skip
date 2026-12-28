#!/usr/bin/env python3
"""Shows the logic frames that wait on the stack, as the proof-checked ratnes has it, in the last frames of an input.

    scripts/chain.py PADS PHASE [FRAMES]     PHASE as in crates/corpus/seeds.tsv, 0/0 to 2/1; 4 frames if not given

Run it from the project's root. A handler that was stopped after it had cleared $1B says by its address how many of its four bytes are still there, so each return address says where the next
one is. Bytes left on the stack by an older chain can look like more of it, so the depth is right only in a frame that begins with $1B = 0.
"""
import subprocess
import sys

pads,phase=sys.argv[1:3]; n=int(sys.argv[3]) if len(sys.argv)>3 else 4
dot,get=phase.split('/')
L=[l.split() for l in open(pads)]
a=len(L)-n
cmd=''.join('step_n 1 %s %s\n'%tuple(l)+('peek 0100 256\npeek 0018 40\n' if i>=a else '') for i,l in enumerate(L))+'quit\n'
r=subprocess.run(['../ratnes/bazel-bin/ratnes','pipe','nes-contra-us/baserom.nes','--power-on-dot-offset',dot,'--power-on-get-first',get],input=cmd,capture_output=True,text=True)
p=[l.split()[3] for l in r.stdout.splitlines() if l.startswith('ok peek')]
left={0xC0AF:4,0xC0B0:3,0xC0B1:3,0xC0B2:2,0xC0B3:2,0xC0B4:1,0xC0B5:0}
for i in range(0,len(p),2):
    s=bytes.fromhex(p[i]); f=bytes.fromhex(p[i+1])
    top=0xFF; chain=[]
    while True:
        pc=s[top]<<8|s[top-1]; chain.append('%04X'%pc)
        t=top-3; # below: this handler's own four bytes; if it is suspended in the window the next return address follows what is left
        nxt=[(l,t-l) for l in (4,3,2,1,0) if t-l>1 and left.get(s[t-l]<<8|s[t-l-1])==l]
        if not nxt: break
        top=nxt[0][1]
    print('frame',a+i//2,'$1B=%02X $34=%02X'%(f[3],f[0x1C]),'depth',len(chain)-1,'returns',' '.join(chain),'top of the last',"01%02X"%top)
