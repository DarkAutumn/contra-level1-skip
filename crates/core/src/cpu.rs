//! 6502 Central Processing Unit (CPU) implementation.
//!
//! <https://wiki.nesdev.org/w/index.php/CPU>
//!
//! [`Cpu`] is the register file and cycle counters - the state a 6502 keeps. Everything it *does*
//! is an inherent method on [`Bus`], since a memory access moves the whole console: reading a byte
//! clocks the PPU, the APU and the board on the way past. Those `impl Bus` blocks are here and in
//! [`instr`].
//!
//! # Stability
//!
//! [`Cpu`]'s fields are the emulation's internal wiring - registers and cycle counters. They are
//! public so that tools can digest them, but they track the implementation, not a stable
//! interface; the stable entry point is [`Console`](crate::Console).

use crate::{
    board::Idle,
    bus::Bus,
    common::ResetKind,
    cpu::instr::AddrMode,
    hunt::Place,
    probe::Probe,
};
use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use std::fmt::{self};

pub mod instr;

/// The CPU at an instruction boundary, before the opcode fetch: what a trace hook is handed.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct TraceRow {
    /// Where the instruction is.
    pub place: Place,
    /// Its opcode.
    pub opcode: u8,
    /// Accumulator.
    pub a: u8,
    /// X index.
    pub x: u8,
    /// Y index.
    pub y: u8,
    /// Status flags.
    pub p: u8,
    /// Stack pointer.
    pub sp: u8,
    /// CPU cycles since power-on.
    pub cycle: u64,
    /// PPU scanline.
    pub scanline: u16,
    /// PPU dot within the scanline.
    pub dot: u16,
}

/// A per-instruction callback (see [`Hunt::trace`](crate::Hunt::trace)).
pub type TraceHook = Box<dyn FnMut(&TraceRow) + Send>;

bitflags! {
    /// Interrupt state, kept as one byte because it is tested on every cycle.
    ///
    /// The `PREV_` flags are the previous cycle's values, which is what makes an interrupt take
    /// effect one instruction late the way the hardware does.
    #[derive(Default, Serialize, Deserialize, Debug, Copy, Clone)]
    #[must_use]
    pub struct IrqFlags: u8 {
        /// NMI line asserted.
        const NMI = 1 << 0;
        /// NMI line as of the previous cycle.
        const PREV_NMI = 1 << 1;
        /// NMI was pending as of the previous cycle.
        const PREV_NMI_PENDING = 1 << 2;
        /// An IRQ will be serviced after the current instruction.
        const RUN_IRQ = 1 << 3;
        /// `RUN_IRQ` as of the previous cycle.
        const PREV_RUN_IRQ = 1 << 4;
        /// What was seen before the last cycle of an instruction: an interrupt comes next.
        const TAKEN = Self::PREV_NMI.bits() | Self::PREV_RUN_IRQ.bits();
    }
}

// Status Registers
// https://wiki.nesdev.org/w/index.php/Status_flags
// 7654 3210
// NVUB DIZC
// |||| ||||
// |||| |||+- Carry
// |||| ||+-- Zero
// |||| |+--- Interrupt Disable
// |||| +---- Decimal Mode - Not used in the NES but still has to function
// |||+------ Break - 1 when pushed to stack from PHP/BRK, 0 from IRQ/NMI
// ||+------- Unused - always set to 1 when pushed to stack
// |+-------- Overflow
// +--------- Negative
bitflags! {
    /// CPU Status Registers.
    #[derive(Default, Serialize, Deserialize, Debug, Copy, Clone, PartialEq, Eq)]
    #[must_use]
    pub struct Status: u8 {
        /// Carry.
        const C = 1;
        /// Zero.
        const Z = 1 << 1;
        /// Disable interrupt.
        const I = 1 << 2;
        /// Decimal mode; unused by the NES, but the flag itself still works.
        const D = 1 << 3;
        /// Break: set when pushed by PHP/BRK, clear when pushed by IRQ/NMI.
        const B = 1 << 4;
        /// Unused; always set when pushed to the stack.
        const U = 1 << 5;
        /// Overflow.
        const V = 1 << 6;
        /// Negative.
        const N = 1 << 7;
    }
}
/// The Central Processing Unit status and registers
#[derive(Default, Copy, Clone, Serialize, Deserialize)]
#[must_use]
#[repr(C)]
pub struct Cpu {
    /// CPU cycles begun since power-on or reset. Everything else is timed by it: the PPU runs three
    /// dots in each.
    pub cycle: u64,
    /// Program counter.
    pub pc: u16,
    /// Stack pointer; the stack itself is at $0100-$01FF.
    pub sp: u8,
    /// Accumulator.
    pub acc: u8,
    /// X index register.
    pub x: u8,
    /// Y index register.
    pub y: u8,
    /// Status register.
    pub status: Status,
    /// Interrupt state.
    pub irq_flags: IrqFlags,
}

impl Cpu {
    /// NMI vector Address.
    pub const NMI_VECTOR: u16 = 0xFFFA;
    /// IRQ vector address
    pub const IRQ_VECTOR: u16 = 0xFFFE;
    /// Reset vector address.
    pub const RESET_VECTOR: u16 = 0xFFFC;
    /// Power on status register values.
    pub const POWER_ON_STATUS: Status = Status::U.union(Status::I);
    /// Power on stack pointer value.
    pub const POWER_ON_SP: u8 = 0xFD;
    /// Stack Pointer base address.
    pub const SP_BASE: u16 = 0x0100;

    /// `JMP` absolute opcode.
    pub const JMP_ABS: u8 = 0x4C;
    /// `RTI` opcode.
    pub const RTI: u8 = 0x40;

