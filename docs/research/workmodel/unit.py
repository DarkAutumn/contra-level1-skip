# Tiles and cycles of each sprite code (1.3): python3 unit.py
from btn import *
P,T=load('h-start'); r0=T(639)
# player sprite codes: tiles, cost of load_sprite_to_cpu_mem (attr 0 / flipped) at x=100,y=100
def spr(code,attr=0,x=100,y=100):
    m=M(r0,(0,0),1); m.r[0]=attr;m.r[1]=y;m.r[2]=x;m.r[4]=0x4c;m.r[7]=0x3f
    c=m.call('load_sprite_to_cpu_mem',a=code); return 0x3f-m.r[7],c
if __name__=='__main__':
    print('spr tiles cost(attr0) cost(hflip) cost(v+h flip) cost(recoil bit3) ')
    for c in list(range(2,0x25))+[0x26,0x27,0x28,0x29,0x2a,0x2b,0x30,0x31,0x32,0x33,0x34,0x35,0x36,0x37,0x38,0x39,0x3a,0x3b,0x3c,0x3d,0x3e,0x3f,0x40,0x47,0x73]:
        a=spr(c); print(hex(c),a[0],a[1],spr(c,0x40)[1],spr(c,0xc0)[1],spr(c,8)[1], 'edge x=5:',spr(c,0,5),'x=250',spr(c,0,250))
