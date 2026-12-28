//! `sound ROM IN.apu OUT.wav`: plays the writes to the sound registers that `video-render` has listed, as a 2A03 would, and writes 48 kHz mono.
//! Good enough to tell when what is heard; the mixer is the usual linear approximation.
use std::fs;

const RATE: f64 = 1_789_772.727;
const LENGTHS: [u8; 32] =
    [10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22, 192, 24, 72, 26, 16, 28, 32, 30];
const NOISE: [u16; 16] = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];
const DMC: [u16; 16] = [428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54];
const DUTY: [[u8; 8]; 4] = [[0, 1, 0, 0, 0, 0, 0, 0], [0, 1, 1, 0, 0, 0, 0, 0], [0, 1, 1, 1, 1, 0, 0, 0], [1, 0, 0, 1, 1, 1, 1, 1]];

#[derive(Default, Clone, Copy)]
struct Tone {
    r: [u8; 4],
    on: bool,
    length: u8,
    start: bool,
    decay: u8,
    divider: u8,
    sweep: u8,
    reload: bool,
    period: u16,
    timer: u16,
    step: u8,
    second: bool,
}

impl Tone {
    fn write(&mut self, at: usize, value: u8) {
        self.r[at] = value;
        match at {
            1 => self.reload = true,
            2 => self.period = self.period & 0x700 | u16::from(value),
            3 => {
                self.period = self.period & 0xFF | u16::from(value & 7) << 8;
                self.length = if self.on { LENGTHS[usize::from(value >> 3)] } else { 0 };
                self.start = true;
                self.step = 0;
            }
            _ => (),
        }
    }
    fn volume(&self) -> u8 {
        if self.r[0] & 16 != 0 { self.r[0] & 15 } else { self.decay }
    }
    fn quarter(&mut self) {
        if self.start {
            (self.start, self.decay, self.divider) = (false, 15, self.r[0] & 15);
        } else if self.divider == 0 {
            self.divider = self.r[0] & 15;
            self.decay = if self.decay > 0 { self.decay - 1 } else if self.r[0] & 32 != 0 { 15 } else { 0 };
        } else {
            self.divider -= 1;
        }
    }
    fn half(&mut self) {
        if self.length > 0 && self.r[0] & 32 == 0 {
            self.length -= 1;
        }
    }
    fn target(&self) -> u16 {
        let change = self.period >> (self.r[1] & 7);
        if self.r[1] & 8 != 0 { self.period.wrapping_sub(change + u16::from(!self.second)) } else { self.period + change }
    }
    fn sweep(&mut self) {
        if self.sweep == 0 && self.r[1] & 128 != 0 && self.r[1] & 7 != 0 && self.period >= 8 && self.target() < 0x800 {
            self.period = self.target();
        }
        if self.sweep == 0 || self.reload {
            (self.sweep, self.reload) = (self.r[1] >> 4 & 7, false);
        } else {
            self.sweep -= 1;
        }
    }
    fn pulse(&self) -> u8 {
        let mute = self.length == 0 || self.period < 8 || (self.r[1] & 8 == 0 && self.target() > 0x7FF);
        if mute { 0 } else { DUTY[usize::from(self.r[0] >> 6)][usize::from(self.step)] * self.volume() }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rom = fs::read(&args[0]).unwrap();
    let last = &rom[rom.len() - 0x4000..];
    let text = fs::read_to_string(&args[1]).unwrap();
    // A frame is 29,780.5 cycles on average.
    let mut writes: Vec<(f64, usize, u8)> = text
        .lines()
        .map(|line| {
            let w: Vec<&str> = line.split(' ').collect();
            let (frame, cycle): (f64, f64) = (w[0].parse().unwrap(), w[1].parse().unwrap());
            (frame * 29780.5 + cycle, usize::from_str_radix(&w[2][2..], 16).unwrap(), u8::from_str_radix(&w[3], 16).unwrap())
        })
        .collect();
    writes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = writes.last().unwrap().0 as u64 + 60_000;
    let mut p = [Tone::default(); 2];
    p[1].second = true;
    let (mut tri, mut noise) = (Tone::default(), Tone::default());
    let (mut linear, mut lreload, mut lfsr) = (0u8, false, 1u16);
    let (mut d, mut level, mut left, mut address, mut bits, mut shift, mut dt) = ([0u8; 4], 0u8, 0u32, 0usize, 0u8, 0u8, 0u16);
    let (mut next, mut fc) = (0, 0u32);
    let (mut out, mut sum, mut count, mut phase) = (Vec::new(), 0f64, 0f64, 0f64);
    for now in 0..end {
        while next < writes.len() && writes[next].0 <= now as f64 {
            let (_, r, v) = writes[next];
            next += 1;
            match r {
                0..4 => p[0].write(r, v),
                4..8 => p[1].write(r - 4, v),
                8..12 => {
                    tri.write(r - 8, v);
                    lreload |= r == 11;
                }
                12..16 => noise.write(r - 12, v),
                16..20 => {
                    d[r - 16] = v;
                    if r == 17 {
                        level = v & 127;
                    }
                }
                0x15 => {
                    let [one, two] = &mut p;
                    for (k, t) in [one, two, &mut tri, &mut noise].into_iter().enumerate() {
                        t.on = v >> k & 1 == 1;
                        if !t.on {
                            t.length = 0;
                        }
                    }
                    if v & 16 == 0 {
                        left = 0;
                    } else if left == 0 {
                        (address, left) = (0xC000 + usize::from(d[2]) * 64, u32::from(d[3]) * 16 + 1);
                    }
                }
                _ => (),
            }
        }
        // Five steps, as Contra sets it.
        fc += 1;
        let (quarter, half) = match fc {
            7457 | 22371 => (true, false),
            14913 => (true, true),
            37281 => {
                fc = 0;
                (true, true)
            }
            _ => (false, false),
        };
        if quarter {
            p[0].quarter();
            p[1].quarter();
            noise.quarter();
            if lreload {
                linear = tri.r[0] & 127;
            } else if linear > 0 {
                linear -= 1;
            }
            if tri.r[0] & 128 == 0 {
                lreload = false;
            }
        }
        if half {
            for t in &mut p {
                t.half();
                t.sweep();
            }
            noise.half();
            if tri.length > 0 && tri.r[0] & 128 == 0 {
                tri.length -= 1;
            }
        }
        if now & 1 == 0 {
            for t in &mut p {
                if t.timer == 0 {
                    t.timer = t.period;
                    t.step = (t.step + 7) & 7;
                } else {
                    t.timer -= 1;
                }
            }
        }
        if noise.timer == 0 {
            noise.timer = NOISE[usize::from(noise.r[2] & 15)] - 1;
            let bit = (lfsr ^ lfsr >> if noise.r[2] & 128 != 0 { 6 } else { 1 }) & 1;
            lfsr = lfsr >> 1 | bit << 14;
        } else {
            noise.timer -= 1;
        }
        if tri.timer == 0 {
            tri.timer = tri.period;
            if linear > 0 && tri.length > 0 && tri.period > 1 {
                tri.step = (tri.step + 1) & 31;
            }
        } else {
            tri.timer -= 1;
        }
        if dt == 0 {
            dt = DMC[usize::from(d[0] & 15)] - 1;
            if bits == 0 && left > 0 {
                (shift, bits, left) = (last[address - 0xC000], 8, left - 1);
                address = if address == 0xFFFF { 0x8000 } else { address + 1 };
                if left == 0 && d[0] & 64 != 0 {
                    (address, left) = (0xC000 + usize::from(d[2]) * 64, u32::from(d[3]) * 16 + 1);
                }
            }
            if bits > 0 {
                if shift & 1 == 1 && level < 126 {
                    level += 2;
                } else if shift & 1 == 0 && level > 1 {
                    level -= 2;
                }
                shift >>= 1;
                bits -= 1;
            }
        } else {
            dt -= 1;
        }
        let t = if tri.step < 16 { 15 - tri.step } else { tri.step - 16 };
        let n = if noise.length > 0 && lfsr & 1 == 0 { noise.volume() } else { 0 };
        let pulses = f64::from(p[0].pulse() + p[1].pulse());
        let rest = f64::from(t) / 8227. + f64::from(n) / 12241. + f64::from(level) / 22638.;
        sum += if pulses > 0. { 95.88 / (8128. / pulses + 100.) } else { 0. } + if rest > 0. { 159.79 / (1. / rest + 100.) } else { 0. };
        count += 1.;
        phase += 48_000. / RATE;
        if phase >= 1. {
            phase -= 1.;
            out.push((sum / count * 32000.) as i16);
            (sum, count) = (0., 0.);
        }
    }
    let size = out.len() as u32 * 2;
    let mut wav = Vec::from(*b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(48_000u32.to_le_bytes());
    wav.extend(96_000u32.to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend(size.to_le_bytes());
    out.iter().for_each(|s| wav.extend(s.to_le_bytes()));
    fs::write(&args[2], wav).unwrap();
}
