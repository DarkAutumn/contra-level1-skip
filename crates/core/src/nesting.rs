//! How long the game's logic frames are, and whether an NMI starts one on top of another.
//!
//! Contra does all its work in the NMI's handler, a *logic frame* for each NMI. A flag tells the next NMI that the handler is still at work. That NMI then
//! only plays the sound, and is a *lag NMI*. At its end the handler clears the flag and pulls its registers. An NMI that comes between the two finds no flag
//! and starts a logic frame on top of the old one, whose last bytes stay on the stack. [`Nesting`] measures how close each logic frame comes to that.
//!
//! IRQs are not told apart from NMIs that come with them. Contra has none.

use crate::{
    board::{PRG_SIZE, PrgRom},
    bus::State,
    cpu::{Cpu, IrqFlags},
    hunt::Place,
    machine::MachineState,
    ppu::{cycle, scanline},
    probe::{Probe, Rare},
};

/// The end of a handler like Contra's: `LDA #0; STA flag; PLA; TAY; PLA; TAX; PLA; PLP; RTI`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handler {
    /// The address of the `LDA`.
    pub end: u16,
    /// The byte of the zero page that isn't 0 while a handler is at work.
    pub flag: u8,
}

impl Handler {
    /// Looks for it in the last bank.
    #[must_use]
    pub fn find(prg: &PrgRom) -> Option<Self> {
        prg[PRG_SIZE - 0x4000..].windows(11).zip(0xC000..).find_map(|(code, end)| match *code {
            [0xA9, 0, 0x85, flag, 0x68, 0xA8, 0x68, 0xAA, 0x68, 0x28, 0x40] => Some(Self { end, flag }),
            _ => None,
        })
    }

    /// How many of the four bytes that the handler pushed are still on the stack if it goes on at `pc`, or nothing if `pc` is not one of the seven
    /// places after the flag is cleared.
    #[must_use]
    pub const fn left(self, pc: u16) -> Option<u8> {
        match pc.wrapping_sub(self.end) {
            4 => Some(4),
            5 | 6 => Some(3),
            7 | 8 => Some(2),
            9 => Some(1),
            10 => Some(0),
            _ => None,
        }
    }

    /// How many logic frames wait to pull their registers, for a CPU that is about to run `pc` with this stack, and the address at which the outermost
    /// handler interrupted the program.
    ///
    /// The return addresses tell it exactly: each says where the handler below stopped, and that says how far up its own return address is.
    #[must_use]
    pub fn suspended(self, ram: &[u8; 0x800], mut pc: u16, mut sp: u8) -> (u32, u16) {
        let mut depth = 0;
        // There is no room for more. But a stack that ran over its end can go round in a circle.
        while depth < 0x100 / 3
            && let Some(left) = self.left(pc)
        {
            let at = |n: u8| ram[0x100 + usize::from(sp.wrapping_add(left + n))];
            pc = u16::from_le_bytes([at(2), at(3)]);
            sp = sp.wrapping_add(left + 3);
            depth += 1;
        }
        (depth, pc)
    }

    /// How many bytes of the stack are in use, from `$01FF` down.
    #[must_use]
    pub const fn stack(state: &MachineState) -> u8 {
        0xFF - state.0.cpu.sp
    }

    /// The depth of the logic frame that an NMI would start now, or nothing if one is at work. Between two frames the next NMI is
    /// already sure, so this is what will be.
    #[must_use]
    pub fn next_depth(self, state: &MachineState) -> Option<u32> {
        let State { cpu, wram, .. } = &state.0;
        (wram[usize::from(self.flag)] == 0).then(|| self.suspended(wram, cpu.pc, cpu.sp).0)
    }
}

/// One logic frame, from its NMI to the next one after it has cleared the flag. All times are CPU cycles since power-on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicFrame {
    /// The frame in which its NMI was served, counted like the lines of a `.pads` file.
    pub frame: u64,
    /// At the end of this cycle the CPU saw the edge of its NMI. For the first one after a [`crate::Console::restore`] it is the cycle in which the NMI was served,
    /// 1 to 5 later, since the edge was before.
    pub begins: u64,
    /// The instruction before which its NMI came.
    pub interrupted: Place,
    /// How many logic frames it runs on top of, and where the outermost of them, or it itself, interrupted the program.
    pub depth: u32,
    /// See [`LogicFrame::depth`].
    pub outermost: u16,
    /// The NMIs that came while it was at work.
    pub lags: u32,
    /// The cycles that their handlers took.
    pub lag_cycles: u64,
    /// The low byte of the stack pointer with which the deepest of those handlers began, or `$FF` if there were none.
    pub lag_sp: u8,
    /// The low byte of the lowest address that was pushed to, the interrupt's own pushes and those of lag NMIs included.
    pub lowest: u8,
    /// The cycle in which it cleared the flag.
    pub ends: u64,
    /// At the end of this cycle the CPU saw the edge of the next NMI.
    pub next: u64,
}

