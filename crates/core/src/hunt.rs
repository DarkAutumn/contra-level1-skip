//! [`Hunt`], the probe for finding things out: who writes to a byte, whether a place in the program is ever reached, what a
//! flipped bit leads to.

use crate::{
    board::PRG_SIZE,
    bus::State,
    cpu::{Cpu, TraceHook, TraceRow},
    probe::{Probe, Rare},
};
use std::{collections::BTreeMap, fmt};

/// Where an instruction is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    /// The bank, which counts only from `$8000` on. It is 7 from `$C000` on.
    pub bank: u8,
    /// The address.
    pub pc: u16,
}

impl Place {
    /// Where the CPU is.
    pub(crate) const fn of(state: &State) -> Self {
        let pc = state.cpu.pc;
        Self {
            bank: if pc < 0x8000 {
                0
            } else if pc < 0xC000 {
                state.bank
            } else {
                7
            },
            pc,
        }
    }

    /// Its offset in the program, if it is there.
    #[must_use]
    pub const fn offset(self) -> Option<usize> {
        if self.pc < 0x8000 { None } else { Some((self.bank as usize & 7) << 14 | (self.pc as usize & 0x3FFF)) }
    }
}

/// `2:9ABC`, or `RAM:0345`, or `open:5000` where nothing answers, or `I/O:2002`.
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.pc {
            0..0x2000 => f.write_str("RAM")?,
            0x2000..0x4020 => f.write_str("I/O")?,
            0x4020..0x8000 => f.write_str("open")?,
            _ => write!(f, "{}", self.bank)?,
        }
        write!(f, ":{:04X}", self.pc)
    }
}

/// When and where something happened.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct At {
    /// The frame, counted like the lines of a `.pads` file, from 0.
    pub frame: u64,
    /// The instruction. For an interrupt, the one before which it came.
    pub place: Place,
    /// Whether an interrupt did it and not the instruction.
    pub interrupt: bool,
}

/// `frame 12 2:9ABC`, with `(NMI)` after it if an interrupt did it.
impl fmt::Display for At {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "frame {} {}{}", self.frame, self.place, if self.interrupt { " (interrupt)" } else { "" })
    }
}

/// A write that changed a watched byte of RAM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RamWrite {
    /// Who wrote it.
    pub at: At,
    /// Its address, `$0000-$07FF`, whichever mirror was used.
    pub addr: u16,
    /// What was there.
    pub old: u8,
    /// What was written.
    pub new: u8,
}

/// What a planned change does to a byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Sets it.
    Poke(u8),
    /// Flips the bits that are set here.
    Flip(u8),
}

/// A change of work RAM from outside: a fault in the hardware, or a what-if.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// The frame, counted like the lines of a `.pads` file, from 0.
    pub frame: u64,
    /// The cycle of the frame at whose end it happens, or 0 for before the first. If the frame is shorter, it happens at its
    /// end, and a snapshot taken then has it.
    ///
    /// A change in the very cycle after which [`Console::frame_ram`](crate::Console::frame_ram) is taken comes after that,
    /// and shows in the next frame's.
    pub cycle: u64,
    /// `$0000-$07FF`.
    pub addr: u16,
    /// What it does.
    pub edit: Edit,
}

/// How often something happened, and when first.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    /// How often.
    pub count: u64,
    /// The first time, if any.
    pub first: At,
}

impl Tally {
    const fn add(&mut self, at: At) {
        if self.count == 0 {
            self.first = at;
        }
        self.count += 1;
    }
}

/// How deep the stack got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depth {
    /// The low byte of the lowest address written by a push.
    pub lowest: u8,
    /// The first push that reached it.
    pub at: At,
    /// Pushes at `$0100`, after which the pointer starts over at `$01FF`.
    pub wrapped: Tally,
}

