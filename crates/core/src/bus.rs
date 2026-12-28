//! NES Memory/Data Bus implementation.
//!
//! <https://wiki.nesdev.org/w/index.php/CPU_memory_map>
//!
//! [`State`] is the whole emulated console - the CPU, PPU, APU, input, the cartridge's board and
//! RAM, the work RAM and open bus - in fixed arrays, so it is `Copy` and a snapshot is a memcpy.
//! [`Bus`] is a running console: a `State` plus what is not emulated state - the PRG-ROM it reads
//! (shared, immutable), the frame buffer pixels go to, and the deadlines that tell when the PPU and
//! the APU have to catch up. `Bus` derefs to its `State`, so the emulation code reads `self.cpu`,
//! `self.ppu`, ... either way.
//!
//! Behavior that needs more than one component lives in an `impl Bus` block in the file that owns
//! the state it reads: the CPU's in [`cpu`](crate::cpu), the instruction set's in
//! [`instr`](crate::cpu::instr), the PPU's in [`ppu`](crate::ppu), the input ports' in
//! [`input`](crate::input). What is here is the CPU-side routing - which address reaches which
//! component.
//!
//! `Bus` carries both address spaces, so its accessors name the one they mean:
//!
//! | | reads | writes |
//! |---|---|---|
//! | CPU, spending a cycle | [`Bus::read`], [`Bus::peek`] | [`Bus::write`] |
//! | PPU address space | [`Bus::ppu_bus_peek`] | |
//! | the cartridge's side of either | [`Bus::cart_peek`], [`Bus::pattern`] | [`Bus::cart_write`], [`Bus::chr_write`] |
//!
//! # Stability
//!
//! [`State`]'s fields are the emulation's internal wiring. They are public so that tools can
//! digest machine state, but they track the implementation rather than any stable surface.

use crate::{
    apu::Apu,
    array::ConstArray,
    board::{CHR_SIZE, Idle, PrgRom},
    common::ResetKind,
    cpu::{Cpu, instr::AddrMode},
    dma::Dma,
    input::Input,
    ppu::{self, Ppu, SpriteRange},
    probe::{Fast, Probe, Rare},
};
use serde::{Deserialize, Serialize};
use std::{
    ops::{Deref, DerefMut},
    sync::Arc,
};

/// A pixel frame: one palette index (plus emphasis bits) per pixel, row-major.
pub type FrameBuffer = [u16; ppu::size::FRAME];

/// A running console: the emulated [`State`], the PRG-ROM it reads, the frame its PPU draws, and a [`Probe`] that watches it.
#[must_use]
pub struct Bus<P: Probe = Fast> {
    /// Everything emulated.
    pub state: State,
    /// The program, shared and immutable.
    pub(crate) prg_rom: Arc<PrgRom>,
    /// RAM at `$6000-$7FFF`, where many test ROMs leave their results.
    #[cfg(test)]
    pub(crate) test_ram: Option<Box<[u8; 0x2000]>>,
    /// Where the PPU draws, when `render` is set.
    pub(crate) frame: Box<FrameBuffer>,
    /// The buttons held on each controller: A = bit 0, B, Select, Start, Up, Down, Left, Right = bit 7.
    pub(crate) pads: [u8; 2],
    /// Whether the PPU draws pixels. Off, it does every bit of the same work except storing them,
    /// so the emulated state is identical either way.
    pub render: bool,
    /// What watches this console or changes how it runs.
    pub probe: P,
    /// Where the program waits for its next NMI ([`Bus::skip_idle_loop`]).
    pub(crate) idle: Option<Idle>,
    /// The current instruction's operand and addressing mode.
    pub(crate) operand: u16,
    pub(crate) addr_mode: AddrMode,
    /// How much of the frame being drawn has had greyscale and colour emphasis applied.
    //
    // Rendering stores raw palette colours and the $2001 bits are folded in over whole runs of
    // pixels, so a frame that never touches them - which is nearly every frame - pays nothing per
    // pixel. Kept up to date whether or not pixels are being stored.
    pub(crate) color_bits_applied: usize,
    /// Which sprites are in range on which line, as far as it has been worked out.
    pub(crate) sprite_range: SpriteRange,
    /// The PPU runs behind the CPU and is caught up only when something can observe it (see
    /// [`Bus::ppu_sync`]). The CPU cycle at whose end it must be caught up, because a VBlank-edge dot
    /// (one is the frame boundary) may be due. Recomputed on every catch-up.
    pub(crate) ppu_deadline: u64,
    /// The CPU cycle that has APU work to do ([`Apu::next_clock`]). Zero (work on the next cycle,
    /// which recomputes it) after anything that changes the APU from outside its cycle.
    pub(crate) tick_deadline: u64,
    /// Whether the interrupt inputs are all low and no interrupt flag is up, so a cycle's
    /// interrupt polling ([`Bus::handle_interrupts`]) would change nothing and is skipped. Cleared
    /// wherever an input can rise; set again between instructions once all is quiet.
    pub(crate) irq_quiet: bool,
    /// Work RAM as it was when VBlank began in the last frame that ran to its end: what a trace of the game's
    /// RAM holds for that frame. [`Bus::RAM_COPY_DOTS`] says which cycle is the last that counts.
    pub(crate) frame_ram: Box<[u8; size::WRAM]>,
    /// Whether the frame that is running has still to fill `frame_ram`.
    pub(crate) ram_copy_due: bool,
}