    /// Whether `opcode` is one of the 151 that the 6502's maker lists.
    #[must_use]
    pub const fn is_official(opcode: u8) -> bool {
        match opcode & 0x1F {
            // The column of immediate operands, `JSR`, `BRK`, returns.
            0x00 => opcode != 0x80,
            0x02 => opcode == 0xA2,
            0x04 => !matches!(opcode, 0x04 | 0x44 | 0x64),
            0x09 => opcode != 0x89,
            0x0C => opcode != 0x0C,
            0x12 => false,
            0x14 => matches!(opcode, 0x94 | 0xB4),
            0x1A => matches!(opcode, 0x9A | 0xBA),
            0x1C => opcode == 0xBC,
            0x1E => opcode != 0x9E,
            low => low & 3 != 3,
        }
    }

    /// Create a new CPU.
    pub fn new() -> Self {
        Self {
            cycle: 0,
            pc: 0x0000,
            sp: 0x00,
            acc: 0x00,
            x: 0x00,
            y: 0x00,
            status: Self::POWER_ON_STATUS,
            irq_flags: IrqFlags::default(),
        }
    }

    /// Resets the registers.
    ///
    /// Updates the SP and Status values to defined constants. [`Bus::reset`] is what resets the
    /// rest of the console, fetches the reset vector into PC, and runs the seven cycles the reset
    /// itself takes.
    pub fn reset(&mut self, kind: ResetKind) {
        match kind {
            ResetKind::Soft => {
                self.status.set(Status::I, true);
                // Reset pushes to the stack similar to IRQ, but since the read bit is set, nothing is
                // written except the SP being decremented
                self.sp = self.sp.wrapping_sub(0x03);
            }
            ResetKind::Hard => {
                self.acc = 0x00;
                self.x = 0x00;
                self.y = 0x00;
                self.status = Self::POWER_ON_STATUS;
                self.sp = Self::POWER_ON_SP;
            }
        }

        self.cycle = 0;
        self.irq_flags = IrqFlags::default();
    }

    // Interrupt flag functions

    /// Clear [`IrqFlags`] flags for the given bits.
    #[inline(always)]
    pub(crate) const fn clear_irq_flags(&mut self, flags: IrqFlags) {
        self.irq_flags = self.irq_flags.difference(flags);
    }

    /// Returns `true` if the [`IrqFlags`] register is set.
    #[inline(always)]
    pub(crate) const fn irq_flags(&self, flags: IrqFlags) -> bool {
        self.irq_flags.intersection(flags).bits() == flags.bits()
    }

    // Status Register functions

    /// Set [`Status`] flags for the given bits.
    #[inline(always)]
    pub(crate) const fn set_status(&mut self, status: Status) {
        self.status = status.difference(Status::U).difference(Status::B);
    }

    /// Returns the [`Status`] register as a byte.
    #[inline(always)]
    pub(crate) const fn status_bit(&self, reg: Status) -> u8 {
        self.status.intersection(reg).bits()
    }

    /// Set accumulator and update [`Status`] flags based on value.
    #[inline(always)]
    pub(crate) fn set_acc(&mut self, val: u8) {
        self.set_zn_status(val);
        self.acc = val;
    }

    /// Set x and update [`Status`] flags based on value.
    #[inline(always)]
    pub(crate) fn set_x(&mut self, val: u8) {
        self.set_zn_status(val);
        self.x = val;
    }

    /// Set y and update [`Status`] flags based on value.
    #[inline(always)]
    pub(crate) fn set_y(&mut self, val: u8) {
        self.set_zn_status(val);
        self.y = val;
    }

    /// Set stack pointer.
    #[inline(always)]
    pub(crate) const fn set_sp(&mut self, val: u8) {
        self.sp = val;
    }

    /// Set both [`Status::Z`] and [`Status::N`] flags based on value.
    #[inline(always)]
    pub(crate) fn set_zn_status(&mut self, val: u8) {
        self.status.set(Status::Z, val == 0x00);
        self.status.set(Status::N, val & 0x80 > 0);
    }

    // Utilities

    /// Returns whether two addresses are on different memory pages.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn pages_differ(addr1: u16, addr2: u16) -> bool {
        (addr1 & 0xFF00) != (addr2 & 0xFF00)
    }
}

/// What `passes` (at least one) of the loop `LDA f; ADC r; STA r` make of `v`, which is `r` plus the carry.
///
/// A pass makes `v + f` of it, less 255 if that is above 255: 256 goes into the carry and comes back as 1. So `v - 1` counts
/// modulo 255, but for the two values that a pass leaves alone.
const fn stirred(v: u64, f: u64, passes: u64) -> u64 {
    if (v == 0 && f == 0) || (v == 256 && f == 255) { v } else { (v + 254 + passes % 255 * f) % 255 + 1 }
}

