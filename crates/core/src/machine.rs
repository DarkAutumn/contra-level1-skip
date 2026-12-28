//! The console as the rest of the project uses it: load the ROM, run frames, read RAM, save and restore.

use crate::{
    board::{self, PrgRom},
    bus::{Bus, PowerOn, State},
    common::ResetKind,
    hunt::Place,
    probe::{Fast, Probe},
};
use std::sync::Arc;

/// Frame width in pixels (the whole picture, no overscan crop).
pub const WIDTH: usize = 256;
/// Frame height in pixels (the whole picture, no overscan crop).
pub const HEIGHT: usize = 240;

/// SHA-1 of the 128 KiB behind the header of *Contra* (US).
pub const CONTRA_SHA1: [u8; 20] = [
    0x97, 0x94, 0x94, 0xe7, 0x86, 0x9a, 0xc7, 0xab, 0x48, 0x15, 0xfd, 0xbd, 0x1d, 0xc9, 0x9f, 0x89, 0x3f, 0x71, 0x3f,
    0xbf,
];

/// Why a ROM image was refused.
#[derive(Debug)]
pub enum RomError {
    /// No iNES header.
    NotInes,
    /// An iNES image, but not of a board like Contra's.
    WrongCart(String),
    /// The right board, but other contents.
    WrongPayload(String),
}

impl std::fmt::Display for RomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInes => f.write_str("not an iNES file"),
            Self::WrongCart(why) => write!(f, "not Contra's board (mapper 2, 8x16 KiB PRG, CHR RAM): {why}"),
            Self::WrongPayload(sha) => write!(f, "the ROM behind the header has SHA-1 {sha}, which is not Contra (US)"),
        }
    }
}

impl std::error::Error for RomError {}

/// A program for Contra's board.
pub struct Rom {
    prg: Arc<PrgRom>,
    sha1: [u8; 20],
}

impl std::fmt::Debug for Rom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rom").field("sha1", &self.sha1).finish_non_exhaustive()
    }
}

impl Rom {
    /// Contra (US), with whatever header: only the board's shape and the SHA-1 of the 128 KiB behind it count.
    pub fn from_ines(bytes: &[u8]) -> Result<Arc<Self>, RomError> {
        let rom = Self::other(bytes)?;
        if rom.sha1 != CONTRA_SHA1 {
            return Err(RomError::WrongPayload(rom.sha1.iter().map(|b| format!("{b:02x}")).collect()));
        }
        Ok(rom)
    }

    /// Any program for the same board, for synthetic tests. A smaller one is repeated up to 128 KiB, which leaves
    /// every bank number on the bytes that it selects on the smaller board.
    pub fn other(bytes: &[u8]) -> Result<Arc<Self>, RomError> {
        if bytes.len() < 16 || &bytes[..4] != b"NES\x1a" {
            return Err(RomError::NotInes);
        }
        let mapper = (bytes[6] >> 4) | (bytes[7] & 0xF0);
        let (banks, payload) = (usize::from(bytes[4]), &bytes[16..]);
        let trainer = bytes[6] & 0x04 != 0;
        if mapper != 2 || !matches!(banks, 2 | 4 | 8) || bytes[5] != 0 || trainer || payload.len() != banks * 0x4000 {
            return Err(RomError::WrongCart(format!(
                "mapper {mapper}, {banks} PRG banks, {} CHR banks, {} bytes, trainer: {trainer}",
                bytes[5],
                bytes.len()
            )));
        }
        let prg = board::prg_image(payload).expect("2, 4 or 8 banks fill the image");
        Ok(Arc::new(Self { prg, sha1: sha1_smol::Sha1::from(payload).digest().bytes() }))
    }

    /// SHA-1 of the bytes after the 16-byte iNES header.
    pub const fn sha1(&self) -> [u8; 20] {
        self.sha1
    }

    /// The program, shared.
    #[cfg(test)]
    pub(crate) fn image(&self) -> Arc<PrgRom> {
        Arc::clone(&self.prg)
    }

    /// The program: eight 16 KiB banks, the last one fixed at `$C000`.
    pub fn prg(&self) -> &PrgRom {
        &self.prg
    }
}

/// A complete machine between two frames: every emulated byte in fixed arrays, so saving and restoring are plain
/// copies. The ROM and the picture are not part of it, and neither are the buttons.
///
/// [`MachineState::to_file`] and [`MachineState::from_file`] turn it into a file and back.
#[derive(Debug, Clone, Copy)]
pub struct MachineState(pub(crate) State);

impl MachineState {
    /// Frames run since power-on.
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.0.ppu.frame_number()
    }

    /// How the console was switched on.
    #[must_use]
    pub const fn power_on(&self) -> PowerOn {
        self.0.power_on
    }

    /// RAM `$0000-$07FF`.
    #[must_use]
    pub fn ram(&self) -> &[u8; 0x800] {
        &self.0.wram
    }

    /// What the picture is made of beside the sprites: the two nametables, the pattern tables and the 32 palette entries. No program can look at them but by way of `$2007`.
    pub fn picture_memory(&self) -> impl Iterator<Item = &u8> {
        self.0.ciram.iter().chain(self.0.chr.iter()).chain(self.0.ppu.palette.iter())
    }
}

