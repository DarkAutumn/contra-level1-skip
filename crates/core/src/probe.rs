//! What can watch a console as it runs, or change how it runs.
//!
//! Every place of interest in the emulation calls its [`Probe`]. [`Fast`] does nothing in any of them, and since the
//! probe's type is part of the console's, no trace of the calls is left in a console that has it. [`Hunt`](crate::Hunt) is
//! the other one.

use crate::bus::State;

/// Something that happens seldom, and whose handling is therefore the least tested part of any emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rare {
    /// The sample channel gave a DMA up after it had stopped the CPU for a cycle.
    AbortedDma,
    /// A sample DMA began right after another, because the first byte was used up at once.
    SecondDma,
    /// The same with a sample of one byte, on a late chip. The byte that comes twice is dropped here unless
    /// [`PowerOn::keeps_late_byte`](crate::PowerOn::keeps_late_byte) says otherwise. Contra's samples are longer.
    OneByteSample,
    /// A sample DMA went on although `$4015` had just switched the channel off. What becomes of its byte is
    /// [not known](crate::PowerOn::keeps_late_byte).
    LateByte,
    /// DMA held the CPU at its read of a pad. That can cost the game a button.
    PadHeld,
    /// An interrupt came too late for a taken branch and waited for one more instruction.
    HeldInterrupt,
    /// A read of `$2002` came one dot before VBlank began, whose flag then never rose.
    LostVblank,
    /// A read of `$2002` took back an NMI that the CPU had not seen yet.
    LostNmi,
    /// An interrupt came while the handler of another was at work.
    Nested,
    /// A read of `$2004`. Contra has none, nor of the next two, and what they give is known to be wrong in places.
    ReadSprites,
    /// A read of `$2007`.
    ReadVideo,
    /// A read of `$4015`.
    ReadAudio,
}

impl Rare {
    /// All of them, in the order of their numbers.
    pub const ALL: [Self; 12] = [
        Self::AbortedDma,
        Self::SecondDma,
        Self::OneByteSample,
        Self::LateByte,
        Self::PadHeld,
        Self::HeldInterrupt,
        Self::LostVblank,
        Self::LostNmi,
        Self::Nested,
        Self::ReadSprites,
        Self::ReadVideo,
        Self::ReadAudio,
    ];
}

/// Watches a console, or changes how it runs. A method that isn't overridden costs nothing.
///
/// `state` is the console as it is at that moment. The PPU in it lags behind, but for [`Probe::instruction`] if
/// [`Probe::looks_at_ppu`] says so.
#[allow(unused_variables)]
pub trait Probe {
    /// Whether there is anything here. If not, arguments that cost something aren't even made.
    const ACTIVE: bool = true;

    /// Whether everything runs in the plain way: the PPU dot by dot after each cycle, the APU and the interrupt inputs
    /// in each. All that the usual way does otherwise is tested against this.
    #[inline(always)]
    fn plain(&self) -> bool {
        false
    }

    /// Whether the PPU fetches nothing and finds no sprites on the 240 lines of the picture. A program that looks at nothing but bit 7 of `$2002`, as Contra does,
    /// has the same RAM and the same times, twice as fast. But the PPU's own state is not a console's, and reads of `$2004` and `$2007` and bits 5 and 6 of `$2002` are not
    /// answered as there.
    #[inline(always)]
    fn blind(&self) -> bool {
        false
    }

    /// Whether the game's idle loop, which changes the byte at `stir` in every pass, may be run in one go.
    #[inline(always)]
    fn skips(&self, stir: u8) -> bool {
        true
    }

    /// Whether an NMI that comes too late for a taken branch ([`Rare::HeldInterrupt`]) is served right after the branch all the same.
    #[inline(always)]
    fn branches_like_mesen(&self) -> bool {
        false
    }

    /// Whether [`Probe::instruction`] wants the PPU caught up.
    #[inline(always)]
    fn looks_at_ppu(&self) -> bool {
        false
    }

    /// A frame is about to run.
    #[inline(always)]
    fn frame(&mut self, state: &mut State) {}

    /// A frame has run to its end.
    #[inline(always)]
    fn frame_end(&mut self, state: &mut State) {}

    /// Whether an NMI is served before the instruction at `state.cpu.pc` though the PPU gave none. Asked between any two instructions but where one is served
    /// anyway. **What follows from a yes is not what a console does.** The next NMI of the PPU comes when it would have.
    #[inline(always)]
    fn forces_nmi(&mut self, state: &mut State) -> bool {
        false
    }

    /// The instruction at `state.cpu.pc` is about to run. Its opcode has not been read yet.
    #[inline(always)]
    fn instruction(&mut self, state: &State) {}

    /// This is its opcode. A place that is no memory can give another each time.
    #[inline(always)]
    fn opcode(&mut self, opcode: u8) {}

    /// The idle loop at `pc` ran, all four instructions of it.
    #[inline(always)]
    fn skipped(&mut self, state: &State, pc: u16) {}

    /// The CPU sees the edge of an NMI at the end of this cycle.
    #[inline(always)]
    fn nmi_edge(&mut self, state: &State) {}

    /// An interrupt is about to be taken. What it pushes follows as writes and pushes.
    #[inline(always)]
    fn interrupt(&mut self, state: &State) {}

    /// `value` is about to be written to work RAM at `addr`, which is below `$0800`.
    #[inline(always)]
    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {}

    /// A byte is about to be pushed at `$0100` plus `state.cpu.sp`.
    #[inline(always)]
    fn push(&mut self, state: &State) {}

    /// The CPU reads `addr`, `$4020-$7FFF`, or writes `value` there. Nothing answers.
    #[inline(always)]
    fn outside(&mut self, state: &State, addr: u16, value: Option<u8>) {}

    /// What the CPU reads from now on is only on its way to the address that it wants, or that is over.
    #[inline(always)]
    fn passes_by(&mut self, begins: bool) {}

    /// Something rare happens.
    #[inline(always)]
    fn rare(&mut self, state: &State, what: Rare) {}

    /// What the CPU gets if it reads `$2002` and the PPU answers `value`.
    #[inline(always)]
    fn status(&self, value: u8) -> u8 {
        value
    }

    /// The next cycle at whose end [`Probe::change`] is wanted, or never.
    #[inline(always)]
    fn next_change(&self) -> u64 {
        u64::MAX
    }

    /// May change the console at the end of a cycle.
    #[inline(always)]
    fn change(&mut self, state: &mut State) {}

    /// The console was set to another state.
    #[inline(always)]
    fn restored(&mut self) {}
}

/// Nothing watches. The console runs as fast as it can.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fast;

impl Probe for Fast {
    const ACTIVE: bool = false;
}
