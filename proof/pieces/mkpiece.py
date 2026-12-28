"""Makes the piece files of the sound. What they take from its data, the places that its pointers can have, is read off the ROM,
so what this makes stays out of git. Untrusted: a wrong place is refused by the search and by spancheck.

    python3 mkpiece.py engine|start|heads > NAME.piece
    python3 mkpiece.py words > sound.words      what every contract that a lag NMI may interrupt has to carry
    python3 mkpiece.py facts > sound.facts      what the shared table has to say
"""
import sys, collections
from streams import *
from mkfacts import rel, S, R
SOUNDS={2,3,0xA,0xC,0xE,0x10,0x12,0x14,0x16,0x18,0x19,0x1B,0x1F,0x20,0x24,0x25,0x26,0x2A,0x4E,0x52,0x54}
DPCM={0x5A,0x5B}
# All sounds: what a silent slot may still hold from any earlier game.
REPEATS.clear()
def closure(start):
    w=list(start); got=set()
    while w:
        x=w.pop()
        if x in got: continue
        got.add(x); w+=[(x[0],x[1],a[0],a[1]) for a in tick(*x)[0] if a]
    return got
LISTS.clear()
QALL=closure((s,l,p,None) for c,s,p,l in starts)
Q=closure((s,l,p,None) for c,s,p,l in starts if c in SOUNDS)
P={s:{q[2] for q in QALL if q[0]==s} for s in range(6)}
RET={s:{q[3] for q in QALL if q[0]==s and q[3]} for s in range(6)}
env={s:{v for q,v in LISTS if q==s} for s in (0,1)}
def inrom(v):
    if v>=128: return True
    a=0x8001+(v*2&255); q=g(a)|g(a+1)<<8; return q>=0x8000
codes=S(SOUNDS|{0})
even=S({v for v in range(256) if not v&9})
odd3=S({v for v in range(256) if v&1})
CODE={s:{c for c,q,p,l in starts if q==s and c in SOUNDS}|{0} for s in range(6)}
# one tick, with what stands in (0112+i,0118+i) at every instruction
def tick2(slot,low,p,ret):
    """places after the tick, and the pairs in the cells on the way"""
    out=[];mid=set();seen=set();st=[(p,0,ret,p>>8,0)]; mx=0; pc=set()
    while st:
        e,y,r_,h,n=x=st.pop()
        if x[:4] in seen: continue
        seen.add(x[:4]); mx=max(mx,n)
        if n>12: raise Exception('long')
        a=e+y; c=g(a); hi,lo=c>>4,c&15
        def adv(q): mid.add((q&255)|h<<8); out.append((q,r_))
        def goto(t,r2): mid.add((t&255)|h<<8); mid.add(t); st.append((t,0,r2,t>>8,n+1))
        def f03(k):
            if k==14:
                REPEATS.add((slot,g(a+1)))
                if g(a+1)!=0xff: st.append((e+y+4,0,r_,h,n+1))
                goto(g(a+2)|g(a+3)<<8,r_)
            elif k==15:
                if r_ is not None: st.append((r_,0,None,h,n+1))
            else: goto(g(a+1)|g(a+2)<<8,e+y+3)
        if low:
            if c>=0xfd: f03(lo); continue
            if hi==2: st.append((e,y+(3 if lo==0 else 2),r_,h,n+1)); continue
            if hi==1: st.append((e,y+(2 if c==0x10 else 1),r_,h,n+1)); continue
            adv(e+y+(3 if c==0xf8 else 2)); continue
        if slot==3:
            if hi==15: f03(lo)
            elif hi==13: st.append((e,y+1,r_,h,n+1))
            else: pc.add(hi); adv(e+y+1)
            continue
        if hi<13: adv(e+y+1); continue
        if hi==13:
            if slot!=2: LISTS.add((slot,g(a+2)))
            st.append((e,y+(2 if slot==2 else 4),r_,h,n+1)); continue
        if hi==14:
            st.append((e,y+(3 if lo==11 and g(a+1)!=0xff else 2 if lo in(11,12) else 1),r_,h,n+1)); continue
        f03(lo)
    return out,mid,mx,pc

