# Buttons in each player state (2.1 to 2.3): python3 states.py
from lab import *
def parts(m,x=0):
    e=[(k,c,n) for k,c,n,d,xx,par in m.ev]
    inv=[n for k,c,n in e if k=='handle_invincibility_and_weapon_strength']
    return inv
r0=base(); r0,_=step(r0,0,12)
def put(**k):
    r=bytearray(r0); setp(r,0,**k); return r
S=collections.OrderedDict()
S['standing']=r0
S['running R (R held 5 frames)']=step(r0,1,5)[0]
S['running L']=step(r0,2,5)[0]
S['prone (D held)']=step(r0,4,3)[0]
S['aim up (U held)']=step(r0,8,3)[0]
j=step(r0,A,1)[0]
S['jump, rising, frame 3']=step(j,A,2)[0]
S['jump, falling, frame 32']=step(j,A,31)[0]
S['jump R drift, frame 10']=step(step(r0,A|1,1)[0],A|1,9)[0]
S['drop through (D+A), frame 5']=step(step(r0,4,2)[0],A|4,5)[0]
d=bytearray(r0); d[RA('PLAYER_STATE')]=0; S['spawn frame (state 0)']=d
S['dropping in, frame 10']=step(d,0,10)[0]
r=bytearray(r0); r[RA('SPRITE_Y_POS')]=0xe7; r[RA('PLAYER_JUMP_STATUS')]=0x11; r[RA('PLAYER_Y_FAST_VELOCITY')]=3; S['falls into the pit: dies this frame']=r
k=step(r,0,1)[0]; S['dead (state 2), frame 3']=step(k,0,3)[0]
S['dead, lying']=step(k,0,40)[0]
g=bytearray(r0); g[RA('P1_GAME_OVER_STATUS')]=1; g[RA('PLAYER_STATE')]=0; g[RA('CPU_SPRITE_BUFFER')]=0; S['player 1 game over']=g
if __name__=='__main__':
    for t,r in S.items():
        try:
            m=cost(r,(0,0)); s=r
            print(f"{t:38s} total {m.total:6d} P1 {parts(m)[0]:5d} spr {st(m.r,0)['spr']}",'P2',parts(m)[1:] )
        except Exception as ex: print(t,ex)
    for t in list(S):
        show(t,S[t])