impl<P: Probe> Deref for Bus<P> {
    type Target = State;

    #[inline(always)]
    fn deref(&self) -> &State {
        &self.state
    }
}

impl<P: Probe> DerefMut for Bus<P> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut State {
        &mut self.state
    }
}

impl<P: Probe> std::fmt::Debug for Bus<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bus")
            .field("state", &self.state)
            .field("render", &self.render)
            .finish_non_exhaustive()
    }
}

impl<P: Probe> Bus<P> {
    /// RAM is copied at the end of the CPU cycle after which VBlank starts within this many dots: the
    /// cycle in the middle of which `ckrun` has it start, with three dots to a cycle.
    pub(crate) const RAM_COPY_DOTS: u32 = 2;

    /// A console with this program, before its first [`Bus::reset`]. It draws pixels.
    pub fn new(prg_rom: Arc<PrgRom>, probe: P) -> Self {
        Self {
            state: State::new(),
            #[cfg(test)]
            test_ram: None,
            frame: vec![0; ppu::size::FRAME]
                .into_boxed_slice()
                .try_into()
                .expect("FRAME pixels"),
            pads: [0; 2],
            render: true,
            idle: Idle::find(&prg_rom),
            operand: 0,
            addr_mode: AddrMode::default(),
            color_bits_applied: ppu::size::FRAME,
            sprite_range: SpriteRange::default(),
            probe,
            prg_rom,
            ppu_deadline: 0,
            tick_deadline: 0,
            irq_quiet: false,
            frame_ram: Box::new([0; size::WRAM]),
            ram_copy_due: false,
        }
    }

    /// The last frame drawn (pixels of frames run with `render` off are not updated).
    #[must_use]
    pub fn frame(&self) -> &FrameBuffer {
        &self.frame
    }

    /// The frame buffer, when this frame is being drawn, alongside the PPU state.
    #[inline(always)]
    pub(crate) fn ppu_and_frame(&mut self) -> (&mut Ppu, Option<&mut FrameBuffer>) {
        let frame = self.render.then_some(&mut *self.frame);
        (&mut self.state.ppu, frame)
    }

    /// Resets the console, forwarding it to every component, and clears the frame buffer.
    pub fn reset(&mut self, kind: ResetKind, power_on: PowerOn) {
        self.frame.fill(0);
        self.state.reset_components(kind, power_on);
        self.ram_copy_due = false;
        self.after_change();
        // The first frame is drawn from its first pixel on.
        self.color_bits_applied = 0;
        self.tick_deadline = 0;
        self.irq_quiet = false;
        // Read straight off the bus so the components are not clocked during the reset itself.
        let lo = self.cpu_bus_read(Cpu::RESET_VECTOR);
        let hi = self.cpu_bus_read(Cpu::RESET_VECTOR + 1);
        self.cpu.pc = u16::from_le_bytes([lo, hi]);
        // The CPU takes 7 cycles to reset/power on (an interrupt sequence with the writes
        // suppressed; nesdev "CPU interrupts"), the PPU and APU running alongside.
        self.set_ppu_deadline();
        for _ in 0..7 {
            self.start_cycle();
            self.end_cycle();
        }
        self.end_run();
    }

    /// Everything here that is worked out from the state is forgotten: the state was set from outside, between two frames.
    pub(crate) fn after_change(&mut self) {
        self.sprite_range = SpriteRange::default();
        self.color_bits_applied = ppu::size::FRAME;
    }
}

/// What differs from console to console, or each time that one is switched on. Contra can't influence
/// it, and what follows depends on it.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerOn {
    /// How many dots the PPU is ahead of the CPU, counted as `ratnes` does: 2 is a PPU that starts its
    /// first line with the CPU's first cycle.
    pub ppu_lead: u16,
    /// Whether DMA can read in the CPU's first cycle, or in its second.
    pub first_get: bool,
    /// The CPU cycle of the sample timer's first tick, the first cycle being 1.
    pub first_dmc_tick: u64,
    /// Whether the CPU is an RP2A03H or an RP2A03G from about 1990 on, which can start one sample DMA
    /// right after another.
    pub late_chip: bool,
    /// Whether the CPU is one of the rare ones that take one more APU cycle from the write that starts a sample to the
    /// DMA for its first byte. AccuracyCoin has an answer key of their own for them.
    pub slow_load: bool,
    /// Whether the byte of a sample DMA is kept, and so played, that comes after `$4015` has switched the channel off, or a second time for a
    /// sample of one byte. If it is, the next sample's first DMA waits until it is used up.
    ///
    /// **Nobody knows.** `ratnes`, `ckrun`, Mesen and TetaNES drop it. NESdev's DMA page says that the byte that comes a second time "goes into
    /// the sample buffer and is played", and Fiskbit (<https://forums.nesdev.org/viewtopic.php?p=298421#p298421>) that a byte that makes it into the
    /// buffer always is. All test ROMs here pass either way.
    pub keeps_late_byte: bool,
}