def table_pair(slot,codes,windows,fresh):
    """What the two halves of the slot's pointer may be together, closed under what the engine does with it, and for each sound the halves.
    windows: also between the stores of the two halves. fresh: also the low half of a new sound with the page of an old one."""
    pair=set(P[slot])|{0}; done=set(); half=lambda ps: ({p&255 for p in ps},{p>>8 for p in ps})
    begin={c:{p for cc,q,p,l in starts if cc==c and q==slot} for c in codes}
    low=slot>3; L={c:half(begin[c])[0] for c in codes}; H={c:half(begin[c])[1] for c in codes}; back={c:{None} for c in codes}
    if fresh: pair|={(p&255)|h<<8 for c in codes for p in begin[c] for h in half(pair)[1]}
    between=set()
    while True:
        work=[(c,p,r) for c in codes for p in pair if p&255 in L[c] and p>>8 in H[c] for r in back[c] if (c,p,r) not in done]
        if not work: return pair,between,L,H
        for c,p,r in work:
            done.add((c,p,r))
            out,mid,_,perc=tick2(slot,low,p,r)
            assert perc<=set(range(8))|{12},(slot,hex(c),hex(p),perc)
            to={x[0] for x in out}
            assert all(0x88<=q>>8<=0xAF for q in mid|to),(slot,hex(c),hex(p))
            between|=mid; pair|=to|(mid if windows else set())
            for q in mid|to: L[c].add(q&255); H[c].add(q>>8)
            back[c]|={x[1] for x in out}
noc=S({v for v in range(256) if not v&9}); odd3=S({v for v in range(256) if v&1}); odd=S({v for v in range(256) if v&9==1})
# Only sound 1B plays a part and comes back from it.
assert {(c,q) for c,q,p,l in starts if c in SOUNDS and any(x[3] for x in closure([(q,l,p,None)]))}=={(0x1B,4)}
# How often a part is played over: FF is for ever, since the counter is never so high.
counts={n for _,n in REPEATS if n!=0xff}
print('low sets by slot',{s:{q[1] for q in Q if q[0]==s} for s in range(6)},'counts',sorted(counts),'positions',{s:len(P[s]) for s in P},'returns',RET,'envelopes outside the ROM',[hex(v) for s in (0,1) for v in env[s] if not inrom(v)],file=sys.stderr)

facts=[f"fact {0x106+s:04X}={{{S(CODE[s])}}}" for s in range(6)]+["fact 013C={00}","fact 013E={00}","fact 015A-015F={00-04}"]
most=max(counts)
for s in range(6):
    silent=f"unless {0x106+s:04X}={{00}}"
    REPEATS.clear(); pair,between,L,H=table_pair(s,sorted(CODE[s]-{0}),s!=3,s==3)
    facts.append(f"pair {0x112+s:04X} {0x118+s:04X} {R(rel(pair|between))} {silent}")
    # Between its two stores slot 3 can name a place from which the engine would run away. That is while the slot is worked on only.
    if s==3:
        facts.append(f"pair 0115 011B {R(rel(pair))} {silent} 0120={{03}}")
    lo=[f"{c:02X}:{S(L[c])}" for c in sorted(L)]; hi=[f"{c:02X}:{S(H[c])}" for c in sorted(H)]
    facts.append(f"pair {0x106+s:04X} {0x112+s:04X} {{00:*;{';'.join(lo)}}}")
    facts.append(f"pair {0x106+s:04X} {0x118+s:04X} {{00:*;{';'.join(hi)}}}")
    if s<4: facts.append(f"pair {0x106+s:04X} {0x124+s:04X} {{00:*;01-FF:{noc}}}")
    often={n for _,n in REPEATS}; top=max(often-{0xff},default=1)
    print('slot',s,'repeats',sorted(often),file=sys.stderr)
    # A part that is played for ever (FF) must not come to its end, so the counter needs a bound. It's counted up before it's
    # compared, so it may be one too high, but only while the slot is worked on. The bound is that of all sounds.
    if 0xff in {n for _,n in REPEATS}:
        facts.append(f"pair 0120 {0x148+s:04X} {{{s:02X}:00-{most:02X};{S(set(range(256))-{s})}:00-{most-1:02X}}}")
