//! One NMI more than the console gives, before any instruction that is wanted. **A what-if, never a witness:** most of the places are out of a real NMI's reach, since
//! NMIs are about a frame apart. It shows what the program relies on that for.
//!
//! [`Forced`] serves the NMI, says what the program was doing, and collects what is needed to judge what came of it.

use crate::{
    bus::State,
    cpu::{Cpu, IrqFlags},
    hunt::Place,
    nesting::Handler,
    probe::Probe,
};
use std::sync::Arc;

/// What [`Forced`] has to know of the program, which has a handler like Contra's ([`Handler`]).
#[derive(Debug, Clone)]
pub struct Marks {
    /// The end of the handler, and its flag.
    pub handler: Handler,
    /// The routine that plays one tick of the sound. Every NMI's handler calls it, unless bit 7 of the flag is set.
    pub tick: Place,
    /// The routine that starts a sound. It sets bit 7 of the flag while it works.
    pub play: Place,
    /// The routine that silences all channels. It uses the same bytes as `play` and doesn't set bit 7.
    pub silence: Place,
    /// For each byte of the program, whether an instruction begins there.
    pub code: Arc<[bool]>,
    /// Bytes of RAM whose every change is noted.
    pub flags: [u16; 4],
    /// Where the length of the list lies that the handler gives to the PPU.
    pub list: u16,
}

/// What the program was doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// No handler is at work: the idle loop, or the end of the reset code.
    Idle,
    /// The beginning of a handler, up to where it sets the flag.
    Head,
    /// Its tick of the sound.
    Tick,
    /// The work of a logic frame.
    Logic,
    /// [`Marks::silence`], called by that work.
    Silence,
    /// The end of the handler, after it has cleared the flag.
    Window,
    /// The handler of a lag NMI, before and after its tick of the sound.
    Lag,
    /// That tick.
    LagTick,
}

/// What an NMI does that comes at some place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The flag is clear: a whole logic frame.
    Whole,
    /// The flag is set: a tick of the sound.
    Tick,
    /// Bit 7 is set as well: nothing.
    Nothing,
}

/// A handler at work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Level {
    /// Of a lag NMI.
    lag: bool,
    /// It has cleared the flag.
    cleared: bool,
    /// The stack pointer at the first instruction of [`Marks::tick`], while that runs. The same for the next two.
    tick: Option<u8>,
    play: Option<u8>,
    silence: Option<u8>,
}

/// The handlers at work, the oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Nest(Vec<Level>);

/// A place between two instructions with NMIs switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    /// CPU cycles since power-on. It names the site, given the state from which the run began.
    pub cycle: u64,
    /// The instruction that comes next.
    pub place: Place,
    /// What the program was doing.
    pub part: Part,
    /// What an NMI does here.
    pub kind: Kind,
    /// Whether [`Marks::play`] is at work.
    pub plays: bool,
    /// Within [`Marks::silence`], its return address less 1. Else the two bytes on top of the stack: in a routine that has pushed nothing, who called it.
    pub top: u16,
}

/// Before which instruction the NMI is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// At the site with this cycle.
    At(u64),
    /// At the first site from this cycle on that is in no tick of the sound.
    TickOver(u64),
    /// At the first site from this cycle on where no handler is at work.
    Idle(u64),
    /// So many times before this instruction, also in the handlers of the NMIs before.
    Before(Place, u32),
}

/// A logic frame's end.
#[derive(Debug, Clone)]
pub struct End {
    /// The cycle in which it cleared the flag.
    pub cycle: u64,
    /// The stack pointer.
    pub sp: u8,
    /// How many NMIs had been served, the forced one included, and how many handlers were at work. Runs in which these differ can't be compared.
    pub nmis: (u32, usize),
    /// RAM just before.
    pub ram: Box<[u8; 0x800]>,
}

/// An instruction that the program doesn't have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wild {
    /// Where it is.
    pub place: Place,
    /// Its opcode if that is none of the official ones and no instruction begins elsewhere. Else nothing: no instruction of the program begins there.
    pub unofficial: Option<u8>,
    /// The instructions before it, the oldest first.
    pub before: Vec<Place>,
}

/// A change of one of [`Marks::flags`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagChange {
    /// The frame, counted like the lines of a `.pads` file.
    pub frame: u64,
    /// The instruction that did it.
    pub place: Place,
    /// Which one, by its number.
    pub flag: usize,
    /// What was written.
    pub value: u8,
}

