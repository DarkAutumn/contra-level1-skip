//! NES PPU (Picture Processing Unit) implementation.
//!
//! [`Ppu`] is the state a 2C02 keeps - registers, OAM and palette RAM. The frame it draws is
//! not part of it: the [`Bus`] owns that buffer and lends it to the pixel path.
//! Anything that reaches the cartridge is an `impl Bus` block further down this file, since a CHR
//! or nametable fetch resolves through the board: [`Bus::ppu_clock`](crate::bus::Bus::ppu_clock)
//! drives a dot and [`Bus::chr_peek`](crate::bus::Bus::chr_peek) resolves an address, while the
//! register reads and the pixel pipeline are here.
//!
//! # Stability
//!
//! [`Ppu`]'s fields are the emulation's internal wiring. They are public so that tools can digest
//! them, but they track the implementation, not a stable interface; the stable entry point is
//! [`Console`](crate::Console). Fields documented as *derived* are caches of state that lives
//! elsewhere; writing one from outside desynchronizes the emulator rather than changing what it
//! does.

use crate::{array::ConstArray, bus::Bus, common::ResetKind, probe::Probe};
use scroll::Scroll;
use serde::{Deserialize, Serialize};
use sprite::Sprite;
use std::cmp::Ordering;

pub mod ctrl;
pub mod mask;
pub mod scroll;
pub mod sprite;
mod span;
pub mod status;

/// Palette RAM which enforces mirroring.
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[must_use]
#[repr(transparent)]
pub struct PaletteRam(ConstArray<u8, 32>);

impl PaletteRam {
    /// All bytes, as they were written.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &u8> {
        self.0.iter()
    }

    /// Return palette address, mirrored.
    //
    // Mirroring on read rather than storing both halves of each backdrop mirror at write time:
    // this pays a second, dependent load per pixel and is still faster, by 4.1% at one code layout
    // and 0.9% at another - measured twice because a single layout cannot tell a real result from
    // an alignment draw. The pair is 5.4% of frame time and neither load is bounds checked, so
    // there was little to win, and the branch write-mirroring adds sits in the CPU write path.
    #[inline(always)]
    const fn mirror(addr: u16) -> usize {
        const PALETTE_MIRROR: [u8; 32] = [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 17, 18, 19, 4, 21, 22, 23, 8,
            25, 26, 27, 12, 29, 30, 31,
        ];
        PALETTE_MIRROR[(addr & 0x1F) as usize] as usize
    }
}

impl PaletteRam {
    /// The 32 bytes as they are stored.
    pub(crate) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Read a colour, with the $3F10/$3F14/$3F18/$3F1C backdrop mirrors applied.
    #[inline(always)]
    fn peek(&self, addr: u16) -> u8 {
        self.0[Self::mirror(addr)]
    }

    /// Write a colour, with the backdrop mirrors applied. It has six bits.
    #[inline(always)]
    fn write(&mut self, addr: u16, val: u8) {
        self.0[Self::mirror(addr)] = val & 0x3F;
    }
}

/// Whether a PPU address fetches a nametable attribute byte.
///
/// A free function rather than an extension trait on `u16`: with one implementor and no generic
/// use, the trait only bought an import at each of the four call sites.
#[inline(always)]
#[must_use]
pub const fn is_attr(addr: u16) -> bool {
    (addr & (size::NAMETABLE - 1)) >= addr::ATTR_OFFSET
}

/// Whether a PPU address lands in palette RAM.
#[inline(always)]
#[must_use]
pub const fn is_palette(addr: u16) -> bool {
    addr >= addr::PALETTE_START
}

/// NES PPU.
///
/// See: <https://wiki.nesdev.org/w/index.php/PPU>
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[must_use]
#[repr(C)]
pub struct Ppu {
    /// Dots run since power-on or reset. Everything the CPU asks of the PPU is timed by it.
    pub dots: u64,
    /// (0, 340) cycles per scanline.
    pub cycle: u16,
    /// (0, 261) NTSC or (0, 311) PAL/Dendy scanlines per frame.
    pub scanline: u16,
    /// First dot on which the background is drawn, or [`Ppu::NEVER_DRAWN`] when it is not.
    ///
    /// Collapses "is the background on, and is this dot past the left-column clip" into one
    /// comparison for the pixel path, which asks it 61,440 times a frame.
    // Derived from `mask_bits`, kept in step by every $2001 write.
    pub mask_min_draw_bg_cycle: u16,
    /// First dot on which sprites are drawn. See [`Ppu::mask_min_draw_bg_cycle`].
    pub mask_min_draw_spr_cycle: u16,
    /// $2001 PPUMASK rendering enable, i.e. background or sprites shown (write-only).
    pub mask_rendering_enabled: bool,
    /// $2001 PPUMASK rendering enable as of the previous dot; it takes effect a cycle late.
    pub mask_prev_rendering_enabled: bool,
    /// Whether [`Ppu::mask_rendering_enabled`] still has that delayed update to apply.
    pub mask_pending_rendering_update: bool,
    // === 20 ===
    /// $2000 PPUCTRL background pattern table select, `$0000` or `$1000` (write-only).
    pub ctrl_bg_select: u16,
    /// $2000 PPUCTRL sprite pattern table select for 8x8, `$0000` or `$1000` (write-only).
    pub ctrl_spr_select: u16,
    /// $2000 PPUCTRL sprite height, 8 or 16 (write-only).
    pub ctrl_spr_height: u16,
    // === 26 ===
    /// $2002 PPUSTATUS sprite 0 hit (read-only).
    pub status_spr_zero_hit: bool,
    /// $2002 PPUSTATUS sprite overflow (read-only).
    pub status_spr_overflow: bool,
    /// $2002 PPUSTATUS vblank started (read-only).
    pub status_in_vblank: bool,
    // === 30 ===
    /// $2000 PPUCTRL VRAM address increment: 32 when set, 1 when clear (write-only).
    pub ctrl_vram_increment: bool,
    /// $2000 PPUCTRL master/slave select (write-only).
    pub ctrl_master_slave: u8,
    /// $2000 PPUCTRL NMI-on-vblank enable (write-only).
    pub ctrl_nmi_enabled: bool,
    /// $2005 PPUSCROLL and $2006 PPUADDR (write-only).
    pub scroll: Scroll,
    /// Tile shift low byte.
    pub tile_shift_lo: u16,
    /// Tile shift high byte.
    pub tile_shift_hi: u16,
    /// Tile address.
    pub tile_addr: u16,
    /// Tile fetch buffer low byte.
    pub tile_lo: u8,
    /// Tile fetch buffer high byte.
    pub tile_hi: u8,
    /// The I/O latch ("open bus"): whatever was last written to or driven by a PPU register.
    /// Read it through [`Ppu::open_bus_now`], which applies the decay.
    pub open_bus: u8,

    /// Current tile palette.
    pub curr_palette: u8,
    /// Previous tile palette.
    pub prev_palette: u8,
    /// Next tile palette.
    pub next_palette: u8,

    // === 64 : end of cache line ===
    // The rest of $2000. Nothing reads these while fetching - a $2000/$2007 access or a vblank NMI
    // does - so they stay out of the per-dot working set above.
    // The rest of $2001. Colour emphasis and greyscale are folded in over runs of pixels rather
    // than per pixel, so nothing here is read while fetching either.
    /// $2001 PPUMASK colour emphasis bits, positioned for the frame buffer (write-only).
    pub mask_emphasis: u16,
    /// $2001 PPUMASK greyscale mask applied to a colour: `0x30` when set, `0x3F` when clear.
    pub mask_grayscale: u8,
    /// $2001 PPUMASK raw register bits (write-only).
    pub mask_bits: mask::Bits,

    // Sprite/OAM evaluation.
    /// Sprite is in scanline range.
    pub spr_in_range: bool,
    /// Sprite 0 is in scanline range.
    pub spr_zero_in_range: bool,
    /// Secondary OAM address.
    pub secondary_oamaddr: u8,
    /// OAM evaluation is complete for scanline.
    pub oam_eval_done: bool,
    /// OAM address low byte.
    pub oamaddr_lo: u8,
    /// OAM address high byte.
    pub oamaddr_hi: u8,
    /// OAM data fetch buffer.
    pub oam_fetch: u8,
    /// $2003 OAM addr (write-only).
    pub oamaddr: u8,
    /// Sprite 0 is visible.
    pub spr_zero_visible: bool,
    /// Number of sprites on the current scanline.
    pub spr_count: u8,
    /// Sprite overflow count (> 8 on a scanline).
    pub overflow_count: u8,

    /// Frames run since power-on, counted when VBlank starts (line 241, dot 1).
    pub frame_count: u64,
    // === 104 ===
    /// Palette RAM: the 32 colours currently loaded, at $3F00-$3F1F.
    pub palette: PaletteRam,
    // === 136 ===
    /// Secondary OAM data on a given scanline.
    pub secondary_oamdata: ConstArray<u8, 32>,

    // === 160 ===
    /// Each scanline can hold 8 sprites at a time before the `spr_overflow` flag is set.
    pub sprites: [Sprite; 8],
    /// Which of the scanline's sprites cover each pixel (indexed by x, i.e. dot - 1), one bit per
    /// index into [`Ppu::sprites`].
    ///
    /// A set bit means that sprite's 8-pixel span contains the pixel, so the pixel path visits only
    /// the sprites that can contribute instead of scanning all [`Ppu::spr_count`] of them and
    /// range-testing each.
    // Rebuilt every scanline.
    pub spr_cover: ConstArray<u8, 256>,
    // === 520 ===
    /// $2004 Object Attribute Memory (OAM) data (read/write).
    pub oamdata: ConstArray<u8, 256>,

