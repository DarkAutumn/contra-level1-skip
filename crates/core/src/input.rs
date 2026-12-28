//! The two standard controller ports.
//!
//! <https://wiki.nesdev.org/w/index.php/Standard_controller>
//!
//! A controller's buttons are the raw NES button byte (A=0x01, B=0x02, Select=0x04, Start=0x08,
//! Up=0x10, Down=0x20, Left=0x40, Right=0x80), set by the caller as it is; opposing D-Pad
//! directions are not filtered.

use crate::{bus::Bus, probe::Probe};
use serde::{Deserialize, Serialize};

/// A single controller button.
#[cfg(test)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JoypadBtn {
    /// Left D-Pad.
    Left,
    /// Right D-Pad.
    Right,
    /// Up D-Pad.
    Up,
    /// Down D-Pad.
    Down,
    /// A Button.
    A,
    /// B Button.
    B,
    /// Select Button.
    Select,
    /// Start Button.
    Start,
}

#[cfg(test)]
impl JoypadBtn {
    /// The button's bit in the NES button byte.
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::A => 0x01,
            Self::B => 0x02,
            Self::Select => 0x04,
            Self::Start => 0x08,
            Self::Up => 0x10,
            Self::Down => 0x20,
            Self::Left => 0x40,
            Self::Right => 0x80,
        }
    }
}

/// The console's input hardware: two standard controllers, each a shift register of eight buttons.
#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize)]
#[must_use]
pub struct Input {
    /// What each controller has still to give, the next button in bit 0. Ones follow the last.
    pub shift: [u8; 2],
    /// The cycle in which each port was last read, or 0 if it wasn't since the strobe. The register moves on as that read
    /// ends, and a read in the very next cycle is still the same one (NES-001 and AV Famicom; other
    /// Famicoms count every cycle).
    pub read_at: [u64; 2],
    /// Whether `$4016` bit 0 is up, which loads both registers all the time.
    pub strobe: bool,
    /// The bit last written there, and the cycle in which the controllers see it: the CPU's pins change
    /// only as a get cycle ends, so a bit that stands for one cycle can get lost.
    pub written: Option<(bool, u64)>,
}

impl Input {
    /// Creates input state with nothing pressed.
    pub const fn new() -> Self {
        Self { shift: [0; 2], read_at: [0; 2], strobe: false, written: None }
    }

    /// The button that `$4016` (`port` 0) or `$4017` (1) gives in cycle `now`, with `pads` held. Moves nothing.
    #[must_use]
    pub const fn peek(&self, port: usize, now: u64, pads: [u8; 2]) -> u8 {
        let held = if self.strobe { pads[port] } else { self.shifted(port, now) };
        held & 1
    }

    /// The port's register as a read in cycle `now` finds it.
    const fn shifted(&self, port: usize, now: u64) -> u8 {
        let shift = self.shift[port];
        if self.read_at[port] != 0 && now > self.read_at[port] + 1 { (shift >> 1) | 0x80 } else { shift }
    }

    /// Reads one port in cycle `now`, with `pads` held.
    pub fn read(&mut self, port: usize, now: u64, pads: [u8; 2]) -> u8 {
        self.settle(now, pads);
        self.shift[port] = self.shifted(port, now);
        self.read_at[port] = now;
        self.peek(port, now, pads)
    }

    /// Writes `$4016` in cycle `now`.
    pub fn write(&mut self, val: u8, now: u64, get: bool, pads: [u8; 2]) {
        self.settle(now, pads);
        self.written = Some((val & 1 != 0, now + if get { 1 } else { 2 }));
    }

    /// Lets the controllers see what they have by cycle `now`. `pads` are the buttons held now, and those held as
    /// the strobe falls count.
    pub fn settle(&mut self, now: u64, pads: [u8; 2]) {
        if let Some((strobe, _)) = self.written.take_if(|(_, at)| *at <= now) {
            if self.strobe || strobe {
                self.shift = pads;
                self.read_at = [0; 2];
            }
            self.strobe = strobe;
        }
    }
}

/// The console's view of the input ports. The pads drive bits 0 to 4; the rest is what the bus carried
/// in the cycle before.
impl<P: Probe> Bus<P> {
    /// Reads `$4016` (`port` 0) or `$4017` (1).
    pub(crate) fn input_read(&mut self, port: usize) -> u8 {
        let (now, pads) = (self.cpu.cycle, self.pads);
        (self.open_bus & 0xE0) | self.input.read(port, now, pads)
    }

    /// Reads `$4016`/`$4017` without moving anything.
    #[must_use]
    pub(crate) const fn input_peek(&self, port: usize) -> u8 {
        (self.state.open_bus & 0xE0) | self.state.input.peek(port, self.state.cpu.cycle, self.pads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [u8; 2] = [0; 2];

    /// Eight reads far enough apart, as one button byte.
    fn read_out(input: &mut Input, port: usize, from: u64) -> u8 {
        (0..8).map(|i| input.read(port, from + 4 * i, NONE) << i).sum()
    }

    /// The registers hold what was held as the strobe fell, whatever is held while they are read. Ones follow.
    #[test]
    fn the_buttons_are_those_held_as_the_strobe_falls() {
        let mut input = Input::new();
        input.write(1, 100, true, NONE);
        let early = [0x11, 0x22];
        assert_eq!((input.read(0, 104, early), input.read(0, 108, early)), (1, 1), "while the strobe is up: always A");
        input.write(0, 110, true, early);
        input.settle(111, [0xA5, 0x3C]);
        assert_eq!([read_out(&mut input, 0, 120), read_out(&mut input, 1, 160)], [0xA5, 0x3C]);
        assert_eq!((input.read(0, 200, NONE), input.read(1, 204, NONE)), (1, 1), "after the last button");
    }

    /// The CPU's pin changes as a get cycle ends. A bit written in a put cycle and taken back in the next is never there.
    #[test]
    fn a_strobe_of_one_cycle_can_get_lost() {
        for (get, loads) in [(true, true), (false, false)] {
            let mut input = Input { shift: [0x5A, 0], ..Input::new() };
            input.write(1, 100, get, [0x81, 0]);
            input.write(0, 101, !get, [0x81, 0]);
            input.settle(105, [0x81, 0]);
            assert_eq!(read_out(&mut input, 0, 110), if loads { 0x81 } else { 0x5A }, "written in a get cycle: {get}");
        }
    }

    /// Two cycles in a row are one read to the pad, for each port by itself.
    #[test]
    fn reads_in_a_row_count_once() {
        let mut input = Input { shift: [0b1010, 0b0110], ..Input::new() };
        let reads = [(0, 10), (0, 11), (0, 12), (1, 13), (0, 14), (1, 15), (1, 16), (0, 18)];
        let bits = reads.map(|(port, now)| input.read(port, now, NONE));
        assert_eq!(bits, [0, 0, 0, 0, 1, 1, 1, 0]);
    }

    /// A frame's buttons count for a strobe that falls in its last cycle, although the pads see it only in the next one.
    #[test]
    fn a_strobe_that_falls_with_the_frame_has_its_buttons() {
        for get in [true, false] {
            let mut bus = Bus::empty();
            bus.cpu.cycle = 100;
            bus.pads = [0x42, 0];
            bus.input = Input { strobe: true, ..Input::new() };
            bus.state.input.write(0, 100, get, bus.pads);
            bus.end_run();
            bus.pads = [0xFF, 0xFF];
            assert_eq!(read_out(&mut bus.input, 0, 110), 0x42);
        }
    }
}
