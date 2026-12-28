# Do the two pads add up (2.7)? 30 random pairs from 36 pads each in four heavy scenes, 120 from all 64 each with both standing: python3 add.py
from btn import *
from cover import state,ALL
random.seed(1)
def pairs(t,r,n,pick):
    b=cost(r,(0,0)).total; e=[]
    for _ in range(n):
        p,q=pick(),pick(); d=cost(r,(p,q)).total-cost(r,(p,0)).total-cost(r,(0,q)).total+b; e.append(d)
        if d: print('   ',nm(p),nm(q),d)
    print(t,'work without buttons',b,'exact',e.count(0),'of',n)
for name,f in(('h-bridge',1705),('h-spread8',3309),('h-screen3',1901),('h-wall',5002)):
    P,T=load(name)
    while T(f-1)[0x1b]: f+=1
    r=T(f-1); print(name,f,'jump',hex(r[0xa0]),hex(r[0xa1]),'water',hex(r[RA('PLAYER_WATER_STATE')]),hex(r[RA('PLAYER_WATER_STATE')+1]),'own bullets',[r[RA('PLAYER_BULLET_SLOT')+i] for i in range(16)])
    pairs(name,r,30,lambda:random.choice([0,1,2,4,8,5,6,9,10])|random.choice([0,0x40,0x80,0xc0]))
for full in(False,True): pairs('both standing, slots '+('full' if full else 'free'),state('standing','standing',0,full),60,lambda:random.choice(ALL))
