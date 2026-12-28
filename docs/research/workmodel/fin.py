# The same on flat ground, and walking that scrolls or is at the left edge (2.1, 2.6): python3 fin.py
from lab import *
from scene import scene
r0,_=step(base(),0,12)
def seqt(r,ps):
    o=[]
    for p in ps:
        m=M(r,(p,0),1); m.frame(lagnmi=False); o.append(m.total); r=m.r
    return o
# standing: one frame of p, then nothing
for t,r in(('no enemy, standing',r0),('7 soldiers + 8 bullets, standing',scene(sold=7,bul=8))):
    b=seqt(r,[0]*22); print(t)
    for p in(1,2,4,8,9,A,B,B|8,5|A):
        s=seqt(r,[p]+[0]*21); print(f'  {nm(p):6s}',' '.join(f'{u-v:+d}' for u,v in zip(s,b)))
# scroll: player 1 at x=$b0, player 2 at x=$60, scroll offset around a column (pixel 8n) and an attribute (16n+3)
for off in(0x10,0x12,0x13,0x17,0x1f):
    q=bytearray(r0); setp(q,0,SPRITE_X_POS=0xb1); q[0x65]=off
    b=cost(q,(0,0)); m=cost(q,(1,0)); m2=M(m.r,(0,0),1); m2.frame(); m3=M(b.r,(0,0),1); m3.frame()
    print('scroll offset',hex(off),'R',m.total-b.total,'next frame',m2.total-m3.total,'x',m.r[RA('SPRITE_X_POS')],'off',hex(m.r[0x65]),'scroll routine',m.incl['load_bank_3_handle_scroll'])
q=bytearray(r0); setp(q,0,SPRITE_X_POS=0x1a-1); print('left edge: L',cost(q,(2,0)).total-cost(q,(0,0)).total,'R',cost(q,(1,0)).total-cost(q,(0,0)).total)
