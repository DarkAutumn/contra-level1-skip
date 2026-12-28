//! The two DMA units, which stop the CPU to read and write in its place.
//!
//! <https://www.nesdev.org/wiki/DMA>
//!
//! A unit can stop the CPU only in a read cycle, and the CPU repeats that read in every cycle in which
//! no unit uses the bus. DMA reads on *get* cycles and writes on *put* cycles, which alternate.
//!
//! - Sprite DMA (`$4014`) takes a halt cycle, waits for a get cycle and then copies 256 bytes.
//! - The sample channel's DMA takes a halt cycle and a dummy cycle, waits for a get cycle and reads one
//!   byte. While sprites are copied, its halt and dummy cycles are cycles of the copy.
//! - A sample DMA that the channel gives up takes the halt cycle alone, and nothing if the CPU
//!   happens to write in that cycle, or while sprites are copied.

use crate::{
    apu::dmc::Request,
    bus::Bus,
    probe::{Probe, Rare},
};
use serde::{Deserialize, Serialize};

/// What the sample channel's DMA does in its next cycle.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// Nothing to fetch.
    #[default]
    Idle,
    /// Stop the CPU.
    Halt,
    /// Wait one cycle.
    Dummy,
    /// Read, if it is a get cycle.
    Read,
}

/// Both DMA units between two CPU cycles.
#[derive(Debug, Default, Copy, Clone, Serialize, Deserialize)]
pub struct Dma {
    /// The CPU's next read has to look here: [`Bus::dma`].
    pub halt: bool,
    /// The sample channel's unit.
    pub sample: Step,
    /// What its byte is wanted for.
    pub wanted: Request,
    /// The one cycle that a sample DMA which is given up can take.
    pub abort_at: u64,
    /// The page that waits to be copied to the sprites.
    pub sprites: Option<u8>,
}

impl<P: Probe> Bus<P> {
    /// Whether cycle `cycle` is one in which DMA can read.
    #[inline(always)]
    pub(crate) const fn is_get(&self, cycle: u64) -> bool {
        cycle & 1 == self.state.power_on.first_get as u64
    }

    /// Hands what the sample channel asked for in the current cycle to its DMA unit.
    pub(crate) fn take_request(&mut self) {
        let Some(request) = self.apu.dmc.request.take() else { return };
        self.dma.halt = true;
        if request == Request::Again {
            self.probe.rare(&self.state, Rare::OneByteSample);
        }
        if request == Request::Abort {
            self.dma.abort_at = self.cpu.cycle + 1;
        } else {
            self.dma.sample = Step::Halt;
            self.dma.wanted = request;
        }
    }

    /// Runs whatever DMA waits as the CPU is about to read `addr`, and returns when the CPU goes on.
    #[cold]
    #[inline(never)]
    pub(crate) fn dma(&mut self, addr: u16) {
        let mut halted = false;
        let mut copied = 0;
        let mut held = None;
        loop {
            let now = self.cpu.cycle + 1;
            let get = self.is_get(now);
            let reads = self.dma.sample == Step::Read && get;
            self.dma.sample = match self.dma.sample {
                Step::Halt => Step::Dummy,
                Step::Dummy => Step::Read,
                step => step,
            };
            if reads {
                self.fetch_sample(addr);
            } else if let Some(page) = self.dma.sprites {
                if halted && get && held.is_none() {
                    self.start_cycle();
                    held = Some(self.dma_read(u16::from_le_bytes([copied, page]), addr));
                    self.end_cycle();
                } else if !get && let Some(byte) = held.take() {
                    self.start_cycle();
                    self.cpu_bus_write(0x2004, byte);
                    self.end_cycle();
                    copied = copied.wrapping_add(1);
                    if copied == 0 {
                        self.dma.sprites = None;
                    }
                } else {
                    self.repeat_read(addr);
                }
            } else if self.dma.sample != Step::Idle {
                self.repeat_read(addr);
            } else if self.dma.abort_at == now {
                self.probe.rare(&self.state, Rare::AbortedDma);
                self.repeat_read(addr);
            } else {
                break;
            }
            halted = true;
        }
        self.dma.halt = false;
    }

