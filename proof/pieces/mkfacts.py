# the facts of the sound engine that rest on its data: positions of each slot, and where a part returns to
from streams import *
import collections
def rel(ps):
    d=collections.defaultdict(set)
    for p in ps: d[p&255].add(p>>8)
    return d
def S(v):
    v=sorted(v); out=[]; i=0
    while i<len(v):
        j=i
        while j+1<len(v) and v[j+1]==v[j]+1: j+=1
        out.append('%02X'%v[i] if i==j else '%02X-%02X'%(v[i],v[j])); i=j+1
    return ','.join(out)
def R(d):
    inv=collections.defaultdict(list)
    for a,s in d.items(): inv[S(s)].append(a)
    return '{'+';'.join(S(a)+':'+s for s,a in sorted(inv.items()))+'}'
ties=[]
for s in range(6):
    ps={p for q,l,p,ret in seen if q==s}|{0}; ties.append(f"{0x112+s:04X}~{0x118+s:04X}:{R(rel(ps))}")
    rs={ret for q,l,p,ret in seen if q==s and ret}|{0}
    ties.append(f"{0x166+s:04X}~{0x16c+s:04X}:{R(rel(rs))}")
TIES=' '.join(ties)
if __name__=='__main__': print(len(TIES)); print(TIES[-900:])
