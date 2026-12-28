# Library: a 6502 and UNROM model of one Contra logic frame, with a cycle profile. No sample DMA.
# Not run by itself. The scripts beside it are: `python3 NAME.py`, from this folder; each says how in its first line.
# CONTRA = the project's folder, CONTRA_PADS = the inputs, CONTRA_TRACES = where RAM traces and rec.pkl go (made when missing).
import re,sys,os,subprocess,bisect,collections
ROOT=os.environ.get('CONTRA',os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))))
PADS=os.environ.get('CONTRA_PADS',ROOT+'/wt/share')
TRACES=os.environ.get('CONTRA_TRACES',ROOT+'/wt/workmodel')
R=open(ROOT+'/nes-contra-us/baserom.nes','rb').read()[16:]
BANK=[R[i*0x4000:(i+1)*0x4000] for i in range(8)]
OPS={}
def d(s,m,c,codes):
    for x in codes.split(): OPS[int(x,16)]=(s,m,c)
T="""ora 01izx6 05zp3 09imm2 0Dabs4 11izy5 15zpx4 19aby4 1Dabx4
and 21izx6 25zp3 29imm2 2Dabs4 31izy5 35zpx4 39aby4 3Dabx4
eor 41izx6 45zp3 49imm2 4Dabs4 51izy5 55zpx4 59aby4 5Dabx4
adc 61izx6 65zp3 69imm2 6Dabs4 71izy5 75zpx4 79aby4 7Dabx4
sta 81izx6 85zp3 8Dabs4 91izy6 95zpx4 99aby5 9Dabx5
lda A1izx6 A5zp3 A9imm2 ADabs4 B1izy5 B5zpx4 B9aby4 BDabx4
cmp C1izx6 C5zp3 C9imm2 CDabs4 D1izy5 D5zpx4 D9aby4 DDabx4
sbc E1izx6 E5zp3 E9imm2 EDabs4 F1izy5 F5zpx4 F9aby4 FDabx4
asl 06zp5 0Aacc2 0Eabs6 16zpx6 1Eabx7
rol 26zp5 2Aacc2 2Eabs6 36zpx6 3Eabx7
lsr 46zp5 4Aacc2 4Eabs6 56zpx6 5Eabx7
ror 66zp5 6Aacc2 6Eabs6 76zpx6 7Eabx7
dec C6zp5 CEabs6 D6zpx6 DEabx7
inc E6zp5 EEabs6 F6zpx6 FEabx7
ldx A2imm2 A6zp3 AEabs4 B6zpy4 BEaby4
ldy A0imm2 A4zp3 ACabs4 B4zpx4 BCabx4
stx 86zp3 8Eabs4 96zpy4
sty 84zp3 8Cabs4 94zpx4
cpx E0imm2 E4zp3 ECabs4
cpy C0imm2 C4zp3 CCabs4
bit 24zp3 2Cabs4
jmp 4Cabs3 6Cind5
jsr 20abs6
rts 60imp6
rti 40imp6
php 08imp3
pha 48imp3
plp 28imp4
pla 68imp4
clc 18imp2
sec 38imp2
cli 58imp2
sei 78imp2
clv B8imp2
cld D8imp2
sed F8imp2
tya 98imp2
txa 8Aimp2
txs 9Aimp2
tay A8imp2
tax AAimp2
tsx BAimp2
dey 88imp2
dex CAimp2
iny C8imp2
inx E8imp2
nop EAimp2
bpl 10rel2
bmi 30rel2
bvc 50rel2
bvs 70rel2
bcc 90rel2
bcs B0rel2
bne D0rel2
beq F0rel2"""
for l in T.split('\n'):
    n,*r=l.split()
    for x in r:
        m=re.match(r'(..)(.*)(\d)$',x); OPS[int(m[1],16)]=(n,m[2],int(m[3]))
LEN={'imp':1,'acc':1,'imm':2,'zp':2,'zpx':2,'zpy':2,'izx':2,'izy':2,'rel':2,'abs':3,'abx':3,'aby':3,'ind':3}
# symbols
SEG={8+i:i for i in range(8)}
labs=collections.defaultdict(dict); RAMSYM={}; ADDR={}
for l in open(ROOT+'/nes-contra-us/contra.dbg'):
    if l.startswith('sym\t') and 'val=' in l and 'type=lab' in l:
        n=re.search(r'name="([^"]*)"',l)[1]; v=int(re.search(r'val=(0x[0-9A-F]+)',l)[1],16); s=re.search(r'seg=(\d+)',l)
        if s and int(s[1]) in SEG:
            b=SEG[int(s[1])]
            if n.startswith('@'): continue
            labs[b].setdefault(v,n); ADDR[n]=(b,v)
        else: RAMSYM.setdefault(n,v)
KEY={b:sorted(labs[b]) for b in labs}
def sym(b,pc):
    k=KEY[b]; i=bisect.bisect_right(k,pc)-1
    return labs[b][k[i]] if i>=0 else hex(pc)
