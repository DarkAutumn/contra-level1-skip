# The 'seen' ranges of stages, enemy routines and lag handlers (1.1, 1.2, 6) and work by number of soldiers (3.2), after gather.py: python3 an.py
from m import TRACES
import pickle,collections
from prof import S
rec=pickle.load(open(TRACES+'/rec.pkl','rb'))
rec=[r for r in rec if r['lr'] in(4,8)]
q=lambda v:(v[0],v[len(v)//10],v[len(v)//2],v[9*len(v)//10],v[-1])
print('frames',len(rec))
for nm in sorted({r['name'] for r in rec}):
    v=sorted(r['tot'] for r in rec if r['name']==nm); print(nm,len(v),q(v))
for k in S:
    v=sorted(r['incl'].get(k,0) for r in rec); print(f'{k:42s}',q(v))
D=collections.defaultdict(list)
for r in rec:
    for k,c,n,x in r['ev']:
        if k=='exe_enemy_routine' and x in r['E']: D[r['E'][x]].append(n)
        elif k in('check_players_collision','bullet_enemy_collision_test'): D[k].append(n)
        elif k in('LAG','play_sound','handle_sound_code','run_player_bullet_routine'): D[k].append(n)
for k in sorted(D,key=str): v=sorted(D[k]); print(k,len(v),q(v))
print('enemies',q(sorted(len(r['E']) for r in rec)),'bullets',q(sorted(r['nb'] for r in rec)))
sold=lambda r:sum(1 for t,_ in r['E'].values() if t==5)
for nm in sorted({r['name'] for r in rec}):
    R=[r for r in rec if r['name']==nm]; c=collections.Counter(map(sold,R))
    print('soldiers alive: (frames, mean work)',nm,{k:(c[k],sum(r['tot'] for r in R if sold(r)==k)//c[k]) for k in sorted(c)})