/// The CPU's view of the console: every access below moves the whole machine, so it takes the
/// [`Bus`] rather than the [`Cpu`].
impl<P: Probe> Bus<P> {
    /// Process an interrupted request.
    ///
    /// <https://wiki.nesdev.org/w/index.php/IRQ>
    ///  #  address R/W description
    /// --- ------- --- -----------------------------------------------
    ///  1    PC     R  fetch PCH
    ///  2    PC     R  fetch PCL
    ///  3  $0100,S  W  push PCH to stack, decrement S
    ///  4  $0100,S  W  push PCL to stack, decrement S
    ///  5  $0100,S  W  push P to stack, decrement S
    ///  6    PC     R  fetch low byte of interrupt vector
    ///  7    PC     R  fetch high byte of interrupt vector
    #[cold]
    #[inline(never)]
    pub fn irq(&mut self) {
        self.probe.interrupt(&self.state);
        self.read(self.cpu.pc); // Dummy read
        self.read(self.cpu.pc); // Dummy read
        self.push_word(self.cpu.pc);

        // Pushing status to the stack has to happen after checking NMI since it can hijack the BRK
        // IRQ when it occurs between cycles 4 and 5.
        // https://www.nesdev.org/wiki/CPU_interrupts#Interrupt_hijacking
        //
        // Set U and !B during push
        let status = ((self.cpu.status | Status::U) & !Status::B).bits();
        let nmi = self.cpu.irq_flags(IrqFlags::NMI);
        self.push_byte(status);
        self.cpu.status.set(Status::I, true);

        if nmi {
            self.cpu.clear_irq_flags(IrqFlags::NMI);
            self.cpu.pc = self.read_word(Cpu::NMI_VECTOR);
        } else {
            self.cpu.pc = self.read_word(Cpu::IRQ_VECTOR);
        }
    }

    /// Handle CPU interrupt requests, if any are pending.
    ///
    /// <https://www.nesdev.org/wiki/CPU_interrupts>
    ///
    /// - `PREV_NMI` takes `NMI`: the internal signal goes high during φ1 of the cycle that follows
    ///   the one where the edge is detected, and stays high until the NMI has been handled.
    /// - The edge detector polls the NMI line during φ2 of each cycle (hence here in `end_cycle`)
    ///   and raises `NMI` when it goes from low on the previous cycle to high on this one.
    /// - The IRQ status at the end of the second-to-last cycle is what matters, so `PREV_RUN_IRQ`
    ///   keeps the previous `RUN_IRQ`.
    ///
    /// Done on the flag byte's bits directly: it runs on every CPU cycle.
    #[inline(always)]
    fn handle_interrupts(&mut self) {
        let nmi_pending = u8::from(self.ppu.nmi_pending);
        let run_irq = u8::from(self.apu.irq_pending() & !self.cpu.status.intersects(Status::I));
        let f = self.cpu.irq_flags.bits();
        let nmi = f & IrqFlags::NMI.bits();
        let prev_nmi_pending = (f >> 2) & 1;
        let nmi_edge = !prev_nmi_pending & nmi_pending;
        if P::ACTIVE && nmi_edge != 0 {
            self.probe.nmi_edge(&self.state);
        }
        let f = nmi
            | nmi_edge
            | (nmi << 1)
            | (nmi_pending << 2)
            | (run_irq << 3)
            | ((f & IrqFlags::RUN_IRQ.bits()) << 1);
        self.cpu.irq_flags = IrqFlags::from_bits_retain(f);
    }

    /// Start a CPU cycle.
    ///
    /// The PPU is not clocked here: it runs behind and is caught up by [`Bus::ppu_sync`] when
    /// something can observe it. That lands it on exactly the dots per-cycle clocking would have.
    #[inline(always)]
    pub(crate) fn start_cycle(&mut self) {
        self.cpu.cycle += 1;
        self.cpu_clock();
    }

    /// End a CPU cycle.
    ///
    /// The NMI edge detector polls /NMI here, so the PPU is caught up first if a VBlank edge (one
    /// is also the frame boundary) may have come during the cycle.
    #[inline(always)]
    pub(crate) fn end_cycle(&mut self) {
        if self.cpu.cycle >= self.ppu_deadline || self.probe.plain() {
            self.ppu_due();
        }
        if !self.irq_quiet || self.probe.plain() {
            self.handle_interrupts();
        }
    }

    /// Whether [`Bus::handle_interrupts`] would leave everything as it is: no interrupt input
    /// high and no interrupt flag up.
    #[inline(always)]
    fn interrupts_quiet(&self) -> bool {
        !self.apu.irq_pending()
            && !self.ppu.nmi_pending
            && self.cpu.irq_flags.is_empty()
    }

    /// Catches the PPU up to the CPU's register access in the current cycle.
    ///
    /// Called before anything that observes or changes what the PPU does - a `$2000-$3FFF`
    /// access - so it sees and changes the same dots it would have clocked one CPU cycle at a time.
    /// The access comes after the first of the cycle's three dots.
    #[inline(always)]
    pub(crate) fn ppu_sync(&mut self) {
        self.ppu_sync_to(3 * self.cpu.cycle - 2);
    }

    /// Catches the PPU up to where the CPU looks for interrupts at the end of the current cycle:
    /// after two of its three dots.
    pub(crate) fn ppu_finish_cycle(&mut self) {
        self.ppu_sync_to(3 * self.cpu.cycle - 1);
    }

    #[inline(never)]
    fn ppu_sync_to(&mut self, dots: u64) {
        self.ppu_clock_to(dots);
        if self.ppu.nmi_pending {
            self.irq_quiet = false;
        }
        self.set_ppu_deadline();
    }

    /// The end of a cycle by which the PPU has to be caught up.
    #[inline(never)]
    fn ppu_due(&mut self) {
        self.ppu_finish_cycle();
        if self.ram_copy_due && self.ppu.dots_to_vblank() <= Self::RAM_COPY_DOTS {
            self.ram_copy_due = false;
            *self.frame_ram = *self.state.wram;
            self.set_ppu_deadline();
        }
        if self.cpu.cycle >= self.probe.next_change() {
            self.probe.change(&mut self.state);
            self.set_ppu_deadline();
        }
    }