    // === 776 ===
    /// The PPU's /NMI output: VBlank is up with NMI enabled (the CPU edge-detects it).
    pub nmi_pending: bool,

    /// $2007 PPUDATA buffer.
    pub vram_buffer: u8,
    /// Prevents VBL from being triggered this frame.
    pub prevent_vbl: bool,
    /// The frame each I/O latch bit was last refreshed (driven by a register access), indexed by
    /// bit: a bit left alone for [`Ppu::OPEN_BUS_DECAY_FRAMES`] has decayed to 0.
    pub open_bus_refreshed: [u64; 8],
}

/// Per visible scanline, bit `n` set when sprite `n`'s Y puts that line in range (`y <= line < y + height`).
/// Worked out from OAM and the sprites' height when first needed, and dropped whenever OAM changes.
#[derive(Debug, Copy, Clone)]
pub(crate) struct SpriteRange {
    pub(crate) valid: bool,
    height: u16,
    lines: [u64; size::HEIGHT as usize],
}

impl Default for SpriteRange {
    fn default() -> Self {
        Self { valid: false, height: 0, lines: [0; size::HEIGHT as usize] }
    }
}

impl SpriteRange {
    /// Bit `n` set when sprite `n` is in range on visible `scanline` (`scanline.wrapping_sub(y) < height`, as
    /// evaluation tests it).
    #[inline(always)]
    fn on_line(&mut self, ppu: &Ppu, scanline: u16) -> u64 {
        debug_assert!(scanline < size::HEIGHT, "sprite evaluation runs on visible lines");
        if !self.valid || self.height != ppu.ctrl_spr_height {
            self.rebuild(ppu);
        }
        self.lines[usize::from(scanline) % size::HEIGHT as usize]
    }

    #[cold]
    #[inline(never)]
    fn rebuild(&mut self, ppu: &Ppu) {
        let height = ppu.ctrl_spr_height;
        let mut lines = [0u64; size::HEIGHT as usize];
        for sprite in 0..64 {
            let y = u16::from(ppu.oamdata[sprite << 2]);
            for line in y..(y + height).min(size::HEIGHT) {
                lines[usize::from(line)] |= 1 << sprite;
            }
        }
        *self = Self { valid: true, height, lines };
    }
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

pub mod addr {
    //! Address constants.

    /// First nametable, at the start of the PPU's VRAM window.
    pub const NAMETABLE_START: u16 = 0x2000;
    /// Offset of a nametable's attribute table from its own start.
    pub const ATTR_OFFSET: u16 = 0x03C0;

    /// First palette entry, i.e. the universal background colour.
    pub const PALETTE_START: u16 = 0x3F00;
    /// One past the last palette entry.
    pub const PALETTE_END: u16 = 0x3F20;
}

pub mod size {
    //! Memory size constants.

    /// Visible pixels per scanline.
    pub const WIDTH: u16 = 256;
    /// Visible scanlines per frame.
    pub const HEIGHT: u16 = 240;
    /// Pixels in one frame.
    pub const FRAME: usize = (WIDTH * HEIGHT) as usize;

    /// Bytes in one nametable, attribute table included.
    pub const NAMETABLE: u16 = 0x0400;
    /// Bytes of primary OAM: 64 four-byte sprites, the most a frame can hold.
    pub const OAM: usize = 256;
    /// Bytes of secondary OAM: 8 four-byte sprites, the most a scanline can hold.
    pub const SECONDARY_OAM: usize = 32;

    /// Bytes of CIRAM, i.e. the two 1K nametables on the console itself.
    pub const VRAM: usize = 0x0800;
    /// Bytes of palette RAM: the 32 colours loadable at a time, out of the 64 the PPU can make.
    pub const PALETTE: usize = 32;
}

pub mod cycle {
    //! Cycle constants.
    //! <https://www.nesdev.org/wiki/PPU_rendering>

    use std::ops::RangeInclusive;

    /// First cycle of a scanline, an idle dot.
    pub const START: u16 = 0;
    /// The cycle odd frames skip when rendering is enabled.
    pub const ODD_SKIP: u16 = 339;
    /// Last cycle of a scanline.
    pub const END: u16 = 340;

    /// Tile data fetching starts.
    pub const VISIBLE_START: u16 = 1;
    /// Tile data fetching ends: 2 cycles each for 4 fetches = 32 tiles.
    pub const VISIBLE_END: u16 = 256;

    /// Cycle on which the VBlank flag is set and cleared.
    pub const VBLANK: u16 = VISIBLE_START;

    /// Secondary OAM clear starts.
    pub const OAM_CLEAR_START: u16 = 1;
    /// Secondary OAM clear ends.
    pub const OAM_CLEAR_END: u16 = 64;

    /// Sprite evaluation for the next scanline starts.
    pub const SPR_EVAL_START: u16 = 65;
    /// One past [`SPR_EVAL_START`], to split up match arms.
    pub const SPR_EVAL_START1: u16 = 66;
    /// One before [`SPR_EVAL_END`], to split up match arms.
    pub const SPR_EVAL_END0: u16 = 255;
    /// Sprite evaluation ends.
    pub const SPR_EVAL_END: u16 = 256;
    /// Fetching the next scanline's sprites starts.
    pub const SPR_FETCH_START: u16 = 257;
    /// Sprite fetching ends: 2 cycles each for 4 fetches = 8 sprites.
    pub const SPR_FETCH_END: u16 = 320;
    /// [`SPR_FETCH_START`]..=[`SPR_FETCH_END`].
    pub const SPR_FETCH_RANGE: RangeInclusive<u16> = SPR_FETCH_START..=SPR_FETCH_END;

    /// Prefetching the next scanline's tile data starts.
    pub const BG_PREFETCH_START: u16 = 321;
    /// Background prefetch ends: 2 cycles each for 4 fetches = 2 tiles.
    pub const BG_PREFETCH_END: u16 = 336;
    /// [`BG_PREFETCH_START`]..=[`BG_PREFETCH_END`].
    pub const BG_PREFETCH_RANGE: RangeInclusive<u16> = BG_PREFETCH_START..=BG_PREFETCH_END;

    /// Two dummy nametable fetches start; what the hardware does with them is unknown.
    pub const BG_DUMMY_START: u16 = 337;
    /// Dummy fetches end, at the end of the scanline.
    pub const BG_DUMMY_END: u16 = END;

    /// Increment the Y scroll, the screen's last visible pixel having been reached.
    pub const INC_Y: u16 = 256;
    /// Copying the Y scroll from `t` to `v` starts (pre-render scanline only).
    pub const COPY_Y_START: u16 = 280;
    /// Copying the Y scroll ends.
    pub const COPY_Y_END: u16 = 304;
    /// [`COPY_Y_START`]..=[`COPY_Y_END`].
    pub const COPY_Y_RANGE: RangeInclusive<u16> = COPY_Y_START..=COPY_Y_END;
}

pub mod scanline {
    //! Scanline constants.
    //! <https://www.nesdev.org/wiki/PPU_rendering>

    /// First scanline of a frame.
    pub const START: u16 = 0;

    /// First visible scanline.
    pub const VISIBLE_START: u16 = START;
    /// Last visible scanline.
    pub const VISIBLE_END: u16 = 239;

    /// The idle scanline between the last visible one and VBlank.
    pub const POSTRENDER: u16 = 240;
    /// NTSC pre-render scanline, where the next frame's state is set up.
    pub const PRERENDER_NTSC: u16 = 261;

    /// NTSC scanline on which VBlank starts.
    pub const VBLANK_NTSC: u16 = 241;
}

impl Ppu {
    /// Create a new PPU instance.
    pub fn new() -> Self {
        let mut ppu = Self {
            dots: 0,
            cycle: 0,
            scanline: 0,
            open_bus: 0x00,

            ctrl_bg_select: 0,
            ctrl_spr_select: 0,
            ctrl_spr_height: 8,
            ctrl_vram_increment: false,
            ctrl_master_slave: 0,
            ctrl_nmi_enabled: false,

            status_spr_zero_hit: false,
            status_spr_overflow: false,
            status_in_vblank: false,

            mask_min_draw_bg_cycle: 0,
            mask_min_draw_spr_cycle: 0,
            mask_rendering_enabled: false,
            mask_prev_rendering_enabled: false,
            mask_pending_rendering_update: false,
            mask_emphasis: 0,
            mask_grayscale: 0x3F,
            mask_bits: mask::Bits::empty(),

            scroll: Scroll::new(),

            // NOTE: PPU RAM is a bit more predictable at power on - games like Huge Insect don't
            // properly initialize both nametables, which can result in garbage sprites when
            // randomizing CIRAM.
            palette: PaletteRam(ConstArray::new()),

            prev_palette: 0x00,
            curr_palette: 0x00,
            next_palette: 0x00,
            tile_shift_lo: 0x0000,
            tile_shift_hi: 0x0000,
            tile_lo: 0x00,
            tile_hi: 0x00,
            tile_addr: 0x0000,

            nmi_pending: false,

            oam_fetch: 0x00,
            oamaddr: 0x0000,
            oamaddr_lo: 0x00,
            oamaddr_hi: 0x00,
            oam_eval_done: false,
            secondary_oamaddr: 0x0000,
            overflow_count: 0,
            spr_in_range: false,
            spr_zero_in_range: false,
            spr_zero_visible: false,
            spr_count: 0,
            vram_buffer: 0x00,

            oamdata: ConstArray::new(),
            secondary_oamdata: ConstArray::new(),
            sprites: [Sprite::new(); 8],
            spr_cover: ConstArray::new(),

            prevent_vbl: false,
            frame_count: 0,

            open_bus_refreshed: [0; 8],
        };

        // Decode both registers from zero rather than trusting the literals above: everything
        // derived from them - the draw thresholds especially, whose "never" value is not zero -
        // then has exactly one definition.
        ppu.write_ctrl(0);
        ppu.write_mask(0);
        ppu.update_emphasis();

        ppu
    }