/// What a [`Hunt`] has seen. It is the same whichever way the console runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Every write that changed a byte of [`Hunt::watch`]. Nothing takes them out but the caller, who should do so
    /// now and then in a long run.
    pub writes: Vec<RamWrite>,
    /// For each byte of the program, the frame in which it first ran as an opcode, or [`Seen::NEVER`].
    pub first_run: Box<[u32]>,
    /// Addresses below `$8000` that ran as opcodes, with the first frame of each.
    pub code_outside: BTreeMap<u16, u64>,
    /// Opcodes that the CPU's maker doesn't list. `ckrun` stops at the first.
    pub unofficial: Tally,
    /// How deep the stack got, once anything was pushed.
    pub depth: Option<Depth>,
    /// Reads and writes at `$4020-$7FFF`, where nothing answers. Contra has none, but for reads on the way to an address in
    /// the next page, which don't count here.
    pub outside: Tally,
    /// How often each of [`Rare::ALL`] happened.
    pub rare: [Tally; Rare::ALL.len()],
}

impl Seen {
    /// In [`Seen::first_run`]: not yet.
    pub const NEVER: u32 = u32::MAX;

    /// The first frame in which the instruction at `place` ran.
    #[must_use]
    pub fn first_run(&self, place: Place) -> Option<u64> {
        match place.offset() {
            Some(offset) => Some(self.first_run[offset]).filter(|frame| *frame != Self::NEVER).map(u64::from),
            None => self.code_outside.get(&place.pc).copied(),
        }
    }
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            writes: Vec::new(),
            first_run: vec![Self::NEVER; PRG_SIZE].into(),
            code_outside: BTreeMap::new(),
            unofficial: Tally::default(),
            depth: None,
            outside: Tally::default(),
            rare: Default::default(),
        }
    }
}

/// The probe with every hook. It only observes, but for what [`Hunt::plan`] was given.
pub struct Hunt {
    /// Run everything the plain way ([`Probe::plain`]).
    pub plain: bool,
    /// Run each pass of the idle loop.
    pub no_skip: bool,
    /// Give the CPU bits 0 to 6 of `$2002` as 0, as `ckrun` does. What follows from bits 5 and 6 rests on parts of the PPU that nobody
    /// has verified, so a finding should be the same with this.
    pub vblank_only: bool,
    /// Serve an NMI right after a taken branch though it came too late for that ([`Rare::HeldInterrupt`]), as Mesen does. Its rule holds IRQs back
    /// and not NMIs, against NESdev, blargg's readme to `cpu_interrupts_v2` and the CPU's netlist (`ratnes/docs/compare-sweep.md`, N1).
    pub mesen_branches: bool,
    /// The first and the last address of the RAM whose changes are listed, below `$0800` whichever mirror the program uses.
    pub watch: Option<(u16, u16)>,
    /// Called before each instruction.
    pub trace: Option<TraceHook>,
    /// What was seen so far.
    pub seen: Seen,
    /// Sorted by frame and cycle.
    changes: Vec<Change>,
    /// How many of them are done or past.
    done: usize,
    /// The cycle of the next one in this frame.
    next: u64,
    /// The instruction or interrupt at work.
    at: At,
    /// The cycle before the frame's first.
    start: u64,
    /// Interrupt handlers that have not returned.
    handlers: u32,
    /// Whether a read is only on its way to another address.
    passing: bool,
    /// What [`Hunt::trace`] gets once the opcode is known.
    row: TraceRow,
}

impl Default for Hunt {
    fn default() -> Self {
        Self {
            plain: false,
            no_skip: false,
            vblank_only: false,
            mesen_branches: false,
            watch: None,
            trace: None,
            seen: Seen::default(),
            changes: Vec::new(),
            done: 0,
            next: u64::MAX,
            at: At::default(),
            start: 0,
            handlers: 0,
            passing: false,
            row: TraceRow::default(),
        }
    }
}

impl fmt::Debug for Hunt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hunt").field("plain", &self.plain).field("no_skip", &self.no_skip).finish_non_exhaustive()
    }
}

