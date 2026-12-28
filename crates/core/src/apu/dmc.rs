//! APU DMC (Delta Modulation Channel): the sample reader the console can observe.
//!
//! See: <https://www.nesdev.org/wiki/APU_DMC> and, for what happens as a sample starts and stops,
//! <https://www.nesdev.org/wiki/DMA#Bugs>
//!
//! The channel's timer runs whether or not a sample plays. Each tick shifts out one bit, and every
//! eighth ends an output cycle, which takes the byte out of the sample buffer and so asks for the
//! next. Only when bytes are fetched is kept here, not what they are: nothing plays them.
//!
//! Ticks are run when something needs them, not every cycle: [`Dmc::next_event`] says when that is.
//! A tick comes before a register write of the same cycle, but after a load of the same cycle.

// The APU's internal wiring, whose meaning is the hardware's rather than this crate's. Public for
// tools that digest machine state, not a stable surface - see the module docs on `apu`.
#![allow(missing_docs)]

use crate::{bus::PowerOn, common::ResetKind};
use serde::{Deserialize, Serialize};

/// What the sample channel wants from the CPU's bus.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// The first byte after `$4015` switched the channel on.
    Load,
    /// The byte after one that the output unit took.
    #[default]
    Reload,
    /// A transfer that is given up as soon as it has stopped the CPU.
    Abort,
    /// The only byte of a sample once more.
    Again,
}

/// The DMC's timer and sample reader: when it asks the CPU for a sample byte (DMA), the bytes left
/// (`$4015` bit 4) and its IRQ. All times are CPU cycles.
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[must_use]
pub struct Dmc {
    /// The timer's next tick.
    pub tick: u64,
    /// The timer's last tick.
    pub last_tick: u64,
    /// Cycles from tick to tick.
    pub period: u16,
    /// Bits left in the current output cycle, 1 to 8.
    pub bits_remaining: u8,
    /// `$4010` bit 7.
    pub irq_enabled: bool,
    /// `$4010` bit 6: restart the sample when it ends.
    pub loops: bool,
    /// DMC IRQ asserted (`$4015` bit 7).
    pub irq_pending: bool,
    /// Whether the sample buffer is empty.
    pub buffer_empty: bool,
    /// Address of the next sample byte.
    pub addr: u16,
    /// `$4012` sample start address.
    pub sample_addr: u16,
    /// Sample bytes still to fetch (`$4015` bit 4).
    pub bytes_remaining: u16,
    /// `$4013` sample length in bytes.
    pub sample_length: u16,
    /// When switching the channel on through `$4015` takes effect; 0 if nothing is on its way.
    pub start_at: u64,
    /// When the last switching off through `$4015` took effect.
    pub stop_at: u64,
    /// When the last [`Request::Load`] had its byte.
    pub loaded_at: u64,
    /// The CPU has yet to pick this up.
    pub request: Option<Request>,
    /// [`PowerOn::late_chip`](crate::PowerOn::late_chip).
    pub late_chip: bool,
    /// [`PowerOn::slow_load`](crate::PowerOn::slow_load).
    pub slow_load: bool,
    /// [`PowerOn::keeps_late_byte`](crate::PowerOn::keeps_late_byte).
    pub keeps_late_byte: bool,
}

impl Default for Dmc {
    fn default() -> Self {
        Self::new()
    }
}

impl Dmc {
    const PERIOD_TABLE_NTSC: [u16; 16] = [428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54];

    pub const fn new() -> Self {
        Self {
            tick: Self::period(0) as u64,
            last_tick: 0,
            period: Self::period(0),
            bits_remaining: 8,
            irq_enabled: false,
            loops: false,
            irq_pending: false,
            buffer_empty: true,
            addr: 0xC000,
            sample_addr: 0xC000,
            bytes_remaining: 0,
            sample_length: 1,
            start_at: 0,
            stop_at: 0,
            loaded_at: 0,
            request: None,
            late_chip: true,
            slow_load: false,
            keeps_late_byte: false,
        }
    }

    /// The timer period for a `$4010` rate index.
    pub const fn period(val: u8) -> u16 {
        Self::PERIOD_TABLE_NTSC[(val & 0x0F) as usize]
    }

    const fn init_sample(&mut self) {
        self.addr = self.sample_addr;
        self.bytes_remaining = self.sample_length;
    }

    /// The byte that DMA fetched in cycle `now` reaches the buffer. If the output cycle ends in the
    /// same cycle, it takes the byte at once.
    pub fn load(&mut self, now: u64, kind: Request) {
        self.clock_to(now - 1);
        if kind == Request::Load {
            self.loaded_at = now;
        }
        if self.bytes_remaining == 0 {
            // The sample was over already, or was switched off meanwhile.
            if self.keeps_late_byte {
                self.buffer_empty = false;
            }
        } else {
            self.buffer_empty = false;
            self.addr = if self.addr == 0xFFFF { 0x8000 } else { self.addr + 1 };
            self.bytes_remaining -= 1;
            if self.bytes_remaining == 0 {
                if self.loops {
                    self.init_sample();
                } else if self.irq_enabled {
                    self.irq_pending = true;
                }
            }
        }
        self.clock_to(now);
    }

    /// `$4010` flags and rate. If the timer ticks in the same cycle, it reloads with the new rate.
    pub fn write_timer(&mut self, val: u8, now: u64) {
        self.clock_to(now);
        self.irq_enabled = val & 0x80 != 0;
        self.loops = val & 0x40 != 0;
        self.period = Self::period(val);
        if self.last_tick == now {
            self.tick = now + self.period as u64;
        }
        if !self.irq_enabled {
            self.irq_pending = false;
        }
    }