    /// Sets [`Bus::ppu_deadline`]: the first cycle at whose end the PPU can have come to its next
    /// VBlank edge or to where RAM is copied, or at whose end the probe changes something.
    #[inline(always)]
    pub(crate) fn set_ppu_deadline(&mut self) {
        let mut dots = self.ppu.dots_to_event();
        if self.ram_copy_due && dots >= self.ppu.dots_to_vblank().saturating_sub(1) {
            dots = dots.saturating_sub(Self::RAM_COPY_DOTS);
        }
        self.ppu_deadline = ((self.ppu.dots + u64::from(dots)) / 3 + 1).min(self.probe.next_change());
    }

    // Stack Functions

    /// Push a byte to the stack.
    #[inline(always)]
    pub(crate) fn push_byte(&mut self, val: u8) {
        self.probe.push(&self.state);
        self.write(Cpu::SP_BASE | u16::from(self.cpu.sp), val);
        self.cpu.sp = self.cpu.sp.wrapping_sub(1);
    }

    /// Pull a byte from the stack.
    #[inline(always)]
    #[must_use]
    pub(crate) fn pop_byte(&mut self) -> u8 {
        self.cpu.sp = self.cpu.sp.wrapping_add(1);
        self.read(Cpu::SP_BASE | u16::from(self.cpu.sp))
    }

    /// The cycle in which the CPU reads the top of the stack while it moves the pointer.
    #[inline(always)]
    pub(crate) fn read_stack(&mut self) {
        self.read(Cpu::SP_BASE | u16::from(self.cpu.sp));
    }

    /// Push a word (two bytes) to the stack
    #[inline(always)]
    pub(crate) fn push_word(&mut self, val: u16) {
        let [lo, hi] = val.to_le_bytes();
        self.push_byte(hi);
        self.push_byte(lo);
    }

    /// Pull a word (two bytes) from the stack
    #[inline(always)]
    pub(crate) fn pop_word(&mut self) -> u16 {
        let lo = self.pop_byte();
        let hi = self.pop_byte();
        u16::from_le_bytes([lo, hi])
    }

    // Memory accesses

    /// Read a byte, spending a full CPU cycle - which clocks the PPU, the APU and the board.
    #[inline(always)]
    pub fn read(&mut self, addr: u16) -> u8 {
        if self.dma.halt {
            self.dma(addr);
        }

        self.start_cycle();
        let val = self.cpu_bus_read(addr);
        self.end_cycle();
        val
    }

    /// Read a byte without side effects, and without moving the console.
    #[inline(always)]
    #[must_use]
    pub fn peek(&self, addr: u16) -> u8 {
        self.cpu_bus_peek(addr)
    }

    /// Write a byte, spending a full CPU cycle - which clocks the PPU, the APU and the board.
    #[inline(always)]
    pub fn write(&mut self, addr: u16, val: u8) {
        self.start_cycle();
        self.cpu_bus_write(addr, val);
        self.end_cycle();
    }

    /// Fetch a byte and increments PC by 1.
    #[inline(always)]
    #[must_use]
    pub(crate) fn fetch_byte(&mut self) -> u8 {
        let val = self.read(self.cpu.pc);
        self.cpu.pc = self.cpu.pc.wrapping_add(1);
        val
    }

    /// Fetch opcode operand based on addressing mode (a constant in each [`Bus::exec`], so this folds away).
    #[inline(always)]
    #[must_use]
    fn fetch_operand(&mut self, mode: AddrMode) -> u16 {
        match mode {
            AddrMode::ACC | AddrMode::IMP => self.acc_imp(),
            AddrMode::IMM | AddrMode::REL | AddrMode::ZP0 => self.imm_rel_zp(),
            AddrMode::ZPX => self.zpx(),
            AddrMode::ZPY => self.zpy(),
            AddrMode::IND => self.ind(),
            AddrMode::IDX => self.idx(),
            AddrMode::IDY => self.idy(false),
            AddrMode::IDYW => self.idy(true),
            AddrMode::ABS => self.abs(),
            AddrMode::ABX => self.abx(false),
            AddrMode::ABXW => self.abx(true),
            AddrMode::ABY => self.aby(false),
            AddrMode::ABYW => self.aby(true),
            AddrMode::OTH => 0,
        }
    }

    /// Fetch a 16-bit word and increments PC by 2.
    #[inline(always)]
    #[must_use]
    pub(crate) fn fetch_word(&mut self) -> u16 {
        let lo = self.fetch_byte();
        let hi = self.fetch_byte();
        u16::from_le_bytes([lo, hi])
    }

    /// Read operand value.
    #[inline(always)]
    #[must_use]
    pub(crate) fn read_operand(&mut self) -> u8 {
        if matches!(
            self.addr_mode,
            AddrMode::ACC | AddrMode::IMP | AddrMode::IMM | AddrMode::REL
        ) {
            self.operand as u8
        } else {
            self.read(self.operand)
        }
    }

    /// Read a 16-bit word.
    #[inline(always)]
    #[must_use]
    pub fn read_word(&mut self, addr: u16) -> u16 {
        let lo = self.read(addr);
        let hi = self.read(addr.wrapping_add(1));
        u16::from_le_bytes([lo, hi])
    }