impl LogicFrame {
    /// From its NMI's edge to the write that clears the flag, lag NMIs and DMA included.
    #[must_use]
    pub const fn work(&self) -> u64 {
        self.ends - self.begins
    }

    /// From that write to the next NMI's edge. It is as low as -3, since the write itself still runs if the edge comes in its first two cycles or in the last
    /// one before. Up to 19 (more if a sample's DMA comes in between) the next logic frame is on top of this one.
    #[must_use]
    pub const fn slack(&self) -> i64 {
        self.next as i64 - self.ends as i64
    }
}

/// For tests only: moves the PPU's beam, so that VBlank and the NMI come at another time than they would. **What follows is not what a console does.** It shows
/// what an NMI at some place would lead to, not that one can come there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Force {
    /// The beam moves as this instruction begins,
    pub place: Place,
    /// after it has begun so many times without that,
    pub skip: u64,
    /// so many times.
    pub times: u64,
    /// The NMI's edge comes at the end of this cycle, counted from the last one before the instruction. At least 2 and at most 27,000.
    pub after: u64,
}

/// The first event after a [`crate::Console::restore`].
const JUMP_SOON: u64 = 0;
/// So long after the NMI the picture is being drawn, and nothing that the program sees happens in the next 5,000 cycles.
const JUMP_AFTER: u64 = 8_000;

/// The probe that measures logic frames. With `QUICK` it takes no [`Nesting::force`], runs no plain way, and the PPU is [blind](Probe::blind).
#[derive(Debug, Default)]
pub struct Nesting<const QUICK: bool = false> {
    /// Run everything the plain way ([`Probe::plain`]).
    pub plain: bool,
    /// Every logic frame that is over and whose next NMI has come. Nothing takes them out but the caller. After [`crate::Console::restore`] the first is the one that
    /// begins next.
    pub done: Vec<LogicFrame>,
    /// How often the CPU read `$2004` or `$2007`, which a [blind](Probe::blind) PPU doesn't answer as a console does.
    pub unsure: u32,
    /// NMIs to put where they wouldn't come.
    pub force: Option<Force>,
    /// A WHAT-IF: so many cycles more that each logic frame takes, at most 5,000. In truth the beam jumps ahead by as much while the picture is drawn, once in each logic frame,
    /// so that the next NMI comes earlier. The sound's hardware doesn't notice.
    pub extra: u64,
    /// When the beam jumps next because of that. [`JUMP_SOON`]: as soon as the cycle is known.
    jump: u64,
    handler: Option<Handler>,
    frame: u64,
    /// The logic frame at work, or that waits for the next NMI.
    open: Option<LogicFrame>,
    /// Whether it has cleared the flag.
    cleared: bool,
    /// The edge of an NMI that hasn't been served.
    edge: Option<u64>,
    /// Handlers of lag NMIs at work, and since when.
    lag: u32,
    lag_since: u64,
    /// The last of them has run its `RTI`.
    lag_over: bool,
    /// The cycle at whose end the beam moves, and the NMI's.
    beam: Option<(u64, u64)>,
}

impl Nesting {
    /// For a program whose handler ends like Contra's. Any other gives no logic frames.
    #[must_use]
    pub fn new(prg: &PrgRom) -> Self {
        Self { handler: Handler::find(prg), ..Self::default() }
    }
}

impl Nesting<true> {
    /// The same for a search.
    #[must_use]
    pub fn quick(prg: &PrgRom) -> Self {
        Self { handler: Handler::find(prg), ..Self::default() }
    }
}

impl<const QUICK: bool> Nesting<QUICK> {
    /// The end of the handler, if it was found.
    #[must_use]
    pub const fn handler(&self) -> Option<Handler> {
        self.handler
    }