# With what the wrong combinations of the pointer's halves would name. All of it is in the ROM.
env={s:{v for q,v in LISTS if q==s}|{0} for s in (0,1)}; assert all(inrom(v) for s in env for v in env[s])
for s in (0,1): facts.append(f"fact {0x11e+s:04X}={{{S(env[s])}}}")
# The low sounds' flags: 01, with 80 and 10 from its commands, and 08 in the part of 1B.
facts.append(f"pair 010A 0128 {{00:*;{S(CODE[4]-{0,0x1B})}:01,11,81,91;1B:01,09,11,19,81,89,91,99}}")
facts.append(f"pair 010B 0129 {{00:*;01-FF:01,11,81,91}} unless 010B={{00}}")
b3=S({v for v in range(256) if v&8}); nb3=S({v for v in range(256) if not v&8})
facts.append(f"pair 0128 016A {{{nb3}:*;{b3}:{S({p&255 for p in RET[4]})}}} unless 010A={{00}}")
facts.append(f"pair 0128 0170 {{{nb3}:*;{b3}:{S({p>>8 for p in RET[4]})}}} unless 010A={{00}}")
# What each contract carries that a lag NMI may interrupt: no slot is being worked on. The engine leaves it so.
TIES='0120=05'
FACTS='\n'.join(facts)
HEAD=f"table ../table.set\nfloor 0197\nsplit 001B\n{FACTS}\n"
LAG=f"""
contract 8 handler lag assumed
writes 001B 00E0-00EF 0100-0185
puts 07ED={{01}}
exit b<b v=0 q=0 i=0 001B=01 {TIES}
row C060 i=0 q=0 t=19456 001B=01 {TIES}

contract 9 handler lag_quiet assumed
exit b<b v=0 q=0 i=0 001B=81
row C060 i=0 q=0 t=19456 001B=81
"""
A=S(SOUNDS|DPCM)
# Deeper than this an NMI is a stop of t3.claim, since the handler would write below 0197: `lag` needs 17 bytes, `lag_quiet` 6.
HEADS=f'''
# An NMI while the last frame's work isn't done: only the sound goes on.
contract 0 handler lag
at A7-F6
row C060 i=0 q=0 t=19456 001B=01 {TIES}

# The same while a sound is being set up: not even that.
contract 1 handler lag_quiet
at 9C-F6
row C060 i=0 q=0 t=19456 001B=81

contract 2 routine handle_sound_slots assumed
writes 001B 00E0-00EF 0100-0185
puts 07ED={{01}}
exit 8102 b=1 v=0 q=0 i=0 t=500 u=16000 001B=01 {TIES}
row 80D5 b=1 v=0 q=0 i=0 t=17000 001B=01 {TIES}
'''
if __name__=='__main__':
    if sys.argv[1]=='words': print(TIES)
    if sys.argv[1]=='facts': print(FACTS)
    if sys.argv[1]=='heads': print(HEAD+HEADS)
    if sys.argv[1]=='engine':
        print(HEAD+f"\ncontract 0 routine handle_sound_slots\nat A0-F6\nrow 80D5 b=1 v=0 q=0 i=0 t=17000 001B=01 {TIES}\n\n# The first call behind RESET.\ncontract 1 routine handle_sound_slots_first\nat A0-F6\nrow 80D5 b=1 v=0 q=0 i=0 t=17000 001B=01 0120=00 0106-010B=00 0148-014B=00\n"+LAG.replace('contract 8','contract 2').replace('contract 9','contract 3'))
    if sys.argv[1]=='start':
        print(HEAD+f"\ncontract 0 routine play_sound\nat A0-F6\nrow C16B i=0 001B=01 A:{{{A}}} {TIES}\n\ncontract 1 routine init_APU_channels\nat A0-F6\nrow C183 i=0 001B=01 {TIES}\n\ncontract 2 routine load_bank_number\nat A0-F6\nrow C139 i=0 001B=01 Y:{{00-07}} {TIES}\n"+LAG.replace('contract 8','contract 3').replace('contract 9','contract 4'))
