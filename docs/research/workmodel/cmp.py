# Model against the core, frame by frame (section 7): python3 cmp.py h-bridge 1701 1901
import sys,subprocess
from m import *
name=sys.argv[1]
P,T=load(name)
for f in map(int,sys.argv[2:]):
    r=T(f-1); assert r[0x1b]==0
    m=M(r,P[f],1); tr=[]; w=m.frame(trace=tr); e=f+len(m.lags)
    out=subprocess.run([ROOT+'/crates/target/release/contra','instructions',f'{PADS}/{name}.pads','--frames',f'{f}-{e}'],capture_output=True,text=True,cwd=ROOT).stdout
    L=[l.split() for l in out.split('\n') if l and l[0]!='#']
    ks=[i for i,l in enumerate(L) if l[4]=='7:C0AD']
    if not ks: print(f,'no end'); continue
    k=ks[0]
    real=int(L[k+1][1])-int(L[0][1])+7
    i=0;same=True; dma=[]
    for a,b in zip(L,tr):
        if a[4]!=f'{b[1]}:{b[2]:04X}': same=False;break
        i+=1
    ex=[(L[j+1][1] and int(L[j+1][1])-int(L[j][1]))-(tr[j+1][0]-tr[j][0]) for j in range(min(i,len(tr)-1,k))]
    print(f'{name} f{f} model {w} measured {real} diff {real-w} lags {m.lags}; same path {same} ({i}/{len(tr)}){"" if same else f"; parts at {L[i][4]} ({sym(int(L[i][4][0]),int(L[i][4][2:],16))}), model {tr[i][1]}:{tr[i][2]:04X}"}; stolen {sum(ex)} in {sum(1 for x in ex if x)} places; samples {len([1 for c,v in m.w4015 if v&0x10])}')