impl Hunt {
    /// Changes of RAM to make, in any order. Panics if one is outside work RAM.
    pub fn plan(&mut self, mut changes: Vec<Change>) {
        assert!(changes.iter().all(|change| change.addr < 0x800), "a change outside work RAM");
        changes.sort_by_key(|change| (change.frame, change.cycle));
        self.changes = changes;
        self.done = 0;
        self.next = u64::MAX;
    }

    /// Makes the changes that are due as `due` says, and finds the next of this frame.
    fn change_while(&mut self, state: &mut State, due: impl Fn(&Change) -> bool) {
        while let Some(change) = self.changes.get(self.done).filter(|change| due(change)) {
            let byte = &mut state.wram[usize::from(change.addr)];
            *byte = match change.edit {
                Edit::Poke(value) => value,
                Edit::Flip(bits) => *byte ^ bits,
            };
            self.done += 1;
        }
        let next = self.changes.get(self.done).filter(|change| change.frame == self.at.frame);
        self.next = next.map_or(u64::MAX, |change| self.start.saturating_add(change.cycle));
    }

    fn ran(&mut self, place: Place) {
        match place.offset() {
            Some(offset) => {
                let first = &mut self.seen.first_run[offset];
                *first = (*first).min(self.at.frame.min(u64::from(Seen::NEVER - 1)) as u32);
            }
            None => {
                self.seen.code_outside.entry(place.pc).or_insert(self.at.frame);
            }
        }
    }
}

impl Probe for Hunt {
    fn plain(&self) -> bool {
        self.plain
    }

    fn skips(&self, stir: u8) -> bool {
        let watched = self.watch.is_some_and(|(from, to)| (from..=to).contains(&u16::from(stir)));
        !self.no_skip && !watched && self.trace.is_none()
    }

    fn looks_at_ppu(&self) -> bool {
        self.trace.is_some()
    }

    fn frame(&mut self, state: &mut State) {
        let frame = state.ppu.frame_count;
        self.at.frame = frame;
        self.start = state.cpu.cycle;
        assert!(self.watch.is_none_or(|(_, to)| to < 0x800), "RAM to watch ends at $07FF");
        // The changes of earlier frames are made, or the state was restored and has them behind it.
        while self.changes.get(self.done).is_some_and(|change| change.frame < frame) {
            self.done += 1;
        }
        self.change_while(state, |change| change.frame == frame && change.cycle == 0);
    }

    fn frame_end(&mut self, state: &mut State) {
        let frame = self.at.frame;
        self.change_while(state, |change| change.frame == frame);
    }

    fn instruction(&mut self, state: &State) {
        self.at = At { place: Place::of(state), interrupt: false, ..self.at };
        if self.trace.is_some() {
            let cpu = &state.cpu;
            self.row = TraceRow {
                place: self.at.place,
                opcode: 0,
                a: cpu.acc,
                x: cpu.x,
                y: cpu.y,
                p: cpu.status.bits(),
                sp: cpu.sp,
                cycle: cpu.cycle,
                scanline: state.ppu.scanline,
                dot: state.ppu.cycle,
            };
        }
    }

    fn opcode(&mut self, opcode: u8) {
        self.ran(self.at.place);
        if !Cpu::is_official(opcode) {
            self.seen.unofficial.add(self.at);
        }
        if opcode == Cpu::RTI {
            self.handlers = self.handlers.saturating_sub(1);
        }
        if let Some(hook) = &mut self.trace {
            hook(&TraceRow { opcode, ..self.row });
        }
    }

    fn skipped(&mut self, _: &State, pc: u16) {
        for offset in [0, 2, 4, 6] {
            self.ran(Place { bank: 7, pc: pc + offset });
        }
    }

    fn interrupt(&mut self, state: &State) {
        self.at = At { place: Place::of(state), interrupt: true, ..self.at };
        self.handlers += 1;
        if self.handlers > 1 {
            self.rare(state, Rare::Nested);
        }
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        let old = state.wram[usize::from(addr)];
        if old != value && self.watch.is_some_and(|(from, to)| (from..=to).contains(&addr)) {
            self.seen.writes.push(RamWrite { at: self.at, addr, old, new: value });
        }
    }