    /// Return the current frame number.
    #[inline(always)]
    #[must_use]
    pub const fn frame_number(&self) -> u64 {
        self.frame_count
    }

    /// Whether the PPU is on one of the 240 lines of the picture.
    #[inline(always)]
    #[must_use]
    pub const fn on_visible_line(&self) -> bool {
        self.scanline <= scanline::VISIBLE_END
    }

    /// Whether the PPU is on the pre-render line.
    #[inline(always)]
    #[must_use]
    pub const fn on_prerender_line(&self) -> bool {
        self.scanline == scanline::PRERENDER_NTSC
    }

    /// Whether the PPU is on a line on which it fetches if rendering is on.
    #[inline(always)]
    #[must_use]
    pub const fn on_render_line(&self) -> bool {
        self.on_visible_line() || self.on_prerender_line()
    }

    /// Whether the pre-render line leaves out a dot while rendering, as it does in every other frame.
    /// The first one after power-on, in which the frame number is 1, doesn't.
    #[inline(always)]
    #[must_use]
    pub const fn frame_is_short(&self) -> bool {
        self.frame_count & 1 == 0
    }

    /// How long an I/O latch bit holds without a refresh: the latch is a capacitor whose bits
    /// decay to 0 "about 600 milliseconds" after they were last driven (nesdev "PPU registers",
    /// open bus; blargg `ppu_open_bus`), 36 frames.
    pub const OPEN_BUS_DECAY_FRAMES: u64 = 36;

    /// The I/O latch as a read sees it now: every bit not refreshed within
    /// [`Ppu::OPEN_BUS_DECAY_FRAMES`] reads 0.
    #[must_use]
    pub fn open_bus_now(&self) -> u8 {
        let mut bus = self.open_bus;
        for (bit, &at) in self.open_bus_refreshed.iter().enumerate() {
            if self.frame_count - at > Self::OPEN_BUS_DECAY_FRAMES {
                bus &= !(1 << bit);
            }
        }
        bus
    }

    /// Drives the I/O latch bits in `mask` with `val`, refreshing them, and returns the latch
    /// (the other bits as they read now, decayed or not).
    pub fn drive_open_bus(&mut self, mask: u8, val: u8) -> u8 {
        let bus = (self.open_bus_now() & !mask) | (val & mask);
        for (bit, at) in self.open_bus_refreshed.iter_mut().enumerate() {
            if mask & (1 << bit) != 0 {
                *at = self.frame_count;
            }
        }
        self.open_bus = bus;
        bus
    }

    /// A register write: the whole latch takes the value written.
    #[inline(always)]
    pub const fn write_open_bus(&mut self, val: u8) {
        self.open_bus = val;
        self.open_bus_refreshed = [self.frame_count; 8];
    }

    /// Dots to run until VBlank starts (dot 1 of line 241), 0 if the last one started it. From the
    /// pre-render line this can be one too many: an odd frame leaves out a dot there.
    #[must_use]
    pub(crate) const fn dots_to_vblank(&self) -> u32 {
        const LINE: u32 = cycle::END as u32 + 1;
        const FRAME: u32 = (scanline::PRERENDER_NTSC as u32 + 1) * LINE;
        const START: u32 = scanline::VBLANK_NTSC as u32 * LINE + cycle::VBLANK as u32;
        let pos = self.scanline as u32 * LINE + self.cycle as u32;
        (START + FRAME - pos) % FRAME
    }

    /// Dots to run until the next edge of VBlank can have come: /NMI rises and falls with them, and the
    /// frame ends with the first. Never too many, but perhaps one too few on the pre-render line,
    /// where an odd frame leaves out a dot.
    #[must_use]
    pub(crate) const fn dots_to_event(&self) -> u32 {
        const LINE: u32 = cycle::END as u32 + 1;
        const VBLANK: u32 = (scanline::PRERENDER_NTSC - scanline::VBLANK_NTSC) as u32 * LINE;
        const REST: u32 = (scanline::PRERENDER_NTSC as u32 + 1) * LINE - VBLANK;
        let start = self.dots_to_vblank();
        if start == 0 {
            VBLANK
        } else if start > REST {
            // In VBlank: its end comes first.
            start - REST
        } else {
            start - (self.scanline == scanline::PRERENDER_NTSC) as u32
        }
    }

    #[inline(always)]
    const fn increment_vram_addr(&mut self) {
        // During rendering, v increments coarse X and coarse Y simultaneously
        if self.scanline > scanline::VISIBLE_END || !self.mask_rendering_enabled {
            self.scroll
                .increment(self.ctrl_vram_increment as u16 * 31 + 1);
        } else {
            self.scroll.increment_x();
            self.scroll.increment_y();
        }
    }

    /// VBlank rises at dot 1 of line 241 and with it /NMI, if enabled (nesdev "NMI"). The frame
    /// ends here: every line drawn, and the NMI handler runs in the next one.
    const fn start_vblank(&mut self) {
        self.frame_count += 1;
        if !self.prevent_vbl {
            self.set_in_vblank(true);
            self.nmi_pending = self.ctrl_nmi_enabled;
        }
        self.prevent_vbl = false;
    }

    const fn stop_vblank(&mut self) {
        self.set_spr_zero_hit(false);
        self.set_spr_overflow(false);
        self.reset_in_vblank();
        self.nmi_pending = false;
    }

    /// One dot of sprite evaluation (dots 65-256): odd dots read OAM, even dots write secondary
    /// OAM and step the OAM address.
    #[inline(always)]
    fn oam_eval_cycle(&mut self, range: &mut SpriteRange, cycle: u16) {
        self.oam_eval_dots(range, cycle, cycle);
    }

    /// Sprite evaluation over dots `from..=to` (within 65-256), the state held in locals for the
    /// run and stored once at the end.
    #[inline(always)]
    fn oam_eval_dots(&mut self, range: &mut SpriteRange, from: u16, to: u16) {
        let scanline = self.scanline;
        let height = self.ctrl_spr_height;
        let mut oamaddr = self.oamaddr;
        let mut oam_eval_done = self.oam_eval_done;
        let mut secondary_oamaddr = self.secondary_oamaddr;
        let mut oam_fetch = self.oam_fetch;
        let mut spr_in_range = self.spr_in_range;
        let mut spr_zero_in_range = self.spr_zero_in_range;
        let mut oamaddr_hi = self.oamaddr_hi;
        let mut oamaddr_lo = self.oamaddr_lo;
        let mut overflow_count = self.overflow_count;
        let mut overflow = self.status_spr_overflow;

        // One even dot: a write to secondary OAM and a step of the OAM address.
        macro_rules! even_dot {
            () => {
                let secondary_oamindex = usize::from(secondary_oamaddr) & 0x1F;

                // oamaddr rolled over, so we're done reading
                if oam_eval_done {
                    oamaddr_hi = (oamaddr_hi + 1) & 0x3F;
                    if secondary_oamaddr >= 0x20 {
                        oam_fetch = self.secondary_oamdata[secondary_oamindex];
                    }
                } else {
                    // If previously not in range, interpret this byte as y
                    let y = u16::from(oam_fetch);
                    spr_in_range |= !spr_in_range && (y..y + height).contains(&scanline);

                    // Even cycles are writes to Secondary OAM
                    if secondary_oamaddr < 0x20 {
                        self.secondary_oamdata[secondary_oamindex] = oam_fetch;

                        if spr_in_range {
                            oamaddr_lo += 1;
                            secondary_oamaddr += 1;

                            spr_zero_in_range |= oamaddr_hi == 0x00;
                            if oamaddr_lo == 0x04 {
                                spr_in_range = false;
                                oamaddr_lo = 0x00;
                                oamaddr_hi = (oamaddr_hi + 1) & 0x3F;
                                oam_eval_done |= oamaddr_hi == 0x00;
                            }
                        } else {
                            oamaddr_hi = (oamaddr_hi + 1) & 0x3F;
                            oam_eval_done |= oamaddr_hi == 0x00;
                        }
                    } else {
                        oam_fetch = self.secondary_oamdata[secondary_oamindex];
                        if spr_in_range {
                            overflow = true;
                            oamaddr_lo += 1;
                            if oamaddr_lo == 0x04 {
                                oamaddr_lo = 0x00;
                                oamaddr_hi = (oamaddr_hi + 1) & 0x3F;
                            }

                            match overflow_count.cmp(&0) {
                                Ordering::Equal => overflow_count = 3,
                                Ordering::Greater => {
                                    overflow_count -= 1;
                                    let no_overflow = overflow_count == 0;
                                    oam_eval_done |= no_overflow;
                                    if no_overflow {
                                        oamaddr_lo = 0;
                                    }
                                }
                                Ordering::Less => (),
                            }
                        } else {
                            oamaddr_hi = (oamaddr_hi + 1) & 0x3F;
                            oamaddr_lo = (oamaddr_lo + 1) & 0x03;
                            oam_eval_done |= oamaddr_hi == 0x00;
                        }
                    }
                }
                oamaddr = (oamaddr_hi << 2) | (oamaddr_lo & 0x03);
            };
        }

        // Odd dots read OAM, even dots write: run them as (odd, even) pairs.
        let mut dot = from;
        if dot & 0x01 == 0 && dot <= to {
            even_dot!();
            dot += 1;
        }
        while dot < to {
            let pairs = (to - dot).div_ceil(2);
            if oam_eval_done {
                // Done: each pair reads OAM, steps the address and, past eight sprites, reloads
                // the fetch from secondary OAM. A run of them leaves the last read and the address.
                let last_read = if pairs == 1 {
                    oamaddr
                } else {
                    (((oamaddr_hi + pairs as u8 - 1) & 0x3F) << 2) | (oamaddr_lo & 0x03)
                };
                oam_fetch = if secondary_oamaddr >= 0x20 {
                    self.secondary_oamdata[usize::from(secondary_oamaddr) & 0x1F]
                } else {
                    self.oamdata[usize::from(last_read)]
                };
                oamaddr_hi = (oamaddr_hi + pairs as u8) & 0x3F;
                oamaddr = (oamaddr_hi << 2) | (oamaddr_lo & 0x03);
                dot += 2 * pairs;
                break;
            }
            if !spr_in_range
                && secondary_oamaddr < 0x20
                && oamaddr_lo == 0
                && oamaddr == oamaddr_hi << 2
            {
                // Scanning: a sprite out of range costs a pair that reads its Y, writes it to
                // the same secondary OAM slot and steps to the next sprite. A run of them leaves
                // only the last Y and the address.
                let max = pairs.min(64 - u16::from(oamaddr_hi)) as u8;
                // The out-of-range run from `oamaddr_hi`: up to the next in-range sprite, at most `max`.
                let ahead = range.on_line(self, scanline) >> oamaddr_hi;
                let run = (ahead.trailing_zeros() as u8).min(max);
                if run > 0 {
                    oam_fetch = self.oamdata[usize::from(oamaddr_hi + run - 1) << 2];
                    self.secondary_oamdata[usize::from(secondary_oamaddr) & 0x1F] = oam_fetch;
                    oamaddr_hi = (oamaddr_hi + run) & 0x3F;
                    oam_eval_done |= oamaddr_hi == 0x00;
                    oamaddr = oamaddr_hi << 2;
                    dot += 2 * u16::from(run);
                    continue;
                }
            }
            oam_fetch = self.oamdata[usize::from(oamaddr)];
            even_dot!();
            dot += 2;
        }
        if dot == to {
            oam_fetch = self.oamdata[usize::from(oamaddr)];
        }

        self.oamaddr = oamaddr;
        self.oamaddr_hi = oamaddr_hi;
        self.oamaddr_lo = oamaddr_lo;
        self.oam_eval_done = oam_eval_done;
        self.secondary_oamaddr = secondary_oamaddr;
        self.oam_fetch = oam_fetch;
        self.spr_in_range = spr_in_range;
        self.spr_zero_in_range = spr_zero_in_range;
        self.overflow_count = overflow_count;
        self.status_spr_overflow = overflow;
    }

