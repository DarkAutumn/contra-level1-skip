# Model run over 753 frames of six inputs into rec.pkl, 40 s; an.py, ev.py and snd.py read it: python3 gather.py
from btn import *
import pickle
rec=[]
for name,A,step_ in (('h-start',620,11),('h-bridge',1500,7),('h-screen3',1700,9),('h-spread8',2400,11),('h-wall',3500,13),('w1',620,29)):
    P,T=load(name)
    for f in range(A,len(P),step_):
        r=T(f-1)
        if r[0x1b] or r[0x18]!=5: continue
        m=M(r,P[f],1); m.frame()
        E={i:(r[RA('ENEMY_TYPE')+i],r[RA('ENEMY_ROUTINE')+i]) for i in range(16) if r[RA('ENEMY_ROUTINE')+i]}
        ev=[(k,c,n,x) for k,c,n,d,x,par in m.ev if k in('exe_enemy_routine','check_players_collision','bullet_enemy_collision_test','load_sprite_to_cpu_mem','handle_invincibility_and_weapon_strength','run_player_bullet_routine','play_sound','handle_sound_code','LAG')]
        rec.append(dict(name=name,f=f,tot=m.total,incl=dict(m.incl),calls=dict(m.calls),E=E,ev=ev,st=(st(r,0),st(r,1)),pad=P[f],scr=r[0x64],lr=r[0x2c],nb=sum(1 for i in range(16) if r[RA('PLAYER_BULLET_SLOT')+i]),free=m.r[7] ,w4015=m.w4015,lags=m.lags,mode=r[RA('PLAYER_MODE')]))
pickle.dump(rec,open(TRACES+'/rec.pkl','wb')); print(len(rec))