    /// Runs one frame: up to the first instruction boundary at which the CPU can have seen the next
    /// VBlank and knows whether an NMI follows.
    ///
    /// If one does, the frame ends before its seven cycles, and the flags that say so stay in the
    /// state. If the NMI's edge came too late for the instruction that saw it, the frame has one more
    /// instruction.
    pub fn clock_frame(&mut self) {
        self.probe.frame(&mut self.state);
        self.begin_run();
        // A frame begins after VBlank did, so there is time. But a state from a file may be about to begin one.
        self.ram_copy_due = !(1..=Self::RAM_COPY_DOTS).contains(&self.ppu.dots_to_vblank());
        if !self.ram_copy_due {
            *self.frame_ram = *self.state.wram;
        }
        self.set_ppu_deadline();
        let frame = self.ppu.frame_number();
        while !self.jammed {
            let opcode = self.step_instr();
            let flags = self.cpu.irq_flags;
            let undecided = flags.contains(IrqFlags::NMI) && !flags.contains(IrqFlags::PREV_NMI);
            if self.ppu.frame_number() != frame && !undecided {
                debug_assert!(!self.ram_copy_due);
                self.probe.frame_end(&mut self.state);
                break;
            }
            // Not before the test above: a frame without an NMI ends in the loop.
            if opcode == Cpu::JMP_ABS
                && self.irq_quiet
                && let Some(idle) = self.idle
                && self.cpu.pc == idle.pc
            {
                self.skip_idle_loop(idle);
            }
        }
        self.end_run();
    }

    /// Runs the CPU one instruction, leaving everything else caught up with it.
    #[cfg(test)]
    pub fn clock_instr(&mut self) {
        self.begin_run();
        self.step_instr();
        self.end_run();
    }

    /// Anything may have changed the state since the console last ran.
    pub(crate) fn begin_run(&mut self) {
        self.set_ppu_deadline();
        self.tick_deadline = 0;
        self.irq_quiet = false;
    }

    /// Brings what runs behind the CPU up to it, so that the state doesn't depend on how it was reached.
    pub(crate) fn end_run(&mut self) {
        let now = self.cpu.cycle;
        self.ppu_finish_cycle();
        self.apu.clock_to(now);
        self.apu.dmc.clock_to(now);
        // The buttons of this frame count for a strobe that ends with it.
        let pads = self.pads;
        self.input.settle(u64::MAX, pads);
    }

    /// Runs the CPU one instruction, and before it an interrupt that the last one saw. Returns the opcode.
    #[inline(always)]
    fn step_instr(&mut self) -> u8 {
        if self.cpu.irq_flags.intersects(IrqFlags::TAKEN) {
            self.irq();
        } else if self.probe.forces_nmi(&mut self.state) {
            self.irq_quiet = false;
            self.cpu.irq_flags.insert(IrqFlags::NMI | IrqFlags::PREV_NMI);
            self.irq();
        }
        if self.probe.looks_at_ppu() {
            self.ppu_finish_cycle();
        }
        self.probe.instruction(&self.state);
        let opcode = self.fetch_byte(); // Cycle 1
        self.probe.opcode(opcode);
        Self::EXEC[usize::from(opcode)](self);
        if !self.irq_quiet {
            self.irq_quiet = self.interrupts_quiet();
        }
        opcode
    }

    /// Runs most of what the game's idle loop does until something else happens, in one go.
    ///
    /// The game waits for its next NMI in `LDA f; ADC r; STA r; JMP back`, 12 cycles that read and write nothing but the two
    /// bytes. Nothing can happen while interrupts are quiet and neither the PPU nor the APU nor the probe has a deadline.
    /// Called right after a `JMP` to the loop, this adds the passes that end before the next one, but for the last two. Those run as
    /// ordinary instructions, and they leave everything as if all had.
    ///
    /// Two passes are left because [`stirred`] gives the sum of `r` and the carry, but not which part is which: the first of
    /// them splits it rightly, and the second sets A and the flags from the parts.
    #[inline(never)]
    fn skip_idle_loop(&mut self, Idle { pc, frame, stir }: Idle) {
        let until = self.ppu_deadline.min(self.tick_deadline);
        let passes = (until.saturating_sub(self.cpu.cycle + 1) / 12).saturating_sub(2);
        if passes == 0 || self.dma.halt || self.probe.plain() || !self.probe.skips(stir) {
            return;
        }
        let v = u64::from(self.wram[usize::from(stir)]) + u64::from(self.cpu.status.contains(Status::C));
        let v = stirred(v, u64::from(self.wram[usize::from(frame)]), passes);
        self.wram[usize::from(stir)] = v.min(255) as u8;
        self.cpu.status.set(Status::C, v == 256);
        self.cpu.cycle += 12 * passes;
        self.probe.skipped(&self.state, pc);
    }

    /// One instruction after its opcode fetch, specialised per opcode: the addressing mode and the operation
    /// are constants here, so the operand fetch is direct and the operation's call can be inlined, leaving
    /// [`Self::EXEC`]'s one indirect call per instruction.
    #[inline(always)]
    pub(crate) fn exec<const OP: u8>(&mut self) {
        let op = const { Self::OPS[OP as usize] };
        self.addr_mode = op.addr_mode();
        self.operand = self.fetch_operand(op.addr_mode());
        op.run(self);
    }
}

