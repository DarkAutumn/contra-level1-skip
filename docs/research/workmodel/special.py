# Work of level set-up, title and level end in w1 (5): python3 special.py
from btn import *
P,T=load('w1'); prev=None
print('w1 by $18/$2C')
seen={}
for f in range(1,len(P)):
    r=T(f-1); k=(r[0x18],r[0x2c],r[0x3b],r[0x2d])
    if r[0x1b]: seen.setdefault(k,[]).append((f,'mid')); continue
    seen.setdefault(k,[]).append((f,None))
for k,v in seen.items():
    fs=[f for f,x in v if x is None]; mids=len(v)-len(fs)
    s=fs[::max(1,len(fs)//8)][:8]+fs[:3]+fs[-2:]; tot=[]
    for f in sorted(set(s)):
        m=M(T(f-1),P[f],1); tot.append((f,m.frame()))
    print('18/2C/3B/2D',[hex(x) for x in k],'frames',v[0][0],'-',v[-1][0],'mid-logic snapshots',mids,tot)
