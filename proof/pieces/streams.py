# positions that the sound engine's pointers can have, by slot, read off the ROM as the engine reads it
import sys,collections
sys.path.insert(0,str(__import__('pathlib').Path(__file__).resolve().parent.parent))
from program import PRG
b=PRG[0x4000:0x8000]
def g(a): return b[a-0x8000]
T=0x88e8
starts=[]; REPEATS=set(); GOES=set(); LISTS=set()
for c in range(1,0x5a):
    n=(g(T+3*c)>>3)&3
    for k in range(n+1):
        e=T+3*(c+k); slot=g(e)&7; p=g(e+1)|g(e+2)<<8
        starts.append((c,slot,p,g(p)<0x30))
class Bad(Exception): pass
def tick(slot,low,p,ret,trace=None):
    """all outcomes of reading one command: list of (new pointer,ret) or None at the end; and the perc nibble"""
    out=[]; seen=set(); st=[(p,0,ret,0)]
    mx=0; perc=set()
    while st:
        e,y,ret_,n=st.pop()
        if (e,y,ret_) in seen: continue
        seen.add((e,y,ret_)); mx=max(mx,n)
        if n>400: raise Bad((slot,hex(p),'long'))
        a=e+y; c=g(a); hi,lo=c>>4,c&15
        def f03(k,y):
            a=e+y
            if k==14:
                REPEATS.add((slot,g(a+1)))
                if g(a+1)!=0xff: st.append((e+y+4,0,ret_,n+1))
                GOES.add(g(a+2)|g(a+3)<<8); st.append((g(a+2)|g(a+3)<<8,0,ret_,n+1))
            elif k==15:
                if ret_ is not None: st.append((ret_,0,None,n+1))
                else: out.append(None)
            else: GOES.add(g(a+1)|g(a+2)<<8); st.append((g(a+1)|g(a+2)<<8,0,e+y+3,n+1))
        if low:
            if c>=0xfd: f03(lo,y); continue
            if hi==2:
                if lo==0: y+=1
                st.append((e,y+2,ret_,n+1)); continue
            if hi==1:
                st.append((e,y+(2 if c==0x10 else 1),ret_,n+1)); continue
            if c==0xf8: y+=1
            out.append((e+y+2,ret_)); continue
        if slot==3:
            if hi==15: f03(lo,y)
            elif hi==13: st.append((e,y+1,ret_,n+1))
            else: perc.add(hi); out.append((e+y+1,ret_))
            continue
        if hi<13: out.append((e+y+1,ret_)); continue
        if hi==13:
            if slot!=2: LISTS.add((slot,g(a+2)))
            st.append((e,y+(2 if slot==2 else 4),ret_,n+1)); continue
        if hi==14:
            if lo<5: y+=1
            elif lo==8: y+=1
            elif lo==11: y+= 2 if g(e+y+1)==0xff else 3
            elif lo==12: y+=2
            else: y+=1
            st.append((e,y,ret_,n+1)); continue
        f03(lo,y)
    return out,mx,perc
pos=collections.defaultdict(set); perc=set(); longest=0
work=[(s,l,p,None) for c,s,p,l in starts]; seen=set()
while work:
    s,l,p,ret=w=work.pop()
    if w in seen: continue
    seen.add(w)
    o,mx,pc=tick(s,l,p,ret); longest=max(longest,mx); perc|=pc
    for x in o:
        if x: work.append((s,l,x[0],x[1]))
if __name__=='__main__':
    for s in range(6):
        a={(p) for q,l,p,ret in seen if q==s}; print(s,'positions',len(a),'with ret',len({(p,ret) for q,l,p,ret in seen if q==s}),'low',len({p for q,l,p,ret in seen if q==s and l}),'rets',len({ret for q,l,p,ret in seen if q==s}),'range',hex(min(a)),hex(max(a)))
    print('all',len(seen),'longest',longest,'perc',sorted(perc))
    lows={p>>8 for q,l,p,ret in seen if l}; highs={p>>8 for q,l,p,ret in seen if not l}; print('low pages',[hex(x) for x in sorted(lows)],'high',[hex(x) for x in sorted(highs)])
    # commands per position, page of slots
    print(collections.Counter(s for c,s,p,l in starts))
