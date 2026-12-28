//! What is on the cartridge's side: Contra's board, UNROM, with 128 KiB of program and 8 KiB of CHR RAM.
//!
//! <https://www.nesdev.org/wiki/UxROM>
//!
//! | CPU | |
//! |---|---|
//! | `$8000-$BFFF` | one of eight 16 KiB banks |
//! | `$C000-$FFFF` | the last bank |
//!
//! A write to `$8000-$FFFF` selects the bank by its low three bits. The board has no protection from bus conflicts: the
//! ROM drives the lines too, and a 0 from either side wins. Below `$8000` nothing answers, so a read finds
//! what the bus carried before. The nametables are mirrored vertically: `$2000` is `$2800`, `$2400` is `$2C00`.
//!
//! The test ROMs are for another board, NROM, but run on this one, being mirrored to fill it. Many leave their results in
//! RAM at `$6000`, so the tests' build can put some there. It is no part of the state.

use crate::{bus::Bus, probe::Probe};
use std::sync::Arc;

/// Bytes of program.
pub const PRG_SIZE: usize = 0x2_0000;
/// Bytes of CHR RAM.
pub const CHR_SIZE: usize = 0x2000;

/// The whole program, eight banks.
pub type PrgRom = [u8; PRG_SIZE];

/// A program of 16, 32, 64 or 128 KiB, repeated to 128 KiB. So every bank number selects what it does on the board that
/// the program was made for.
#[must_use]
pub fn prg_image(prg: &[u8]) -> Option<Arc<PrgRom>> {
    if !prg.len().is_power_of_two() || !(0x4000..=PRG_SIZE).contains(&prg.len()) {
        return None;
    }
    let image: Box<PrgRom> = prg.repeat(PRG_SIZE / prg.len()).into_boxed_slice().try_into().ok()?;
    Some(Arc::from(image))
}

/// Where the program waits for its next NMI, if it does so as Contra does: `LDA f; ADC r; STA r; JMP` back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Idle {
    /// Address of the loop.
    pub pc: u16,
    /// The byte of the zero page that the loop adds. In Contra it counts the frames.
    pub frame: u8,
    /// The byte that it adds to.
    pub stir: u8,
}

impl Idle {
    /// Looks for the loop in the last bank, which is always there.
    #[must_use]
    pub fn find(prg: &PrgRom) -> Option<Self> {
        for (code, pc) in prg[PRG_SIZE - 0x4000..].windows(9).zip(0xC000..) {
            if let [0xA5, frame, 0x65, stir, 0x85, to, 0x4C, lo, hi] = *code
                && stir == to
                && frame != stir
                && u16::from_le_bytes([lo, hi]) == pc
            {
                return Some(Self { pc, frame, stir });
            }
        }
        None
    }
}

impl<P: Probe> Bus<P> {
    /// A byte of the program at `$8000-$FFFF`.
    #[inline(always)]
    pub(crate) fn rom(&self, addr: u16) -> u8 {
        let bank = if addr < 0xC000 { self.bank } else { 7 };
        self.prg_rom[usize::from(bank & 7) << 14 | usize::from(addr & 0x3FFF)]
    }

    /// A read of `$4020-$FFFF`.
    #[inline(always)]
    pub(crate) fn cart_peek(&self, addr: u16) -> u8 {
        if addr >= 0x8000 {
            return self.rom(addr);
        }
        #[cfg(test)]
        if let Some(ram) = &self.test_ram
            && addr >= 0x6000
        {
            return ram[usize::from(addr & 0x1FFF)];
        }
        self.open_bus
    }

    /// Tells the probe about an access where nothing answers.
    pub(crate) fn report_outside(&mut self, addr: u16, val: Option<u8>) {
        if addr < 0x8000 {
            self.probe.outside(&self.state, addr, val);
        }
    }

    /// A write to `$4020-$FFFF`. What the PPU fetches doesn't depend on the bank, so it needs no catching up.
    #[inline(always)]
    pub(crate) fn cart_write(&mut self, addr: u16, val: u8) {
        #[cfg(test)]
        if let Some(ram) = &mut self.test_ram
            && (0x6000..0x8000).contains(&addr)
        {
            ram[usize::from(addr & 0x1FFF)] = val;
        }
        if addr >= 0x8000 {
            self.bank = val & self.rom(addr) & 7;
        }
        if P::ACTIVE {
            self.report_outside(addr, Some(val));
        }
    }

    /// A byte of the pattern tables, `$0000-$1FFF` on the PPU's bus.
    #[inline(always)]
    pub(crate) fn pattern(&self, addr: u16) -> u8 {
        self.chr[usize::from(addr) & (CHR_SIZE - 1)]
    }