    /// A cycle in which the CPU stands still at its read of `addr`.
    fn repeat_read(&mut self, addr: u16) {
        self.start_cycle();
        self.cpu_bus_read(addr);
        self.end_cycle();
    }

    /// What DMA reads at `from` while the CPU stands still at its read of `addr`.
    ///
    /// The CPU's registers are selected by the low five bits of the address on the bus, but by the other bits
    /// of the address that the CPU itself holds. So DMA can't read them, unless the CPU was about to: then
    /// they answer all over the memory, together with what else is there.
    fn dma_read(&mut self, from: u16, addr: u16) -> u8 {
        if from & 0xFFE0 != 0x4000 {
            self.cpu_bus_read(from);
        }
        match 0x4000 | (from & 0x1F) {
            register @ 0x4015..=0x4017 if addr & 0xFFE0 == 0x4000 => self.cpu_bus_read(register),
            _ => self.open_bus,
        }
    }

    /// The get cycle of the sample channel's DMA, with the CPU standing still at `addr`.
    fn fetch_sample(&mut self, addr: u16) {
        self.start_cycle();
        if matches!(addr, 0x4016 | 0x4017) {
            self.probe.rare(&self.state, Rare::PadHeld);
        }
        self.dma_read(self.apu.dmc.addr, addr);
        self.end_cycle();
        self.dma.sample = Step::Idle;
        let now = self.cpu.cycle;
        if self.apu.dmc.bytes_remaining == 0 && self.dma.wanted != Request::Again {
            self.probe.rare(&self.state, Rare::LateByte);
        }
        let wanted = self.dma.wanted;
        self.apu.dmc.load(now, wanted);
        // An early end of the output cycle may ask for the next byte at once.
        if self.apu.dmc.request.is_some() {
            self.probe.rare(&self.state, Rare::SecondDma);
            self.take_request();
        }
        self.tick_deadline = 0;
        self.irq_quiet = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PowerOn, apu::dmc::Dmc, input::Input};

    /// The CPU reads a pad and the sample channel's DMA comes in between. The pad sees two reads, unless the sample's address has
    /// the pad's low five bits: then DMA reads the pad as well, and all is one read. With those of the other pad, that one is read.
    /// <https://www.nesdev.org/wiki/DMA#Register_conflicts>
    #[test]
    fn a_sample_fetch_during_a_read_of_a_pad() {
        for (from, read, reads) in [
            (0xC000, 0x4016, [2, 0]),
            (0xC016, 0x4016, [1, 0]),
            (0xFFF6, 0x4016, [1, 0]),
            (0xC017, 0x4016, [2, 1]),
            (0xC015, 0x4016, [2, 0]),
            (0xC017, 0x4017, [0, 1]),
            (0xC036, 0x4017, [1, 2]),
            (0xC016, 0x0016, [0, 0]),
        ] {
            let mut bus = Bus::empty();
            bus.cpu.cycle = 1000;
            bus.apu.clock = 1000;
            bus.apu.dmc.tick = 9000;
            (bus.apu.dmc.addr, bus.apu.dmc.bytes_remaining) = (from, 5);
            (bus.dma.halt, bus.dma.sample) = (true, Step::Halt);
            bus.input = Input { shift: [0b1111_0000; 2], ..Input::new() };
            bus.read(read);
            assert!(!bus.apu.dmc.buffer_empty, "the byte came");
            // The next read, some cycles later, shows how far each register got.
            let now = bus.cpu.cycle + 10;
            let left = [0, 1].map(|port| (0..8).take_while(|i| bus.input.read(port, now + 4 * i, [0; 2]) == 0).count());
            assert_eq!(left, reads.map(|n| 4 - n), "sample at {from:04X}, read of {read:04X}");
        }
    }