impl PowerOn {
    /// One of the six phases that `ckrun` offers: the PPU's lead in dots within a CPU cycle, `0..=2`, and whether the
    /// first cycle is a get cycle. The other values are `ratnes`'s.
    #[must_use]
    pub const fn phase(dot_offset: u16, first_get: bool) -> Self {
        assert!(dot_offset < 3, "a CPU cycle has three dots");
        // The timer ticks on get cycles.
        Self {
            ppu_lead: 6 + dot_offset,
            first_get,
            first_dmc_tick: 1024 - first_get as u64,
            late_chip: true,
            slow_load: false,
            keeps_late_byte: false,
        }
    }

    /// Whether a console can start like this, and if not, why.
    pub const fn validate(&self) -> Result<(), &'static str> {
        if self.ppu_lead < 2 || self.ppu_lead > 342 {
            Err("the PPU's lead is 2 to 342 dots: it starts somewhere in its first line")
        } else if self.first_dmc_tick & 1 != self.first_get as u64 {
            Err("the sample timer ticks on get cycles, so its first tick is odd if the first cycle is one, and even if not")
        } else if self.first_dmc_tick == 0 || self.first_dmc_tick > 1 << 20 {
            Err("the sample timer's first tick comes within a second")
        } else {
            Ok(())
        }
    }
}

impl Default for PowerOn {
    fn default() -> Self {
        Self::phase(0, false)
    }
}

/// The whole emulated console, `Copy`.
///
/// <https://wiki.nesdev.org/w/index.php/CPU_memory_map>
///
/// | CPU address | |
/// |---|---|
/// | `$0000-$07FF` | work RAM; three mirrors up to `$1FFF` |
/// | `$2000-$2007` | PPU registers; mirrors up to `$3FFF` |
/// | `$4000-$4017` | APU, DMA and pads |
/// | `$4020-$7FFF` | nothing |
/// | `$8000-$FFFF` | the program, see [`board`](crate::board) |
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[must_use]
#[repr(C)]
pub struct State {
    /// Central Processing Unit registers and cycle counters. What the CPU *does* is an
    /// `impl Bus` block in [`cpu`](crate::cpu), since every access moves the whole console.
    pub cpu: Cpu,
    /// Picture Processing Unit.
    pub ppu: Ppu,
    /// The bank at `$8000`, 0 to 7.
    pub bank: u8,
    /// The cartridge's 8 KiB of CHR RAM.
    pub chr: ConstArray<u8, CHR_SIZE>,
    /// The console's 2 KiB of video RAM: two nametables.
    pub ciram: ConstArray<u8, { ppu::size::VRAM }>,
    /// Audio Processing Unit.
    pub apu: Apu,
    /// Joypad inputs.
    pub input: Input,
    /// DMA, which stops the CPU.
    pub dma: Dma,
    /// How the console was switched on.
    pub power_on: PowerOn,
    /// 2K of work RAM on the console itself, at $0000-$07FF and mirrored to $1FFF.
    pub wram: ConstArray<u8, { size::WRAM }>,
    /// Whatever was last read or written to to the Bus.
    pub open_bus: u8,
    /// Set when an opcode has stopped the CPU for good.
    pub jammed: bool,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

pub mod size {
    //! Memory size constants.

    /// 2K of work RAM on the console itself, available to the CPU.
    pub const WRAM: usize = 0x800;
}

impl State {
    /// A console whose RAM is all `$00`. The hardware leaves that open; `ckrun` and `ratnes` start so too,
    /// and twelve test ROMs need it.
    pub fn new() -> Self {
        Self {
            wram: ConstArray::new(),
            cpu: Cpu::new(),
            ppu: Ppu::new(),
            bank: 0,
            chr: ConstArray::new(),
            ciram: ConstArray::new(),
            apu: Apu::new(),
            input: Input::new(),
            dma: Dma::default(),
            power_on: PowerOn::default(),
            open_bus: 0x00,
            jammed: false,
        }
    }

