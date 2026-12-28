# Single numbers: a shot by parity, the lag handler alone, one player, length of a jump and of a death: python3 misc.py
from lab import *
r0=step(base(),0,12)[0]; r1=step(r0,0,1)[0]
for r in(r0,r1): print('shot with $1A odd' if r[0x1a]&1 else 'shot with $1A even',cost(r,(B,0)).total-cost(r,(0,0)).total)
g=bytearray(r0); setp(g,1,P1_GAME_OVER_STATUS=1,PLAYER_STATE=0,CPU_SPRITE_BUFFER=0); g[RA('PLAYER_MODE')]=0; g[RA('PLAYER_MODE_1D')]=1
print('one player',cost(g,(0,0)).total,'two',cost(r0,(0,0)).total)
for v in(1,0x81):
    m=M(r0,(0,0),0); m.r[0x1b]=v; m.s=0xf0; m.push(2); m.push(0); m.push(4); m.pc=0xc060; m.c=7; m.stop=0x200
    t=m.frame(lagnmi=False,go=False); print('lag handler with $1B =',hex(v),t,'without its sound',t-m.incl['handle_sound_slots'])
r=step(r0,A,1)[0]; n=1
while r[RA('PLAYER_JUMP_STATUS')]: r=step(r,0,1)[0]; n+=1
print('flat jump, frames',n)
m=M(r0,(0,0),0); m.call('kill_player',x=0); k=m.r; n=0
while k[RA('PLAYER_STATE')]!=1: k=step(k,0,1)[0]; n+=1
print('death on flat ground to new life, frames',n)
