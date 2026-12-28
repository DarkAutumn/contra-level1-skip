# play_sound by code, some single routines, spread of the sound slots (4.2, 6), after gather.py: python3 snd.py
from btn import *
import pickle
rec=[r for r in pickle.load(open(TRACES+'/rec.pkl','rb')) if r['lr'] in(4,8)]
v=sorted(r['incl']['handle_sound_slots']/r['calls']['handle_sound_slots'] for r in rec); print('sound slots per call',[int(v[int(len(v)*q)]) for q in(0,.1,.25,.5,.75,.9,.97,.999)])
v=sorted(n for r in rec for n in r['lags']); print('lag handler',len(v),[v[int(len(v)*q)] for q in(0,.1,.25,.5,.75,.9,.97,.999)])
# exact lag cost over consecutive ticks of one steady song: model successive handler calls from one state
P,T=load('h-bridge'); r=T(1704)
out=[]; codes=[]
for i in range(400):
    m=M(r,(0,0),1); r2=bytearray(r); m.r[0xe0:0xf0]=r[0xe0:0xf0]
    c=m.call('handle_sound_slots'); r=bytearray(m.r); out.append(c); codes.append((c,len([1 for _,v in m.w4015 if v&0x10]),tuple(hex(r[0x106-0+i]) for i in ())))
s=sorted(out); print('music only, 400 ticks: handle_sound_slots',s[0],s[40],s[200],s[360],s[-1]); print('first 64',out[:64]); print('sample starts at ticks',[i for i,c in enumerate(codes) if c[1]][:40]); print(sorted(collections.Counter(out).items(),key=lambda t:-t[1])[:14])
print('SOUND_CODE at',hex(RA('SOUND_CODE')),[hex(x) for x in T(1704)[RA('SOUND_CODE'):RA('SOUND_CODE')+6]])
r=T(1704)
for code in(3,0x0a,0x0c,0x10,0x12,0x14,0x16,0x18,0x19,0x1f,0x24,0x25,0x27,0x52,0x54,0x02,0x5a,0x5b):
    m=M(r,(0,0),0); print('play_sound',hex(code),m.call('play_sound',a=code,x=0,y=0),end='; ')
q=bytearray(r); q[RA('SOUND_CODE')+4]=0x52;q[RA('SOUND_CODE')+5]=0x52
print('\nwith a higher code playing:',[M(q,(0,0),0).call('play_sound',a=c) for c in(3,0xa,0x12)])
for f_ in('set_bullet_routine_to_2','get_bg_collision','get_bg_collision_far','add_scroll_to_enemy_pos','load_column_of_tiles_to_cpu_buffer','write_col_attribute_to_cpu_memory','kill_player','add_enemy_score_set_enemy_routine','update_enemy_pos','bullet_generation'):
    if f_ in ADDR:
        m=M(r,(0,0),0); print(f_,m.call(f_,a=100,x=1,y=100))
