//! Digests of the machine by parts, so that two runs can be compared frame by frame and a difference names what differs.
//!
//! They are made of the values, each written the same way whatever its place in memory or in a state file. So a change of layout
//! leaves them as they are, and only a change of what is emulated moves them.

use crate::{
    apu::{Apu, dmc::Dmc, frame_counter::FrameCounter, length_counter::LengthCounter},
    bus::State,
    cpu::Cpu,
    dma::Dma,
    input::Input,
    machine::MachineState,
    ppu::{Ppu, scroll::Scroll, sprite::Sprite},
};

/// The parts, in the order of [`MachineState::digests`].
pub const PARTS: [&str; 9] = ["cpu", "ram", "ppu", "sprites", "palette", "nametables", "chr", "apu", "board"];

/// Takes values in, each with its full width in little-endian order.
#[derive(Default)]
struct Digest(sha1_smol::Sha1);

impl Digest {
    fn bytes(mut self, bytes: &[u8]) -> Self {
        self.0.update(bytes);
        self
    }

    fn values<const N: usize>(self, values: [u64; N]) -> Self {
        values.iter().fold(self, |digest, value| digest.bytes(&value.to_le_bytes()))
    }

    fn finish(self) -> u64 {
        let sha1 = self.0.digest().bytes();
        u64::from_be_bytes(sha1[..8].try_into().expect("8 bytes"))
    }
}

macro_rules! values {
    ($($value:expr),* $(,)?) => { [$(u64::from($value)),*] };
}

impl MachineState {
    /// The first 64 bits of the SHA-1 of each of [`PARTS`].
    #[must_use]
    pub fn digests(&self) -> [u64; PARTS.len()] {
        self.0.digests()
    }

    /// One digest of the whole machine.
    #[must_use]
    pub fn digest(&self) -> u64 {
        Digest::default().values(self.digests()).finish()
    }

    /// The same as if the bytes of RAM that are `free` were 0. Two states with equal ones go on alike as long as nobody reads those bytes before writing them.
    #[must_use]
    pub fn digest_without(&self, free: impl Fn(usize) -> bool) -> u64 {
        let mut state = *self;
        (0..0x800).filter(|at| free(*at)).for_each(|at| state.0.wram[at] = 0);
        state.digest()
    }
}

impl State {
    /// [`MachineState::digests`].
    pub(crate) fn digests(&self) -> [u64; PARTS.len()] {
        let Self { cpu, ppu, bank, chr, ciram, apu, input, dma, power_on, wram, open_bus, jammed } = self;

        let Cpu { cycle, pc, sp, acc, x, y, status, irq_flags } = *cpu;
        let cpu = Digest::default().values(values![
            cycle,
            pc,
            sp,
            acc,
            x,
            y,
            status.bits(),
            irq_flags.bits(),
            *open_bus,
            *jammed
        ]);

        let Dma { halt, sample, wanted, abort_at, sprites } = *dma;
        let Apu { clock, frame_counter, pulse1, pulse2, triangle, noise, dmc, should_clock, frame_irq_falls_at } = *apu;
        let FrameCounter { step, mode, write_buffer, write_delay, block_counter, cycle, inhibit_irq, irq_pending } =
            frame_counter;
        let mut apu = Digest::default()
            .values(values![halt, sample as u8, wanted as u8, abort_at, sprites.is_some(), sprites.unwrap_or(0)])
            .values(values![
                clock,
                should_clock,
                frame_irq_falls_at,
                step as u32,
                mode,
                write_buffer.is_some(),
                write_buffer.unwrap_or(0)
            ])
            .values(values![write_delay, block_counter, cycle, inhibit_irq, irq_pending]);
        for LengthCounter { enabled, halt, new_halt, counter, previous_counter, reload } in
            [pulse1, pulse2, triangle, noise]
        {
            apu = apu.values(values![enabled, halt, new_halt, counter, previous_counter, reload]);
        }
        let Dmc {
            tick,
            last_tick,
            period,
            bits_remaining,
            irq_enabled,
            loops,
            irq_pending,
            buffer_empty,
            addr,
            sample_addr,
            bytes_remaining,
            sample_length,
            start_at,
            stop_at,
            loaded_at,
            request,
            late_chip,
            slow_load,
            keeps_late_byte,
        } = dmc;
        let apu = apu
            .values(values![tick, last_tick, period, bits_remaining, irq_enabled, loops, irq_pending, buffer_empty])
            .values(values![addr, sample_addr, bytes_remaining, sample_length, start_at, stop_at, loaded_at])
            .values(values![request.map_or(0, |request| request as u8 + 1), late_chip, slow_load, keeps_late_byte]);

        let Input { shift, read_at, strobe, written } = *input;
        let (level, at) = written.unwrap_or((false, 0));
        let board = Digest::default()
            .values(values![*bank, shift[0], shift[1], read_at[0], read_at[1], strobe, written.is_some(), level, at])
            .values(values![power_on.ppu_lead, power_on.first_get, power_on.first_dmc_tick, power_on.late_chip]);

        let (ppu, sprites, palette) = ppu_digests(ppu);
        [
            cpu.finish(),
            Digest::default().bytes(wram.as_slice()).finish(),
            ppu,
            sprites,
            palette,
            Digest::default().bytes(ciram.as_slice()).finish(),
            Digest::default().bytes(chr.as_slice()).finish(),
            apu.finish(),
            board.finish(),
        ]
    }
}