    /// Resets every component. A hard reset is a power cycle, so it also clears the work RAM.
    fn reset_components(&mut self, kind: ResetKind, power_on: PowerOn) {
        power_on.validate().unwrap_or_else(|why| panic!("{why}: {power_on:?}"));
        self.power_on = power_on;
        self.dma = Dma::default();
        self.jammed = false;
        self.cpu.reset(kind);
        if kind == ResetKind::Hard {
            self.wram.fill(0);
            self.bank = 0;
        }
        self.ppu.reset(kind, power_on.ppu_lead - 2);
        self.apu.reset(kind, power_on);
    }
}

impl<P: Probe> Bus<P> {
    /// Clocks what the CPU's cycle drives: the APU (the PPU catches up on its own, see
    /// [`Bus::ppu_sync`]), and that only when it has something to do.
    #[inline(always)]
    pub fn cpu_clock(&mut self) {
        if self.cpu.cycle >= self.tick_deadline || self.probe.plain() {
            self.cpu_clock_due();
        }
    }

    /// A cycle on which the APU has work: its frame counter, its length counters, or the sample channel,
    /// whose request for a byte halts the CPU at its next read ([`Bus::dma`]).
    #[inline(never)]
    fn cpu_clock_due(&mut self) {
        let now = self.cpu.cycle;
        if self.probe.plain() {
            // Every cycle by itself. A tick of the sample timer in this one may have to wait for a byte that comes in it.
            self.apu.clock_to(now - 1);
            self.apu.dmc.clock_to(now - 1);
        }
        self.apu.clock_due(now);
        self.take_request();
        self.tick_deadline = self.apu.next_clock(now);
        if self.apu.irq_pending() {
            self.irq_quiet = false;
        }
    }
}

impl<P: Probe> Bus<P> {
    /// Route a read to whichever component owns `addr`, without moving the console.
    ///
    /// The address decode alone; [`Bus::read`] spends a CPU cycle and then comes through here.
    #[inline(always)]
    pub(crate) fn cpu_bus_read(&mut self, addr: u16) -> u8 {
        self.open_bus = if addr < 0x2000 {
            self.wram[usize::from(addr & 0x07FF)]
        } else if addr >= 0x4020 {
            if P::ACTIVE {
                self.report_outside(addr, None);
            }
            self.cart_peek(addr)
        } else if addr < 0x4000 {
            self.ppu_register_read(addr & 0x2007)
        } else {
            match addr {
                0x4015 => {
                    // Inside the CPU: the byte doesn't go over the bus, which keeps the one before.
                    self.probe.rare(&self.state, Rare::ReadAudio);
                    self.tick_deadline = 0;
                    self.irq_quiet = false;
                    let now = self.cpu.cycle;
                    let get = self.is_get(now);
                    return self.apu.read_status(now, get) | (self.open_bus & 0x20);
                }
                0x4016 | 0x4017 => self.input_read(usize::from(addr & 1)),
                _ => self.open_bus,
            }
        };
        self.open_bus
    }

    /// A read of `$2000-$2007`, after catching the PPU up to it.
    #[inline(never)]
    pub(crate) fn ppu_register_read(&mut self, addr: u16) -> u8 {
        self.ppu_sync();
        match addr {
            0x2002 => self.read_status(),
            0x2004 => {
                self.probe.rare(&self.state, Rare::ReadSprites);
                self.ppu.read_oamdata()
            }
            0x2007 => {
                self.probe.rare(&self.state, Rare::ReadVideo);
                self.read_data()
            }
            _ => self.ppu.open_bus_now(),
        }
    }

    /// Bits 5 and 6 of `$2002`, sprite overflow and sprite 0 hit, for a read in the current cycle.
    ///
    /// The PPU freezes bit 7 as the read begins, but not these: the CPU gets them as they are when it takes the byte
    /// (<https://www.nesdev.org/wiki/PPU_registers#PPUSTATUS>). By then two more dots have begun. A clear comes as its dot begins, and a hit in
    /// the middle of one, so that of the second dot is too late. AccuracyCoin's "$2002 flag timing" finds both edges.
    fn sprite_bits_as_the_cycle_ends(&mut self) -> u8 {
        if (ppu::scanline::VBLANK_NTSC..ppu::scanline::PRERENDER_NTSC - 1).contains(&self.ppu.scanline) {
            return self.ppu.peek_status() & 0x60; // they don't change in VBlank
        }
        // Two dots ahead and back again.
        let (ppu, render, color_bits_applied) = (self.state.ppu, self.render, self.color_bits_applied);
        self.render = false;
        let [one, two] = [(); 2].map(|()| {
            self.ppu_clock();
            self.ppu.peek_status()
        });
        (self.state.ppu, self.render, self.color_bits_applied) = (ppu, render, color_bits_applied);
        one & two & 0x60
    }

