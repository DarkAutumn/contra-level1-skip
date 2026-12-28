# held.nes: a branch that is taken all the time, a sample that plays all the time, and a handler that notes where it came from
import sys
def h(s): return bytes.fromhex(s.replace(" ",""))
out=bytearray(0x4000)
reset=h("78 D8 A2 FF 9A A9 00 8D 00 20 8D 01 20 2C 02 20 10 FB 2C 02 20 10 FB A9 40 8D 17 40 A9 0F 8D 10 40 A9 00 8D 12 40 A9 FF 8D 13 40 A9 90 8D 00 20")
loop=0xC000+len(reset); reset+=h("E8 D0 FD 4C")+bytes([loop&255,loop>>8])
# NMI: A,X; note X and the return address's low byte at $0300+count and $0400+count; wait by count; restart the sample
nmi=h("48 8A 48 98 48 BA A4 10 BD 05 01 99 00 03 8A 99 00 04 A9 1F 8D 15 40 A6 11 CA D0 FD E6 10 A5 11 18 69 07 85 11 AD 02 20 68 A8 68 AA 68 40")
out[:len(reset)]=reset; out[0x1000:0x1000+len(nmi)]=nmi; out[0x3FFA:]=h("00 D0 00 C0 00 C0")
rom=b"NES\x1a"+bytes([2,0,0x21,0])+bytes(8)+bytes(0x4000)+bytes(out)
open("held.nes","wb").write(rom); open("held.pads","w").write("00 00\n"*int(sys.argv[1]))