    /// Both the flag is cleared and the next NMI's edge has come.
    fn close(&mut self) {
        if self.cleared
            && let Some(next) = self.edge
            && let Some(logic) = self.open.take()
        {
            self.done.push(LogicFrame { next, ..logic });
        }
    }

    const fn end_lag(&mut self, now: u64) {
        if self.lag_over {
            self.lag_over = false;
            if let Some(logic) = &mut self.open {
                logic.lag_cycles += now - self.lag_since;
            }
        }
    }
}

impl<const QUICK: bool> Probe for Nesting<QUICK> {
    fn plain(&self) -> bool {
        !QUICK && (self.plain || self.force.is_some())
    }

    fn blind(&self) -> bool {
        QUICK
    }

    fn frame(&mut self, state: &mut State) {
        self.frame = state.ppu.frame_count;
    }

    fn instruction(&mut self, state: &State) {
        let now = state.cpu.cycle;
        self.end_lag(now);
        if !QUICK
            && let Some(force) = &mut self.force
            && state.cpu.pc == force.place.pc
            && Place::of(state) == force.place
            && force.times > 0
        {
            if force.skip > 0 {
                force.skip -= 1;
            } else {
                force.times -= 1;
                self.beam = Some((now + 1, now + force.after));
            }
        }
    }

    fn opcode(&mut self, opcode: u8) {
        if opcode == Cpu::RTI && self.lag > 0 {
            self.lag -= 1;
            self.lag_over = self.lag == 0;
        }
    }

    fn nmi_edge(&mut self, state: &State) {
        self.edge = Some(state.cpu.cycle);
        if self.extra > 0 && self.handler.is_some_and(|handler| state.wram[usize::from(handler.flag)] == 0) {
            self.jump = state.cpu.cycle + JUMP_AFTER;
        }
        self.close();
    }

    fn interrupt(&mut self, state: &State) {
        let now = state.cpu.cycle;
        self.end_lag(now);
        let Some(handler) = self.handler else { return };
        if !state.cpu.irq_flags.contains(IrqFlags::PREV_NMI) {
            return;
        }
        // Without an edge the state was restored just before the NMI.
        let begins = self.edge.take().unwrap_or(now);
        if state.wram[usize::from(handler.flag)] != 0 {
            if self.lag == 0 {
                self.lag_since = now;
            }
            self.lag += 1;
            if let Some(logic) = &mut self.open {
                logic.lags += 1;
                logic.lag_sp = logic.lag_sp.min(state.cpu.sp.wrapping_sub(3));
            }
            return;
        }
        let cpu = &state.cpu;
        let (depth, outermost) = handler.suspended(&state.wram, cpu.pc, cpu.sp);
        self.cleared = false;
        self.lag = 0;
        self.open = Some(LogicFrame {
            frame: self.frame,
            begins,
            interrupted: Place::of(state),
            depth,
            outermost,
            lags: 0,
            lag_cycles: 0,
            lag_sp: 0xFF,
            lowest: cpu.sp,
            ends: 0,
            next: 0,
        });
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        if value == 0
            && let Some(handler) = self.handler
            && addr == u16::from(handler.flag)
            && state.cpu.pc == handler.end + 4
            && let Some(logic) = &mut self.open
        {
            logic.ends = state.cpu.cycle;
            self.cleared = true;
            self.close();
        }
    }

    fn rare(&mut self, _: &State, what: Rare) {
        self.unsure += u32::from(QUICK && matches!(what, Rare::ReadSprites | Rare::ReadVideo));
    }

    fn push(&mut self, state: &State) {
        if let Some(logic) = &mut self.open {
            logic.lowest = logic.lowest.min(state.cpu.sp);
        }
    }

    fn next_change(&self) -> u64 {
        match self.beam {
            Some((at, _)) if !QUICK => at,
            _ if self.extra > 0 => self.jump,
            _ => u64::MAX,
        }
    }

    fn change(&mut self, state: &mut State) {
        let Some((_, edge)) = self.beam.take() else {
            if self.jump == JUMP_SOON {
                self.jump = state.cpu.cycle + JUMP_AFTER;
            } else {
                let dot = u64::from(state.ppu.scanline) * LINE + u64::from(state.ppu.cycle) + 3 * self.extra;
                (state.ppu.scanline, state.ppu.cycle) = ((dot / LINE) as u16, (dot % LINE) as u16);
                self.jump = u64::MAX;
            }
            return;
        };
        const LINE: u64 = cycle::END as u64 + 1;
        const VBLANK: u64 = scanline::VBLANK_NTSC as u64 * LINE + cycle::VBLANK as u64;
        // The PPU is two dots into this cycle, and the CPU sees the edge if VBlank begins with the second dot of its cycle.
        let dot = VBLANK - 3 * (edge - state.cpu.cycle);
        (state.ppu.scanline, state.ppu.cycle) = ((dot / LINE) as u16, (dot % LINE) as u16);
    }