/// The PPU's registers, its sprites, its palette.
fn ppu_digests(ppu: &Ppu) -> (u64, u64, u64) {
    let Ppu {
        dots,
        scanline,
        cycle,
        mask_min_draw_bg_cycle,
        mask_min_draw_spr_cycle,
        mask_rendering_enabled,
        mask_prev_rendering_enabled,
        mask_pending_rendering_update,
        status_spr_zero_hit,
        status_spr_overflow,
        status_in_vblank,
        ctrl_bg_select,
        ctrl_spr_select,
        ctrl_spr_height,
        ctrl_vram_increment,
        ctrl_master_slave,
        ctrl_nmi_enabled,
        scroll,
        tile_shift_lo,
        tile_shift_hi,
        tile_addr,
        tile_lo,
        tile_hi,
        open_bus,
        curr_palette,
        prev_palette,
        next_palette,
        mask_emphasis,
        mask_grayscale,
        mask_bits,
        spr_in_range,
        spr_zero_in_range,
        secondary_oamaddr,
        oam_eval_done,
        oamaddr_lo,
        oamaddr_hi,
        oam_fetch,
        oamaddr,
        spr_zero_visible,
        spr_count,
        overflow_count,
        frame_count,
        palette,
        secondary_oamdata,
        sprites,
        spr_cover,
        oamdata,
        nmi_pending,
        vram_buffer,
        prevent_vbl,
        open_bus_refreshed,
    } = ppu;
    let Scroll { v, delay_v, t, fine_x, write_latch, delay_v_cycles } = *scroll;
    let registers = Digest::default()
        .values(values![*dots, *scanline, *cycle, *frame_count, *nmi_pending, *prevent_vbl, *vram_buffer, *open_bus])
        .values(*open_bus_refreshed)
        .values(values![
            *mask_min_draw_bg_cycle,
            *mask_min_draw_spr_cycle,
            *mask_rendering_enabled,
            *mask_prev_rendering_enabled
        ])
        .values(values![*mask_pending_rendering_update, *mask_emphasis, *mask_grayscale, mask_bits.bits()])
        .values(values![*status_spr_zero_hit, *status_spr_overflow, *status_in_vblank])
        .values(values![
            *ctrl_bg_select,
            *ctrl_spr_select,
            *ctrl_spr_height,
            *ctrl_vram_increment,
            *ctrl_master_slave,
            *ctrl_nmi_enabled
        ])
        .values(values![v, delay_v, t, fine_x, write_latch, delay_v_cycles])
        .values(values![
            *tile_shift_lo,
            *tile_shift_hi,
            *tile_addr,
            *tile_lo,
            *tile_hi,
            *curr_palette,
            *prev_palette,
            *next_palette
        ]);
    let mut line = Digest::default()
        .bytes(oamdata.as_slice())
        .bytes(secondary_oamdata.as_slice())
        .bytes(spr_cover.as_slice())
        .values(values![
            *spr_in_range,
            *spr_zero_in_range,
            *secondary_oamaddr,
            *oam_eval_done,
            *oamaddr_lo,
            *oamaddr_hi
        ])
        .values(values![*oam_fetch, *oamaddr, *spr_zero_visible, *spr_count, *overflow_count]);
    for Sprite { x, y, tile_addr, tile_lo, tile_hi, palette, bg_priority, flip_horizontal } in *sprites {
        line = line.values(values![x, y, tile_addr, tile_lo, tile_hi, palette, bg_priority, flip_horizontal]);
    }
    (registers.finish(), line.finish(), Digest::default().bytes(palette.bytes()).finish())
}
