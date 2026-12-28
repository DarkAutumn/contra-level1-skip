//! A [`MachineState`] as a file, and the check of everything in it.
//!
//! | Bytes | |
//! |---|---|
//! | 8 | `CTRSTATE` |
//! | 2 | [`VERSION`], little-endian like the length |
//! | 20 | SHA-1 of the program |
//! | 4 | length of the body |
//! | | the body: the state as `postcard` writes it |
//! | 20 | SHA-1 of everything before |
//!
//! A file is refused if it is of another version or program, if a single bit of it changed, if its length is wrong by a byte, or if a
//! value in it is one that no console can have. The last is for files with a right checksum that some
//! other program wrote: the emulation relies on those ranges and does not test them again.

use crate::{
    apu::{
        Apu,
        dmc::{Dmc, Request},
        frame_counter::FrameCounter,
    },
    bus::State,
    cpu::{Cpu, IrqFlags},
    dma::{Dma, Step},
    input::Input,
    machine::{MachineState, Rom},
    ppu::{Ppu, scroll::Scroll},
};

const MAGIC: &[u8; 8] = b"CTRSTATE";
/// Goes up with every change of what the body holds.
pub const VERSION: u16 = 1;
const HEADER: usize = 34;
const SHA1: usize = 20;

/// Why a state file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateFileError {
    /// It doesn't begin like one, or is too short to be one.
    NotAState,
    /// It has another version.
    Version(u16),
    /// It is of a console with another program, which has this SHA-1.
    OtherRom([u8; 20]),
    /// It has more or fewer bytes than it says.
    Length,
    /// Something in it changed.
    Checksum,
    /// The body doesn't hold a state.
    Body,
    /// A value that no console can have.
    Value(&'static str),
}

impl std::fmt::Display for StateFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAState => f.write_str("not a state file"),
            Self::Version(version) => write!(f, "a state file of version {version}, and this is version {VERSION}"),
            Self::OtherRom(sha1) => {
                f.write_str("the state of a console with another ROM, whose program has SHA-1 ")?;
                sha1.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
            Self::Length => f.write_str("the state file has the wrong length"),
            Self::Checksum => f.write_str("the state file is damaged: its checksum is wrong"),
            Self::Body => f.write_str("the state file has the right checksum but doesn't hold a state"),
            Self::Value(what) => write!(f, "the state file holds an impossible value: {what}"),
        }
    }
}

impl std::error::Error for StateFileError {}

fn sha1(bytes: &[u8]) -> [u8; SHA1] {
    sha1_smol::Sha1::from(bytes).digest().bytes()
}

impl MachineState {
    /// The file for this state of a console with `rom`.
    pub fn to_file(&self, rom: &Rom) -> Vec<u8> {
        let body = postcard::to_allocvec(&self.0).expect("the state has nothing that can't be written");
        let mut file = Vec::with_capacity(HEADER + body.len() + SHA1);
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&VERSION.to_le_bytes());
        file.extend_from_slice(&rom.sha1());
        file.extend_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend_from_slice(&body);
        file.extend_from_slice(&sha1(&file));
        file
    }

    /// The state in a file, for a console with `rom`.
    pub fn from_file(file: &[u8], rom: &Rom) -> Result<Self, StateFileError> {
        if file.len() < HEADER + SHA1 || &file[..8] != MAGIC {
            return Err(StateFileError::NotAState);
        }
        let version = u16::from_le_bytes([file[8], file[9]]);
        if version != VERSION {
            return Err(StateFileError::Version(version));
        }
        let length = u32::from_le_bytes([file[30], file[31], file[32], file[33]]);
        if file.len() - HEADER - SHA1 != length as usize {
            return Err(StateFileError::Length);
        }
        let (content, checksum) = file.split_at(file.len() - SHA1);
        if sha1(content) != checksum {
            return Err(StateFileError::Checksum);
        }
        let program: [u8; 20] = file[10..30].try_into().expect("20 bytes");
        if program != rom.sha1() {
            return Err(StateFileError::OtherRom(program));
        }
        match postcard::take_from_bytes::<State>(&content[HEADER..]) {
            Ok((state, [])) => {
                check(&state).map_err(StateFileError::Value)?;
                Ok(Self(state))
            }
            _ => Err(StateFileError::Body),
        }
    }
}

