# RAM after each logic frame, model against trace; only $34 should differ (section 0): python3 val.py h-start 1000-1120
import sys,time; from m import *
name=sys.argv[1]; A,B=map(int,sys.argv[2].split('-')); show=len(sys.argv)>3
P,T=load(name)
f=A; t0=time.time()
while f<=B:
    r=T(f)
    if r[0x1b]: f+=1; continue
    m=M(r,P[f+1],1); 
    if len(P)>f+2: pass
    tot=m.frame(); k=f+1+len(m.lags); g=T(k)
    diff=[hex(i) for i in range(2048) if m.r[i]!=g[i] and i not in(0x23,) and not 0x190<=i<0x200]
    print(f+1,'work',tot,'lags',m.lags,'last',k,'RAMdiff',diff[:12],len(diff))
    f=k
print(time.time()-t0)