    fn spr_eval_cycle(&mut self, range: &mut SpriteRange) {
        // Local variables improve cache locality
        match self.cycle {
            // 1. Clear Secondary OAM
            // 1..=64
            cycle::OAM_CLEAR_START..=cycle::OAM_CLEAR_END => {
                self.oam_fetch = 0xFF;
                // Hardware clears secondary OAM one byte at a time across cycles 1-64. Nothing
                // reads it until sprite evaluation starts at cycle 65, so filling once on the
                // last cycle of the range leaves identical state - including when rendering is
                // enabled part way through - while avoiding rewriting all 32 bytes on all 64
                // cycles of every scanline.
                if self.cycle == cycle::OAM_CLEAR_END {
                    self.secondary_oamdata = ConstArray::filled(0xFF);
                }
            }
            // 2. Read OAM to find first eight sprites on this scanline
            // 3. With > 8 sprites, check (wrongly) for more sprites to set overflow flag
            // 64..=256
            cycle::SPR_EVAL_START => {
                self.spr_in_range = false;
                self.spr_zero_in_range = false;
                self.secondary_oamaddr = 0x00;
                self.oam_eval_done = false;
                self.oamaddr_hi = (self.oamaddr >> 2) & 0x3F;
                self.oamaddr_lo = self.oamaddr & 0x03;
                self.oam_eval_cycle(range, self.cycle);
            }
            cycle::SPR_EVAL_END => {
                self.spr_zero_visible = self.spr_zero_in_range;
                self.spr_count = self.secondary_oamaddr >> 2;
                self.oam_eval_cycle(range, self.cycle);
            }
            cycle::SPR_EVAL_START1..=cycle::SPR_EVAL_END0 => self.oam_eval_cycle(range, self.cycle),
            _ => (),
        }
    }

    /// Reload the BG tile shift registers from the last fetched tile bytes and rotate the
    /// attribute palette latches, at the start of each 8-dot tile fetch.
    //
    // Not run on the garbage sprite-period NT fetches or the dummy NT fetches at 337-340:
    // hardware has no reload event at either, and rotating on the dummy fetches would collapse
    // the palette latch pipeline before dot 1, rendering the first tile's left pixels with the
    // second prefetched tile's attributes.
    #[inline(always)]
    fn reload_bg_shifters(&mut self) {
        // The tile bytes are read before the palette latches are written: the compiler loads the
        // neighbouring fields in one wide read, which stalls on store forwarding if it follows the
        // two narrow palette stores.
        self.tile_shift_lo |= u16::from(self.tile_lo);
        self.tile_shift_hi |= u16::from(self.tile_hi);

        self.prev_palette = self.curr_palette;
        self.curr_palette = self.next_palette;
    }

    #[inline]
    fn pixel_palette(&mut self, cycle: u16) -> u8 {
        let x = cycle - 1;
        let fine_x = self.scroll.fine_x;
        let bg_shift = 15 - fine_x;

        let bg_mask = u8::from(cycle > self.mask_min_draw_bg_cycle);
        let bg_color = bg_mask
            * ((((self.tile_shift_hi >> bg_shift) & 0x01) << 1)
                | ((self.tile_shift_lo >> bg_shift) & 0x01)) as u8;

        let mut covering = self.spr_cover[usize::from(x)];
        if (covering != 0) & (cycle > self.mask_min_draw_spr_cycle) {
            while covering != 0 {
                // Lowest set bit first, which is sprite priority order.
                let i = covering.trailing_zeros() as usize;
                covering &= covering - 1;
                let sprite = &self.sprites[i];

                // The cover bits are rebuilt from `sprites` each scanline, but only when rendering
                // was on at dot 257 - toggling it mid-frame can leave a bit set against a sprite
                // that has since moved, so the span is still checked here.
                let spr_shift = x.wrapping_sub(sprite.x);
                if spr_shift <= 7 {
                    let spr_shift = if sprite.flip_horizontal {
                        spr_shift
                    } else {
                        7 - spr_shift
                    };
                    let spr_color = (((sprite.tile_hi >> spr_shift) & 0x01) << 1)
                        | ((sprite.tile_lo >> spr_shift) & 0x01);

                    if spr_color != 0 {
                        if self.mask_rendering_enabled
                            & !self.status_spr_zero_hit
                            & self.spr_zero_visible
                            & (cycle != 256)
                            & (i == 0)
                            & (bg_color != 0)
                        {
                            // Assigned directly rather than through `set_spr_zero_hit`: that takes
                            // `&mut self`, which would conflict with the borrow of `self.sprites`
                            // above and force a copy of the sprite per pixel.
                            self.status_spr_zero_hit = true;
                        }

                        if !sprite.bg_priority | (bg_color == 0) {
                            return sprite.palette + spr_color;
                        }
                        break;
                    }
                }
            }
        }

        let palette_mask = u8::from((fine_x + (x & 0x07)) < 8);
        let palette = palette_mask * self.prev_palette + (1 - palette_mask) * self.curr_palette;
        palette + bg_color
    }

    /// Sprite 0 hit detection at one visible dot when no pixels are being drawn.
    #[inline]
    fn headless_sprite_zero_hit(&mut self, cycle: u16) {
        if !self.spr_zero_visible || self.status_spr_zero_hit {
            return;
        }

        let bg_mask = u8::from(cycle > self.mask_min_draw_bg_cycle);
        if (bg_mask == 0)
            | (cycle <= self.mask_min_draw_spr_cycle)
            | (cycle == 256)
            | (self.spr_cover[usize::from(cycle - 1)] == 0)
        {
            return;
        }

        let bg_shift = 15 - self.scroll.fine_x;
        let bg_color = bg_mask
            * ((((self.tile_shift_hi >> bg_shift) & 0x01) << 1)
                | ((self.tile_shift_lo >> bg_shift) & 0x01)) as u8;
        if bg_color == 0 {
            return;
        }

        let sprite = &self.sprites[0];
        let spr_shift = cycle.wrapping_sub(sprite.x).wrapping_sub(1);
        if spr_shift <= 7 {
            let spr_shift = if sprite.flip_horizontal {
                spr_shift
            } else {
                7 - spr_shift
            };
            let spr_color = (((sprite.tile_hi >> spr_shift) & 0x01) << 1)
                | ((sprite.tile_lo >> spr_shift) & 0x01);
            if spr_color != 0 {
                self.set_spr_zero_hit(true);
            }
        }
    }

    #[inline(always)]
    fn render_pixel(&mut self, frame: &mut crate::bus::FrameBuffer, cycle: u16) {
        let addr = self.scroll.addr();
        let color = if self.mask_rendering_enabled || !is_palette(addr) {
            let palette = u16::from(self.pixel_palette(cycle));
            self.palette
                .peek(addr::PALETTE_START | ((palette & 0x03 > 0) as u16 * palette))
        } else {
            self.palette.peek(addr)
        };

        frame[usize::from(cycle - 1) + (usize::from(self.scanline) << 8)] = u16::from(color);
    }

    /// One past the frame-buffer index of the last pixel rendered.
    #[inline]
    fn rendered_through(&self) -> usize {
        if self.scanline > scanline::VISIBLE_END {
            return size::FRAME;
        }
        (usize::from(self.scanline) << 8) + usize::from(self.cycle).min(256)
    }