    /// A read of `$2002`, which can keep this frame's VBlank flag or NMI from coming.
    fn read_status(&mut self) -> u8 {
        let (coming, rising) = (self.ppu.prevent_vbl, self.ppu.nmi_pending);
        let sprites = self.sprite_bits_as_the_cycle_ends();
        let status = self.ppu.read_status() & 0x9F | sprites;
        if P::ACTIVE {
            if self.ppu.prevent_vbl && !coming {
                self.probe.rare(&self.state, Rare::LostVblank);
            }
            if rising && !self.cpu.irq_flags.contains(crate::cpu::IrqFlags::PREV_NMI_PENDING) {
                self.probe.rare(&self.state, Rare::LostNmi);
            }
        }
        self.probe.status(status)
    }

    /// Route a read to whichever component owns `addr`, with no side effects at all.
    #[must_use]
    pub(crate) fn cpu_bus_peek(&self, addr: u16) -> u8 {
        let addr = match addr {
            0x0800..=0x1FFF => addr & 0x07FF,
            0x2008..=0x3FFF => addr & 0x2007,
            _ => addr,
        };
        match addr {
            0x0000..=0x07FF => self.wram[usize::from(addr)],
            0x4020..=0xFFFF => self.cart_peek(addr),
            0x2002 => self.ppu.peek_status(),
            0x2004 => self.ppu.peek_oamdata(),
            0x2007 => self.peek_data(),
            0x4015 => self.apu.peek_status() | (self.open_bus & 0x20),
            0x4016 | 0x4017 => self.input_peek(usize::from(addr & 1)),
            0x2000 | 0x2001 | 0x2003 | 0x2005 | 0x2006 => self.ppu.open_bus_now(),
            _ => self.open_bus,
        }
    }

    /// Route a write to whichever component owns `addr`, without moving the console.
    ///
    /// [`Bus::write`] is the cycle-spending form.
    #[inline(always)]
    pub(crate) fn cpu_bus_write(&mut self, addr: u16, val: u8) {
        self.open_bus = val;
        if addr < 0x2000 {
            self.probe.ram_write(&self.state, addr & 0x07FF, val);
            self.wram[usize::from(addr & 0x07FF)] = val;
        } else if addr >= 0x4020 {
            self.cart_write(addr, val);
        } else if addr < 0x4000 {
            self.ppu_register_write(addr & 0x2007, val);
        } else {
            match addr {
                0x4000..=0x4013 | 0x4015 | 0x4017 => {
                    self.tick_deadline = 0;
                    self.irq_quiet = false;
                    let now = self.cpu.cycle;
                    let get = self.is_get(now);
                    self.apu.write(addr, val, now, get);
                }
                0x4014 => {
                    self.dma.sprites = Some(val);
                    self.dma.halt = true;
                }
                0x4016 => {
                    let now = self.cpu.cycle;
                    let get = self.is_get(now);
                    let pads = self.pads;
                    self.input.write(val, now, get, pads);
                }
                _ => (),
            }
        }
    }

    /// A write to `$2000-$2007`, after catching the PPU up to it.
    #[inline(never)]
    pub(crate) fn ppu_register_write(&mut self, addr: u16, val: u8) {
        self.ppu_sync();
        match addr {
            0x2000 => self.write_ctrl(val),
            0x2001 => self.write_mask(val),
            0x2002 => self.ppu.write_open_bus(val),
            0x2003 => self.ppu.write_oamaddr(val),
            0x2004 => {
                self.sprite_range.valid = false;
                self.ppu.write_oamdata(val);
            }
            0x2005 => self.ppu.write_scroll(val),
            0x2006 => self.ppu.write_addr(val),
            _ => self.write_data(val),
        }
    }
}

impl Bus<Fast> {
    /// A console whose program is all zeroes.
    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self::new(Arc::new([0; crate::board::PRG_SIZE]), Fast)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::input::JoypadBtn;

    /// Looking two dots ahead for `$2002` leaves nothing behind: not in the state, nor in the picture, wherever in a frame it is done.
    #[test]
    fn a_look_at_the_sprite_bits_leaves_no_trace() {
        for mask in [0x1E, 0x18, 0x00] {
            let mut bus = Bus::empty();
            bus.reset(ResetKind::Hard, PowerOn::default());
            bus.render = true;
            let mut byte = 1u32;
            let mut random = || {
                byte = byte.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (byte >> 16) as u8
            };
            (0..0x3F20).for_each(|addr| bus.ppu_bus_write(addr, random()));
            bus.ppu.oamdata.iter_mut().for_each(|sprite| *sprite = random());
            bus.ppu_register_write(0x2001, mask);
            let mut other = Bus::empty();
            (other.state, other.render) = (bus.state, true);
            other.color_bits_applied = bus.color_bits_applied;
            let (mut hits, mut frames) = (0, 0);
            // Two short frames and one long one, or the other way round.
            while frames < 3 {
                hits += u32::from(bus.sprite_bits_as_the_cycle_ends() & 0x40 != 0);
                bus.ppu_clock();
                other.ppu_clock();
                let (line, dot) = (bus.ppu.scanline, bus.ppu.cycle);
                frames += u32::from((line, dot) == (0, 0));
                if dot == 340 || matches!(line, 0 | 1 | 100 | 239..=241 | 260 | 261) {
                    assert_eq!(bus.state.digests(), other.state.digests(), "line {line}, dot {dot}, mask {mask:02X}");
                    assert_eq!(bus.color_bits_applied, other.color_bits_applied);
                }
                if dot == 340 {
                    assert!(bus.frame == other.frame, "the picture, line {line}, mask {mask:02X}");
                }
            }
            assert_eq!(hits > 0, mask != 0, "sprite 0 hits if anything is drawn");
        }
    }