def RA(n): return RAMSYM[n]
class M:
    def __init__(s,ram,pads=(0,0),bank=0):
        s.r=bytearray(ram); s.pads=pads; s.bank=bank; s.sh=[0,0]; s.strobe=0
        s.a=s.x=s.y=0; s.s=0xff; s.c=0; s.n=s.z=s.v=s.C=0; s.i=1; s.dd=0; s.odd=0
        s.ppulog=0; s.w4015=[]; s.lags=[]; s.hook=None; s.sprdma=0
    def rd(s,a):
        if a<0x2000: return s.r[a&0x7ff]
        if a>=0xc000: return BANK[7][a-0xc000]
        if a>=0x8000: return BANK[s.bank][a-0x8000]
        if a==0x2002: return 0x80
        if a==0x4016 or a==0x4017:
            p=a&1
            if s.strobe: return 0x40|(s.pads[p]&0x80>>7)
            v=s.sh[p]>>7&1; s.sh[p]=(s.sh[p]<<1|1)&0xff; return 0x40|v
        return 0
    def wr(s,a,v):
        if a<0x2000: s.r[a&0x7ff]=v
        elif a>=0x8000: s.bank=v&7
        elif a==0x4014: s.dma=1
        elif a==0x4016:
            s.strobe=v&1
            if v&1: s.sh=[s.pads[0],s.pads[1]]
        elif a==0x4015 : s.w4015.append((s.c,v))
    def push(s,v): s.r[0x100+s.s]=v; s.s=(s.s-1)&255
    def pop(s): s.s=(s.s+1)&255; return s.r[0x100+s.s]
    def P(s): return s.n<<7|s.v<<6|0x20|s.dd<<3|s.i<<2|s.z<<1|s.C
    def setP(s,p): s.n=p>>7;s.v=p>>6&1;s.dd=p>>3&1;s.i=p>>2&1;s.z=p>>1&1;s.C=p&1
    def nmi(s):
        s.push(s.pc>>8); s.push(s.pc&255); s.push(s.P()&0xef); s.i=1; s.pc=0xc060; s.c+=7
    # run a logic frame; prof(sym path) gets cycles
    def call(s,name,a=0,x=0,y=0,sp=0xf0):
        # cost of `jsr name`..rts, from the 1st instruction to after the rts
        b,v=ADDR[name] if isinstance(name,str) else name
        if b<7: s.bank=b
        s.s=sp; s.push(0x01); s.push(0xff); s.pc=v; s.c=0; s.a=a;s.x=x;s.y=y; s.stop=0x200
        return s.frame(lagnmi=False,go=False)
    def frame(s,period=29780.5,lagnmi=True,trace=None,go=True):
        r=s.r
        if go:
            s.stop=None; s.pc=0xcc00; s.push(0xc0);s.push(0x5c);s.push(4); s.i=1; s.pc=0xc060; s.c=0
        self=collections.Counter(); incl=collections.Counter(); calls=collections.Counter(); 
        s.self=self; s.incl=incl; s.calls=calls; s.ev=[]
        nxt=period-7; inlag=None; prev=[]; stack=[('ROOT',s.s,0,0)]
        rd=s.rd; wr=s.wr; s.dma=0; N=0
        while True:
            pc=s.pc
            if lagnmi and s.c>=nxt and inlag is None:
                if r[0x1b]:
                    inlag=(s.s,s.c); s.nmi(); nxt+=period; pc=s.pc
                    stack.append(('LAG',inlag[0],inlag[1],0))
                else: break
            b=7 if pc>=0xc000 else s.bank
            B=BANK[b]; o=pc&0x3fff; op=B[o]; n,m,cy=OPS[op]
            if trace is not None: trace.append((s.c,b,pc,s.s))
            if s.hook: s.hook(s,b,pc)
            s.pc=pc+LEN[m]; c0=s.c
            if m=='imp' or m=='acc': pass
            elif m=='imm': ea=pc+1
            elif m=='zp': ea=B[o+1]
            elif m=='zpx': ea=(B[o+1]+s.x)&255
            elif m=='zpy': ea=(B[o+1]+s.y)&255
            elif m=='rel': ea=s.pc+(B[o+1]^128)-128
            else:
                if m=='abs': ea=B[o+1]|B[o+2]<<8
                elif m=='abx' or m=='aby':
                    base=B[o+1]|B[o+2]<<8; ea=(base+(s.x if m=='abx' else s.y))&0xffff
                    if cy==4 and (base^ea)&0xff00: cy+=1
                elif m=='izy':
                    z=B[o+1]; base=r[z]|r[(z+1)&255]<<8; ea=(base+s.y)&0xffff
                    if cy==5 and (base^ea)&0xff00: cy+=1
                elif m=='izx': z=(B[o+1]+s.x)&255; ea=r[z]|r[(z+1)&255]<<8
                elif m=='ind': z=B[o+1]|B[o+2]<<8; ea=rd(z)|rd((z&0xff00)|((z+1)&255))<<8
            v=None
            if n in('lda','ldx','ldy','ora','and','eor','adc','sbc','cmp','cpx','cpy','bit'):
                v=rd(ea)
                if n=='lda': s.a=v
                elif n=='ldx': s.x=v
                elif n=='ldy': s.y=v
                elif n=='ora': s.a|=v; v=s.a
                elif n=='and': s.a&=v; v=s.a
                elif n=='eor': s.a^=v; v=s.a
                elif n=='adc' or n=='sbc':
                    if n=='sbc': v^=255
                    t=s.a+v+s.C; s.v=((~(s.a^v))&(s.a^t))>>7&1; s.C=t>>8; s.a=v=t&255
                elif n=='bit': s.n=v>>7;s.v=v>>6&1;s.z=(v&s.a)==0; v=None
                else:
                    q=s.a if n=='cmp' else s.x if n=='cpx' else s.y
                    s.C=int(q>=v); v=(q-v)&255
            elif n=='sta': wr(ea,s.a)
            elif n=='stx': wr(ea,s.x)
            elif n=='sty': wr(ea,s.y)
            elif m=='rel':
                t={'bpl':not s.n,'bmi':s.n,'bvc':not s.v,'bvs':s.v,'bcc':not s.C,'bcs':s.C,'bne':not s.z,'beq':s.z}[n]
                if t:
                    cy+=1+(((s.pc^ea)&0xff00)!=0); s.pc=ea
            elif n in('inc','dec'): v=(rd(ea)+(1 if n=='inc' else 255))&255; wr(ea,v)
            elif n in('asl','lsr','rol','ror'):
                v=s.a if m=='acc' else rd(ea)
                if n=='asl': c=v>>7;v=v<<1&255
                elif n=='lsr': c=v&1;v>>=1
                elif n=='rol': c=v>>7;v=(v<<1|s.C)&255
                else: c=v&1;v=v>>1|s.C<<7
                s.C=c
                if m=='acc': s.a=v
                else: wr(ea,v)
            elif n=='jsr':
                q=s.pc-1; s.push(q>>8); s.push(q&255); s.pc=ea
            elif n=='rts': q=s.pop(); q|=s.pop()<<8; s.pc=q+1
            elif n=='rti': s.setP(s.pop()); q=s.pop(); s.pc=q|s.pop()<<8
            elif n=='jmp': s.pc=ea
            elif n=='pha': s.push(s.a)
            elif n=='php': s.push(s.P()|0x10)
            elif n=='pla': s.a=v=s.pop()
            elif n=='plp': s.setP(s.pop())
            elif n=='tax': s.x=v=s.a
            elif n=='txa': s.a=v=s.x
            elif n=='tay': s.y=v=s.a
            elif n=='tya': s.a=v=s.y
            elif n=='tsx': s.x=v=s.s
            elif n=='txs': s.s=s.x
            elif n=='inx': s.x=v=(s.x+1)&255
            elif n=='dex': s.x=v=(s.x-1)&255
            elif n=='iny': s.y=v=(s.y+1)&255
            elif n=='dey': s.y=v=(s.y-1)&255
            elif n=='clc': s.C=0
            elif n=='sec': s.C=1
            if v is not None: s.n=v>>7; s.z=int(v==0)
            s.n=int(s.n); s.z=int(s.z)
            if s.dma: cy+=513+(s.c&1); s.dma=0; s.sprdma=513
            s.c+=cy
            nb=7 if s.pc>=0xc000 else s.bank
            self[sym(b,pc)]+=cy
            if n=='jsr': stack.append((sym(nb,s.pc),(s.s+2)&255,s.c-6,s.x)); calls[stack[-1][0]]+=1
            while stack and s.s>=stack[-1][1] and len(stack)>1 and n in('rts','rti','pla'):
                nm,_,c,x=stack.pop(); incl[nm]+=s.c-c; s.ev.append((nm,c,s.c-c,len(stack),x,stack[-1][0]))
                if nm=='LAG': s.lags.append(s.c-c); inlag=None
            N+=1
            if s.stop is not None and s.pc==s.stop: s.total=s.c; break
            if pc==0xc0ad and b==7: s.total=s.c+7; break   # sta $1B done: work, NMI edge ~ entry
        s.N=N
        return s.total
def pads(path):
    return [tuple(int(f'{int(x,16):08b}'[::-1],2) for x in l.split()[:2]) for l in open(path) if l.strip() and not l.startswith('#')]
def ramtrace(path):
    t=open(path,'rb').read(); return lambda f:t[f*2048:(f+1)*2048]
def load(name):
    # an input's pads (bits as in the game's RAM) and its RAM trace: T(f) = RAM at the end of frame f
    p=f'{PADS}/{name}.pads'; t=f'{TRACES}/{name}.ram'
    if not os.path.exists(t):
        os.makedirs(TRACES,exist_ok=True)
        subprocess.run([ROOT+'/crates/target/release/contra','replay',p,'--trace',t],check=True,cwd=ROOT,stdout=subprocess.DEVNULL)
    return pads(p),ramtrace(t)