/// The cells that only the sound uses, `$0100-$0185`.
pub const SOUND: std::ops::Range<usize> = 0x100..0x186;

/// How many instructions [`Wild::before`] has.
const BEFORE: usize = 24;

/// The probe. After a [`crate::Console::restore`], [`Forced::begin`] has to be called.
#[derive(Debug)]
pub struct Forced {
    /// Where to put the NMI. It is served once, but for [`When::Before`].
    pub when: Option<When>,
    /// Where to put the next one after that.
    pub then: Option<When>,
    /// What to put into [`SOUND`] as it is served.
    pub sound: Option<Box<[u8; SOUND.end - SOUND.start]>>,
    /// Where it was served last.
    pub served: Option<Site>,
    /// Every site, if wanted. Nothing takes them out but the caller.
    pub sites: Option<Vec<Site>>,
    /// For each byte of the program 1 if it ran as a site, 2 if it ran where no NMI can come, 3 for both, if wanted.
    pub ran: Option<Box<[u8]>>,
    /// The first ends of logic frames, as many as [`Forced::begin`] was told.
    pub ends: Vec<End>,
    /// How many there were in all.
    pub ended: u64,
    /// The first wild instruction.
    pub wild: Option<Wild>,
    /// Changes of the flags.
    pub changes: Vec<FlagChange>,
    /// The greatest value of [`Marks::list`].
    pub longest: u8,
    /// Whether a tick of the sound has started a sound.
    pub beat: bool,
    marks: Marks,
    nest: Nest,
    keep: usize,
    frame: u64,
    nmis: u32,
    /// NMIs were on as the last instruction began. Not so after an interrupt, whose first instruction always runs.
    on: bool,
    here: Place,
    before: [Place; BEFORE],
    at: usize,
}

impl Nest {
    /// The best guess for a state that nobody has watched on its way there.
    #[must_use]
    pub fn of(marks: &Marks, state: &crate::MachineState) -> Self {
        let State { cpu, wram, .. } = &state.0;
        if wram[usize::from(marks.handler.flag)] != 0 {
            return Self(vec![Level::default()]);
        }
        let (depth, _) = marks.handler.suspended(wram, cpu.pc, cpu.sp);
        Self(vec![Level { cleared: true, ..Level::default() }; depth as usize])
    }
}

impl Forced {
    /// It does nothing until it is told.
    #[must_use]
    pub fn new(marks: Marks) -> Self {
        Self {
            when: None,
            then: None,
            sound: None,
            served: None,
            sites: None,
            ran: None,
            ends: Vec::new(),
            ended: 0,
            wild: None,
            changes: Vec::new(),
            longest: 0,
            beat: false,
            marks,
            nest: Nest::default(),
            keep: 0,
            frame: 0,
            nmis: 0,
            on: false,
            here: Place::default(),
            before: [Place::default(); BEFORE],
            at: 0,
        }
    }

    /// Forgets the run before. The next one begins between two frames with these handlers at work. The first `keep` ends of logic frames are kept.
    pub fn begin(&mut self, nest: &Nest, keep: usize) {
        self.nest.0.clone_from(&nest.0);
        self.keep = keep;
        self.ends.clear();
        self.changes.clear();
        (self.when, self.then, self.sound, self.served, self.wild) = (None, None, None, None, None);
        (self.ended, self.longest, self.beat, self.on, self.at, self.nmis) = (0, 0, false, false, 0, 0);
    }

    /// The handlers at work.
    #[must_use]
    pub const fn nest(&self) -> &Nest {
        &self.nest
    }

    /// Notes which of the marked routines the program is in as the instruction at `place` comes next. Twice for the same one is no harm.
    fn enter_and_leave(&mut self, place: Place, sp: u8) {
        let Some(level) = self.nest.0.last_mut() else { return };
        // A routine is over once its return address has been pulled.
        for within in [&mut level.tick, &mut level.play, &mut level.silence] {
            if within.is_some_and(|began| sp > began) {
                *within = None;
            }
        }
        if place == self.marks.tick {
            level.tick = Some(sp);
        } else if place == self.marks.play {
            level.play = Some(sp);
            self.beat |= level.tick.is_some();
        } else if place == self.marks.silence {
            level.silence = Some(sp);
        }
    }

