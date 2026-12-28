# Reach of the two pads (2.7): each player's 64 deltas in one common state, added; the first rows checked by simulated pairs: python3 cover.py
from lab import *
from scene import scene
ALL=[p|e for e in(0,0x40,0x80,0xc0) for p in range(16)]
# what a player does before the frame in question; the last entry is that of the frame before
SEQ={'standing':[0],'standing, A and B held':[0],'standing, B held':[0],'walked R':[1]*5,'jumping':[A]*3,'drifting':[A|1]*10,'falling':[4,4]+[A|4]*5}
def state(a,b,w=0,full=False,held=0):
    n=40; pa,pb=([0]*n+SEQ[k if k in SEQ else 'standing'] for k in(a,b)); m=max(len(pa),len(pb))
    pa=[0]*(m-len(pa))+pa; pb=[0]*(m-len(pb))+pb
    r=base(w=(w,w))
    for p,q in zip(pa,pb): r,_=step(r,p&~held,1,q&~held)
    for x,k in((0,a),(1,b)):
        if k=='dead': m=M(r,(0,0),0); m.call('kill_player',x=x); r=bytearray(m.r); r,_=step(r,0,3)
    for i in range(0x368,0x4b8): r[i]=0
    if full:
        for i in(range(16) if w==3 else [0,1,2,3,10,11,12,13]):
            for n_,v in dict(PLAYER_BULLET_SLOT=1+w,PLAYER_BULLET_SPRITE_CODE=0x1e,PLAYER_BULLET_ROUTINE=1,PLAYER_BULLET_X_POS=60+8*i,PLAYER_BULLET_Y_POS=60,PLAYER_BULLET_AIM_DIR=2,PLAYER_BULLET_OWNER=int(i>=10)).items(): r[RA(n_)+i]=v
    if a.endswith('held'): h=B if 'A and' not in a else A|B; r[0xf9]=r[0xfa]=h
    else: r[0xf9]&=0x3f; r[0xfa]&=0x3f
    return r
def reach(s,w=23): s=sorted(s); return sum(min(w,b-a) for a,b in zip(s,s[1:]))+w
if __name__=='__main__':
    random.seed(2)
    for a,b,w,full,chk in(('standing','standing',0,False,40),('standing','standing',3,False,20),('standing','standing',3,True,20),('standing','standing',0,True,40),('standing','walked R',0,True,0),('standing, A and B held','standing, A and B held',0,True,0),('standing, B held','standing, B held',0,True,0),('standing','jumping',0,True,0),('standing','drifting',0,True,0),('jumping','jumping',0,True,0),('drifting','drifting',0,True,0),('standing','dead',0,True,0),('falling','falling',0,True,0)):
        r=state(a,b,w,full); z=cost(r,(0,0)).total
        da={p:cost(r,(p,0)).total-z for p in ALL}; db={p:cost(r,(0,p)).total-z for p in ALL}
        s={x+y for x in da.values() for y in db.values()}; bad=0
        for _ in range(chk):
            p,q=random.choice(ALL),random.choice(ALL); bad+=cost(r,(p,q)).total-z!=da[p]+db[q]
        print(f'{a} + {b}, weapon {w}, {"slots full" if full else "slots free"}: base {z}, sums {len(s)}, reach {reach(s)} of {max(s)-min(s)+23}, from {min(s)} to {max(s)}; pads of player 2 that differ from 1: {sum(da[p]!=db[p] for p in ALL)} by at most {max(abs(da[p]-db[p]) for p in ALL)}; simulated pairs not equal to the sum: {bad} of {chk}')