    fn restored(&mut self) {
        *self = Self {
            plain: self.plain,
            force: self.force,
            extra: self.extra,
            handler: self.handler,
            done: std::mem::take(&mut self.done),
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Console, Fast, Hunt, PowerOn, Rom,
        programs::{pads, program},
    };
    use std::sync::Arc;

    /// The cycles of [`handler`] from its first to the one that clears the flag.
    const fn cycles(turns: u8, more: usize) -> u64 {
        1286 * turns as u64 + 36 + 2 * more as u64
    }

    /// A program with Contra's idle loop and a handler like Contra's at `$D000`, whose work is a loop of so many turns, and so many `NOP`s.
    fn rom(turns: u8, more: usize) -> Arc<Rom> {
        let main = [
            &[0xA2, 0xFF, 0x9A, 0xA9, 0x90, 0x8D, 0x00, 0x20][..], // LDX #$FF; TXS; LDA #$90; STA $2000
            &[0xA5, 0x1A, 0x65, 0x34, 0x85, 0x34, 0x4C, 0x08, 0xC0], // $C008 LDA $1A; ADC $34; STA $34; JMP $C008
        ];
        let handler = [
            // PHP; PHA; TXA; PHA; TYA; PHA; LDA $2002; LDY $1B; BNE to the end, past the STA
            &[0x08, 0x48, 0x8A, 0x48, 0x98, 0x48, 0xAD, 0x02, 0x20, 0xA4, 0x1B, 0xD0, 16 + more as u8][..],
            &[0xE6, 0x1B, 0xA0, turns], // INC $1B; LDY #turns
            &[0xA2, 0, 0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8], // LDX #0; DEX; BNE; DEY; BNE
            &vec![0xEA; more],
            &[0xA9, 0, 0x85, 0x1B, 0x68, 0xA8, 0x68, 0xAA, 0x68, 0x28, 0x40],
        ];
        let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 2, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        file.resize(16 + 0x8000, 0);
        for (at, bytes) in
            [(0xC000, main.concat()), (0xD000, handler.concat()), (0xFFFA, vec![0x00, 0xD0, 0x00, 0xC0, 0x00, 0xD0])]
        {
            file[16 + at - 0x8000..][..bytes.len()].copy_from_slice(&bytes);
        }
        Rom::other(&file).expect("a program")
    }

    /// The end of the handler of [`rom`].
    const fn end(more: usize) -> u16 {
        0xD000 + 25 + more as u16
    }

    fn run(rom: &Arc<Rom>, frames: usize, plain: bool, force: Option<Force>) -> Vec<LogicFrame> {
        let probe = Nesting { plain, force, ..Nesting::new(rom.prg()) };
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), probe);
        (0..frames).for_each(|_| console.run_frame([0; 2], false).expect("no jam"));
        std::mem::take(&mut console.probe_mut().done)
    }

    /// Work and slack against the cycles of the instructions. The picture is off, so three frames are 89,342 cycles.
    #[test]
    fn work_and_slack_are_what_the_cycles_say() {
        for (turns, more) in [(1, 0), (10, 5), (23, 0), (23, 60)] {
            let rom = rom(turns, more);
            assert_eq!(Handler::find(rom.prg()), Some(Handler { end: end(more), flag: 0x1B }));
            let all = run(&rom, 40, false, None);
            assert_eq!(all, run(&rom, 40, true, None), "the plain way");
            assert!(all.len() > 30);
            for logic in &all {
                // The NMI waits for the instruction of the idle loop, and takes seven cycles.
                let waits = logic.work() - 7 - cycles(turns, more);
                assert!((1..=3).contains(&waits), "{turns} turns: {logic:?}");
                assert!((0xC008..0xC011).contains(&logic.interrupted.pc) && logic.outermost == logic.interrupted.pc);
                assert_eq!((logic.depth, logic.lags, logic.lag_cycles, logic.lowest), (0, 0, 0, 0xF9));
            }
            for four in all.windows(4) {
                assert_eq!(four[3].begins - four[0].begins, 89_342);
                assert_eq!(four[0].next, four[1].begins);
                assert_eq!(four[0].slack() + four[0].work() as i64, (four[1].begins - four[0].begins) as i64);
            }
        }
    }

    /// The what-if of longer logic frames: each NMI comes so much earlier after the last one, also the first after a restore, and nothing else is different.
    #[test]
    fn extra_cycles_bring_the_next_nmi_nearer() {
        let rom = rom(10, 5);
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::quick(rom.prg()));
        (0..10).for_each(|_| console.run_frame([0; 2], false).unwrap());
        let start = console.snapshot();
        let mut run = |extra| {
            console.restore(&start);
            console.probe_mut().extra = extra;
            console.probe_mut().done.clear();
            (0..12).for_each(|_| console.run_frame([0; 2], false).unwrap());
            std::mem::take(&mut console.probe_mut().done)
        };
        let usual = run(0);
        for extra in [1, 100, 1000, 4000] {
            let nearer = run(extra);
            assert_eq!(nearer.len(), usual.len());
            // The program waits in a loop of 9 cycles or less, so an NMI is served up to that much sooner or later.
            for (now, then) in nearer.iter().zip(&usual).take(8) {
                let off = then.slack() - now.slack() - extra as i64;
                assert!(off.abs() <= 9, "{extra}: {off}");
                assert_eq!((now.lags, now.depth), (0, 0));
            }
            let all = |logics: &[LogicFrame]| logics[7].next - logics[0].next;
            assert!((all(&usual) - all(&nearer)).abs_diff(7 * extra) <= 9, "{extra}");
        }
    }

    /// A handler of about one and a half and of two and a half frames, with one and two lag NMIs. A lag NMI's handler takes 7 cycles to begin,
    /// 23 up to its branch, 3 for that, 20 for the registers and 6 for `RTI`.
    #[test]
    fn lag_nmis_and_their_cycles_are_counted() {
        for (turns, lags) in [(35, 1), (58, 2)] {
            let rom = rom(turns, 0);
            let all = run(&rom, 40, false, None);
            assert_eq!(all, run(&rom, 40, true, None), "the plain way");
            assert!(all.len() >= 12);
            for logic in &all {
                assert_eq!((logic.lags, logic.lag_cycles, logic.depth), (lags, 59 * u64::from(lags), 0));
                assert!((1..=3).contains(&(logic.work() - logic.lag_cycles - 7 - cycles(turns, 0))), "{logic:?}");
                assert_eq!(logic.lowest, 0xF2, "two handlers");
            }

            // The stack pointer with which its lag handler began, as the CPU has it at the handler's first instruction.
            let mut hunt = Hunt::default();
            let (send, rows) = std::sync::mpsc::channel();
            hunt.trace = Some(Box::new(move |row| send.send(*row).expect("the receiver is there")));
            let mut console = Console::with_probe(rom, PowerOn::default(), hunt);
            (0..40).for_each(|_| console.run_frame([0; 2], false).expect("no jam"));
            let starts: Vec<_> = rows.try_iter().filter(|row| row.place.pc == 0xD000).map(|row| row.sp).collect();
            for (logic, starts) in all.iter().zip(starts.chunks_exact(1 + lags as usize)) {
                assert_eq!(starts[0], 0xFC);
                assert!(starts[1..].iter().all(|sp| *sp == logic.lag_sp), "{starts:02X?} {logic:?}");
            }
        }
    }

    /// Work that ends 6 to 9 cycles before the next NMI, each time: the logic frames pile up without end. The depth is what counting the
    /// handlers gives, and the stack where the CPU's own pointer says.
    #[test]
    fn a_program_that_nests_for_ever() {
        let rom = rom(23, 75);
        assert_eq!(cycles(23, 75), 29_764);
        let all = run(&rom, 60, false, None);
        assert_eq!(all, run(&rom, 60, true, None), "the plain way");

        let mut hunt = Hunt::default();
        let (send, rows) = std::sync::mpsc::channel();
        hunt.trace = Some(Box::new(move |row| send.send(*row).expect("the receiver is there")));
        let mut console = Console::with_probe(rom, PowerOn::default(), hunt);
        (0..60).for_each(|_| console.run_frame([0; 2], false).expect("no jam"));
        let rows: Vec<_> = rows.try_iter().collect();
        let starts: Vec<_> = rows.iter().filter(|row| row.place.pc == 0xD000).collect();

        // As long as the stack holds that: 105 bytes of 5 or 6 each time.
        for (depth, (logic, start)) in all.iter().zip(starts).take(35).enumerate() {
            assert_eq!(logic.depth as usize, depth);
            assert_eq!(logic.lowest, start.sp - 3, "four pushes from there on");
            assert!((0xC008..0xC011).contains(&logic.outermost), "the idle loop is at the bottom of it all");
            assert_eq!(logic.interrupted.pc == logic.outermost, depth == 0);
            assert!((5..=10).contains(&logic.slack()), "{logic:?}");
        }
    }

    /// Where an NMI interrupts the end of the handler, by the slack: after the instruction in whose last cycle but one, or earlier, its edge comes.
    #[test]
    fn the_window_by_the_cycle() {
        let rom = rom(10, 0);
        let end = end(0);
        for slack in -8..=30i64 {
            // The write is in the fifth cycle after the LDA begins. That one can't see an edge before its second.
            let after = u64::try_from(5 + slack.max(-3)).expect("not before");
            let force = Force { place: Place { bank: 7, pc: end }, skip: 5, times: 1, after };
            let all = run(&rom, 12, false, Some(force));
            let slack = slack.max(-3);
            assert_eq!(all[5].slack(), slack);
            let stops = match slack {
                ..=-1 => Some((4, 4)),
                0..=3 => Some((5, 3)),
                4..=5 => Some((6, 3)),
                6..=9 => Some((7, 2)),
                10..=11 => Some((8, 2)),
                12..=15 => Some((9, 1)),
                16..=19 => Some((10, 0)),
                _ => None,
            };
            let next = all[6];
            match stops {
                Some((at, left)) => {
                    assert_eq!((next.interrupted.pc, next.depth), (end + at, 1), "slack {slack}");
                    assert_eq!(Handler { end, flag: 0x1B }.left(next.interrupted.pc), Some(left));
                    // Three bytes of the outer interrupt and what is left of four, then the same seven again.
                    assert_eq!(next.lowest, 0xF9 - 3 - left, "slack {slack}");
                }
                None => assert_eq!((next.interrupted.pc, next.depth, next.lowest), (next.outermost, 0, 0xF9), "slack {slack}"),
            }
            assert_eq!(all[7].depth, 0, "only once");
        }
    }

    /// The probe changes nothing and says the same on the fast paths and the plain way, also in a console that goes on from a snapshot.
    #[test]
    fn it_only_watches() {
        for seed in (0..36).filter(|seed| seed % 4 != 3) {
            let rom = Rom::other(&program(seed)).expect("a program");
            let mut fast = Console::with_probe(rom.clone(), PowerOn::default(), Fast);
            let probe = |plain| Nesting { plain, ..Nesting::new(rom.prg()) };
            let mut runs = [false, true].map(|plain| Console::with_probe(rom.clone(), PowerOn::default(), probe(plain)));
            let mut other = Console::with_probe(rom.clone(), PowerOn::default(), probe(false));
            let mut since = 0;
            for (frame, pads) in pads(seed, 80).into_iter().enumerate() {
                if frame == 30 {
                    other.restore(&fast.snapshot());
                    since = fast.cycles();
                }
                if frame >= 30 {
                    other.run_frame(pads, false).expect("no jam");
                }
                fast.run_frame(pads, false).expect("no jam");
                for run in &mut runs {
                    run.run_frame(pads, false).expect("no jam");
                    assert_eq!(run.snapshot().digests(), fast.snapshot().digests(), "seed {seed}, frame {frame}");
                }
            }
            let [quick, plain] = runs.map(|mut run| std::mem::take(&mut run.probe_mut().done));
            assert!(quick.len() > 10, "seed {seed}: {} logic frames", quick.len());
            assert_eq!(quick, plain, "seed {seed}");
            let later = &other.probe().done;
            let same = &quick[quick.len() - later.len()..];
            assert!(later.len() > 5 && later[1..] == same[1..], "seed {seed}: from a snapshot");
            // The edge of the first NMI was before it.
            assert!(later[0].begins >= since && later[0].ends == same[0].ends && later[0].slack() == same[0].slack());
        }
    }
}
