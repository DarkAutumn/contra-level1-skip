//! `video-render ROM PADS OUT [--from A] [--to B] [--poke FRAME:ADDR=VALUE] [--phase D/G]`
//!
//! Plays PADS from power-on and writes, for frames A to B, a record of 65,824 bytes to `OUT.frames`: 61,440 pixels (colour 0-63), 2,048 bytes of work RAM as it
//! was when VBlank began, and, as the picture was drawn, 2,048 bytes of video RAM, 32 of palette and 256 of sprites.
//! `OUT.chr` has a line-up of (frame u32, 8,192 bytes) for each change of the tiles. `OUT.apu` is text: frame, cycle in the frame, register, value.
use contra_core::{Console, PowerOn, Probe, Rom, bus::State};
use std::{fs, io::Write};

/// Keeps a copy of the PPU's memory at the end of each frame, and the writes to the sound registers.
struct Watch {
    prg: Box<[u8; 0x2_0000]>,
    vram: Vec<u8>,
    chr: Vec<u8>,
    start: u64,
    frame: u64,
    log: Vec<u8>,
}

impl Probe for Watch {
    fn frame(&mut self, state: &mut State) {
        self.start = state.cpu.cycle;
        self.frame = state.ppu.frame_number();
    }

    fn frame_end(&mut self, state: &mut State) {
        self.vram.clear();
        self.vram.extend_from_slice(&*state.ciram);
        // SAFETY: `PaletteRam` is a transparent wrapper around 32 bytes.
        let palette: [u8; 32] = unsafe { std::mem::transmute_copy(&state.ppu.palette) };
        self.vram.extend_from_slice(&palette);
        self.vram.extend_from_slice(&*state.ppu.oamdata);
        self.chr.clear();
        self.chr.extend_from_slice(&*state.chr);
    }

    fn instruction(&mut self, state: &State) {
        let pc = usize::from(state.cpu.pc);
        let at = |a: usize| match a {
            0x8000..0xC000 => self.prg[usize::from(state.bank) * 0x4000 + a - 0x8000],
            0xC000..0x1_0000 => self.prg[0x1_C000 + a - 0xC000],
            _ => state.wram[a & 0x7FF],
        };
        let (value, index) = match at(pc) {
            0x8D => (state.cpu.acc, 0),
            0x9D => (state.cpu.acc, state.cpu.x),
            0x99 => (state.cpu.acc, state.cpu.y),
            0x8E => (state.cpu.x, 0),
            0x8C => (state.cpu.y, 0),
            _ => return,
        };
        let address = usize::from(at(pc + 1)) + usize::from(at(pc + 2)) * 256 + usize::from(index);
        if (0x4000..0x4018).contains(&address) && address != 0x4014 && address != 0x4016 {
            writeln!(self.log, "{} {} {address:04X} {value:02X}", self.frame, state.cpu.cycle - self.start).unwrap();
        }
    }
}

fn main() {
    let mut words = Vec::new();
    let (mut from, mut to, mut pokes, mut phase) = (0, u64::MAX, Vec::new(), (0, false));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().expect("a value");
        match arg.as_str() {
            "--from" => from = value().parse().unwrap(),
            "--to" => to = value().parse().unwrap(),
            "--phase" => {
                let text = value();
                let (dot, get) = text.split_once('/').unwrap();
                phase = (dot.parse().unwrap(), get == "1");
            }
            "--poke" => {
                let text = value();
                let (frame, rest) = text.split_once(':').unwrap();
                let (address, byte) = rest.split_once('=').unwrap();
                pokes.push((
                    frame.parse::<u64>().unwrap(),
                    u16::from_str_radix(address, 16).unwrap(),
                    u8::from_str_radix(byte, 16).unwrap(),
                ));
            }
            _ => words.push(arg),
        }
    }
    let [rom, pads, out] = words.try_into().expect("ROM PADS OUT");
    let rom = Rom::from_ines(&fs::read(rom).unwrap()).unwrap();
    let watch = Watch { prg: Box::new(*rom.prg()), vram: Vec::new(), chr: Vec::new(), start: 0, frame: 0, log: Vec::new() };
    let mut console = Console::with_probe(rom, PowerOn::phase(phase.0, phase.1), watch);
    let mut frames = std::io::BufWriter::new(fs::File::create(format!("{out}.frames")).unwrap());
    let mut tiles = fs::File::create(format!("{out}.chr")).unwrap();
    let mut last = Vec::new();
    for line in fs::read_to_string(pads).unwrap().lines() {
        let frame = console.frame();
        if frame > to {
            break;
        }
        for &(_, address, value) in pokes.iter().filter(|poke| poke.0 == frame) {
            console.poke(address, value);
        }
        let mut two = line.split_whitespace().map(|word| u8::from_str_radix(word, 16).unwrap());
        console.run_frame([two.next().unwrap(), two.next().unwrap()], true).unwrap();
        if frame < from {
            continue;
        }
        let pixels: Vec<u8> = console.pixels().unwrap().iter().map(|&p| (p & 63) as u8).collect();
        frames.write_all(&pixels).unwrap();
        frames.write_all(console.frame_ram().unwrap()).unwrap();
        frames.write_all(&console.probe().vram).unwrap();
        let chr = &console.probe().chr;
        if last != *chr {
            tiles.write_all(&(frame as u32).to_le_bytes()).unwrap();
            tiles.write_all(chr).unwrap();
            last.clone_from(chr);
        }
    }
    fs::write(format!("{out}.apu"), &console.probe().log).unwrap();
}
