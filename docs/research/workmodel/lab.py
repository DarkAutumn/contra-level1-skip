# Buttons on flat ground, by weapon (2.1), and the made-up base state (base, step, show): python3 lab.py
from btn import *
P,T=load('h-start')
def setp(r,x,**k):
    for n,v in k.items(): r[RA(n)+x]=v
def base(frame=640,clear_b=True,clear_e=True,w=(0,0),src=None):
    r=bytearray((src or T)(frame-1))
    if clear_b:
        for i in range(0x368,0x4b8): r[i]=0
    if clear_e:
        for i in range(0x4b8,0x5f8): r[i]=0
        for i in range(16): r[RA('ENEMY_SPRITES')+i]=0
    for x in(0,1): setp(r,x,NEW_LIFE_INVINCIBILITY_TIMER=0,P1_CURRENT_WEAPON=w[x],PLAYER_M_WEAPON_FIRE_TIME=0,PLAYER_RECOIL_TIMER=0)
    # silence
    for i in range(0x100,0x182): r[i]=0
    r[0x30]=0
    return r
def step(r,p,n=1,q=0):
    for _ in range(n):
        m=M(r,(p,q),1); m.frame(lagnmi=False); r=m.r
    return r,m
def why(m0,m1):
    d={k:m1.self[k]-m0.self[k] for k in set(m0.self)|set(m1.self)}
    return ' '.join(f'{k}{v:+d}' for k,v in sorted(d.items(),key=lambda t:-abs(t[1])) if v)
B,A=0x40,0x80
def groups(r,q=0,ps=None):
    g=collections.defaultdict(list); b=cost(r,(0,q))
    ps=ps or [p|e for e in(0,A,B,A|B) for p in(0,1,2,4,8,5,6,9,10,3,12)]
    for p in ps: 
        m=cost(r,(p,q)); g[m.total-b.total].append(nm(p))
    return b.total,g
def show(t,r,q=0):
    b,g=groups(r,q); print(f'## {t}: no buttons = {b}  | {st(r,0)["spr"]}')
    for k in sorted(g): print(f'  {k:+5d} {" ".join(g[k])}')
if __name__=='__main__':
    r=base(); r,_=step(r,0,12)
    show('standing, no bullets, B/A up before',r)
    b=cost(r,(0,0))
    for p in(4,8,1,2,5,9,A,A|1,B,B|A,3): print('   ',nm(p),why(b,cost(r,(p,0))))
    for w in(1,2,3,4,0x10): r1=base(w=(w,0)); r1,_=step(r1,0,12); show(f'standing weapon {w:x}',r1)
