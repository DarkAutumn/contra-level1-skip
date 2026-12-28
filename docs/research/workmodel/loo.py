# Whole cost of an enemy or bullet, by taking it out of real frames (1.2), 30 s: python3 loo.py
from btn import *
D=collections.defaultdict(list); Bd=collections.defaultdict(list); ex=collections.defaultdict(set)
for name,A,s_ in(('h-start',900,149),('h-bridge',1705,101),('h-screen3',1900,157),('h-spread8',2500,151),('h-wall',3700,157),('w1',1500,400)):
    P,T=load(name)
    for f in range(A,len(P),s_):
        r=T(f-1)
        if r[0x1b] or r[0x2c] not in(4,8): continue
        b=cost(r,P[f])
        ns=sum(1 for i in range(16) if r[RA('PLAYER_BULLET_SLOT')+i])
        for i in range(16):
            if r[RA('ENEMY_ROUTINE')+i]:
                q=bytearray(r); q[RA('ENEMY_ROUTINE')+i]=0; q[RA('ENEMY_SPRITES')+i]=0
                k=(r[RA('ENEMY_TYPE')+i],r[RA('ENEMY_ROUTINE')+i]); D[k].append(b.total-cost(q,P[f]).total); ex[k].add(r[RA('ENEMY_SPRITES')+i])
        for i in (0,3,10,13):
            w=r[RA('PLAYER_BULLET_SLOT')+i]
            if w:
                q=bytearray(r)
                q[RA('PLAYER_BULLET_SLOT')+i]=0;q[RA('PLAYER_BULLET_SPRITE_CODE')+i]=0; Bd[w,'enemies',len([1 for j in range(16) if r[RA('ENEMY_ROUTINE')+j]])//4*4].append(b.total-cost(q,P[f]).total)
for d in(D,Bd):
    for k in sorted(d): v=sorted(d[k]); print(k,'n',len(v),'min/med/max',v[0],v[len(v)//2],v[-1],[hex(x) for x in sorted(ex.get(k,[]))][:6])