    /// A DMA that is given up holds the CPU for one cycle, if that is one in which it reads. The pad sees one read.
    #[test]
    fn a_dma_that_is_given_up() {
        for (wait, taken) in [(0, 1), (1, 0)] {
            let mut bus = Bus::empty();
            bus.cpu.cycle = 1000;
            bus.input = Input { shift: [0b1111_0000; 2], ..Input::new() };
            (bus.dma.halt, bus.dma.abort_at) = (true, 1001);
            for _ in 0..wait {
                bus.write(0x0010, 0);
            }
            let before = bus.cpu.cycle;
            bus.read(0x4016);
            assert_eq!(bus.cpu.cycle - before, 1 + taken, "after {wait} writes");
            assert!(!bus.dma.halt);
            assert_eq!(bus.input.read(0, 1010, [0; 2]), 0);
            assert_eq!(bus.input.shift[0], 0b1111_1000, "read once");
        }
    }

    /// A bus whose sample channel asks for a byte in cycle `request`, which is one in which DMA can read, and that is at cycle 1000.
    fn asks_in(request: u64) -> Bus {
        let mut bus = Bus::empty();
        bus.cpu.cycle = 1000;
        bus.ppu.dots = 2999;
        bus.apu.clock = 1000;
        bus.apu.dmc.tick = request;
        assert!(bus.is_get(request));
        (bus.apu.dmc.bits_remaining, bus.apu.dmc.buffer_empty, bus.apu.dmc.bytes_remaining) = (1, false, 9);
        bus.begin_run();
        bus
    }

    /// A sample's next byte costs two cycles while sprites are copied. At the end it costs one if the copy's last cycles
    /// are its halt and dummy cycles, and three if only the halt is: <https://www.nesdev.org/wiki/DMA#DMC_DMA_during_OAM_DMA>.
    #[test]
    fn a_sample_fetch_as_a_sprite_dma_ends() {
        // The write to $4014 is in cycle 1001 or 1002, so the copy ends in 1515 either way.
        for writes in [0, 1] {
            for (request, more) in [(1200, 2), (1202, 2), (1508, 2), (1510, 2), (1512, 1), (1514, 3), (1516, 0)] {
                let mut bus = asks_in(request);
                for _ in 0..writes {
                    bus.write(0x0010, 0);
                }
                bus.write(0x4014, 0x02);
                bus.read(0x0010);
                assert_eq!(bus.cpu.cycle, 1516 + more, "asks in {request}, {writes} writes before");
            }
        }
    }

    /// A sample that has fetched its last byte is over, though that byte still plays. Switching the channel off then stops nothing, so the CPU
    /// loses no cycle, wherever the byte's output cycle ends. `ckrun` loses some, and `ratnes` none: input 41 of the corpus.
    ///
    /// With bytes left it loses what `dmc_dma_explicit_stop_test` found on consoles.
    #[test]
    fn a_sample_that_is_over_is_not_stopped() {
        for late_chip in [true, false] {
            for (left, lost) in [(0, [0; 8]), (9, [0, 0, 0, 0, 1, 1, 4, 3])] {
                for (write, lost) in (1094..=1101).zip(lost) {
                    let mut bus = asks_in(1100);
                    bus.apu.dmc.late_chip = late_chip;
                    bus.apu.dmc.bytes_remaining = left;
                    while bus.cpu.cycle < write - 1 {
                        bus.read(0x0010);
                    }
                    bus.write(0x4015, 0x0F);
                    let mut cycles = 0;
                    for _ in 0..200 {
                        let before = bus.cpu.cycle;
                        bus.read(0x0010);
                        cycles += bus.cpu.cycle - before - 1;
                    }
                    assert_eq!(
                        cycles, lost,
                        "{left} bytes left, off in {write}, output ends in 1100, late chip {late_chip}"
                    );
                }
            }
        }
    }

