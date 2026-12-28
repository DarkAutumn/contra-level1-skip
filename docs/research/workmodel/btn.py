# All 64 pads of each player in one frame, effect on that frame's work: python3 btn.py h-bridge 1705 (also the helpers cost, st, desc, nm)
import sys,random
from m import *
BN='RLDU'
def nm(p):
    s=''.join(c for i,c in enumerate('RLDU') if p>>i&1) or '-'
    return s+('+A' if p&0x80 else '')+('+B' if p&0x40 else '')
def st(r,x):
    g=lambda n:r[RA(n)+x]
    return dict(state=g('PLAYER_STATE'),xy=(g('SPRITE_X_POS'),g('SPRITE_Y_POS')),jump=hex(g('PLAYER_JUMP_STATUS')),yv=g('PLAYER_Y_FAST_VELOCITY'),edge=hex(g('EDGE_FALL_CODE')),water=hex(g('PLAYER_WATER_STATE')),aim=g('PLAYER_AIM_DIR'),wpn=hex(g('P1_CURRENT_WEAPON')),recoil=g('PLAYER_RECOIL_TIMER'),spr=hex(g('PLAYER_SPRITE_CODE')),ani=g('PLAYER_ANIM_FRAME_TIMER'),bg=hex(g('PLAYER_BG_FLAG_EDGE_DETECT')),known=hex(r[0xf9+x]))
def desc(r):
    e=[(i,r[RA('ENEMY_TYPE')+i],r[RA('ENEMY_ROUTINE')+i]) for i in range(16) if r[RA('ENEMY_ROUTINE')+i]]
    b=[r[RA('PLAYER_BULLET_SLOT')+i] for i in range(16)]
    return f'screen {r[0x64]} off {r[0x65]:02x} enemies(slot,type,rtn) {e} bullets {b}'
def cost(r,p,lag=False):
    m=M(r,p,1); m.frame(lagnmi=lag); return m
if __name__=='__main__':
    name,f=sys.argv[1],int(sys.argv[2]); P,T=load(name); r=T(f-1)
    print(desc(r)); print('p1',st(r,0)); print('p2',st(r,1))
    base=cost(r,(0,0)); print('pads now',[nm(p) for p in P[f]],'work with no buttons',base.total)
    for x in(0,1):
        g=collections.defaultdict(list)
        for p in list(range(16))+[p|0x80 for p in range(16)]+[p|0x40 for p in range(16)]+[p|0xc0 for p in range(16)]:
            m=cost(r,(p,0) if x==0 else (0,p)); g[m.total-base.total].append(nm(p))
        print('player',x+1)
        for k in sorted(g): print(f'  {k:+6d}  {" ".join(g[k])}')