    fn part(&self, flag: u8) -> Part {
        match self.nest.0.last() {
            None => Part::Idle,
            Some(Level { cleared: true, .. }) => Part::Window,
            Some(Level { lag: true, tick: Some(_), .. }) => Part::LagTick,
            Some(Level { lag: true, .. }) => Part::Lag,
            Some(Level { tick: Some(_), .. }) => Part::Tick,
            Some(_) if flag == 0 => Part::Head,
            Some(Level { silence: Some(_), .. }) => Part::Silence,
            Some(_) => Part::Logic,
        }
    }

    fn site(&self, state: &State) -> Site {
        let flag = state.wram[usize::from(self.marks.handler.flag)];
        let part = self.part(flag);
        let silence = self.nest.0.last().and_then(|level| level.silence).filter(|_| part == Part::Silence);
        let sp = silence.unwrap_or(state.cpu.sp);
        let on_stack = |n| state.wram[0x100 + usize::from(sp.wrapping_add(n))];
        Site {
            cycle: state.cpu.cycle,
            place: Place::of(state),
            part,
            kind: match flag {
                0 => Kind::Whole,
                1..0x80 => Kind::Tick,
                _ => Kind::Nothing,
            },
            plays: self.nest.0.last().is_some_and(|level| level.play.is_some()),
            top: u16::from_le_bytes([on_stack(1), on_stack(2)]),
        }
    }

    fn is_wild(&self, place: Place) -> bool {
        place.offset().is_none_or(|offset| !self.marks.code[offset])
    }

    fn found(&mut self, unofficial: Option<u8>) {
        let mut before = self.before;
        before.rotate_left(self.at % BEFORE);
        let before = before.into_iter().skip(BEFORE - self.at.min(BEFORE)).collect();
        self.wild = Some(Wild { place: self.here, unofficial, before });
    }
}

impl Probe for Forced {
    fn blind(&self) -> bool {
        true
    }

    fn frame(&mut self, state: &mut State) {
        self.frame = state.ppu.frame_count;
    }

    fn forces_nmi(&mut self, state: &mut State) -> bool {
        // An edge that the CPU has seen in the last cycle is served one instruction on. Then there would be one, not two.
        if !self.on || state.cpu.irq_flags.contains(IrqFlags::NMI) {
            return false;
        }
        self.enter_and_leave(Place::of(state), state.cpu.sp);
        if let Some(sites) = &self.sites {
            let site = self.site(state);
            debug_assert!(sites.last().is_none_or(|last| last.cycle < site.cycle));
            self.sites.as_mut().expect("it is there").push(site);
        }
        if let Some(ran) = &mut self.ran
            && let Some(offset) = Place::of(state).offset()
        {
            ran[offset] |= 1;
        }
        let Some(when) = self.when else { return false };
        let (cycle, pc) = (state.cpu.cycle, state.cpu.pc);
        if let When::At(from) | When::TickOver(from) | When::Idle(from) = when
            && cycle < from
        {
            return false;
        }
        if let When::Before(place, _) = when
            && pc != place.pc
        {
            return false;
        }
        let site = self.site(state);
        let here = match when {
            When::At(at) => cycle == at,
            When::TickOver(_) => !matches!(site.part, Part::Tick | Part::LagTick),
            When::Idle(_) => site.part == Part::Idle,
            When::Before(place, _) => site.place == place,
        };
        if here {
            self.when = match when {
                When::Before(place, times @ 2..) => Some(When::Before(place, times - 1)),
                _ => self.then.take(),
            };
            self.served = Some(site);
            if let Some(sound) = self.sound.take() {
                state.wram[SOUND].copy_from_slice(&*sound);
            }
        }
        here
    }

    fn interrupt(&mut self, state: &State) {
        self.on = false;
        if state.cpu.irq_flags.contains(IrqFlags::PREV_NMI) {
            self.nmis += 1;
            let lag = state.wram[usize::from(self.marks.handler.flag)] != 0;
            self.nest.0.push(Level { lag, ..Level::default() });
        }
    }

    fn instruction(&mut self, state: &State) {
        let place = Place::of(state);
        if !self.on
            && let Some(ran) = &mut self.ran
            && let Some(offset) = place.offset()
        {
            ran[offset] |= 2;
        }
        self.on = state.ppu.ctrl_nmi_enabled;
        self.here = place;
        self.enter_and_leave(place, state.cpu.sp);
        if self.wild.is_none() && self.is_wild(place) {
            self.found(None);
        }
        self.before[self.at % BEFORE] = place;
        self.at += 1;
    }