    fn push(&mut self, state: &State) {
        let (sp, at) = (state.cpu.sp, self.at);
        let depth = self.seen.depth.get_or_insert(Depth { lowest: sp, at, wrapped: Tally::default() });
        if sp < depth.lowest {
            (depth.lowest, depth.at) = (sp, at);
        }
        if sp == 0 {
            depth.wrapped.add(at);
        }
    }

    fn outside(&mut self, _: &State, _: u16, _: Option<u8>) {
        if !self.passing {
            self.seen.outside.add(self.at);
        }
    }

    fn passes_by(&mut self, begins: bool) {
        self.passing = begins;
    }

    fn rare(&mut self, _: &State, what: Rare) {
        self.seen.rare[what as usize].add(self.at);
    }

    fn branches_like_mesen(&self) -> bool {
        self.mesen_branches
    }

    fn status(&self, value: u8) -> u8 {
        if self.vblank_only { value & 0x80 } else { value }
    }

    fn next_change(&self) -> u64 {
        self.next
    }

    fn change(&mut self, state: &mut State) {
        let (frame, cycle) = (self.at.frame, state.cpu.cycle - self.start);
        self.change_while(state, |change| change.frame == frame && change.cycle <= cycle);
    }

    fn restored(&mut self) {
        self.handlers = 0;
        self.done = 0;
        self.next = u64::MAX;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Console, PowerOn, Rom};

    /// Four banks, all `NOP`, with these pieces of code in the bank at their address.
    fn rom(pieces: &[(usize, u16, &[u8])]) -> std::sync::Arc<Rom> {
        let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 4, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        file.resize(16 + 0x1_0000, 0xEA);
        for (bank, at, bytes) in pieces {
            file[16 + bank * 0x4000 + usize::from(at & 0x3FFF)..][..bytes.len()].copy_from_slice(bytes);
        }
        Rom::other(&file).expect("a program")
    }

    const VECTORS: (usize, u16, &[u8]) = (3, 0xFFFA, &[0x00, 0xD0, 0x00, 0xC0, 0x00, 0xD0]);

