# The music as a timetable of handler calls (4.1), and which calls have a drum sample running: python3 song.py
from btn import *
P,T=load('h-start')
def run(silent):
    # silent: slots 4 and 5 emptied before each call. Otherwise the music's own drum tick is left in slot 5
    r=bytearray(T(548)); r[0x10a]=r[0x10b]=0; seen={}; c=[]; smp=[]
    for i in range(9000):
        if silent: r[0x10a]=r[0x10b]=0
        k=bytes(r[0x100:0x182])
        if k in seen: break
        seen[k]=i; m=M(r,(0,0),1); c.append(m.call('handle_sound_slots')); r=m.r
        smp.append([v for _,v in m.w4015 if v&16]!=[]); L.setdefault(i,None)
        if smp[-1]: L[i]=m.dmc
    return c,smp,i,seen.get(k)
L={}
_w=M.wr
def wr(s,a,v):
    if a==0x4013: s.dmc=v*16+1
    _w(s,a,v)
M.wr=wr
q=lambda v:[sorted(v)[min(len(v)-1,int(len(v)*x))] for x in(0,.1,.5,.9,1)]
for silent in(True,False):
    c,smp,n,first=run(silent); print('slots 4 and 5 emptied' if silent else 'drum tick left in slot 5','| state repeats: call',n,'= call',first)
    lo=first or 0; 
    for t,ph in(('calls 0 mod 6',[0]),('calls 1 to 5 mod 6',[1,2,3,4,5])):
        print('  ',t,'low 10% median 90% high: all',q([x for i,x in enumerate(c) if i%6 in ph]),'loop only',q([x for i,x in enumerate(c) if i%6 in ph and i>=lo]))
    big=[i for i,x in enumerate(c) if x>1700 and i>=lo]; print('   above 1,700 in the loop',len(big),'gaps',sorted(collections.Counter(b-a for a,b in zip(big,big[1:]+[big[0]+n-lo])).items()))
    for lim in(1000,1300,1700):
        a=0;o=[]
        for i in range(len(c)+1):
            if i==len(c) or c[i]>lim:
                if i-a>=11: o.append((i-a,a))
                a=i+1
        print('   longest stretches (length, first call), all <=',lim,sorted(o,reverse=True)[:10])
    if silent:
        end=-1; on=[]
        for i in range(len(c)):
            if smp[i]: end=i*29780.5+L[i]*432
            on.append(i*29780.5<end)
        l=on[lo:]; print('   samples started in the loop',sum(smp[lo:]),collections.Counter(L[i] for i in range(lo,len(c)) if smp[i]),'calls with a sample running',sum(l),'of',len(l))
        b=[];a=lo
        for i in range(lo,len(c)+1):
            if i==len(c) or on[i]:
                b.append((i-a,a)); a=i+1
        print('   longest stretches without a sample',sorted(b,reverse=True)[:6])