    /// What the channel has as Contra starts another sample.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Before {
        /// The last sample is over, and so is its last byte.
        Nothing,
        /// Its last byte waits for the output unit.
        LastByte,
        /// It still plays.
        Sample,
    }

    /// The cycles that the CPU loses up to the second write to `$4015`, those that it loses in the 60 after it, and how long
    /// after it the first byte comes.
    type Start = (u64, u64, u64);

    /// Contra starts a sample: `$4015 = $0F`, the four registers, and `$4015 = $1F` 38 cycles after the first write, if none is lost. That write is in
    /// a get cycle or not, and the output cycle under way ends `end` cycles after it.
    fn start(channel: Before, end: i64, get: bool, chip: PowerOn) -> Start {
        const LENGTH: u16 = 81;
        let mut bus = Bus::empty();
        let first = 1000 + u64::from(!get);
        assert_eq!(bus.is_get(first), get);
        bus.cpu.cycle = first - 4;
        bus.ppu.dots = 3 * bus.cpu.cycle - 1;
        bus.apu.clock = bus.cpu.cycle;
        let dmc = &mut bus.apu.dmc;
        dmc.reset(crate::common::ResetKind::Hard, chip);
        dmc.period = 54;
        dmc.bytes_remaining = if channel == Before::Sample { 40 } else { 0 };
        dmc.buffer_empty = channel == Before::Nothing;
        let ticks = end.unsigned_abs().div_ceil(54).clamp(1, 8);
        (dmc.tick, dmc.bits_remaining) = (first.wrapping_add_signed(end) - 54 * (ticks - 1), ticks as u8);
        bus.begin_run();
        (0..3).for_each(|_| _ = bus.read(0x0010));
        bus.write(0x4015, 0x0F);
        for (register, value) in [(0x4010, 0x0F), (0x4011, 0x00), (0x4012, 0x30), (0x4013, 0x05)] {
            (0..7).for_each(|_| _ = bus.read(0x0010));
            bus.write(register, value);
        }
        (0..5).for_each(|_| _ = bus.read(0x0010));
        bus.write(0x4015, 0x1F);
        let second = bus.cpu.cycle;
        let (mut lost, mut came) = (0, None);
        for _ in 0..500 {
            let before = bus.cpu.cycle;
            bus.read(0x0010);
            if bus.cpu.cycle <= second + 60 {
                lost += bus.cpu.cycle - before - 1;
            }
            if came.is_none() && bus.apu.dmc.bytes_remaining < LENGTH {
                // DMA's last cycle is the one before the read's own. But if another DMA followed at once, this is the first's.
                let loaded = bus.apu.dmc.loaded_at;
                came = Some(if loaded > second { loaded } else { bus.cpu.cycle - 1 } - second);
            }
        }
        (second - first - 38, lost, came.expect("a byte"))
    }

    /// What [`start`] has to give, by the rules in `UPSTREAM.md`, put as Contra meets them.
    fn start_by_the_rules(channel: Before, end: i64, get: bool, chip: PowerOn) -> Start {
        // An output cycle that ends just before the first write, with it or just after it asks for a byte of a sample that is being
        // switched off. The byte comes too late, in 3 cycles if the write holds the DMA up, else in 4, or the DMA is given up (R4, R5).
        let (before, late_byte) = match end {
            -1 if channel == Before::Sample => (3, true),
            0 if channel == Before::Sample => (4, true),
            1 | 2 if channel == Before::Sample => (1, false),
            _ => (0, false),
        };
        // From here on, times count from the second write.
        let end = end - 38 - before;
        let next = if before > 0 { end + 432 } else { end };
        let get = get ^ (before % 2 == 1);
        // The first byte's own DMA has it in the third get cycle after the write.
        let load = 5 + i64::from(get) + if chip.slow_load { 2 } else { 0 };
        // Another DMA takes 4 cycles from the one after the output cycle's end. Those that are over in time count.
        let reload = |end: i64| if end + 5 <= 60 { 4 } else { 0 };
        let full = match channel {
            Before::Nothing => false,
            // The buffer that empties until the channel is on again is filled by the first byte's own DMA (R7).
            Before::LastByte => end > load - 4,
            Before::Sample if before > 0 => late_byte && chip.keeps_late_byte,
            Before::Sample => end > load - 4,
        };
        let (lost, came) = if full {
            (reload(next), next + 4)
        } else {
            // An output cycle that ends as the byte comes takes it. A late chip asks for the next one at once (R6).
            let next = if next < load || (next == load && !chip.late_chip) { next + 432 } else { next };
            (3 + reload(next), load)
        };
        (before as u64, lost as u64, came as u64)
    }

    /// Contra's way to start a sample, from every state of the channel, wherever the output cycle under way ends, in both halves of the APU's cycle, on each kind of chip.
    #[test]
    fn contra_starts_a_sample() {
        let usual = PowerOn::default();
        for chip in [
            usual,
            PowerOn { late_chip: false, ..usual },
            PowerOn { slow_load: true, ..usual },
            PowerOn { keeps_late_byte: true, ..usual },
        ] {
            for channel in [Before::Nothing, Before::LastByte, Before::Sample] {
                // The sample timer ticks in get cycles.
                for end in -1..=431 {
                    let get = end % 2 == 0;
                    let (got, want) = (start(channel, end, get, chip), start_by_the_rules(channel, end, get, chip));
                    assert_eq!(got, want, "{channel:?}, output ends {end} cycles after the first write, {chip:?}");
                }
            }
        }
        // The numbers themselves, once for each rule.
        for (channel, end, chip, want) in [
            (Before::Nothing, 200, usual, (0, 3, 6)),
            (Before::Nothing, 44, usual, (0, 7, 6)),
            (Before::Nothing, 44, PowerOn { late_chip: false, ..usual }, (0, 3, 6)),
            (Before::LastByte, 39, usual, (0, 3, 5)),
            (Before::LastByte, 40, usual, (0, 3, 6)),
            (Before::LastByte, 42, usual, (0, 4, 8)),
            (Before::Sample, 0, usual, (4, 3, 6)),
            (Before::Sample, 0, PowerOn { keeps_late_byte: true, ..usual }, (4, 0, 394)),
            (Before::Sample, 1, usual, (1, 3, 6)),
            (Before::Sample, 200, usual, (0, 0, 166)),
        ] {
            assert_eq!(start(channel, end, end % 2 == 0, chip), want, "{channel:?}, {end}, {chip:?}");
        }
    }

    /// On an early chip a buffer that is emptied and filled in one cycle counts as full. If Contra starts another sample before the output
    /// cycle after that ends, the new one's first byte waits for it.
    #[test]
    fn an_early_chip_whose_byte_is_used_at_once() {
        for (late_chip, lost) in [(true, [7, 0]), (false, [3, 0])] {
            let mut bus = asks_in(1100);
            bus.apu.dmc =
                Dmc { tick: 1110, bits_remaining: 1, buffer_empty: true, bytes_remaining: 0, late_chip, ..bus.apu.dmc };
            bus.apu.dmc.period = 54;
            bus.apu.dmc.sample_length = 81;
            let on = |bus: &mut Bus, value| {
                bus.write(0x4015, value);
                let from = bus.cpu.cycle;
                (0..30).for_each(|_| _ = bus.read(0x0010));
                bus.cpu.cycle - from - 30
            };
            // The write is in a get cycle, so its byte comes 6 cycles later, in 1110.
            while bus.cpu.cycle < 1103 {
                bus.read(0x0010);
            }
            let first = on(&mut bus, 0x1F);
            assert_eq!(bus.apu.dmc.loaded_at, 1110);
            assert_eq!(on(&mut bus, 0x0F), 0);
            assert_eq!([first, on(&mut bus, 0x1F)], lost, "late chip {late_chip}");
        }
    }

    /// `$4015` = 0 changes nothing in the channel if its sample is over, but for the IRQ that it takes back.
    #[test]
    fn switching_off_what_is_over_changes_nothing() {
        for (buffer_empty, late_chip, end) in [true, false]
            .into_iter()
            .flat_map(|a| [true, false].map(|b| (a, b)))
            .flat_map(|(a, b)| (0..8).map(move |end| (a, b, end)))
        {
            let mut dmc = Dmc {
                tick: 1000 + end,
                bits_remaining: 1,
                period: 54,
                buffer_empty,
                late_chip,
                irq_pending: true,
                ..Dmc::new()
            };
            let mut other = dmc;
            dmc.set_enabled(false, 1000, end % 2 == 0);
            other.clock_to(1000);
            other.irq_pending = false;
            assert_eq!(
                format!("{dmc:?}"),
                format!("{other:?}"),
                "empty {buffer_empty}, late chip {late_chip}, output ends {end} later"
            );
        }
    }
}