impl fmt::Debug for Cpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> std::result::Result<(), fmt::Error> {
        f.debug_struct("Cpu")
            .field("cycle", &self.cycle)
            .field("pc", &format_args!("${:04X}", self.pc))
            .field("sp", &format_args!("${:02X}", self.sp))
            .field("acc", &format_args!("${:02X}", self.acc))
            .field("x", &format_args!("${:02X}", self.x))
            .field("y", &format_args!("${:02X}", self.y))
            .field("status", &self.status)
            .field("interrupt_flags", &self.irq_flags)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Fast, Probe, cpu::instr::Instr::*};

    /// An instruction is as long as its addressing mode's operand says.
    #[test]
    fn every_opcodes_length_matches_what_executing_it_consumes() {
        use super::*;
        let mut bus = Bus::empty();

        for instr_ref in Cpu::INSTR_REF.iter() {
            // A jam never leaves the instruction, and a branch or jump moves PC by its own rules.
            if matches!(
                instr_ref.instr,
                HLT | JMP | JSR | RTS | RTI | BRK | BCC | BCS | BEQ | BMI | BNE | BPL | BVC | BVS
            ) {
                continue;
            }
            bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
            bus.cpu_bus_write(0x0000, instr_ref.opcode);
            bus.cpu.pc = 0x0000;
            let len = 1 + u16::from(instr_ref.addr_mode.operand_len());
            bus.clock_instr();
            let consumed = bus.cpu.pc;
            assert_eq!(
                len, consumed,
                "${:02X} {:?} #{:?} runs {consumed} bytes",
                instr_ref.opcode, instr_ref.instr, instr_ref.addr_mode
            );
        }
    }

    #[test]
    fn cycle_timing() {
        use super::*;
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        bus.clock_instr();

        assert_eq!(bus.cpu.cycle, 14, "cpu after power + one clock");

        for instr_ref in Cpu::INSTR_REF.iter() {
            let extra_cycle = match instr_ref.instr {
                BCC | BNE | BPL | BVC => 1,
                _ => 0,
            };
            // Ignore invalid opcodes
            if instr_ref.instr == HLT {
                continue;
            }
            bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
            bus.cpu_bus_write(0x0000, instr_ref.opcode);
            bus.clock_instr();
            let cpu_cyc = u64::from(7 + instr_ref.cycles + extra_cycle);
            assert_eq!(
                bus.cpu.cycle, cpu_cyc,
                "cpu ${:02X} {:?} #{:?}",
                instr_ref.opcode, instr_ref.instr, instr_ref.addr_mode
            );
        }
    }

    /// OAM DMA halts the CPU at the read after `STA $4014` for 513 cycles, 514 when it halts on
    /// a put (odd) cycle (nesdev "DMA").
    #[test]
    fn oam_dma_takes_513_or_514_cycles_from_the_next_read() {
        use super::*;
        let mut lens = Vec::new();
        // With and without a 3-cycle `LDA $00` first, so the halt lands on both cycle parities.
        for prefix in [&[][..], &[0xA5, 0x00][..]] {
            let mut bus = Bus::empty();
            bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
            let code: Vec<u8> = [prefix, &[0x8D, 0x14, 0x40, 0xEA][..]].concat();
            for (addr, &val) in (0x0010u16..).zip(&code) {
                bus.cpu_bus_write(addr, val);
            }
            bus.cpu.pc = 0x0010;
            bus.cpu.acc = 0x02;
            if !prefix.is_empty() {
                bus.clock_instr();
            }
            let before = bus.cpu.cycle;
            bus.clock_instr();
            assert_eq!(bus.cpu.cycle - before, 4, "the STA itself");
            let before = bus.cpu.cycle;
            bus.clock_instr();
            lens.push(bus.cpu.cycle - before - 2);
        }
        lens.sort_unstable();
        assert_eq!(lens, [513, 514]);
    }

    /// A playing DMC sample halts the CPU for each byte, 3 or 4 cycles between NOPs, once per
    /// eight timer periods once the first byte is shifting, and its last byte raises the DMC IRQ
    /// (nesdev "APU DMC", "DMA").
    #[test]
    fn dmc_fetches_halt_the_cpu_once_per_byte() {
        use super::*;
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        // NOPs from $0010, looping back with `JMP $0010` at $07FD.
        for addr in 0x0010u16..0x07FD {
            bus.cpu_bus_write(addr, 0xEA);
        }
        for (addr, val) in [(0x07FDu16, 0x4Cu8), (0x07FE, 0x10), (0x07FF, 0x00)] {
            bus.cpu_bus_write(addr, val);
        }
        bus.cpu.pc = 0x0010;
        // IRQ on, fastest rate (54 cycles); 17 bytes from $C000.
        for (addr, val) in [(0x4010u16, 0x8Fu8), (0x4012, 0x00), (0x4013, 0x01), (0x4015, 0x10)] {
            bus.cpu_bus_write(addr, val);
        }
        let mut fetches = Vec::new();
        for _ in 0..4000 {
            let base = if bus.cpu.pc == 0x07FD { 3 } else { 2 };
            let before = bus.cpu.cycle;
            bus.clock_instr();
            let stolen = bus.cpu.cycle - before - base;
            if stolen > 0 {
                assert!((3..=4).contains(&stolen), "a fetch stole {stolen} cycles");
                fetches.push(before);
            }
        }
        assert_eq!(fetches.len(), 17, "{fetches:?}");
        // The second fetch waits for the first byte to reach the shifter.
        for gap in fetches.windows(2).skip(1).map(|w| w[1] - w[0]) {
            assert!((8 * 54 - 4..=8 * 54 + 4).contains(&gap), "gap {gap} in {fetches:?}");
        }
        assert!(bus.apu.dmc.irq_pending && bus.apu.peek_status() & 0x80 != 0);
        assert_eq!(bus.apu.dmc.bytes_remaining, 0);
    }

    /// A bus with an empty cartridge and `program` at $0200, run to its end after `setup` has
    /// set registers and memory. No branches, so "PC past the end" is the end.
    fn run(program: &[u8], setup: impl FnOnce(&mut super::Bus)) -> super::Bus {
        use super::*;
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        for (addr, &val) in (0x0200u16..).zip(program) {
            bus.cpu_bus_write(addr, val);
        }
        bus.cpu.pc = 0x0200;
        setup(&mut bus);
        let end = 0x0200 + program.len() as u16;
        while bus.cpu.pc < end {
            bus.clock_instr();
        }
        bus
    }

    /// The NES 6502 has no BCD: ADC and SBC (and the unofficial SBC $EB) add in binary with the
    /// decimal flag set, and carry, overflow, zero and negative follow signed/unsigned overflow.
    #[test]
    fn adc_and_sbc_are_binary_with_carry_and_overflow() {
        use super::*;
        let nzcv = Status::N | Status::Z | Status::C | Status::V;
        #[rustfmt::skip]
        let cases = [
            // opcode, A, operand, carry in, result, flags
            (0x69, 0x50, 0x50, false, 0xA0, Status::V | Status::N),
            (0x69, 0xFF, 0x01, false, 0x00, Status::C | Status::Z),
            (0x69, 0x80, 0x80, false, 0x00, Status::C | Status::V | Status::Z),
            (0x69, 0x7F, 0x00, true,  0x80, Status::V | Status::N),
            (0x69, 0x09, 0x01, false, 0x0A, Status::empty()), // BCD would give $10
            (0xE9, 0x50, 0xF0, true,  0x60, Status::empty()),
            (0xE9, 0x50, 0xB0, true,  0xA0, Status::V | Status::N),
            (0xE9, 0x00, 0x01, true,  0xFF, Status::N),
            (0xE9, 0x10, 0x01, false, 0x0E, Status::C), // borrow in
            (0xE9, 0x80, 0x01, true,  0x7F, Status::C | Status::V),
            (0xEB, 0x80, 0x01, true,  0x7F, Status::C | Status::V),
        ];
        for (opcode, a, operand, carry, result, flags) in cases {
            let bus = run(&[opcode, operand], |bus| {
                bus.cpu.acc = a;
                bus.cpu.status.set(Status::D, true);
                bus.cpu.status.set(Status::C, carry);
            });
            let case = format!("${opcode:02X} A=${a:02X} #${operand:02X} C={carry}");
            assert_eq!(bus.cpu.acc, result, "{case}");
            assert_eq!(bus.cpu.status & nzcv, flags, "{case}");
            assert!(bus.cpu.status.contains(Status::D), "{case}: D untouched");
        }
    }

    /// The stable unofficial read-modify-write and immediate opcodes, each against the official
    /// pair it fuses.
    #[test]
    fn unofficial_opcodes_fuse_their_official_pairs() {
        use super::*;
        let zp = |val: u8, a: u8, x: u8, carry: bool| {
            move |bus: &mut Bus| {
                bus.cpu_bus_write(0x80, val);
                bus.cpu.acc = a;
                bus.cpu.x = x;
                bus.cpu.status.set(Status::C, carry);
            }
        };
        let c = |bus: &Bus| bus.cpu.status.contains(Status::C);

        let b = run(&[0xA7, 0x80], zp(0x8F, 0, 0, false)); // LAX: LDA + TAX
        assert_eq!((b.cpu.acc, b.cpu.x), (0x8F, 0x8F), "LAX");
        assert!(b.cpu.status.contains(Status::N), "LAX sets N");

        let b = run(&[0x87, 0x80], zp(0, 0xF0, 0x3C, false)); // SAX: store A & X
        assert_eq!(b.peek(0x80), 0x30, "SAX");

        let b = run(&[0xC7, 0x80], zp(0x41, 0x40, 0, false)); // DCP: DEC + CMP
        assert_eq!(b.peek(0x80), 0x40, "DCP decrements");
        assert!(b.cpu.status.contains(Status::Z) && c(&b), "DCP compares equal");

        let b = run(&[0xE7, 0x80], zp(0x0F, 0x20, 0, true)); // ISB: INC + SBC
        assert_eq!((b.peek(0x80), b.cpu.acc, c(&b)), (0x10, 0x10, true), "ISB");

        let b = run(&[0x07, 0x80], zp(0x81, 0x01, 0, false)); // SLO: ASL + ORA
        assert_eq!((b.peek(0x80), b.cpu.acc, c(&b)), (0x02, 0x03, true), "SLO");

        let b = run(&[0x27, 0x80], zp(0x81, 0xFF, 0, false)); // RLA: ROL + AND
        assert_eq!((b.peek(0x80), b.cpu.acc, c(&b)), (0x02, 0x02, true), "RLA");

        let b = run(&[0x47, 0x80], zp(0x03, 0x0F, 0, false)); // SRE: LSR + EOR
        assert_eq!((b.peek(0x80), b.cpu.acc, c(&b)), (0x01, 0x0E, true), "SRE");

        // RRA: ROR (carry out 1) + ADC with that carry.
        let b = run(&[0x67, 0x80], zp(0x03, 0x10, 0, false));
        assert_eq!((b.peek(0x80), b.cpu.acc, c(&b)), (0x01, 0x12, false), "RRA");

        let b = run(&[0x0B, 0x80], zp(0, 0xFF, 0, false)); // ANC: AND, C = bit 7
        assert_eq!((b.cpu.acc, c(&b)), (0x80, true), "ANC");

        let b = run(&[0x4B, 0x03], zp(0, 0xFF, 0, false)); // ALR: AND + LSR
        assert_eq!((b.cpu.acc, c(&b)), (0x01, true), "ALR");

        // ARR: AND + ROR, C from bit 6 and V from bit 6 ^ bit 5 of the result.
        let b = run(&[0x6B, 0xFF], zp(0, 0xC0, 0, true));
        assert_eq!((b.cpu.acc, c(&b)), (0xE0, true), "ARR");
        assert!(!b.cpu.status.contains(Status::V), "ARR V = 1 ^ 1");
        let b = run(&[0x6B, 0xFF], zp(0, 0x40, 0, false));
        assert_eq!((b.cpu.acc, c(&b)), (0x20, false), "ARR");
        assert!(b.cpu.status.contains(Status::V), "ARR V = 0 ^ 1");

        let b = run(&[0xCB, 0x02], zp(0, 0x0F, 0x06, false)); // AXS: X = (A & X) - imm
        assert_eq!((b.cpu.x, b.cpu.acc, c(&b)), (0x04, 0x0F, true), "AXS");
        let b = run(&[0xCB, 0x07], zp(0, 0x0F, 0x06, true));
        assert_eq!((b.cpu.x, c(&b)), (0xFF, false), "AXS borrows without carry in");

        // LAS: A, X and SP all get memory & SP.
        let b = run(&[0xBB, 0x80, 0x00], |bus: &mut Bus| {
            bus.cpu_bus_write(0x80, 0x0F);
            bus.cpu.sp = 0xFD;
            bus.cpu.y = 0;
        });
        assert_eq!((b.cpu.acc, b.cpu.x, b.cpu.sp), (0x0D, 0x0D, 0x0D), "LAS");
    }

    /// Which cycle of a branch the sample channel's DMA holds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Held {
        None,
        Second,
        Third,
    }

    /// Where the CPU goes on after an NMI that rises in cycle `rise`, counted from 0, of a taken `BNE` with `NOP`s after it. DMA takes four
    /// cycles between two of the branch's.
    fn return_address(rise: u32, held: Held, cross: bool, probe: impl Probe) -> u16 {
        use super::*;
        let at = if cross { 0x02FD } else { 0x0280 };
        // An output cycle ends as the cycle before the held one is read, and that is a get cycle.
        let start = if held == Held::Second { 1001 } else { 1000 };
        let mut bus = run(&[], |bus| {
            bus.wram.fill(0xEA);
            bus.cpu_bus_write(at, 0xD0);
            bus.cpu_bus_write(at + 1, 0x10);
            bus.cpu.pc = at;
            bus.cpu.cycle = start;
            bus.ppu.dots = 3 * start - 1;
            bus.apu.clock = start;
            bus.apu.dmc.tick = 1_000_000;
        });
        assert!(bus.is_get(1002));
        if held != Held::None {
            bus.apu.dmc = crate::apu::dmc::Dmc { tick: 1002, bits_remaining: 1, buffer_empty: false, bytes_remaining: 9, ..bus.apu.dmc };
        }
        let state = bus.state;
        let mut bus = Bus::new(std::sync::Arc::new([0; crate::board::PRG_SIZE]), probe);
        bus.state = state;
        let position = 241 * 341 + 1 - 3 * (rise + 1);
        (bus.ppu.scanline, bus.ppu.cycle) = ((position / 341) as u16, (position % 341) as u16);
        bus.write_ctrl(0x80);
        bus.clock_instr();
        assert_eq!(bus.cpu.cycle - start, 3 + u64::from(cross) + if held == Held::None { 0 } else { 4 }, "the branch's length");
        while !bus.cpu.irq_flags.intersects(IrqFlags::TAKEN) {
            bus.clock_instr();
        }
        bus.cpu.pc
    }

    /// The CPU looks for interrupts before the second cycle of a taken branch, and before the fourth if there is one, but not before the
    /// third: <https://www.nesdev.org/wiki/CPU_interrupts#Branch_instructions_and_interrupts>. A CPU that DMA holds repeats its read,
    /// "making no forward progress nor handling interrupts" (<https://www.nesdev.org/wiki/DMA#Behavior>). So an NMI that rises while the
    /// second cycle is held is seen before that cycle comes, and one that rises while the third is held isn't.
    #[test]
    fn a_taken_branch_looks_for_interrupts_early() {
        // The first cycle in which an NMI is too late for the branch.
        for (held, late, length) in [(Held::None, 1, 3), (Held::Third, 1, 7), (Held::Second, 5, 7)] {
            for rise in 0..length {
                let goes_on = if rise < late { 0x0292 } else { 0x0293 };
                assert_eq!(return_address(rise, held, false, Fast), goes_on, "rises in cycle {rise}, held {held:?}");
            }
        }
        assert_eq!([0, 1, 2, 3].map(|rise| return_address(rise, Held::None, true, Fast)), [0x030F, 0x030F, 0x030F, 0x0310], "over a page");
    }

    /// Mesen's way with an NMI, for comparisons with it: the branch looks for one as every other instruction does, before its last cycle.
    #[test]
    fn a_taken_branch_can_be_mesens() {
        struct Mesen;
        impl Probe for Mesen {
            const ACTIVE: bool = false;

            fn branches_like_mesen(&self) -> bool {
                true
            }
        }
        for (held, length) in [(Held::None, 3), (Held::Third, 7), (Held::Second, 7)] {
            for rise in 0..length {
                let goes_on = if rise < length - 1 { 0x0292 } else { 0x0293 };
                assert_eq!(return_address(rise, held, false, Mesen), goes_on, "rises in cycle {rise}, held {held:?}");
            }
        }
    }

    #[test]
    fn the_idle_loops_formula_is_what_its_passes_do() {
        for f in 0..256 {
            for v in 0..=256 {
                let mut slow = v;
                for passes in 1..=520 {
                    slow += f;
                    if slow > 255 {
                        slow -= 255;
                    }
                    assert_eq!(super::stirred(v, f, passes), slow, "f {f}, v {v}, {passes} passes");
                }
            }
        }
    }

    #[test]
    fn the_official_opcodes_are_those_without_a_star() {
        use super::Cpu;
        let named = |opcode: u8| !Cpu::INSTR_REF[usize::from(opcode)].to_string().starts_with('*');
        assert!((0..=255).all(|opcode| Cpu::is_official(opcode) == named(opcode)));
        assert_eq!((0..=255).filter(|opcode| Cpu::is_official(*opcode)).count(), 151);
    }
}