    /// `$4012` sample address.
    pub const fn write_addr(&mut self, val: u8) {
        self.sample_addr = 0xC000 | ((val as u16) << 6);
    }

    /// `$4013` sample length.
    pub const fn write_length(&mut self, val: u8) {
        self.sample_length = ((val as u16) << 4) | 1;
    }

    /// `$4015` bit 4, written in cycle `now`. It takes effect at the end of the next APU cycle.
    pub fn set_enabled(&mut self, enabled: bool, now: u64, get: bool) {
        self.clock_to(now);
        let effect = now + if get { 3 } else { 2 };
        if !enabled {
            // A sample that has fetched its last byte is over already, and nothing is left to stop.
            if self.bytes_remaining > 0 {
                self.bytes_remaining = 0;
                self.stop_at = effect;
            }
        } else if self.bytes_remaining == 0 {
            self.init_sample();
            self.start_at = effect + if self.slow_load { 2 } else { 0 };
        }
        self.irq_pending = false;
    }

    /// The cycle of the tick that ends the current output cycle.
    const fn output_end(&self) -> u64 {
        self.tick + (self.bits_remaining as u64 - 1) * self.period as u64
    }

    /// The first cycle in which [`Dmc::clock`] can have something to ask for, or never (`u64::MAX`).
    #[must_use]
    pub fn next_event(&self) -> u64 {
        let end = self.output_end();
        let asks = !self.buffer_empty
            && (self.bytes_remaining > 0 || end < self.stop_at || (self.loaded_at != 0 && end <= self.loaded_at + 2));
        let start = if self.start_at == 0 { u64::MAX } else { self.start_at };
        if asks { end.min(start) } else { start }
    }

    /// The work of cycle `now`, if [`Dmc::next_event`] is due.
    pub fn clock(&mut self, now: u64) {
        if now < self.next_event() {
            return;
        }
        self.clock_to(now);
        if self.start_at != 0 && now >= self.start_at {
            self.start_at = 0;
            if self.buffer_empty && self.bytes_remaining > 0 {
                self.request = Some(Request::Load);
            }
        }
    }

    /// Runs the timer's ticks up to and including cycle `now`.
    pub fn clock_to(&mut self, now: u64) {
        while self.tick <= now {
            let at = self.tick;
            if self.buffer_empty {
                // Ticks only shift now.
                let more = (now - at) / u64::from(self.period);
                self.last_tick = at + more * u64::from(self.period);
                self.bits_remaining = ((self.bits_remaining + 7 - (more % 8) as u8 + 7) % 8) + 1;
            } else {
                self.last_tick = at;
                self.bits_remaining -= 1;
                if self.bits_remaining == 0 {
                    self.bits_remaining = 8;
                    self.end_output(at);
                }
            }
            self.tick = self.last_tick + u64::from(self.period);
        }
    }

    /// The end of an output cycle in cycle `now`, with a byte in the buffer.
    const fn end_output(&mut self, now: u64) {
        // The byte came in this cycle, or one APU cycle earlier.
        let just_loaded = self.loaded_at != 0 && now == self.loaded_at;
        if just_loaded && !self.late_chip {
            // A buffer that is emptied and filled in one cycle counts as full on an early chip, so the next byte is asked for only
            // at the end of the next output cycle: <https://forums.nesdev.org/viewtopic.php?p=275499#p275499>.
            return;
        }
        self.buffer_empty = true;
        let loaded_before = self.loaded_at != 0 && now == self.loaded_at + 2;
        self.request = if self.bytes_remaining > 0 {
            if self.start_at != 0 {
                // The channel is being switched on: the request comes with that.
                None
            } else {
                Some(Request::Reload)
            }
        } else if now < self.stop_at || loaded_before {
            Some(Request::Abort)
        } else if just_loaded {
            // The only byte of its sample, and the chip fetches it once more.
            self.addr = self.sample_addr;
            Some(Request::Again)
        } else {
            None
        };
    }

    pub const fn reset(&mut self, kind: ResetKind, power_on: PowerOn) {
        let (sample_addr, sample_length) = match kind {
            ResetKind::Hard => (0xC000, 1),
            ResetKind::Soft => (self.sample_addr, self.sample_length),
        };
        let PowerOn { first_dmc_tick: tick, late_chip, slow_load, keeps_late_byte, .. } = power_on;
        *self = Self { tick, sample_addr, sample_length, late_chip, slow_load, keeps_late_byte, ..Self::new() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A write to `$4010` counts for the reload of the same cycle, and else from the next one on. The length
    /// of a tick that is under way stays.
    #[test]
    fn a_rate_written_as_the_timer_reloads_counts_at_once() {
        for (wait, next) in [(0, 1000 + 54), (1, 1000 + 428), (427, 1000 + 428), (428, 1428 + 54)] {
            let mut dmc = Dmc { tick: 1000, ..Dmc::new() };
            dmc.clock_to(1000 + wait);
            dmc.write_timer(0x0F, 1000 + wait);
            assert_eq!(dmc.tick, next, "written {wait} cycles after the tick");
            dmc.clock_to(next);
            assert_eq!(dmc.tick, next + 54);
        }
    }

    /// The timer needn't be run every cycle: any way of getting there leaves the same state.
    #[test]
    fn ticks_can_be_run_in_one_go() {
        for full in [false, true] {
            let start = Dmc { tick: 7, period: 54, buffer_empty: !full, bytes_remaining: 0, ..Dmc::new() };
            let mut slow = start;
            for now in 0..5000 {
                slow.clock_to(now);
                let mut fast = start;
                fast.clock_to(now);
                assert_eq!(format!("{fast:?}"), format!("{slow:?}"), "cycle {now}");
            }
        }
    }
}