    #[test]
    fn chr_ram() {
        let mut bus = Bus::empty();
        bus.cpu.cycle = 1;
        bus.chr.fill(0x66);

        bus.cpu_bus_write(0x2006, 0x00);
        bus.cpu_bus_write(0x2006, 0x00);
        bus.cpu_bus_read(0x2007);
        assert_eq!(bus.cpu_bus_read(0x2007), 0x66, "chr_ram start");
        bus.cpu_bus_write(0x2006, 0x1F);
        bus.cpu_bus_write(0x2006, 0xFF);
        bus.cpu_bus_read(0x2007);
        assert_eq!(bus.cpu_bus_read(0x2007), 0x66, "chr_ram end");

        // Writes allowed
        bus.cpu_bus_write(0x2006, 0x10);
        bus.cpu_bus_write(0x2006, 0x00);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.cpu_bus_write(0x2007, 0x77);

        bus.cpu_bus_write(0x2006, 0x10);
        bus.cpu_bus_write(0x2006, 0x00);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.cpu_bus_read(0x2007);
        assert_eq!(bus.cpu_bus_read(0x2007), 0x77, "chr_ram write");
    }

    #[test]
    fn read_write_ram() {
        let mut bus = Bus::empty();

        bus.cpu_bus_write(0x0001, 0x66);
        assert_eq!(bus.cpu_bus_peek(0x0001), 0x66, "peek ram");
        assert_eq!(bus.cpu_bus_read(0x0001), 0x66, "read ram");
        assert_eq!(bus.cpu_bus_read(0x0801), 0x66, "peek mirror 1");
        assert_eq!(bus.cpu_bus_read(0x0801), 0x66, "read mirror 1");
        assert_eq!(bus.cpu_bus_read(0x1001), 0x66, "peek mirror 2");
        assert_eq!(bus.cpu_bus_read(0x1001), 0x66, "read mirror 2");
        assert_eq!(bus.cpu_bus_read(0x1801), 0x66, "peek mirror 3");
        assert_eq!(bus.cpu_bus_read(0x1801), 0x66, "read mirror 3");

        bus.cpu_bus_write(0x0802, 0x77);
        assert_eq!(bus.cpu_bus_read(0x0002), 0x77, "write mirror 1");
        bus.cpu_bus_write(0x1002, 0x88);
        assert_eq!(bus.cpu_bus_read(0x0002), 0x88, "write mirror 2");
        bus.cpu_bus_write(0x1802, 0x99);
        assert_eq!(bus.cpu_bus_read(0x0002), 0x99, "write mirror 3");
    }

    /// $2000-$2007 repeat every 8 bytes up to $3FFF, so the mirror mask is what decides which
    /// register a write lands on. Reads of the write-only registers return the PPU's open bus
    /// rather than anything latched.
    #[test]
    fn read_write_ppu() {
        let mut bus = Bus::empty();
        bus.cpu.cycle = 1;

        bus.cpu_bus_write(0x2000, 0x80);
        assert!(bus.ppu.ctrl_nmi_enabled, "$2000 PPUCTRL");
        bus.cpu_bus_write(0x3FF8, 0x00);
        assert!(!bus.ppu.ctrl_nmi_enabled, "$3FF8 mirrors $2000");

        bus.cpu_bus_write(0x2001, 0x1E);
        assert_eq!(bus.ppu.mask_bits.bits(), 0x1E, "$2001 PPUMASK");
        bus.cpu_bus_write(0x3FF9, 0x00);
        assert_eq!(bus.ppu.mask_bits.bits(), 0x00, "$3FF9 mirrors $2001");
        bus.cpu_bus_write(0x2003, 0x42);
        assert_eq!(bus.ppu.oamaddr, 0x42, "$2003 OAMADDR");

        // OAMDATA round-trips through $2004, and the address post-increments on write.
        bus.cpu_bus_write(0x2003, 0x10);
        bus.cpu_bus_write(0x2004, 0x99);
        assert_eq!(bus.ppu.oamaddr, 0x11, "OAMADDR increments on write");
        bus.cpu_bus_write(0x2003, 0x10);
        assert_eq!(bus.cpu_bus_read(0x2004), 0x99, "$2004 OAMDATA");

        // The write-only registers read back the PPU's open bus, not their contents.
        bus.ppu.open_bus = 0xA5;
        for addr in [0x2000, 0x2001, 0x2003, 0x2005, 0x2006] {
            assert_eq!(bus.cpu_bus_read(addr), 0xA5, "${addr:04X} is write-only");
        }

        // $2002 clears the vblank flag as a side effect, so a second read differs - and `peek`
        // must not do it.
        bus.ppu.set_in_vblank(true);
        assert_ne!(bus.cpu_bus_peek(0x2002) & 0x80, 0, "peek sees vblank");
        assert_ne!(bus.cpu_bus_peek(0x2002) & 0x80, 0, "and leaves it set");
        assert_ne!(bus.cpu_bus_read(0x2002) & 0x80, 0, "read sees vblank");
        assert_eq!(bus.cpu_bus_read(0x2002) & 0x80, 0, "and clears it");
    }

