//! Programs for Contra's board, made from a seed, that do what Contra does and more: an idle loop like its own, handlers longer
//! than a frame, samples, pads read while a sample plays, banks switched against the ROM, `$2000-$2002` at awkward times.
//! They let the fast paths be tested without the game.

use std::collections::BTreeMap;

/// xorshift64*.
pub struct Random(u64);

impl Random {
    pub const fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub const fn word(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    pub const fn below(&mut self, end: u64) -> u64 {
        self.word() % end
    }

    pub const fn byte(&mut self) -> u8 {
        self.word() as u8
    }

    pub const fn of<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.below(choices.len() as u64) as usize]
    }
}

/// Code at one address after another. A branch or jump to a label may come before the label.
struct Code {
    at: u16,
    bytes: Vec<u8>,
    labels: BTreeMap<u32, u16>,
    branches: Vec<(usize, u32, bool)>,
    next: u32,
}

impl Code {
    const fn new(at: u16) -> Self {
        Self { at, bytes: Vec::new(), labels: BTreeMap::new(), branches: Vec::new(), next: 0 }
    }

    fn put(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    const fn label(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    fn here(&mut self, label: u32) {
        self.labels.insert(label, self.at + self.bytes.len() as u16);
    }

    fn branch(&mut self, opcode: u8, label: u32) {
        self.branches.push((self.bytes.len(), label, false));
        self.put(&[opcode, 0]);
    }

    fn jump(&mut self, label: u32) {
        self.branches.push((self.bytes.len(), label, true));
        self.put(&[0x4C, 0, 0]);
    }

    /// `LDA #value; STA to`.
    fn store(&mut self, value: u8, to: u16) {
        self.put(&[0xA9, value, 0x8D, to as u8, (to >> 8) as u8]);
    }

    fn finish(mut self) -> Vec<u8> {
        for (at, label, jump) in self.branches {
            let to = self.labels[&label];
            if jump {
                self.bytes[at + 1..at + 3].copy_from_slice(&to.to_le_bytes());
            } else {
                let offset = i32::from(to) - i32::from(self.at) - at as i32 - 2;
                self.bytes[at + 1] = i8::try_from(offset).expect("a short branch") as u8;
            }
        }
        self.bytes
    }
}

/// One piece of the NMI's handler. `$1A` counts frames, `$34` is stirred by the idle loop, `$04` and `$05` are the pads.
fn piece(code: &mut Code, random: &mut Random) {
    let (again, over) = (code.label(), code.label());
    match random.below(17) {
        // LDX from something that changes; DEX; BNE
        0 | 1 => {
            code.put(&[0xA6, random.of(&[0x34, 0x34, 0x04, 0x1A])]);
            code.here(again);
            code.put(&[0xCA]);
            code.branch(0xD0, again);
            code.put(&[0xA5, 0x34, 0x69, random.byte(), 0x85, 0x34]);
        }
        // both pads
        2 | 3 => {
            code.put(&[0xA2, 1, 0x8E, 0x16, 0x40, 0xCA, 0x8E, 0x16, 0x40, 0xA0, 8]);
            code.here(again);
            code.put(&[0xAD, 0x16, 0x40, 0x4A, 0x26, 0x04, 0xAD, 0x17, 0x40, 0x4A, 0x26, 0x05, 0x88]);
            code.branch(0xD0, again);
        }
        // the strobe stays up until a later frame
        4 => code.put(&[0xA5, 0x1A, 0x29, 1, 0x8D, 0x16, 0x40, 0xAD, 0x16, 0x40, 0x85, 0x06]),
        // a sample, whose place, length and rate depend on $34, if A is held
        5..=7 => {
            code.put(&[0xA5, 0x34, 0x29, 0x80 | random.byte()]);
            code.branch(0xF0, over);
            code.put(&[0xA5, 0x34, 0x29, random.of(&[0x0F, 0x0F, 0x4F, 0x8F]), 0x8D, 0x10, 0x40]);
            code.put(&[0xA5, 0x34, 0x8D, 0x12, 0x40, 0x29, random.of(&[0, 1, 3]), 0x8D, 0x13, 0x40]);
            code.store(0x0F, 0x4015);
            code.store(0x1F, 0x4015);
            code.here(over);
        }
        8 => code.store(random.of(&[0x00, 0x0F, 0x10]), 0x4015),
        // the picture on or off
        9 => code.store(random.of(&[0x00, 0x1E, 0x18, 0x08]), 0x2001),
        // NMI off and on again, which raises another while VBlank lasts
        10 => {
            code.store(0x10, 0x2000);
            code.store(0x90, 0x2000);
        }
        // now and then a handler longer than a frame
        11 => {
            code.put(&[0xA5, 0x1A, 0x29, random.of(&[3, 7])]);
            code.branch(0xD0, over);
            code.put(&[0xA0, 10 + random.byte() % 40, 0xA2, 0]);
            code.here(again);
            code.put(&[0xCA]);
            code.branch(0xD0, again);
            code.put(&[0x88]);
            code.branch(0xD0, again);
            code.here(over);
        }
        // into the pre-render line, and then look at or write to the PPU: 2,273 cycles after VBlank began
        12 | 13 => {
            code.put(&[0xA0, 1, 0xA2, 100 + random.byte() % 80]);
            code.here(again);
            code.put(&[0xCA]);
            code.branch(0xD0, again);
            code.put(&[0x88]);
            code.branch(0x10, again);
            code.put(random.of(&[
                &[0x2C, 0x02, 0x20],
                &[0xEA, 0x2C, 0x02, 0x20],
                &[0xA9, 0x1E, 0x8D, 0x01, 0x20],
                &[0xA9, 0x90, 0x8D, 0x00, 0x20],
            ]));
        }
        // video RAM and the scroll
        14 => {
            let high = random.of(&[0x20, 0x24, 0x3F, 0x00]);
            code.put(&[0xA9, high, 0x8D, 0x06, 0x20, 0xA5, 0x34, 0x8D, 0x06, 0x20, 0xA2, 24]);
            code.here(again);
            code.put(&[0xA5, 0x1A, 0x65, 0x34, 0x8D, 0x07, 0x20, 0xCA]);
            code.branch(0xD0, again);
            code.put(&[
                0xAD, 0x07, 0x20, 0x85, 0x07, 0xAD, 0x04, 0x20, 0x85, 0x08, 0xA5, 0x1A, 0x8D, 0x05, 0x20, 0x8D, 0x05,
                0x20,
            ]);
        }
        // wait for VBlank by looking at it, which now and then takes the NMI away
        15 => {
            code.put(&[0xA5, 0x1A, 0x29, random.of(&[3, 7])]);
            code.branch(0xD0, over);
            code.here(again);
            code.put(random.of(&[&[0x2C, 0x02, 0x20], &[0xAD, 0x02, 0x20], &[0xEA, 0x2C, 0x02, 0x20]]));
            code.branch(0x10, again);
            code.here(over);
        }
        // unofficial opcodes: SLO, RLA, DCP, ISB, LAX, SAX
        _ => code.put(&[0x07, 0x60, 0x27, 0x61, 0xC7, 0x62, 0xE7, 0x63, 0xA7, 0x64, 0x87, 0x65]),
    }
}

/// The program of `seed`, as an iNES file. One in four has IRQs, from the frame counter and from samples.
pub fn program(seed: u64) -> Vec<u8> {
    let mut random = Random::new(seed);
    let irqs = seed % 4 == 3;

    let mut reset = Code::new(0xC000);
    reset.put(&[0x78, 0xD8, 0xA2, 0xFF, 0x9A]);
    reset.store(0, 0x2000);
    reset.store(0, 0x2001);
    for _ in 0..2 {
        let wait = reset.label();
        reset.here(wait);
        reset.put(&[0x2C, 0x02, 0x20]);
        reset.branch(0x10, wait);
    }
    reset.store(0x1E, 0x2001);
    reset.store(if irqs { 0x00 } else { 0x40 }, 0x4017);
    if irqs {
        reset.put(&[0x58]);
    }
    reset.store(0x90, 0x2000);
    let idle = reset.label();
    reset.here(idle);
    reset.put(&[0xA5, 0x1A, 0x65, 0x34, 0x85, 0x34]);
    reset.jump(idle);

    // Like Contra's: a handler that finds another at work ($1B) does little.
    let mut nmi = Code::new(0xD000);
    let (first, out) = (nmi.label(), nmi.label());
    nmi.put(&[0x08, 0x48, 0x8A, 0x48, 0x98, 0x48, 0xAD, 0x02, 0x20, 0xA4, 0x1B]);
    nmi.branch(0xF0, first);
    nmi.put(&[0xE6, 0x50, 0xA5, 0x34, 0x65, 0x1A, 0x85, 0x51]);
    nmi.jump(out);
    nmi.here(first);
    nmi.put(&[0xE6, 0x1B, 0xE6, 0x1A]);
    nmi.store(0, 0x2003);
    nmi.store(2, 0x4014);
    for _ in 0..4 + random.below(8) {
        piece(&mut nmi, &mut random);
    }
    // a bank by the low bits of $34 through a table, whose bytes the ROM puts on the bus as well, and a call there
    nmi.put(&[0xA5, 0x34, 0x29, 3, 0xA8, 0xB9, 0x00, 0xFF, 0x99, 0x00, 0xFF, 0x20, 0x00, 0x80]);
    nmi.put(&[0xA9, 0, 0x85, 0x1B]);
    nmi.here(out);
    nmi.put(&[0x68, 0xA8, 0x68, 0xAA, 0x68, 0x28, 0x40]);

    // PHA; LDA $4015; ORA #0; STA $52; INC $53; PLA; RTI
    let irq = [0x48, 0xAD, 0x15, 0x40, 0x85, 0x52, 0xE6, 0x53, 0x68, 0x40];

    let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 4, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for bank in 0..3u8 {
        // LDA $34; ADC #; STA $0300,X; INC $60+bank; RTS
        let mut bytes = vec![0xA5, 0x34, 0x69, 17 * bank + 1, 0x9D, 0x00, 0x03, 0xE6, 0x60 + bank, 0x60];
        bytes.resize(0x4000, bank);
        file.extend(bytes);
    }
    let mut last: Vec<u8> = (0..0x4000).map(|_| random.byte()).collect();
    let mut place = |at: u16, bytes: &[u8]| last[usize::from(at - 0xC000)..][..bytes.len()].copy_from_slice(bytes);
    place(0xC000, &reset.finish());
    let handler = nmi.finish();
    assert!(handler.len() < 0x1000);
    place(0xD000, &handler);
    place(0xF000, &irq);
    place(0xFF00, &[0, 1, 2, 1]);
    place(0xFFFA, &[0x00, 0xD0, 0x00, 0xC0, 0x00, 0xF0]);
    file.extend(last);
    file
}

/// Buttons for a program, held for a few frames each.
pub fn pads(seed: u64, frames: usize) -> Vec<[u8; 2]> {
    let mut random = Random::new(seed ^ 0x5EED);
    let mut held = [0; 2];
    (0..frames)
        .map(|_| {
            if random.below(5) == 0 {
                held = [random.byte(), random.byte() & random.byte()];
            }
            held
        })
        .collect()
}