    /// A byte of the nametables, `$2000-$3EFF` on the PPU's bus.
    #[inline(always)]
    pub(crate) fn nametable(&self, addr: u16) -> u8 {
        self.ciram[usize::from(addr & 0x7FF)]
    }

    /// Writes a byte of the pattern tables or nametables, `$0000-$3EFF` on the PPU's bus.
    pub(crate) fn chr_write(&mut self, addr: u16, val: u8) {
        if addr < 0x2000 {
            self.chr[usize::from(addr)] = val;
        } else {
            self.ciram[usize::from(addr & 0x7FF)] = val;
        }
    }

    /// A console with a test ROM, whose CHR ROM is RAM here, and with RAM at `$6000` if it needs that.
    #[cfg(test)]
    pub(crate) fn with_test_rom(ines: &[u8], ram: bool, probe: P) -> Self {
        assert_eq!(&ines[..4], b"NES\x1A");
        assert_eq!((ines[6] >> 4, ines[7] >> 4), (0, 0), "NROM");
        let (prg, chr) = ines[16..].split_at(usize::from(ines[4]) * 0x4000);
        let mut bus = Self::new(prg_image(prg).expect("16 or 32 KiB"), probe);
        if !chr.is_empty() {
            *bus.state.chr = chr.try_into().expect("8 KiB");
        }
        bus.test_ram = ram.then(|| Box::new([0; 0x2000]));
        bus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::Fast;

    /// Every byte of bank `n` is `n`, but for one at `$8000` and one at `$C000`, which are `$FF`.
    fn board() -> Bus {
        let mut prg: Vec<u8> = (0..8).flat_map(|bank| [bank; 0x4000]).collect();
        for bank in 0..8 {
            prg[bank * 0x4000] = 0xFF;
        }
        Bus::new(prg_image(&prg).expect("128 KiB"), Fast)
    }

    #[test]
    fn a_write_selects_the_lower_bank_only() {
        let mut bus = board();
        assert_eq!((bus.rom(0x8001), bus.rom(0xBFFF), bus.rom(0xC001), bus.rom(0xFFFF)), (0, 0, 7, 7), "at power-on");
        for (addr, val, bank) in [(0x8000, 3, 3), (0xC000, 5, 5), (0xC000, 0xFA, 2), (0x8000, 7, 7)] {
            bus.cpu_bus_write(addr, val);
            assert_eq!((bus.rom(0x8001), bus.rom(0xBFFF)), (bank, bank), "{val:02X} at {addr:04X}");
            assert_eq!((bus.rom(0xC001), bus.rom(0xFFFF)), (7, 7));
        }
    }

    /// The board latches the AND of the byte that the CPU writes and the one that the ROM has there.
    #[test]
    fn the_rom_takes_part_in_a_write() {
        let mut bus = board();
        bus.cpu_bus_write(0x8000, 6);
        bus.cpu_bus_write(0x9000, 3); // there is a 6
        assert_eq!(bus.bank, 2);
        bus.cpu_bus_write(0x9000, 5); // there is a 2
        assert_eq!(bus.bank, 0);
        bus.cpu_bus_write(0xD000, 5); // there is a 7
        assert_eq!(bus.bank, 5);
    }

    #[test]
    fn nothing_answers_between_the_registers_and_the_rom() {
        let mut bus = board();
        bus.cpu_bus_write(0x8000, 3);
        for addr in [0x4020, 0x5000, 0x6000, 0x7FFF] {
            bus.cpu_bus_write(addr, 5);
            assert_eq!(bus.bank, 3);
            bus.cpu_bus_read(0x8001);
            assert_eq!(bus.cpu_bus_read(addr), 3, "the byte before stays on the bus at {addr:04X}");
        }
    }

    #[test]
    fn small_programs_repeat() {
        let prg: Vec<u8> = (0..2).flat_map(|bank| [bank; 0x4000]).collect();
        let image = prg_image(&prg).expect("32 KiB");
        assert_eq!((image[0], image[0x4000], image[0x1_8000], image[0x1_C000]), (0, 1, 0, 1));
        assert!(prg_image(&prg[..0x6000]).is_none());
        assert!(prg_image(&[]).is_none());
        assert!(prg_image(&vec![0; 0x4_0000]).is_none());
    }

    #[test]
    fn nametables_are_mirrored_vertically() {
        let mut bus = board();
        for (i, addr) in [0x2000, 0x2400, 0x2800, 0x2C00].into_iter().enumerate() {
            bus.chr_write(addr, i as u8 + 1);
        }
        assert_eq!([0x2000, 0x2400, 0x2800, 0x2C00].map(|addr| bus.nametable(addr)), [3, 4, 3, 4]);
        assert_eq!(bus.nametable(0x3000), 3, "$3000 is $2000 again");
    }
}
