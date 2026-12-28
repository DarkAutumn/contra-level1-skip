# Do effects change the music (4.1)? Slots 0-3 with the recorded effects against slots 4 and 5 emptied, h-bridge from 1704: python3 heavy.py
from btn import *
P,T=load('h-bridge')
def call(r):
    m=M(r,(0,0),1); m.call('handle_sound_slots'); c=[0]*6
    for k,cc,n,d,x,par in m.ev:
        if k=='handle_sound_code': c[x]+=n
    return c,m.r
D=collections.Counter(); n=0; st_=0; busy=0
for f in range(1704,1944):
    x=T(f)
    if x[0x1b]: continue
    a,ra=call(x); y=bytearray(x); y[0x10a]=y[0x10b]=0; b,rb=call(y); n+=1; busy+=bool(x[0x10a]and x[0x10b])
    st_+=any(ra[0x100+6*k+s]!=rb[0x100+6*k+s] for k in range(21) for s in range(4))
    for s in range(4):
        if a[s]!=b[s]: D[s,a[s]-b[s]]+=1
print(n,'calls; both effect slots busy in',busy,'; calls after which the music\'s own bytes differ',st_); print('(slot, cycles with effects minus without): calls',sorted(D.items()))
