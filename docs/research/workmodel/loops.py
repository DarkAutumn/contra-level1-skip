# Cycles of each pass of the two collision loops (1.2): python3 loops.py
from btn import *
b,bt=ADDR['bullet_enemy_collision_test']; b,cp=ADDR['check_players_collision']; b,ed=ADDR['set_enemy_collision_box'];
H=collections.Counter(); PH=collections.Counter()
# loop head of bullets: first `lda PLAYER_BULLET_SPRITE_CODE,x` ; find by opcode BD 68 03
code=BANK[7]; o=code.find(bytes([0xbd,RA('PLAYER_BULLET_SPRITE_CODE')&255,RA('PLAYER_BULLET_SPRITE_CODE')>>8]),bt-0xc000); head=0xc000+o
phead=cp+2  # after ldx #$01
print(hex(head),hex(phead),hex(cp),'player bullets at',hex(RA('PLAYER_BULLET_SPRITE_CODE')))
import bisect
for name,A,s_ in(('h-bridge',1705,37),('h-spread8',3309,71),('h-screen3',1900,71),('h-wall',4000,97),('h-start',900,97)):
    P,T=load(name)
    for f in range(A,len(P),s_):
        r=T(f-1)
        if r[0x1b]: continue
        m=M(r,P[f],1); tr=[]; m.frame(trace=tr,lagnmi=False)
        i=0;n=len(tr)
        while i<n:
            c,bk,pc,s=tr[i]
            if bk==7 and pc in(head,phead):
                j=i+1; path=[pc]
                while j<n:
                    c2,b2,p2,s2=tr[j]
                    if b2==7 and p2==pc and s2==s: break
                    if s2>s and p2!=pc: break
                    if pc==head and b2==7 and p2==ADDR['bullet_collision_logic'][1]: path.append('HIT')
                    if b2==7 and s2==s: path.append(p2)
                    j+=1
                if j<n:
                    k=(H if pc==head else PH)
                    # classify by last pc before the next-iteration tail
                    q=[x for x in path if x!='HIT']; hit='HIT' in path
                    k[(tr[j][0]-c, 'HIT' if hit else '', len(q), tr[j][2]==pc)]+=1
            i+=1
for t,K in(('bullet loop',H),('player loop',PH)):
    print(t)
    for k,v in sorted(K.items(),key=lambda t:-t[1])[:36]: print('  ',k,v)