/// Tests every value that indexes something, counts down, or has to agree with another. Each struct is taken apart by name,
/// so that a new field can't be forgotten here.
fn check(state: &State) -> Result<(), &'static str> {
    let State { cpu, ppu, bank, chr: _, ciram: _, apu, input, dma, power_on, wram: _, open_bus: _, jammed: _ } = state;
    let ensure = |ok: bool, what: &'static str| if ok { Ok(()) } else { Err(what) };

    let Cpu { cycle, pc: _, sp: _, acc: _, x: _, y: _, status: _, irq_flags } = cpu;
    let now = *cycle;
    // Every sum with a time in it stays far from the end of 64 bits.
    ensure((7..1 << 48).contains(&now), "the CPU's cycle")?;
    ensure(irq_flags.difference(IrqFlags::all()).is_empty(), "the CPU's interrupt flags")?;
    ensure(*bank < 8, "the bank")?;
    power_on.validate()?;

    let Dma { halt, sample, wanted, abort_at, sprites } = dma;
    ensure(matches!(sample, Step::Idle | Step::Halt), "a sample DMA at work between two instructions")?;
    ensure(*halt || (*sample == Step::Idle && sprites.is_none()), "a DMA that doesn't stop the CPU")?;
    ensure(*abort_at <= now + 1, "when a DMA is given up")?;
    ensure(*wanted != Request::Abort, "a DMA for nothing")?;

    let Input { shift: _, read_at, strobe: _, written } = input;
    ensure(written.is_none(), "a pad strobe under way")?;
    ensure(read_at.iter().all(|at| *at <= now), "when a pad was read")?;

    let Apu {
        clock,
        frame_counter,
        pulse1: _,
        pulse2: _,
        triangle: _,
        noise: _,
        dmc,
        should_clock: _,
        frame_irq_falls_at,
    } = apu;
    ensure(*clock == now, "the APU's clock")?;
    ensure(*frame_irq_falls_at == 0 || (now + 1..=now + 2).contains(frame_irq_falls_at), "when the frame IRQ falls")?;
    let FrameCounter { step, mode, write_buffer, write_delay, block_counter, cycle, inhibit_irq: _, irq_pending: _ } =
        frame_counter;
    ensure(*step < 6 && *mode < 2, "the frame counter's step")?;
    ensure(*cycle < frame_counter.step_end(), "the frame counter's cycle")?;
    ensure(*block_counter <= 2 && *write_delay <= 4, "the frame counter's delays")?;
    ensure(write_buffer.is_none() || *write_delay > 0, "a write to the frame counter that never lands")?;

    let Dmc {
        tick,
        last_tick,
        period,
        bits_remaining,
        irq_enabled: _,
        loops: _,
        irq_pending: _,
        buffer_empty: _,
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
    ensure((0..16).any(|rate| Dmc::period(rate) == *period), "the sample timer's period")?;
    ensure((now + 1..=(now + 428).max(power_on.first_dmc_tick)).contains(tick), "the sample timer's next tick")?;
    ensure(*last_tick <= now, "the sample timer's last tick")?;
    ensure((1..=8).contains(bits_remaining), "the bits of the output cycle")?;
    ensure(*addr >= 0x8000 && *sample_addr >= 0xC000 && sample_addr % 0x40 == 0, "the sample's address")?;
    ensure(sample_length % 16 == 1 && *sample_length <= 0xFF1 && *bytes_remaining <= 0xFF1, "the sample's length")?;
    ensure(
        *start_at == 0 || (now + 1..=now + if *slow_load { 5 } else { 3 }).contains(start_at),
        "when a sample starts",
    )?;
    ensure(*stop_at <= now + 3 && *loaded_at <= now, "when a sample stopped")?;
    ensure(request.is_none(), "a sample request that nobody took")?;
    let chip = (*late_chip, *slow_load, *keeps_late_byte);
    ensure(chip == (power_on.late_chip, power_on.slow_load, power_on.keeps_late_byte), "the CPU's revision")?;

    check_ppu(ppu, now).map_or(Ok(()), Err)
}

