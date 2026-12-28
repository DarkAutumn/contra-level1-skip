# Pause, death and game over in a heavy scene (5): python3 pause.py
from lab import *
P,T2=load('h-bridge'); f=1901
while T2(f-1)[0x1b]: f+=1
r=T2(f-1); print(desc(r))
def seq(r,ps,lag=True):
    o=[]
    for p in ps:
        m=M(r,p,1); m.frame(lagnmi=lag); o.append((m.total,m.incl['draw_sprites'],m.incl['handle_sound_slots']-m.incl.get('LAG',0)*0,m.lags)); r=m.r
    return o,r
rec=[P[f+i] for i in range(12)]
print('play   ',seq(r,rec)[0][:4])
o,rp=seq(r,[(0x10,0)]+[(0x10,0)]+[(0,0)]*4+[(0x10,0)]+[(0,0)]*3); print('pause at 1st, unpause at 7th'); [print('  ',x) for x in o]
# game over: both out of lives and gone
g=bytearray(r)
for x in(0,1): setp(g,x,P1_GAME_OVER_STATUS=1,CPU_SPRITE_BUFFER=0,PLAYER_STATE=0)
o,g2=seq(g,[(0,0)]*100)
print('both game over: totals',[x[0] for x in o]); print('2c',hex(g2[0x2c]))
# death of player 1 in the heavy scene
d=bytearray(r); setp(d,0,SPRITE_Y_POS=0xe7,PLAYER_JUMP_STATUS=0x11,PLAYER_Y_FAST_VELOCITY=3)
o,d2=seq(d,[(0,0)]*160); b,_=seq(r,[(0,0)]*160)
print('p1 dies in frame 1; difference to living',[x[0]-y[0] for x,y in zip(o,b)][:150:6]); print('living',[x[0] for x in b][:150:6])