/// The CPU ran an opcode that stops it for good, and the frame was not finished. Only a [`Console::restore`] gets the
/// console going again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jammed {
    /// Where the opcode is.
    pub place: Place,
}

impl std::fmt::Display for Jammed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the opcode at {} stops the CPU", self.place)
    }
}

impl std::error::Error for Jammed {}

/// One console with a program in it, and a [`Probe`] that watches it.
#[derive(Debug)]
pub struct Console<P: Probe = Fast> {
    rom: Arc<Rom>,
    bus: Bus<P>,
    /// Whether the picture and the RAM of the last frame are those of this machine.
    drawn: bool,
    copied: bool,
}

impl Console<Fast> {
    /// Power on, with every byte of RAM `$00` and no frame run yet. Panics if `power_on` is not
    /// [possible](PowerOn::validate).
    pub fn power_on(rom: Arc<Rom>, power_on: PowerOn) -> Self {
        Self::with_probe(rom, power_on, Fast)
    }
}

impl<P: Probe> Console<P> {
    /// [`Console::power_on`] with something watching.
    pub fn with_probe(rom: Arc<Rom>, power_on: PowerOn, probe: P) -> Self {
        let mut bus = Bus::new(Arc::clone(&rom.prg), probe);
        bus.reset(ResetKind::Hard, power_on);
        Self { rom, bus, drawn: false, copied: false }
    }

    /// The program in this console.
    pub const fn rom(&self) -> &Arc<Rom> {
        &self.rom
    }

    /// What watches this console.
    pub const fn probe(&self) -> &P {
        &self.bus.probe
    }

    /// What watches this console, to take out what it saw or change what it does.
    pub const fn probe_mut(&mut self) -> &mut P {
        &mut self.bus.probe
    }

    /// The emulation itself.
    #[cfg(test)]
    pub(crate) const fn bus(&self) -> &Bus<P> {
        &self.bus
    }

    /// The emulation itself.
    #[cfg(test)]
    pub(crate) const fn bus_mut(&mut self) -> &mut Bus<P> {
        &mut self.bus
    }

    /// Runs one frame with `pads` held on the two controllers: A = bit 0, B, Select, Start, Up, Down, Left, Right =
    /// bit 7. Without `render` no pixel is stored; the machine is the same either way.
    pub fn run_frame(&mut self, pads: [u8; 2], render: bool) -> Result<(), Jammed> {
        self.bus.render = render;
        self.bus.pads = pads;
        if !self.bus.jammed {
            self.bus.clock_frame();
        }
        let done = !self.bus.jammed;
        (self.drawn, self.copied) = (done && render, done);
        if done { Ok(()) } else { Err(Jammed { place: Place::of(&self.bus.state) }) }
    }

    /// Palette index (and emphasis bits, from bit 6 on) of each pixel of the last frame, row by row, if it was
    /// rendered.
    pub fn pixels(&self) -> Option<&[u16; WIDTH * HEIGHT]> {
        self.drawn.then_some(self.bus.frame())
    }

    /// RAM `$0000-$07FF` as it was when VBlank began in the last frame. The frame itself ends an instruction or
    /// two later, so [`Console::ram`] can differ. There is none before the first frame, after a restore, or after a
    /// frame that the CPU didn't finish.
    pub fn frame_ram(&self) -> Option<&[u8; 0x800]> {
        self.copied.then_some(&self.bus.frame_ram)
    }

    /// RAM `$0000-$07FF` as it is now.
    pub fn ram(&self) -> &[u8; 0x800] {
        &self.bus.wram
    }

    /// Changes a byte of RAM `$0000-$07FF`. Panics on any other address.
    pub fn poke(&mut self, addr: u16, value: u8) {
        assert!(addr < 0x800, "poke at ${addr:04X}, outside RAM");
        self.bus.wram[usize::from(addr)] = value;
    }

    /// A copy of the whole machine.
    pub const fn snapshot(&self) -> MachineState {
        MachineState(self.bus.state)
    }

    /// Goes back to a [`Console::snapshot`] of a console with the same program.
    pub fn restore(&mut self, state: &MachineState) {
        self.bus.state = state.0;
        self.bus.after_change();
        self.bus.probe.restored();
        (self.drawn, self.copied) = (false, false);
    }

    /// Frames run since power-on. The next one takes the line of a `.pads` file with this number, counted from 0.
    pub const fn frame(&self) -> u64 {
        self.bus.state.ppu.frame_number()
    }

    /// CPU cycles since power-on.
    pub const fn cycles(&self) -> u64 {
        self.bus.state.cpu.cycle
    }
}
