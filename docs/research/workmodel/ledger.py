# The stages of h-bridge 1705 in order (1.1); weapons by slots in use, water, stance (2.1, 2.3, 2.4): python3 ledger.py
from lab import *
from scene import scene
P,T2=load('h-bridge')
r=T2(1704); m=cost(r,P[1705]); print('h-bridge 1705 ledger; total',m.total,'nmi_start self',m.self['nmi_start'],'rest self',{k:v for k,v in m.self.items() if k in('game_routine_05','exe_game_routine','run_game_routine','level_routine_04','check_game_over_run_enemy_logic','run_level_enemy_logic','level_routine_04_exit')})
top=[(k,c,n,d) for k,c,n,d,x,par in m.ev if d<=3]; top.sort(key=lambda t:t[1])
for k,c,n,d in top: print('  '*d,c+7,k,n)
# lag handler: fixed part
l=M(r,(0,0),6); 
f=1901
while T2(f-1)[0x1b]: f+=1
m=M(T2(f-1),P[f],1); m.frame(); 
i=[(k,c,n,d) for k,c,n,d,x,par in m.ev if k in('LAG','handle_sound_slots')]; print(i)
b=cost(base(),(0,0)).total
for n in(0,1,2,3,4):
    q=base(); setp(q,0,P1_NUM_LIVES=n); print('lives p1',n,cost(q,(0,0)).total-b,end='; ')
print()
# bullets: per weapon, one bullet in flight, no enemy; and firing cost per weapon with n free slots
for w in range(5):
    q=scene(bul=16,w=w); z=scene(bul=0,w=w)
    for i in range(16): q[RA('PLAYER_BULLET_Y_POS')+i]=60; q[RA('PLAYER_BULLET_TIMER')+i]=9;q[RA('PLAYER_BULLET_FS_X')+i]=60+8*i;q[RA('PLAYER_BULLET_F_Y')+i]=80
    t=(cost(q,(0,0)).total-cost(z,(0,0)).total)/16
    o=[]
    for busy in range(0,11):
        q=scene(bul=busy,w=w)
        try: o.append(cost(q,(B,0)).total-cost(q,(0,0)).total)
        except Exception as e: o.append(None)
    print('weapon',w,'per bullet',round(t,1),'fire edge with n slots busy',o)
print('sold=7, prone vs stand vs jump (p1)',[cost(scene(sold=7),(p,0)).total-cost(scene(sold=7),(0,0)).total for p in(4,A)], 'without',[cost(scene(),(p,0)).total-cost(scene(),(0,0)).total for p in(4,A)])
q=scene(sold=7); setp(q,0,PLAYER_WATER_STATE=5); q0=scene(); setp(q0,0,PLAYER_WATER_STATE=5)
for t,z in(('water, 7 soldiers',q),('water, none',q0)): print(t,cost(z,(0,0)).total,'D',cost(z,(4,0)).total-cost(z,(0,0)).total,'U',cost(z,(8,0)).total-cost(z,(0,0)).total,'L',cost(z,(2,0)).total-cost(z,(0,0)).total,'R',cost(z,(1,0)).total-cost(z,(0,0)).total)