    fn opcode(&mut self, opcode: u8) {
        if self.wild.is_none() && !Cpu::is_official(opcode) {
            self.at -= 1;
            self.found(Some(opcode));
            self.at += 1;
        }
        if opcode == Cpu::RTI {
            self.nest.0.pop();
        }
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        if addr > 0xFF {
            return;
        }
        let Marks { handler, flags, list, .. } = &self.marks;
        if addr == u16::from(handler.flag) && value == 0 && state.cpu.pc == handler.end + 4 {
            self.ended += 1;
            if let Some(level) = self.nest.0.last_mut() {
                level.cleared = true;
            }
            if self.ends.len() < self.keep {
                let nmis = (self.nmis, self.nest.0.len());
                self.ends.push(End { cycle: state.cpu.cycle, sp: state.cpu.sp, nmis, ram: Box::new(*state.wram) });
            }
        } else if addr == *list {
            self.longest = self.longest.max(value);
        } else if let Some(flag) = flags.iter().position(|flag| *flag == addr)
            && state.wram[usize::from(addr)] != value
        {
            self.changes.push(FlagChange { frame: self.frame, place: self.here, flag, value });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Console, PowerOn, Rom, board::PRG_SIZE};

    /// The idle loop, and a handler with all that [`Forced`] knows: `$D000` the head, `$D010` the tick, `$D018` the work.
    fn rom() -> Arc<Rom> {
        let main: &[u8] = &[
            0xA2, 0xFF, 0x9A, 0xA9, 0x90, 0x8D, 0x00, 0x20, // LDX #$FF; TXS; LDA #$90; STA $2000
            0xA5, 0x1A, 0x65, 0x34, 0x85, 0x34, 0x4C, 0x08, 0xC0, // $C008 LDA $1A; ADC $34; STA $34; JMP $C008
        ];
        let handler: &[u8] = &[
            0x08, 0x48, 0x8A, 0x48, 0x98, 0x48, // $D000 PHP; PHA; TXA; PHA; TYA; PHA
            0xA4, 0x1B, 0xD0, 0x18, // $D006 LDY $1B; BNE lag
            0xE6, 0x1B, // $D00A INC $1B
            0x20, 0x00, 0xD1, // $D00C JSR tick
            0x20, 0x10, 0xD1, // $D00F JSR play
            0x20, 0x20, 0xD1, // $D012 JSR silence
            0xE6, 0x18, // $D015 INC $18
            0xA9, 0, 0x85, 0x1B, 0x68, 0xA8, 0x68, 0xAA, 0x68, 0x28, 0x40, // $D017
            0x30, 0x03, // $D022 BMI +3
            0x20, 0x00, 0xD1, // $D024 JSR tick
            0x4C, 0x1B, 0xD0, // $D027 JMP $D01B
        ];
        let tick: &[u8] = &[0xE6, 0x40, 0xE6, 0x41, 0x60]; // $D100 INC $40; INC $41; RTS
        let play: &[u8] = &[0xA9, 0x81, 0x85, 0x1B, 0xA9, 0x01, 0x85, 0x1B, 0x60]; // $D110 LDA #$81; STA $1B; LDA #1; STA $1B; RTS
        let silence: &[u8] = &[0xEA, 0x60]; // $D120 NOP; RTS
        let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 2, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        file.resize(16 + 0x8000, 0);
        for (at, bytes) in [
            (0xC000, main),
            (0xD000, handler),
            (0xD100, tick),
            (0xD110, play),
            (0xD120, silence),
            (0xFFFA, &[0x00, 0xD0, 0x00, 0xC0, 0x00, 0xD0]),
        ] {
            file[16 + at - 0x8000..][..bytes.len()].copy_from_slice(bytes);
        }
        Rom::other(&file).expect("a program")
    }

    fn console() -> Console<Forced> {
        let rom = rom();
        let at = |pc| Place { bank: 7, pc };
        let marks = Marks {
            handler: Handler::find(rom.prg()).expect("a handler like Contra's"),
            tick: at(0xD100),
            play: at(0xD110),
            silence: at(0xD120),
            code: vec![true; PRG_SIZE].into(),
            flags: [0x18, 0x2C, 0x30, 0x3B],
            list: 0x21,
        };
        assert_eq!(marks.handler, Handler { end: 0xD017, flag: 0x1B });
        Console::with_probe(rom, PowerOn::default(), Forced::new(marks))
    }

    /// An NMI before each instruction of one logic frame, by the program's own bytes: what was at work there, and what the NMI does.
    #[test]
    fn an_nmi_before_every_instruction() {
        let mut console = console();
        (0..5).for_each(|_| console.run_frame([0; 2], false).unwrap());
        let (start, nest) = (console.snapshot(), console.probe().nest().clone());
        assert_eq!(nest, Nest::default(), "the idle loop");
        console.probe_mut().begin(&nest, 4);
        console.probe_mut().sites = Some(Vec::new());
        console.run_frame([0; 2], false).unwrap();
        let sites = console.probe_mut().sites.take().unwrap();
        let plain = console.snapshot();
        let work: Vec<_> = sites.iter().take_while(|site| site.part != Part::Idle).copied().collect();

        // No NMI can come before the handler's first instruction.
        assert_eq!(work[0].place.pc, 0xD001);
        assert_eq!(work.len(), 8 + 1 + 3 + 1 + 5 + 1 + 2 + 3 + 7);
        for site in &work {
            let (part, kind, plays) = match site.place.pc {
                0xD001..=0xD00A => (Part::Head, Kind::Whole, false),
                0xD100..=0xD104 => (Part::Tick, Kind::Tick, false),
                0xD110..=0xD112 | 0xD118 => (Part::Logic, Kind::Tick, true),
                0xD114 | 0xD116 => (Part::Logic, Kind::Nothing, true),
                0xD120 | 0xD121 => (Part::Silence, Kind::Tick, false),
                0xD00C..=0xD019 => (Part::Logic, Kind::Tick, false),
                0xD01B..=0xD021 => (Part::Window, Kind::Whole, false),
                pc => panic!("${pc:04X}"),
            };
            assert_eq!((site.part, site.kind, site.plays), (part, kind, plays), "{}", site.place);

            console.restore(&start);
            let probe = console.probe_mut();
            probe.begin(&nest, 4);
            probe.when = Some(When::At(site.cycle));
            console.run_frame([0; 2], false).unwrap();
            assert_eq!(console.probe().served, Some(*site));
            assert_eq!(console.probe().nest(), &nest, "all handlers have returned");
            let count = |state: &crate::MachineState, at: usize| state.ram()[at] - start.ram()[at];
            let now = console.snapshot();
            let ticks = 1 + u8::from(kind != Kind::Nothing);
            let frames = 1 + u8::from(kind == Kind::Whole);
            assert_eq!((count(&plain, 0x40), count(&plain, 0x18)), (1, 1));
            assert_eq!([0x40, 0x41, 0x18].map(|at| count(&now, at)), [ticks, ticks, frames], "{}", site.place);
            assert_eq!(console.probe().ended, u64::from(frames));
            assert_eq!(console.probe().changes.len(), usize::from(frames));
        }

        // The same after the tick, and in the idle loop.
        for (when, part) in [(When::TickOver(sites[10].cycle), Part::Logic), (When::Idle(sites[0].cycle), Part::Idle)] {
            console.restore(&start);
            console.probe_mut().begin(&nest, 4);
            console.probe_mut().when = Some(when);
            console.run_frame([0; 2], false).unwrap();
            assert_eq!(console.probe().served.unwrap().part, part);
        }
    }

    /// Without an NMI of its own the probe changes nothing, and an address without an instruction is named with the way there.
    #[test]
    fn it_only_watches_and_finds_what_is_wild() {
        let mut fast = Console::power_on(rom(), PowerOn::default());
        let mut watched = console();
        for _ in 0..20 {
            fast.run_frame([0; 2], false).unwrap();
            watched.run_frame([0; 2], false).unwrap();
            assert!(fast.ram() == watched.ram() && fast.cycles() == watched.cycles());
        }
        assert_eq!(watched.probe().wild, None);

        let mut code = vec![true; PRG_SIZE];
        code[7 << 14 | 0x1102] = false;
        let mut other = console();
        other.probe_mut().marks.code = code.into();
        (0..3).for_each(|_| other.run_frame([0; 2], false).unwrap());
        let wild = other.probe().wild.clone().expect("$D102 is no instruction now");
        assert_eq!((wild.place, wild.unofficial), (Place { bank: 7, pc: 0xD102 }, None));
        let before: Vec<_> = wild.before.iter().rev().take(3).map(|place| place.pc).collect();
        assert_eq!(before, [0xD100, 0xD00C, 0xD00A]);
    }
}