/// What is wrong with the PPU, if anything.
fn check_ppu(ppu: &Ppu, now: u64) -> Option<&'static str> {
    let mut derived = *ppu;
    derived.update_draw_thresholds();
    derived.update_emphasis();
    let Scroll { v, delay_v, t, fine_x, write_latch: _, delay_v_cycles } = ppu.scroll;
    let select = |table: u16| table == 0 || table == 0x1000;
    let palette = |p: u8| p <= 0x0C && p.is_multiple_of(4);
    let sprite = |s: &crate::ppu::sprite::Sprite| {
        s.x < 256 && s.y < 256 && s.tile_addr < 0x2000 && (0x07..0x20).contains(&s.palette)
    };
    let rules = [
        (ppu.dots == 3 * now - 1, "the PPU's clock"),
        (ppu.scanline <= 261 && ppu.cycle <= 340, "the PPU's place in the picture"),
        (
            ppu.frame_count < 1 << 48 && ppu.open_bus_refreshed.iter().all(|frame| *frame <= ppu.frame_count),
            "the PPU's frame",
        ),
        (select(ppu.ctrl_bg_select) && select(ppu.ctrl_spr_select), "the pattern tables"),
        (matches!(ppu.ctrl_spr_height, 8 | 16) && ppu.ctrl_master_slave < 2, "the sprites' height"),
        (ppu.mask_grayscale == if ppu.mask_bits.bits() & 1 == 0 { 0x3F } else { 0x30 }, "the grey mask"),
        (
            (ppu.mask_min_draw_bg_cycle, ppu.mask_min_draw_spr_cycle, ppu.mask_emphasis)
                == (derived.mask_min_draw_bg_cycle, derived.mask_min_draw_spr_cycle, derived.mask_emphasis),
            "what follows from the PPU's mask",
        ),
        (v < 0x8000 && t < 0x8000 && delay_v < 0x8000 && fine_x < 8 && delay_v_cycles <= 2, "the scroll registers"),
        (ppu.tile_addr < 0x2000, "the tile"),
        (palette(ppu.curr_palette) && palette(ppu.prev_palette) && palette(ppu.next_palette), "the tiles' palettes"),
        (ppu.spr_count <= 8 && ppu.secondary_oamaddr <= 0x20, "the sprites of the line"),
        (ppu.oamaddr_lo < 4 && ppu.oamaddr_hi < 64 && ppu.overflow_count <= 3, "the sprite evaluation"),
        (ppu.sprites.iter().all(sprite), "a sprite of the line"),
        (ppu.palette.bytes().iter().all(|colour| *colour < 0x40), "the palette"),
    ];
    rules.iter().find(|(ok, _)| !ok).map(|(_, what)| *what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Console, PowerOn,
        programs::{Random, pads, program},
    };
    use std::sync::Arc;

    fn rom(seed: u64) -> Arc<Rom> {
        Rom::other(&program(seed)).expect("a program")
    }

    /// A console after some frames of a program that plays samples.
    fn console(frames: usize) -> Console {
        let mut console = Console::power_on(rom(3), PowerOn::phase(1, true));
        for pads in pads(3, frames) {
            console.run_frame(pads, false).unwrap();
        }
        console
    }

    /// The file with this body and a right checksum.
    fn with_body(file: &[u8], change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let mut body = file[HEADER..file.len() - SHA1].to_vec();
        change(&mut body);
        let mut file = file[..HEADER].to_vec();
        file[30..34].copy_from_slice(&(body.len() as u32).to_le_bytes());
        file.extend(body);
        let checksum = sha1(&file);
        file.extend(checksum);
        file
    }

    /// The file of a busy console. If this fails because the state has other fields or another order, raise [`VERSION`] and
    /// put the new values here. If only the emulation behaves differently, the values are enough.
    #[test]
    fn the_layout_is_pinned() {
        let console = console(40);
        let file = console.snapshot().to_file(console.rom());
        let pinned = (VERSION, file.len(), sha1_smol::Sha1::from(&file).digest().to_string());
        assert_eq!(pinned, (1, 13153, "2fe7ee1b506ff724e9a171bf918402bfaa0f8d51".to_owned()));
        assert_eq!(size_of::<MachineState>(), 13352);
    }

    /// A restored machine goes on as the one that was saved, as a copy and through a file, whatever the console did before.
    #[test]
    fn a_restored_state_goes_on_as_if_nothing_had_been() {
        let (mut nmis, mut irqs, mut strobes, mut samples) = (0, 0, 0, 0);
        for seed in [0, 1, 3, 4, 7, 11] {
            let rom = rom(seed);
            let [mut original, mut copied, mut loaded] =
                [0, 1, 2].map(|lead| Console::power_on(rom.clone(), PowerOn::phase(lead, false)));
            for pads in pads(seed, 60) {
                let state = original.snapshot();
                let file = state.to_file(&rom);
                let from_file = MachineState::from_file(&file, &rom).expect("a good file");
                assert_eq!(from_file.to_file(&rom), file, "the same state makes the same file");
                copied.restore(&state);
                loaded.restore(&from_file);
                for console in [&mut original, &mut copied, &mut loaded] {
                    console.run_frame(pads, true).unwrap();
                }
                for other in [&copied, &loaded] {
                    let frame = original.frame() - 1;
                    assert_eq!(other.snapshot().digests(), original.snapshot().digests(), "seed {seed}, frame {frame}");
                    assert!(other.frame_ram() == original.frame_ram() && other.pixels() == original.pixels());
                }
                let State { cpu, input, apu, .. } = state.0;
                nmis += u32::from(cpu.irq_flags.contains(IrqFlags::PREV_NMI));
                irqs += u32::from(cpu.irq_flags.contains(IrqFlags::PREV_RUN_IRQ) || apu.irq_pending());
                strobes += u32::from(input.strobe);
                samples += u32::from(apu.dmc.bytes_remaining > 0);
            }
        }
        // `frames.rs` has the states with a DMA that waits or is given up.
        let counts = [nmis, irqs, strobes, samples];
        assert!(counts.iter().all(|count| *count > 5), "NMIs, IRQs, strobes, samples under way: {counts:?}");
    }

    /// Two states that a crashed game can get into, or that only a file can hold.
    #[test]
    fn a_state_at_the_edge_of_what_there_is() {
        let start = console(20);
        let rom = start.rom().clone();
        let good = start.snapshot();
        let reload = |state: &State| MachineState::from_file(&MachineState(*state).to_file(&rom), &rom);
        // Reads of $2007 with the address at its end.
        for (step, v) in [(false, 0x7FFF), (true, 0x7FE5)] {
            let mut bus = crate::bus::Bus::empty();
            bus.state = good.0;
            bus.state.ppu.scroll.v = v;
            bus.state.ppu.ctrl_vram_increment = step;
            bus.write_mask(0);
            bus.ppu_clock();
            bus.ppu_clock();
            bus.cpu_bus_read(0x2007);
            assert_eq!(bus.ppu.scroll.v, if step { 0x0005 } else { 0 });
            bus.state.ppu.dots = good.0.ppu.dots;
            assert!(reload(&bus.state).is_ok());
        }
        // One dot and two before VBlank: the RAM of the frame is due before the first cycle.
        for (scanline, cycle) in [(241, 0), (240, 340)] {
            let mut state = good.0;
            (state.ppu.scanline, state.ppu.cycle) = (scanline, cycle);
            let mut console = console(1);
            console.restore(&reload(&state).expect("a state that can be"));
            let ram = *console.ram();
            console.run_frame([0; 2], false).unwrap();
            assert_eq!(console.frame_ram(), Some(&ram));
            console.run_frame([0; 2], false).unwrap();
        }
    }

    /// Every bound that [`check`] has: a state at it is accepted and runs, and one beyond it is refused.
    #[test]
    fn every_value_is_checked() {
        type Set = fn(&mut State, u64);
        #[rustfmt::skip]
        const RULES: &[(&str, Set, &[u64], &[u64])] = &[
            // What it changes, and values that are possible and impossible. Times are counted from the CPU's cycle.
            ("bank", |s, v| s.bank = v as u8, &[0, 7], &[8, 255]),
            ("interrupt flags", |s, v| s.cpu.irq_flags = IrqFlags::from_bits_retain(v as u8), &[0], &[0x20, 0x80]),
            ("PPU lead", |s, v| s.power_on.ppu_lead = v as u16, &[2, 342], &[0, 1, 343]),
            ("DMA step", |s, v| (s.dma.halt, s.dma.sample) = (true, if v == 0 { Step::Halt } else if v == 1 { Step::Dummy } else { Step::Read }), &[0], &[1, 2]),
            ("DMA that doesn't halt", |s, v| (s.dma.halt, s.dma.sample, s.dma.sprites) = (v == 0, Step::Idle, Some(2)), &[0], &[1]),
            ("DMA given up", |s, v| (s.dma.halt, s.dma.abort_at) = (true, s.cpu.cycle + v), &[0, 1], &[2]),
            ("pad read", |s, v| s.input.read_at[1] = s.cpu.cycle + v, &[0], &[1]),
            ("strobe under way", |s, v| s.input.written = (v == 1).then_some((true, s.cpu.cycle + 1)), &[0], &[1]),
            ("APU clock", |s, v| s.apu.clock = s.cpu.cycle + v, &[0], &[1]),
            ("frame IRQ's fall", |s, v| s.apu.frame_irq_falls_at = if v == 9 { 0 } else { s.cpu.cycle + v }, &[1, 2, 9], &[0, 3]),
            ("step", |s, v| (s.apu.frame_counter.step, s.apu.frame_counter.cycle) = (v as usize, 0), &[0, 5], &[6]),
            ("mode", |s, v| s.apu.frame_counter.mode = v as u8, &[0, 1], &[2]),
            ("step's cycle", |s, v| (s.apu.frame_counter.step, s.apu.frame_counter.cycle) = (0, first_step(s) - 1 + v as u32), &[0], &[1]),
            ("block counter", |s, v| s.apu.frame_counter.block_counter = v as u8, &[0, 2], &[3]),
            ("write delay", |s, v| (s.apu.frame_counter.write_buffer, s.apu.frame_counter.write_delay) = (Some(0), v as u8), &[1, 4], &[0, 5]),
            ("sample period", |s, v| s.apu.dmc.period = v as u16, &[54, 428], &[0, 55]),
            ("sample tick", |s, v| s.apu.dmc.tick = s.cpu.cycle + v, &[1, 428], &[0, 429]),
            ("last tick", |s, v| s.apu.dmc.last_tick = s.cpu.cycle + v, &[0], &[1]),
            ("bits", |s, v| s.apu.dmc.bits_remaining = v as u8, &[1, 8], &[0, 9]),
            ("address", |s, v| s.apu.dmc.addr = v as u16, &[0x8000, 0xFFFF], &[0x7FFF]),
            ("sample's address", |s, v| s.apu.dmc.sample_addr = v as u16, &[0xC000, 0xFFC0], &[0xBFC0, 0xC001]),
            ("sample's length", |s, v| s.apu.dmc.sample_length = v as u16, &[1, 0xFF1], &[0, 2, 0x1001]),
            ("bytes left", |s, v| s.apu.dmc.bytes_remaining = v as u16, &[0, 0xFF1], &[0xFF2]),
            ("start", |s, v| s.apu.dmc.start_at = s.cpu.cycle + v, &[1, 3], &[0, 4]),
            ("stop", |s, v| s.apu.dmc.stop_at = s.cpu.cycle + v, &[0, 3], &[4]),
            ("loaded", |s, v| s.apu.dmc.loaded_at = s.cpu.cycle + v, &[0], &[1]),
            ("request", |s, v| s.apu.dmc.request = (v == 1).then_some(crate::apu::dmc::Request::Load), &[0], &[1]),
            ("start on a slow chip", |s, v| (s.power_on.slow_load, s.apu.dmc.slow_load, s.apu.dmc.start_at) = (true, true, s.cpu.cycle + v), &[1, 5], &[0, 6]),
            ("DMA for nothing", |s, v| s.dma.wanted = if v == 0 { Request::Again } else { Request::Abort }, &[0], &[1]),
            ("slow chip", |s, v| s.apu.dmc.slow_load = v == 1, &[0], &[1]),
            ("late byte", |s, v| s.apu.dmc.keeps_late_byte = v == 1, &[0], &[1]),
            ("chip", |s, v| s.apu.dmc.late_chip = v == 0, &[0], &[1]),
            ("dots", |s, v| s.ppu.dots = 3 * s.cpu.cycle - 1 + v, &[0], &[1]),
            ("line", |s, v| s.ppu.scanline = v as u16, &[0, 261], &[262]),
            ("dot", |s, v| s.ppu.cycle = v as u16, &[0, 340], &[341]),
            ("frame", |s, v| s.ppu.frame_count = v, &[1000, (1 << 48) - 1], &[0, 1 << 48]),
            ("open bus", |s, v| s.ppu.open_bus_refreshed[7] = s.ppu.frame_count + v, &[0], &[1]),
            ("background table", |s, v| s.ppu.ctrl_bg_select = v as u16, &[0, 0x1000], &[0x0800, 0x2000]),
            ("sprite table", |s, v| s.ppu.ctrl_spr_select = v as u16, &[0, 0x1000], &[0x0800, 0x2000]),
            ("sprite height", |s, v| s.ppu.ctrl_spr_height = v as u16, &[8, 16], &[0, 12, 17]),
            ("master or slave", |s, v| s.ppu.ctrl_master_slave = v as u8, &[0, 1], &[2]),
            ("grey", |s, v| s.ppu.mask_grayscale = v as u8, &[0x3F], &[0x30, 0xFF]),
            ("first dot of the background", |s, v| s.ppu.mask_min_draw_bg_cycle += v as u16, &[0], &[1]),
            ("first dot of the sprites", |s, v| s.ppu.mask_min_draw_spr_cycle += v as u16, &[0], &[1]),
            ("emphasis", |s, v| s.ppu.mask_emphasis += v as u16, &[0], &[1]),
            ("v", |s, v| s.ppu.scroll.v = v as u16, &[0, 0x7FFF], &[0x8000]),
            ("t", |s, v| s.ppu.scroll.t = v as u16, &[0, 0x7FFF], &[0x8000]),
            ("late v", |s, v| s.ppu.scroll.delay_v = v as u16, &[0, 0x7FFF], &[0x8000]),
            ("fine x", |s, v| s.ppu.scroll.fine_x = v as _, &[0, 7], &[8]),
            ("late v's dots", |s, v| s.ppu.scroll.delay_v_cycles = v as _, &[0, 2], &[3]),
            ("tile", |s, v| s.ppu.tile_addr = v as u16, &[0, 0x1FFF], &[0x2000]),
            ("tile's palette", |s, v| s.ppu.curr_palette = v as u8, &[0, 0x0C], &[1, 0x10]),
            ("last tile's palette", |s, v| s.ppu.prev_palette = v as u8, &[0, 0x0C], &[1, 0x10]),
            ("next tile's palette", |s, v| s.ppu.next_palette = v as u8, &[0, 0x0C], &[1, 0x10]),
            ("sprites of the line", |s, v| s.ppu.spr_count = v as u8, &[0, 8], &[9]),
            ("second OAM's address", |s, v| s.ppu.secondary_oamaddr = v as u8, &[0, 0x20], &[0x21]),
            ("OAM's byte", |s, v| s.ppu.oamaddr_lo = v as u8, &[0, 3], &[4]),
            ("OAM's sprite", |s, v| s.ppu.oamaddr_hi = v as u8, &[0, 63], &[64]),
            ("overflow", |s, v| s.ppu.overflow_count = v as u8, &[0, 3], &[4]),
            ("sprite's x", |s, v| s.ppu.sprites[7].x = v as u16, &[0, 255], &[256]),
            ("sprite's y", |s, v| s.ppu.sprites[7].y = v as u16, &[0, 255], &[256]),
            ("sprite's tile", |s, v| s.ppu.sprites[7].tile_addr = v as u16, &[0, 0x1FFF], &[0x2000]),
            ("sprite's palette", |s, v| s.ppu.sprites[7].palette = v as u8, &[0x07, 0x1F], &[0x06, 0x20]),
            ("colour", |s, v| s.ppu.palette = postcard::from_bytes(&[v as u8; 32]).expect("32 bytes"), &[0, 0x3F], &[0x40]),
        ];
        fn first_step(s: &State) -> u32 {
            let mut counter = s.apu.frame_counter;
            counter.step = 0;
            counter.step_end()
        }
        // Loops for ever with NMI on, so nothing that a value does can crash the program.
        let start = console(40);
        let rom = start.rom().clone();
        let mut console = console(1);
        for (what, set, good, bad) in RULES {
            for (value, possible) in good.iter().map(|v| (v, true)).chain(bad.iter().map(|v| (v, false))) {
                let mut state = start.snapshot();
                set(&mut state.0, *value);
                let read = MachineState::from_file(&state.to_file(&rom), &rom);
                assert_eq!(read.is_ok(), possible, "{what}: {value:#X} gives {:?}", read.err());
                if let Ok(state) = read {
                    console.restore(&state);
                    for _ in 0..3 {
                        console.run_frame([0; 2], true).unwrap_or_else(|jam| panic!("{what}: {value:#X}: {jam}"));
                    }
                }
            }
        }
        // The CPU's own cycle, with all that is counted from it.
        for (cycle, possible) in [(6, false), (7, true), ((1 << 48) - 1, true), (1 << 48, false)] {
            let mut state = Console::power_on(rom.clone(), PowerOn::default()).snapshot();
            state.0.cpu.cycle = cycle;
            state.0.ppu.dots = 3 * cycle - 1;
            state.0.apu.clock = cycle;
            state.0.apu.dmc.tick = cycle + 1;
            let read = MachineState::from_file(&state.to_file(&rom), &rom);
            assert_eq!(read.is_ok(), possible, "cycle {cycle}");
            if let Ok(state) = read {
                console.restore(&state);
                console.run_frame([0; 2], false).unwrap();
            }
        }
    }

    #[test]
    fn a_file_with_any_bit_changed_is_refused() {
        let console = console(20);
        let mut file = console.snapshot().to_file(console.rom());
        // Every bit of the header and of the checksum, and one in 23 between.
        let bits = file.len() * 8;
        let ends = (HEADER * 8, bits - SHA1 * 8);
        for bit in (0..ends.0).chain((ends.0..ends.1).step_by(23)).chain(ends.1..bits) {
            file[bit / 8] ^= 1 << (bit % 8);
            assert!(MachineState::from_file(&file, console.rom()).is_err(), "bit {bit}");
            file[bit / 8] ^= 1 << (bit % 8);
        }
        assert!(MachineState::from_file(&file, console.rom()).is_ok());
    }

    #[test]
    fn a_refusal_says_why() {
        let console = console(20);
        let rom = console.rom();
        let file = console.snapshot().to_file(rom);
        let error = |file: &[u8]| MachineState::from_file(file, rom).unwrap_err();
        for length in [0, 7, HEADER, HEADER + SHA1 - 1] {
            assert_eq!(error(&file[..length]), StateFileError::NotAState);
        }
        assert_eq!(error(&file[..file.len() - 1]), StateFileError::Length);
        assert_eq!(error(&[&file[..], &[0]].concat()), StateFileError::Length);
        let mut other = file.clone();
        other[8] = 9;
        assert_eq!(error(&other), StateFileError::Version(9));
        other = file.clone();
        other[100] ^= 1;
        assert_eq!(error(&other), StateFileError::Checksum);
        assert_eq!(MachineState::from_file(&file, &self::rom(4)).unwrap_err(), StateFileError::OtherRom(rom.sha1()));
        assert_eq!(error(&with_body(&file, |body| body.push(0))), StateFileError::Body, "a byte after the state");
        assert_eq!(error(&with_body(&file, |body| _ = body.pop())), StateFileError::Body, "a byte too few");
        assert_eq!(with_body(&file, |_| ()), file);
    }

    /// Values that no console can have are refused even with a right checksum, and whatever gets through can't make the
    /// emulation panic or hang.
    #[test]
    fn a_made_up_state_is_refused_or_runs() {
        let start = console(20);
        let rom = start.rom().clone();
        let file = start.snapshot().to_file(&rom);
        let mut console = console(1);
        let mut random = Random::new(1);
        let (mut refused, mut ran) = (0, 0);
        for _ in 0..3000 {
            let made_up = with_body(&file, |body| {
                for _ in 0..=random.below(3) {
                    // Half of the changes go where the registers are, which are few beside the arrays.
                    let end = if random.below(2) == 0 { 900 } else { body.len() as u64 };
                    let at = random.below(end) as usize;
                    // From the end, too: the APU, DMA and the rest come last.
                    let at = if random.below(3) == 0 { body.len() - 1 - at.min(2400) } else { at };
                    body[at] = random.byte();
                }
            });
            match MachineState::from_file(&made_up, &rom) {
                Err(_) => refused += 1,
                Ok(state) => {
                    console.restore(&state);
                    for _ in 0..3 {
                        // Its RAM can hold anything, and so the program may run into a jam.
                        if console.run_frame([random.byte(), 0], random.below(2) == 0).is_err() {
                            break;
                        }
                    }
                    ran += 1;
                }
            }
        }
        assert!(refused > 100 && ran > 300, "{refused} refused, {ran} ran");
    }
}