    /// $4015 is the APU status register both ways, but $4017 is not symmetric: writing it sets the
    /// APU frame counter while reading it returns controller two. Getting that backwards is silent.
    #[test]
    fn read_write_apu() {
        let mut bus = Bus::empty();

        // $4015 write enables length counters; reading it reports which are non-zero.
        bus.cpu_bus_write(0x4015, 0x0F);
        assert!(bus.apu.pulse1.enabled, "pulse1 enabled");
        assert!(bus.apu.pulse2.enabled, "pulse2 enabled");
        assert!(bus.apu.triangle.enabled, "triangle enabled");
        assert!(bus.apu.noise.enabled, "noise enabled");
        bus.cpu_bus_write(0x4015, 0x00);
        assert!(!bus.apu.pulse1.enabled, "pulse1 disabled");

        // $4017 write is the frame counter; bit 6 inhibits the frame IRQ.
        bus.cpu_bus_write(0x4017, 0x40);
        assert!(
            bus.apu.frame_counter.inhibit_irq,
            "$4017 bit 6 inhibits the frame IRQ"
        );

        // $4017 read is controller two, not the frame counter.
        bus.pads[1] = JoypadBtn::A.bit();
        for level in [0x01, 0x00] {
            bus.cpu_bus_write(0x4016, level);
            bus.cpu.cycle += 4;
        }
        assert_eq!(
            bus.cpu_bus_read(0x4017) & 0x01,
            0x01,
            "$4017 reads controller two"
        );
    }

    /// Each channel's length load and halt flag reach its own counter only.
    #[test]
    fn write_apu_lengths() {
        let mut bus = Bus::empty();
        bus.cpu_bus_write(0x4015, 0x0F);

        // Halt flags: D5 for pulse/noise, D7 for the triangle.
        bus.cpu_bus_write(0x4000, 0x20);
        bus.cpu_bus_write(0x4008, 0x80);
        bus.cpu_bus_write(0x400C, 0x20);
        assert!(bus.apu.pulse1.new_halt, "$4000 D5");
        assert!(!bus.apu.pulse2.new_halt, "pulse2 untouched");
        assert!(bus.apu.triangle.new_halt, "$4008 D7");
        assert!(bus.apu.noise.new_halt, "$400C D5");

        // Length loads latch a reload value; the next APU clock applies it.
        bus.cpu_bus_write(0x4003, 0x08);
        assert_eq!(bus.apu.pulse1.reload, 254, "$4003 length");
        assert_eq!(bus.apu.pulse2.reload, 0, "pulse2 untouched");
        bus.cpu_bus_write(0x4007, 0x10);
        bus.cpu_bus_write(0x400B, 0x18);
        bus.cpu_bus_write(0x400F, 0x20);
        assert_eq!(bus.apu.noise.reload, 40, "$400F length");
        bus.start_cycle();
        assert_eq!(bus.apu.peek_status() & 0x0F, 0x0F, "all four counting");

        // A disabled channel ignores the write.
        bus.cpu_bus_write(0x4015, 0x00);
        bus.cpu_bus_write(0x400F, 0x10);
        assert_eq!(bus.apu.noise.reload, 0, "a disabled channel ignores the write");

        // $4009 and $400D are not registers.
        bus.cpu_bus_write(0x4015, 0x0F);
        bus.cpu_bus_write(0x4009, 0xFF);
        bus.cpu_bus_write(0x400D, 0xFF);
        assert_eq!(bus.apu.triangle.reload, 0, "$4009 is unmapped");
        assert_eq!(bus.apu.noise.reload, 0, "$400D is unmapped");
    }