    // $2002 | R   | PPUSTATUS
    //       | 0-5 | Unknown (???)
    //       |   6 | Sprite0 Hit Flag, 1 = PPU rendering has hit sprite #0
    //       |     | This flag resets to 0 when VBlank starts, or CPU reads $2002
    //       |   7 | VBlank Flag, 1 = PPU is generating a Vertical Blanking Impulse
    //       |     | This flag resets to 0 when VBlank ends, or CPU reads $2002
    /// Reads $2002 PPUSTATUS, which clears the VBlank flag and resets the address latch as a side
    /// effect. Use [`Ppu::peek_status`] to look without disturbing it.
    ///
    /// The flags read as they stand at the read's PPU dot. Clearing VBlank releases /NMI, so a
    /// read on or just after the dot VBlank rises suppresses that frame's NMI; reading one dot
    /// before (line 241, dot 0) returns it clear and keeps it from rising this frame (nesdev
    /// "PPU frame timing", "NMI").
    ///
    /// Bits 5-7 are driven onto the I/O latch (refreshing it); bits 0-4 read the latch.
    pub fn read_status(&mut self) -> u8 {
        let status = self.drive_open_bus(0xE0, self.read_status_bits());
        self.reset_in_vblank();
        self.nmi_pending = false;
        self.scroll.reset_latch();
        if self.scanline == scanline::VBLANK_NTSC && self.cycle == cycle::START {
            self.prevent_vbl = true;
        }
        status
    }

    // $2002 | R   | PPUSTATUS
    //       | 0-5 | Unknown (???)
    //       |   6 | Sprite0 Hit Flag, 1 = PPU rendering has hit sprite #0
    //       |     | This flag resets to 0 when VBlank starts, or CPU reads $2002
    //       |   7 | VBlank Flag, 1 = PPU is generating a Vertical Blanking Impulse
    //       |     | This flag resets to 0 when VBlank ends, or CPU reads $2002
    //
    // Non-mutating version of `read_status`.
    /// Reads $2002 PPUSTATUS without its side effects.
    #[inline(always)]
    pub fn peek_status(&self) -> u8 {
        // Only upper 3 bits are connected for this register
        (self.read_status_bits() & 0xE0) | (self.open_bus_now() & 0x1F)
    }

    // $2003 | W   | OAMADDR
    //       |     | Used to set the address in the 256-byte Sprite Memory to be
    //       |     | accessed via $2004. This address will increment by 1 after
    //       |     | each access to $2004. The Sprite Memory contains coordinates,
    //       |     | colors, and other attributes of the sprites.
    /// Writes $2003 OAMADDR, the index the next OAM access starts from.
    #[inline(always)]
    pub const fn write_oamaddr(&mut self, val: u8) {
        self.write_open_bus(val);
        self.oamaddr = val;
    }

    // $2004 | RW  | OAMDATA
    //       |     | Used to read the Sprite Memory. The address is set via
    //       |     | $2003 and increments after each access. The Sprite Memory
    //       |     | contains coordinates, colors, and other attributes of the
    //       |     | sprites.
    /// Reads $2004 OAMDATA at the current OAM address.
    #[inline(always)]
    pub fn read_oamdata(&mut self) -> u8 {
        let val = self.peek_oamdata();
        self.write_open_bus(val);
        val
    }

    // $2004 | RW  | OAMDATA
    //       |     | Used to read the Sprite Memory. The address is set via
    //       |     | $2003 and increments after each access. The Sprite Memory
    //       |     | contains coordinates, colors, and other attributes of the
    //       |     | sprites.
    // Non-mutating version of `read_oamdata`.
    /// Reads $2004 OAMDATA without side effects.
    #[inline(always)]
    pub fn peek_oamdata(&self) -> u8 {
        // Reading OAMDATA during rendering will expose OAM accesses during sprite evaluation and loading
        if self.scanline <= scanline::VISIBLE_END
            && self.mask_rendering_enabled
            && cycle::SPR_FETCH_RANGE.contains(&self.cycle)
        {
            self.secondary_oamdata[self.secondary_oamaddr as usize]
        } else {
            self.oamdata[self.oamaddr as usize]
        }
    }

    // $2004 | RW  | OAMDATA
    //       |     | Used to write the Sprite Memory. The address is set via
    //       |     | $2003 and increments after each access. The Sprite Memory
    //       |     | contains coordinates, colors, and other attributes of the
    //       |     | sprites.
    /// Writes $2004 OAMDATA at the current OAM address, incrementing it.
    pub fn write_oamdata(&mut self, mut val: u8) {
        self.write_open_bus(val);

        if self.mask_rendering_enabled && (self.on_render_line()) {
            // https://www.nesdev.org/wiki/PPU_registers#OAMDATA
            // Writes to OAMDATA during rendering do not modify values, but do perform a glitch
            // increment of OAMADDR, bumping only the high 6 bits
            self.oamaddr = self.oamaddr.wrapping_add(4);
        } else {
            if self.oamaddr & 0x03 == 0x02 {
                // Bits 2-4 of sprite attr (byte 2) are unimplemented and always read back as 0
                val &= 0xE3;
            }
            self.oamdata[self.oamaddr as usize] = val;
            self.oamaddr = self.oamaddr.wrapping_add(1);
        }
    }

    // $2005 | W   | PPUSCROLL
    //       |     | There are two scroll registers, vertical and horizontal,
    //       |     | which are both written via this port. The first value written
    //       |     | will go into the Vertical Scroll Register (unless it is >239,
    //       |     | then it will be ignored). The second value will appear in the
    //       |     | Horizontal Scroll Register. The Name Tables are assumed to be
    //       |     | arranged in the following way:
    //       |     |
    //       |     |           +-----------+-----------+
    //       |     |           | 2 ($2800) | 3 ($2C00) |
    //       |     |           +-----------+-----------+
    //       |     |           | 0 ($2000) | 1 ($2400) |
    //       |     |           +-----------+-----------+
    //       |     |
    //       |     | When scrolled, the picture may span over several Name Tables.
    //       |     | Remember, though, that because of the mirroring, there are
    //       |     | only 2 real Name Tables, not 4.
    /// Writes $2005 PPUSCROLL: X then Y, selected by the shared address latch.
    #[inline(always)]
    pub fn write_scroll(&mut self, val: u8) {
        self.write_open_bus(val);
        self.scroll.write(val);
    }

    // $2006 | W   | PPUADDR
    /// Writes $2006 PPUADDR: high byte then low, selected by the shared address latch.
    #[inline(always)]
    pub fn write_addr(&mut self, val: u8) {
        self.write_open_bus(val);
        self.scroll.write_addr(val);
    }

