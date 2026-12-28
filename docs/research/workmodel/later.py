# One frame of another choice in real scenes, effect on the next 14 frames (2.6): python3 later.py
from btn import *
def seq(r,ps):
    o=[]
    for p in ps:
        m=M(r,p,1); m.frame(lagnmi=False); o.append(m.total); r=m.r
    return o,r
for name,f in(('h-bridge',1705),('h-screen3',1901),('h-wall',5002)):
    P,T=load(name)
    while T(f-1)[0x1b]: f+=1
    r=T(f-1); N=14; ps=[P[f+i] for i in range(N)]; b,rb=seq(r,ps)
    print(name,f,'pads',[nm(a)+'/'+nm(c) for a,c in ps][:6],'base',b); 
    for x in(0,1): print('  p',x+1,st(r,x))
    for x in(0,1):
        for p in(0,1,2,4,8,9,5,0x80,0x40,0xc0):
            q=list(ps); q[0]=(p,ps[0][1]) if x==0 else (ps[0][0],p)
            s,rs=seq(r,q); print(f'   p{x+1} {nm(p):6s}',' '.join(f'{u-v:+5d}' for u,v in zip(s,b)))