    /// $4013 sets the DMC sample length, stored scaled; $4015 bit 4 reports it once enabled.
    #[test]
    fn write_dmc() {
        let mut bus = Bus::empty();

        bus.cpu_bus_write(0x4013, 0x02);
        assert_eq!(bus.apu.dmc.sample_length, 0x21, "$4013 is n*16 + 1");
        assert_eq!(bus.apu.peek_status() & 0x10, 0, "not playing");
        bus.cpu_bus_write(0x4015, 0x10);
        assert_eq!(bus.apu.dmc.bytes_remaining, 0x21, "enabled");
        assert_eq!(bus.apu.peek_status() & 0x10, 0x10, "$4015 bit 4");
        bus.cpu_bus_write(0x4015, 0x00);
        assert_eq!(bus.apu.peek_status() & 0x10, 0, "disabled");
    }

    /// $4016 writes strobe both controllers; $4016 and $4017 read them back one bit at a time.
    #[test]
    fn read_write_input() {
        let mut bus = Bus::empty();

        bus.pads[0] = JoypadBtn::A.bit() | JoypadBtn::Right.bit();

        // Strobe high then low latches the button state and rewinds to bit 0.
        let strobe = |bus: &mut Bus| {
            for level in [0x01, 0x00] {
                bus.cpu.cycle += 4;
                bus.cpu_bus_write(0x4016, level);
            }
            bus.cpu.cycle += 4;
        };
        strobe(&mut bus);

        // A, B, Select, Start, Up, Down, Left, Right - so bit 0 is A and bit 7 is Right.
        let mut read = |_| {
            bus.cpu.cycle += 4;
            bus.cpu_bus_read(0x4016) & 0x01
        };
        let bits: Vec<u8> = (0..8).map(&mut read).collect();
        assert_eq!(bits, [1, 0, 0, 0, 0, 0, 0, 1], "controller one shifts out");

        // Re-strobing rewinds it.
        strobe(&mut bus);
        assert_eq!(
            bus.cpu_bus_read(0x4016) & 0x01,
            0x01,
            "back to the A button"
        );

        // Controller two is a separate shift register on $4017.
        assert_eq!(
            bus.cpu_bus_read(0x4017) & 0x01,
            0x00,
            "controller two is idle"
        );
    }

    /// In each phase, the PPU's place, the first get cycle and the sample timer's first tick, in cycles counted from 1. `ckrun`
    /// counts from 0 or, if the first cycle is a get cycle, from 1, and has that tick in its cycle 1023.
    #[test]
    fn how_each_phase_begins() {
        for (dots, first_get) in [(0, false), (1, false), (2, false), (0, true), (1, true), (2, true)] {
            let power_on = PowerOn::phase(dots, first_get);
            assert_eq!(power_on.validate(), Ok(()));
            let mut bus = Bus::empty();
            bus.reset(ResetKind::Hard, power_on);
            // The reset takes seven cycles, and the PPU is two of their three dots into the last.
            assert_eq!((bus.cpu.cycle, bus.ppu.scanline, bus.ppu.cycle), (7, 0, 4 + dots + 7 * 3 - 1));
            assert_eq!([1, 2, 3].map(|cycle| bus.is_get(cycle)), [first_get, !first_get, first_get]);
            let tick = 1023 + u64::from(!first_get);
            bus.apu.dmc.clock_to(tick - 1);
            assert_eq!((bus.apu.dmc.last_tick, bus.apu.dmc.bits_remaining), (0, 8));
            bus.apu.dmc.clock_to(tick);
            assert_eq!((bus.apu.dmc.last_tick, bus.apu.dmc.bits_remaining), (tick, 7));
            assert!(bus.is_get(tick));
        }
    }

    #[test]
    fn an_impossible_power_on_is_refused() {
        let good = PowerOn::default();
        for bad in [
            PowerOn { ppu_lead: 1, ..good },
            PowerOn { ppu_lead: 343, ..good },
            PowerOn { first_get: true, ..good },
            PowerOn { first_dmc_tick: 1023, ..good },
            PowerOn { first_dmc_tick: 0, ..good },
            PowerOn { first_dmc_tick: 1 << 40, ..good },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

    /// A hard reset re-fills WRAM with the power-on $00; a soft reset leaves it alone.
    #[test]
    fn reset() {
        let mut bus = Bus::empty();
        bus.cpu.cycle = 1;

        bus.cpu_bus_write(0x0001, 0x66);
        bus.cpu_bus_write(0x2000, 0x80);

        bus.reset(ResetKind::Soft, PowerOn::default());
        assert_eq!(
            bus.cpu_bus_peek(0x0001),
            0x66,
            "a soft reset preserves WRAM"
        );

        bus.reset(ResetKind::Hard, PowerOn::default());
        assert_eq!(bus.cpu_bus_peek(0x0001), 0x00, "a hard reset refills WRAM");
    }
}