    /// Resets the PPU, which then has run `start` dots of line 0. A soft reset leaves VRAM and palette
    /// RAM alone, as the console does.
    pub fn reset(&mut self, kind: ResetKind, start: u16) {
        self.dots = 0;
        self.cycle = start;
        self.scanline = 0;
        self.open_bus = 0x00;
        self.open_bus_refreshed = [0; 8];

        self.reset_mask(kind);
        self.scroll.reset(kind);
        self.reset_ctrl(kind);

        self.reset_status(kind);
        self.nmi_pending = false;

        self.oam_fetch = 0x00;
        self.oam_eval_done = false;
        self.secondary_oamaddr = 0x0000;
        self.overflow_count = 0;
        self.spr_in_range = false;
        self.spr_zero_in_range = false;
        self.spr_zero_visible = false;
        self.spr_count = 0;
        self.vram_buffer = 0x00;

        if kind == ResetKind::Hard {
            self.oamaddr = 0x0000;
            self.oamdata = ConstArray::new();
        }
        self.sprites = [Sprite::new(); 8];
        self.spr_cover = ConstArray::new();
        self.prevent_vbl = false;
        self.frame_count = 0;
    }
}

/// The PPU's view of the console: everything here reaches the cartridge, so it takes the [`Bus`]
/// rather than the [`Ppu`].
impl<P: Probe> Bus<P> {
    /// Route a read on the PPU bus: pattern tables, nametables, and palette RAM on the PPU itself.
    ///
    /// The internal PPU bus, not the CPU-facing I/O latch; [`Bus::read_data`] drives that.
    #[inline]
    #[must_use]
    pub fn ppu_bus_peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.pattern(addr),
            0x2000..=0x3EFF => self.nametable(addr),
            0x3F00..=0x3FFF => self.ppu.palette.peek(addr),
            // The PPU address bus is 14 bits wide; nothing above $3FFF reaches here.
            _ => 0x00,
        }
    }

    /// Route a write on the PPU bus.
    #[inline]
    pub(crate) fn ppu_bus_write(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x3EFF => self.chr_write(addr, val),
            0x3F00..=0x3FFF => self.ppu.palette.write(addr, val),
            _ => {}
        }
    }

    /// Fold greyscale and colour emphasis into every pixel rendered since this last ran.
    ///
    /// Called where the $2001 bits are about to change and once at the end of a frame, so each run
    /// is covered by the settings it was drawn under. Neither bit is set in the overwhelming
    /// majority of frames, which is the case this exists to make free. If this frame is not being
    /// drawn only the bookkeeping moves.
    fn apply_color_bits(&mut self, through: usize) {
        let through = through.min(size::FRAME);
        if through <= self.color_bits_applied {
            return;
        }
        let (grayscale, emphasis) = (u16::from(self.ppu.mask_grayscale), self.ppu.mask_emphasis);
        if self.render && (grayscale != 0x3F || emphasis != 0) {
            for pixel in &mut self.frame[self.color_bits_applied..through] {
                *pixel = (*pixel & grayscale) | emphasis;
            }
        }
        self.color_bits_applied = through;
    }

    /// Fetch BG nametable byte.
    ///
    /// See: <https://wiki.nesdev.org/w/index.php/PPU_scrolling#Tile_and_attribute_fetching>
    #[inline]
    fn fetch_bg_nt_byte(&mut self) {
        let nametable_addr_mask = 0x0FFF; // Only need lower 12 bits
        let addr = addr::NAMETABLE_START | (self.ppu.scroll.addr() & nametable_addr_mask);
        let tile_index = u16::from(self.nametable(addr));
        self.ppu.tile_addr =
            self.ppu.ctrl_bg_select | (tile_index << 4) | (self.ppu.scroll.v >> 12);
    }

    /// Fetch BG attribute byte.
    ///
    /// See: <https://wiki.nesdev.org/w/index.php/PPU_scrolling#Tile_and_attribute_fetching>
    #[inline(always)]
    fn fetch_bg_attr_byte(&mut self) {
        let addr = self.ppu.scroll.attr_addr();
        let shift = self.ppu.scroll.attr_shift();
        self.ppu.next_palette = ((self.nametable(addr) >> shift) & 0x03) << 2;
    }

    /// Fetch 4 tiles and write out shift registers every 8th cycle.
    /// Each tile fetch takes 2 cycles.
    ///
    /// See: <https://wiki.nesdev.org/w/index.php/PPU_scrolling#Tile_and_attribute_fetching>
    #[inline(always)]
    fn bg_fetch_cycle(&mut self, cycle: u16) {
        let phase = cycle & 0x07;

        // Uses conditional branches instead of a match, because it compiles to jump table and one
        // indirect jump per rendered dot accounts for half of branch mispredicts. Each test is
        // periodic in the dot counter and is easier to predict.
        if phase & 1 == 0 {
            // Even phases don't fetch. Phase 0 is the start of a new block: increment Coarse X
            // every 8 cycles (e.g. 8 pixels) since sprites are 8x wide.
            if phase == 0 && self.ppu.mask_prev_rendering_enabled {
                self.ppu.scroll.increment_x();
                // Increment Fine Y when we reach the end of the screen
                if cycle == cycle::INC_Y {
                    self.ppu.scroll.increment_y();
                }
            }
        } else if phase < 4 {
            if phase == 1 {
                self.ppu.reload_bg_shifters();
                self.fetch_bg_nt_byte();
            } else {
                self.fetch_bg_attr_byte();
            }
        } else if phase == 5 {
            self.ppu.tile_lo = self.pattern(self.ppu.tile_addr);
        } else {
            self.ppu.tile_hi = self.pattern(self.ppu.tile_addr + 8);
        }
    }

    /// Loads one sprite slot of the next scanline (dots 260, 268, ..., 316).
    #[inline(never)]
    fn load_sprites(&mut self, cycle: u16) {
        // Local variables improve cache locality
        let scanline = self.ppu.scanline;
        let spr_count = usize::from(self.ppu.spr_count);

        let idx = (cycle - cycle::SPR_FETCH_START) as usize / 8;
        let oam_idx = idx << 2;

        if let [y, tile_index, attr, x] = self.ppu.secondary_oamdata[oam_idx..=oam_idx + 3] {
            let x = u16::from(x);
            let y = u16::from(y);
            let mut tile_index = u16::from(tile_index);
            let flip_vertical = (attr & 0x80) == 0x80;

            let height = self.ppu.ctrl_spr_height;
            // Should be in the range 0..=7 or 0..=15 depending on sprite height
            let mut line_offset = if (y..y + height).contains(&scanline) {
                scanline - y
            } else {
                0
            };
            if flip_vertical {
                line_offset = height - 1 - line_offset;
            }

            if idx >= spr_count {
                line_offset = 0;
                tile_index = 0xFF;
            }

            let tile_addr = if height == 16 {
                // Use bit 0 of tile index to determine pattern table
                let sprite_select = (tile_index & 0x01) * 0x1000;
                if line_offset >= 8 {
                    line_offset += 8;
                }
                sprite_select | ((tile_index & 0xFE) << 4) | line_offset
            } else {
                self.ppu.ctrl_spr_select | (tile_index << 4) | line_offset
            };

            if idx < spr_count {
                self.ppu.sprites[idx] = Sprite {
                    x,
                    y,
                    tile_addr,
                    tile_lo: self.pattern(tile_addr),
                    tile_hi: self.pattern(tile_addr + 8),
                    palette: ((attr & 0x03) << 2) | 0x10,
                    bg_priority: (attr & 0x20) == 0x20,
                    flip_horizontal: (attr & 0x40) == 0x40,
                };
                // Indexed by pixel x (dot - 1): the last pixel, x = 255, is dot 256.
                let x = usize::from(x);
                let bit = 1 << idx;
                for dot in &mut self.ppu.spr_cover[x..(x + 8).min(256)] {
                    *dot |= bit;
                }
            }
        }
    }

    // https://wiki.nesdev.org/w/index.php/PPU_OAM
    #[inline]
    fn spr_fetch_cycle(&mut self) {
        // OAMADDR is held at $00 (an internal reset: the CPU-facing I/O latch is untouched).
        self.ppu.oamaddr = 0x00;

        match self.ppu.cycle & 0x07 {
            // Garbage NT sprite fetch (257, 265, 273, etc.)
            // Required for proper MC-ACC IRQs (MMC3 clone)
            1 => self.fetch_bg_nt_byte(),   // Garbage NT fetch
            3 => self.fetch_bg_attr_byte(), // Garbage attr fetch
            // Cycle 260, 268, etc. This is an approximation (each tile is actually loaded in 8
            // steps (e.g from 257 to 264))
            4 => self.load_sprites(self.ppu.cycle),
            _ => (),
        }
    }

    /// The visible and pre-render scanlines: background/sprite fetches for every dot. This is
    /// the hot path - ~92% of scanlines land here.
    #[inline]
    fn clock_render_scanline(&mut self) {
        if self.ppu.cycle <= cycle::VISIBLE_END {
            if self.ppu.on_visible_line() {
                self.state.ppu.spr_eval_cycle(&mut self.sprite_range);
            }

            self.bg_fetch_cycle(self.ppu.cycle);

            if self.ppu.on_prerender_line() && self.ppu.cycle <= 8 && self.ppu.oamaddr >= 0x08 {
                // If OAMADDR is not less than eight when rendering starts, the eight bytes
                // starting at OAMADDR & 0xF8 are copied to the first eight bytes of OAM
                let addr = (self.ppu.cycle as usize) - 1;
                let oamindex = (self.ppu.oamaddr as usize & 0xF8) + addr;
                self.ppu.oamdata[addr] = self.ppu.oamdata[oamindex];
                self.sprite_range.valid = false;
            }
        } else if self.ppu.cycle <= cycle::SPR_FETCH_END {
            if self.ppu.mask_prev_rendering_enabled && self.ppu.cycle == cycle::SPR_FETCH_START {
                // Copy X bits at the start of a new line since we're going to start writing
                // new x values to t
                self.ppu.scroll.copy_x();
                self.ppu.spr_cover = ConstArray::new();
            }
            // 280..=304
            if self.ppu.on_prerender_line() && cycle::COPY_Y_RANGE.contains(&self.ppu.cycle) {
                // Y scroll bits are supposed to be reloaded during this pixel range of PRERENDER
                // if rendering is enabled
                // https://wiki.nesdev.org/w/index.php/PPU_rendering#Pre-render_scanline_.28-1.2C_261.29
                self.ppu.scroll.copy_y();
            }
            self.spr_fetch_cycle();
        } else {
            // 336
            if self.ppu.cycle <= cycle::BG_PREFETCH_END {
                self.bg_fetch_cycle(self.ppu.cycle);
            } else {
                // 337..=340: two dummy NT fetches of two dots each; the reads land on 337 and
                // 339. MMC5 counts consecutive same-address NT reads to detect scanlines, so the
                // read count here is part of the bus contract, not just filler.
                if self.ppu.cycle & 0x01 == 1 {
                    self.fetch_bg_nt_byte();
                }
            }

            self.ppu.oam_fetch = self.ppu.secondary_oamdata[0];

            if self.ppu.on_prerender_line()
                && self.ppu.cycle == cycle::ODD_SKIP
                && self.ppu.frame_is_short()
            {
                // NTSC behavior while rendering - each odd PPU frame is one clock shorter
                // (skipping from 339 over 340 to 0)
                self.ppu.cycle = cycle::END;
            }
        }
    }

    /// Advance to the next scanline. Taken once every 341 dots, so kept out of line to keep it
    /// out of the hot path's instruction footprint.
    #[cold]
    #[inline(never)]
    fn end_scanline(&mut self) {
        self.ppu.cycle = 0;
        self.ppu.scanline += 1;
        // === POST-RENDER (240/261) ===
        match self.ppu.scanline {
            scanline::POSTRENDER => {
                // Every visible scanline is done, so a consumer can ask for the buffer from here
                // (the frame counter advances a line later, with VBlank). The mark stays at the
                // end of the buffer through vblank, so a $2001 write there finds nothing
                // outstanding rather than folding the bits into the finished frame a second time.
                self.apply_color_bits(size::FRAME);
            }
            scanline::PRERENDER_NTSC => {
                // No sprite evaluation happens on the pre-render line, so its sprite fetches
                // load the dummy $FF tiles and no sprites are drawn on line 0 - not line 239's
                // evaluation for line 240. Also fixes shaking in Ninja Gaiden 3 stage 1 after
                // beating the boss. <https://www.nesdev.org/wiki/PPU_sprite_evaluation>
                self.ppu.spr_count = 0;
            }
            s if s > scanline::PRERENDER_NTSC => {
                // Wrap scanline back to 0
                self.ppu.scanline = 0;
                self.color_bits_applied = 0;
            }
            _ => (),
        }
    }

    /// Clocks the PPU a single dot, whatever state it is in.
    ///
    /// The general form of the dot loop; [`Bus::ppu_clock_to`] runs whole spans of dots through
    /// specialised paths instead and comes here only for dots those do not cover (a $2001 or
    /// $2006 update still settling).
    #[inline(never)]
    pub fn ppu_clock(&mut self) {
        // === SCANLINE TRANSITION (cycle 340) ===
        if self.ppu.cycle >= cycle::END {
            self.end_scanline();
            return;
        }

        self.ppu.cycle += 1;

        // === RENDER LINE (scanlins 0-239, 261) ===
        if self.ppu.mask_rendering_enabled && self.ppu.on_render_line() {
            self.clock_render_scanline();
        }

        self.ppu.clock_mask();
        self.ppu.scroll.delayed_update();

        // The pixel and the shift registers both want the visible dots, so the range is tested
        // once for the two of them rather than once each.
        if self.ppu.cycle <= cycle::VISIBLE_END {
            // Pixels should be put even if rendering is disabled, as this is what blanks out the
            // screen. Rendering disabled just means we don't evaluate/read bg/sprite info
            if self.ppu.on_visible_line() {
                let cycle = self.ppu.cycle;
                let (ppu, frame) = self.ppu_and_frame();
                match frame {
                    Some(frame) => ppu.render_pixel(frame, cycle),
                    None => ppu.headless_sprite_zero_hit(cycle),
                }
            }
            self.ppu.tile_shift_lo <<= 1;
            self.ppu.tile_shift_hi <<= 1;
        } else if cycle::BG_PREFETCH_RANGE.contains(&self.ppu.cycle) {
            self.ppu.tile_shift_lo <<= 1;
            self.ppu.tile_shift_hi <<= 1;
        }

        // === VBLANK / IDLE ===
        // Both edges land on dot 1, so that compare goes first and rejects 340 of every 341 dots.
        if self.ppu.cycle == cycle::VBLANK {
            if self.ppu.scanline == scanline::VBLANK_NTSC {
                self.ppu.start_vblank();
            } else if self.ppu.on_prerender_line() {
                self.ppu.stop_vblank();
            }
        }
    }

    // $2007 | RW  | PPUDATA
    /// Reads $2007 PPUDATA. Everything below the palettes returns the *previous* read's buffered
    /// value, and the address is incremented either way.
    pub fn read_data(&mut self) -> u8 {
        let addr = self.ppu.scroll.addr();
        self.ppu.increment_vram_addr();

        // Buffering quirk resulting in a dummy read for the CPU
        // for reading pre-palette data in $0000 - $3EFF
        let val = self.ppu_bus_peek(addr);
        if addr < addr::PALETTE_START {
            let buffer = self.ppu.vram_buffer;
            self.ppu.vram_buffer = val;
            self.ppu.drive_open_bus(0xFF, buffer)
        } else {
            // Set internal buffer with mirrors of nametable when reading palettes
            // Since we're reading from > $3EFF subtract $1000 to fill
            // buffer with nametable mirror data
            self.ppu.vram_buffer = self.ppu_bus_peek(addr - 0x1000);
            // A palette entry is six bits: the top two read the I/O latch.
            let entry = val & self.ppu.mask_grayscale;
            self.ppu.drive_open_bus(0x3F, entry)
        }
    }

    // $2007 | RW  | PPUDATA
    //
    // Non-mutating version of `read_data`.
    /// Reads $2007 PPUDATA without side effects.
    pub fn peek_data(&self) -> u8 {
        let addr = self.ppu.scroll.addr();
        if addr < addr::PALETTE_START {
            self.ppu.vram_buffer
        } else {
            // A palette entry is six bits: the top two read the I/O latch (as `read_data`).
            (self.ppu_bus_peek(addr) & self.ppu.mask_grayscale) | (self.ppu.open_bus_now() & 0xC0)
        }
    }

    // $2007 | RW  | PPUDATA
    /// Writes $2007 PPUDATA at the current VRAM address, incrementing it.
    pub fn write_data(&mut self, val: u8) {
        let addr = self.ppu.scroll.addr();
        self.ppu.write_open_bus(val);
        self.ppu.increment_vram_addr();
        self.ppu_bus_write(addr, val);
    }

    // $2000 | RW  | PPUCTRL
    //       | 0-1 | Name Table to show:
    //       |     |
    //       |     |           +-----------+-----------+
    //       |     |           | 2 ($2800) | 3 ($2C00) |
    //       |     |           +-----------+-----------+
    //       |     |           | 0 ($2000) | 1 ($2400) |
    //       |     |           +-----------+-----------+
    //       |     |
    //       |     | Remember, though, that because of the mirroring, there are
    //       |     | only 2 real Name Tables, not 4.
    //       |   2 | Vertical Write, 1 = PPU memory address increments by 32:
    //       |     |
    //       |     |    Name Table, VW=0          Name Table, VW=1
    //       |     |   +----------------+        +----------------+
    //       |     |   |----> write     |        | | write        |
    //       |     |   |                |        | V              |
    //       |     |
    //       |   3 | Sprite Pattern Table address, 1 = $1000, 0 = $0000
    //       |   4 | Screen Pattern Table address, 1 = $1000, 0 = $0000
    //       |   5 | Sprite Size, 1 = 8x16, 0 = 8x8
    //       |   6 | Hit Switch, 1 = generate interrupts on Hit (incorrect ???)
    //       |   7 | VBlank Switch, 1 = generate interrupts on VBlank
    /// Writes $2000 PPUCTRL: nametable select, VRAM increment, pattern table selects, sprite size
    /// and NMI enable.
    ///
    /// /NMI is VBlank AND the enable bit: setting the bit while VBlank is up raises it (an NMI
    /// after the next instruction boundary, and another each time it is toggled), clearing it
    /// drops it, cancelling an NMI whose edge the CPU has not seen yet (nesdev "NMI").
    pub fn write_ctrl(&mut self, val: u8) {
        self.ppu.write_open_bus(val);
        self.ppu.write_ctrl(val);
        self.ppu.scroll.write_nametable_select(val);
        self.ppu.nmi_pending = self.ppu.ctrl_nmi_enabled && self.ppu.status_in_vblank;
        if self.ppu.nmi_pending {
            self.irq_quiet = false;
        }
    }

    // $2001 | RW  | PPUMASK
    //       |   0 | Unknown (???)
    //       |   1 | BG Mask, 0 = don't show background in left 8 columns
    //       |   2 | Sprite Mask, 0 = don't show sprites in left 8 columns
    //       |   3 | BG Switch, 1 = show background, 0 = hide background
    //       |   4 | Sprites Switch, 1 = show sprites, 0 = hide sprites
    //       | 5-7 | Unknown (???)
    /// Writes $2001 PPUMASK: greyscale, the two left-column clips, the two render enables and
    /// colour emphasis.
    #[inline(always)]
    pub fn write_mask(&mut self, val: u8) {
        self.ppu.write_open_bus(val);
        // Settle the pixels drawn under the old greyscale/emphasis before adopting the new ones.
        self.apply_color_bits(self.ppu.rendered_through());
        self.ppu.write_mask(val);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sprite at X=248 covers pixels 248-255; the last one is dot 256 and must be drawn.
    #[test]
    fn sprite_pixels_reach_x_255() {
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        for row in 0..16 {
            bus.ppu_bus_write(0x0010 + row, 0xFF);
        }
        bus.ppu_bus_write(0x3F13, 0x30);
        for (i, v) in [100u8, 1, 0, 248].into_iter().enumerate() {
            bus.ppu.oamdata[i] = v;
        }
        for i in 4..256 {
            bus.ppu.oamdata[i] = 0xFF;
        }
        bus.write_mask(0x14);
        for _ in 0..(3 * 341 * 262) {
            bus.ppu_clock();
        }
        let frame = bus.frame();
        let row = &frame[103 * 256..104 * 256];
        let sprite = row[248];
        assert_ne!(sprite, frame[100], "the sprite shows at x=248");
        assert!(
            row[248..256].iter().all(|&p| p == sprite),
            "{:?}",
            &row[244..256]
        );
    }

    /// Sprite evaluation does not run on the pre-render line, so nothing line 239 found for
    /// line 240 may be drawn on line 0. <https://www.nesdev.org/wiki/PPU_sprite_evaluation>
    #[test]
    fn line_239_sprites_are_not_drawn_on_line_0() {
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        // Tile 1 is solid colour 3; sprite colour 3 is white.
        for row in 0..16 {
            bus.ppu_bus_write(0x0010 + row, 0xFF);
        }
        bus.ppu_bus_write(0x3F13, 0x30);
        // One sprite at Y=235: rows 236-243, still in range when line 239 evaluates line 240.
        for (i, v) in [235u8, 1, 0, 40].into_iter().enumerate() {
            bus.ppu.oamdata[i] = v;
        }
        for i in 4..256 {
            bus.ppu.oamdata[i] = 0xFF;
        }
        bus.write_mask(0x14);
        for _ in 0..(3 * 341 * 262) {
            bus.ppu_clock();
        }
        let frame = bus.frame();
        let backdrop = frame[100];
        assert_ne!(
            frame[239 * 256 + 44],
            backdrop,
            "the sprite shows on line 239"
        );
        assert!(
            (40..48).all(|x| frame[x] == backdrop),
            "line 0 must show no sprite: {:?}",
            &frame[36..52]
        );
    }

    #[test]
    fn vram_writes() {
        let mut bus = Bus::empty();
        bus.ppu.write_addr(0x23);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.write_data(0x66); // write to $2305

        assert_eq!(bus.nametable(0x2305), 0x66);
    }

    #[test]
    fn vram_reads() {
        let mut bus = Bus::empty();
        bus.write_ctrl(0x00);
        bus.ppu_bus_write(0x2305, 0x66);

        bus.ppu.write_addr(0x23);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.ppu.scroll.addr(), 0x2306);
        assert_eq!(bus.read_data(), 0x66);
        assert_eq!(bus.ppu.scroll.addr(), 0x2307);
    }

    #[test]
    fn vram_read_pagecross() {
        let mut bus = Bus::empty();
        bus.write_ctrl(0x00);
        bus.ppu_bus_write(0x21FF, 0x66);
        bus.ppu_bus_write(0x2200, 0x77);

        bus.ppu.write_addr(0x21);
        bus.ppu.write_addr(0xFF);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.read_data(), 0x66);
        assert_eq!(bus.read_data(), 0x77);
    }

    #[test]
    fn vram_read_vertical_increment() {
        let mut bus = Bus::empty();
        bus.write_ctrl(0b100);
        bus.ppu_bus_write(0x21FF, 0x66);
        bus.ppu_bus_write(0x21FF + 32, 0x77);
        bus.ppu_bus_write(0x21FF + 64, 0x88);

        bus.ppu.write_addr(0x21);
        bus.ppu.write_addr(0xFF);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.read_data(), 0x66);
        assert_eq!(bus.read_data(), 0x77);
        assert_eq!(bus.read_data(), 0x88);
    }

    // Vertical: https://wiki.nesdev.org/w/index.php/Mirroring
    //   [0x2000 A ] [0x2400 B ]
    //   [0x2800 a ] [0x2C00 b ]
    #[test]
    fn vram_vertical_mirror() {
        let mut bus = Bus::empty();

        bus.ppu.write_addr(0x20);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.write_data(0x66); // write to A at $2005

        bus.ppu.write_addr(0x2C);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.write_data(0x77); // write to b at $2C05

        bus.ppu.write_addr(0x28);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.read_data(), 0x66); // read a from $2805

        bus.ppu.write_addr(0x24);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.read_data(), 0x77); // read B from $2405
    }

    #[test]
    fn read_status_resets_latch() {
        let mut bus = Bus::empty();
        bus.ppu_bus_write(0x2305, 0x66);

        bus.ppu.write_addr(0x21);
        bus.ppu.write_addr(0x23);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.ppu.write_addr(0x05);
        bus.read_data(); // buffer read
        assert_ne!(bus.read_data(), 0x66);

        bus.ppu.read_status();

        bus.ppu.write_addr(0x23);
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.read_data(), 0x66);
    }

    #[test]
    fn vram_mirroring() {
        let mut bus = Bus::empty();
        bus.write_ctrl(0);
        bus.ppu_bus_write(0x2305, 0x66);

        bus.ppu.write_addr(0x63); // 0x6305 mirrors to 0x2305
        bus.ppu.write_addr(0x05);
        // PPU writes to $2006 are delayed by 2 PPU clocks
        bus.ppu_clock();
        bus.ppu_clock();
        bus.read_data(); // buffer read
        assert_eq!(bus.ppu.scroll.addr(), 0x2306);
        assert_eq!(bus.read_data(), 0x66);
        assert_eq!(bus.ppu.scroll.addr(), 0x2307);
    }

    #[test]
    fn read_status_resets_vblank() {
        let mut bus = Bus::empty();
        bus.ppu.set_in_vblank(true);

        let status = bus.ppu.read_status();
        assert_eq!(status >> 7, 1);
        assert_eq!(bus.ppu.read_status_bits() >> 7, 0);
    }

    /// A frame ends when VBlank starts: line 241, dot 1, with the frame drawn and the NMI handler
    /// still to run. Both the dot loop and the span catch-up land on it.
    #[test]
    fn frame_ends_when_vblank_starts() {
        let mut bus = Bus::empty();
        for _ in 0..3 {
            let frame = bus.ppu.frame_number();
            while bus.ppu.frame_number() == frame {
                bus.ppu_clock();
            }
            assert_eq!((bus.ppu.scanline, bus.ppu.cycle), (241, 1));
        }
        let frame = bus.ppu.frame_number();
        let mut dots = bus.ppu.dots;
        while bus.ppu.frame_number() == frame {
            dots += 1;
            bus.ppu_clock_to(dots);
        }
        assert_eq!((bus.ppu.scanline, bus.ppu.cycle), (241, 1));
    }

    /// Peeking $2007 at a palette address gives what reading it gives: the palette entry, not
    /// the nametable byte under it that the read only buffers.
    #[test]
    fn peek_data_matches_read_data_on_the_palette() {
        let mut bus = Bus::empty();
        bus.ppu_bus_write(0x3F01, 0x2A);
        bus.ppu_bus_write(0x2F01, 0x55);
        bus.ppu.scroll.v = 0x3F01;
        let peeked = bus.peek_data();
        assert_eq!(peeked & 0x3F, 0x2A);
        assert_eq!(peeked, bus.read_data());
    }

    #[test]
    fn sprite_zero_hit_headless_visible_cycle() {
        let mut bus = Bus::empty();
        bus.write_mask(0x18);
        bus.render = false;
        bus.ppu.scanline = 0;
        bus.ppu.cycle = 10;
        bus.ppu.scroll.fine_x = 0;

        bus.ppu.tile_shift_lo = 0x8000;
        bus.ppu.tile_shift_hi = 0x0000;

        bus.ppu.spr_zero_visible = true;
        bus.ppu.spr_cover[8..16].fill(1 << 0);

        bus.ppu.sprites[0].x = 8;
        bus.ppu.sprites[0].tile_lo = 0b0100;
        bus.ppu.sprites[0].tile_hi = 0b0000;
        bus.ppu.sprites[0].flip_horizontal = true;
        bus.ppu.sprites[0].bg_priority = false;

        bus.ppu_clock();

        assert!(bus.ppu.status_spr_zero_hit);
    }

    #[test]
    fn oam_read_write() {
        let mut bus = Bus::empty();
        bus.ppu.write_oamaddr(0x10);
        bus.ppu.write_oamdata(0x66);
        bus.ppu.write_oamdata(0x77);

        bus.ppu.write_oamaddr(0x10);
        assert_eq!(bus.ppu.read_oamdata(), 0x66);

        bus.ppu.write_oamaddr(0x11);
        assert_eq!(bus.ppu.read_oamdata(), 0x77);
    }

    /// The deadline is the first cycle at whose end an edge of VBlank or the RAM's copy is due, from every dot of long and short frames
    /// and with every place of the dot in its cycle: never too late, and a cycle early only where a dot may be left out.
    #[test]
    fn the_deadline_from_every_dot() {
        for rendering in [false, true] {
            let mut bus = Bus::empty();
            bus.write_mask(if rendering { 0x1E } else { 0 });
            let (mut deadlines, mut edges) = (Vec::new(), Vec::new());
            while bus.ppu.frame_number() < 8 {
                let was = bus.ppu.status_in_vblank;
                bus.ppu_clock();
                bus.ppu.dots += 1;
                if bus.ppu.status_in_vblank != was {
                    edges.push((bus.ppu.dots, !was));
                }
                let deadline = [false, true].map(|copy_due| {
                    bus.ram_copy_due = copy_due;
                    bus.set_ppu_deadline();
                    bus.ppu_deadline
                });
                deadlines.push((bus.ppu.dots, bus.ppu.scanline, deadline));
            }
            let cycle_with = |dot: u64| (dot + 1).div_ceil(3);
            let last_start = edges.iter().rfind(|(_, start)| *start).expect("a VBlank").0;
            let mut early = 0;
            for (now, line, deadline) in deadlines.into_iter().filter(|(now, ..)| *now < last_start) {
                let edge = edges.iter().find(|(at, _)| *at > now).expect("another edge").0;
                let start = edges.iter().find(|(at, start)| *at > now && *start).expect("another VBlank").0;
                for (deadline, due) in deadline.into_iter().zip([edge, edge.min(now.max(start - 2))]) {
                    let want = cycle_with(due);
                    assert!(deadline <= want, "dot {now}, line {line}: deadline {deadline}, due in {want}");
                    if deadline < want {
                        assert!(deadline + 1 == want && matches!(line, 241 | 261), "dot {now}, line {line}: {deadline} for {want}");
                        early += 1;
                    }
                }
            }
            assert!(early < 8 * 341, "{early} are early");
        }
    }

    /// Every other frame leaves out a dot while rendering is on. The first one to do so has the second pre-render line after
    /// power-on.
    #[test]
    fn the_second_pre_render_line_is_the_first_short_one() {
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        bus.write_mask(0x1E);
        let mut frame_dots = || {
            let frame = bus.ppu.frame_number();
            (1..).find(|_| {
                bus.ppu_clock();
                bus.ppu.frame_number() != frame
            })
        };
        frame_dots();
        let lens: Vec<u32> = (0..6).filter_map(|_| frame_dots()).collect();
        let (long, short) = (341 * 262, 341 * 262 - 1);
        assert_eq!(lens, [long, short, long, short, long, short]);
    }

    /// NTSC odd frames skip the pre-render line's last dot only while rendering is enabled
    /// (nesdev "PPU frame timing"): with it off, every frame is 341 * 262 dots.
    #[test]
    fn odd_frames_keep_every_dot_with_rendering_off() {
        let mut bus = Bus::empty();
        bus.reset(ResetKind::Hard, crate::bus::PowerOn::default());
        let mut frame_dots = || {
            let start = bus.ppu.frame_number();
            let mut dots = 0u32;
            while bus.ppu.frame_number() == start {
                bus.ppu_clock();
                dots += 1;
            }
            dots
        };
        frame_dots();
        let lens: Vec<u32> = (0..4).map(|_| frame_dots()).collect();
        assert_eq!(lens, [341 * 262; 4]);
    }
}