    /// Every hook against what a short program is known to do.
    #[test]
    fn what_a_program_does_is_what_is_reported() {
        let main = [
            &[0xA2, 0xFF, 0x9A][..], // $C000 LDX #$FF; TXS
            &[0xA9, 0x05],           // $C003 LDA #5
            &[0x8D, 0x10, 0x18],     // $C005 STA $1810, which is $0010
            &[0x85, 0x10],           // $C008 STA $10: no change
            &[0xE6, 0x10],           // $C00A INC $10
            &[0x20, 0x00, 0x80],     // $C00C JSR $8000, in bank 0
            &[0xA9, 0x01],           // $C00F LDA #1
            &[0x8D, 0x10, 0xC0],     // $C011 STA $C010, which holds 1: bank 1
            &[0x20, 0x00, 0x80],     // $C014 JSR $8000, in bank 1
            &[0xAD, 0x00, 0x50],     // $C017 LDA $5000
            &[0x8D, 0xFF, 0x7F],     // $C01A STA $7FFF
            &[0x04, 0x00],           // $C01D an unofficial NOP
            &[0xA9, 0x60],           // $C01F LDA #$60
            &[0x8D, 0x00, 0x02],     // $C021 STA $0200: RTS
            &[0x20, 0x00, 0x02],     // $C024 JSR $0200
            &[0xA9, 0x90],           // $C027 LDA #$90
            &[0x8D, 0x00, 0x20],     // $C029 STA $2000: NMI on
            &[0x4C, 0x2C, 0xC0],     // $C02C JMP $C02C
        ]
        .concat();
        let rom = rom(&[
            (3, 0xC000, &main),
            (3, 0xD000, &[0x40]),                   // RTI
            (0, 0x8000, &[0x8D, 0x10, 0x03, 0x60]), // STA $0310; RTS
            // INC $0310; LDA $7F02,X, which is $8001, by way of $7F01; RTS
            (1, 0x8000, &[0xEE, 0x10, 0x03, 0xBD, 0x02, 0x7F, 0x60]),
            VECTORS,
        ]);
        let place = |bank, pc| Place { bank, pc };
        for plain in [false, true] {
            let mut hunt = Hunt::default();
            (hunt.plain, hunt.watch) = (plain, Some((0x0000, 0x07FF)));
            let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt);
            for _ in 0..3 {
                console.run_frame([0; 2], false).unwrap();
            }
            let seen = &console.probe().seen;
            let writes: Vec<_> = seen
                .writes
                .iter()
                .map(|write| {
                    (write.at.frame, write.at.place.to_string(), write.at.interrupt, write.addr, write.old, write.new)
                })
                .collect();
            let by = |place: &str, addr, old, new| (0, place.to_owned(), false, addr, old, new);
            assert_eq!(
                writes,
                [
                    by("7:C005", 0x0010, 0, 5),
                    by("7:C00A", 0x0010, 5, 6),
                    by("7:C00C", 0x01FF, 0, 0xC0),
                    by("7:C00C", 0x01FE, 0, 0x0E),
                    by("0:8000", 0x0310, 0, 5),
                    by("7:C014", 0x01FE, 0x0E, 0x16),
                    by("1:8000", 0x0310, 5, 6),
                    by("7:C021", 0x0200, 0, 0x60),
                    by("7:C024", 0x01FE, 0x16, 0x26),
                    // The NMI: the high byte is there already.
                    (1, "7:C02C".to_owned(), true, 0x01FE, 0x26, 0x2C),
                    (1, "7:C02C".to_owned(), true, 0x01FD, 0, 0xA4),
                ]
            );
            for (at, frame) in [
                (place(7, 0xC000), Some(0)),
                (place(7, 0xC02C), Some(0)),
                (place(7, 0xD000), Some(1)),
                (place(0, 0x8000), Some(0)),
                (place(0, 0x8003), Some(0)),
                (place(1, 0x8003), Some(0)),
                (place(2, 0x8000), None),
                (place(7, 0xC001), None), // an operand
                (place(0, 0x0200), Some(0)),
                (place(0, 0x0201), None),
            ] {
                assert_eq!(seen.first_run(at), frame, "{at}");
            }
            let run = seen.first_run.iter().filter(|frame| **frame != Seen::NEVER).count();
            assert_eq!(run, 19 + 1 + 2 + 3, "the main program, the handler, the two banks");
            assert_eq!(seen.code_outside.len(), 1);
            let at = |frame, place, interrupt| At { frame, place, interrupt };
            let depth = Depth { lowest: 0xFD, at: at(1, place(7, 0xC02C), true), wrapped: Tally::default() };
            assert_eq!(seen.depth, Some(depth));
            assert_eq!(seen.outside, Tally { count: 2, first: at(0, place(7, 0xC017), false) });
            assert_eq!(seen.unofficial, Tally { count: 1, first: at(0, place(7, 0xC01D), false) });
            assert!(seen.rare.iter().all(|tally| tally.count == 0), "{:?}", seen.rare);
        }
    }

    /// A stack that runs over its end is reported, with the push that did it.
    #[test]
    fn a_stack_that_starts_over_is_reported() {
        // LDX #1; TXS; PHA; PHA; PHA; JMP *
        let code = [0xA2, 0x01, 0x9A, 0x48, 0x48, 0x48, 0x4C, 0x06, 0xC0];
        let mut console = Console::with_probe(rom(&[(3, 0xC000, &code), VECTORS]), PowerOn::default(), Hunt::default());
        console.run_frame([0; 2], false).unwrap();
        let at = At { frame: 0, place: Place { bank: 7, pc: 0xC004 }, interrupt: false };
        assert_eq!(console.probe().seen.depth, Some(Depth { lowest: 0, at, wrapped: Tally { count: 1, first: at } }));
    }
}
