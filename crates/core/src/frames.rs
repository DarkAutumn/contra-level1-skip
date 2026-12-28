//! Where a frame ends, what its RAM is, and that a saved state goes on as if nothing had been.
//!
//! What is expected here is worked out from [`PowerOn`] and the instructions' first cycles alone:
//!
//! - VBlank `n` begins with dot `V(n)`, counted from power-on. The CPU sees it at the end of the first cycle `s` with
//!   `3s - 1 >= V`, since the PPU has run two of a cycle's three dots by then.
//! - The RAM of the frame is that at the end of the first cycle `c` with `3c - 1 >= V - 2`. That is `ckrun`'s `cut`.
//! - If an NMI comes and `s` lies before an instruction's last cycle, the frame ends with that instruction. If `s` is the last
//!   cycle, one more instruction runs. If none comes, the frame ends with the instruction that has `s` in it.
//! - A read of `$2002` in cycle `s` itself takes the NMI away.

use crate::{
    Console, Fast, Hunt, PowerOn, Rom, TraceRow,
    cpu::IrqFlags,
    hunt::{Change, Edit},
};
use std::sync::{Arc, Mutex};

/// A program at `$C000` with an NMI handler at `$D000`, on two banks.
fn rom(program: &[u8], handler: &[u8]) -> Arc<Rom> {
    let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 2, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    file.resize(16 + 0x8000, 0xEA);
    let mut put = |at: usize, bytes: &[u8]| file[16 + at - 0x8000..][..bytes.len()].copy_from_slice(bytes);
    put(0xC000, program);
    put(0xD000, handler);
    put(0xFFFA, &[0x00, 0xD0, 0x00, 0xC0, 0x00, 0xC0]);
    Rom::other(&file).expect("a program")
}

/// Rendering on, NMI as told, then a loop that counts at `$10` and whose length changes with X:
/// `[BIT $2002]; INC $10; INX; LDA $0280,X; JMP`. If `sample`, one plays all the time.
fn program(nmi: bool, status: bool, sample: bool) -> Vec<u8> {
    let mut code = vec![0xA2, 0x00, 0xA9, 0x1E, 0x8D, 0x01, 0x20];
    if sample {
        // $4010 = $4F: the fastest rate, over and over.
        code.extend([0xA9, 0x4F, 0x8D, 0x10, 0x40, 0xA9, 0xFF, 0x8D, 0x13, 0x40, 0xA9, 0x10, 0x8D, 0x15, 0x40]);
    }
    code.extend([0xA9, if nmi { 0x90 } else { 0x10 }, 0x8D, 0x00, 0x20]);
    let back = 0xC000 + code.len() as u16;
    if status {
        code.extend([0x2C, 0x02, 0x20]);
    }
    code.extend([0xE6, 0x10, 0xE8, 0xBD, 0x80, 0x02, 0x4C]);
    code.extend(back.to_le_bytes());
    code
}

/// INC $11; RTI
const HANDLER: [u8; 3] = [0xE6, 0x11, 0x40];

/// The dot with which VBlank `n`, counted from 1, begins, if rendering is on all the time.
fn vblank(power_on: PowerOn, n: u64) -> u64 {
    let first = 241 * 341 + 1 - u64::from(power_on.ppu_lead - 2);
    // Every second pre-render line leaves out a dot, and the first one doesn't.
    first + (n - 1) * 341 * 262 - (n - 1) / 2
}

/// The first cycle at whose end the PPU has run so many dots.
const fn cycle_with(dots: u64) -> u64 {
    (dots + 1).div_ceil(3)
}

fn phases() -> impl Iterator<Item = PowerOn> {
    (0..6).map(|i| PowerOn::phase(i / 2, i % 2 == 1))
}

/// A console, and every instruction it runs.
fn traced(rom: &Arc<Rom>, power_on: PowerOn) -> (Console<Hunt>, Arc<Mutex<Vec<TraceRow>>>) {
    let rows = Arc::new(Mutex::new(Vec::new()));
    let sink = rows.clone();
    let mut hunt = Hunt::default();
    hunt.trace = Some(Box::new(move |row| sink.lock().unwrap().push(*row)));
    (Console::with_probe(rom.clone(), power_on, hunt), rows)
}

/// How often each kind of end came up.
#[derive(Debug, Default)]
struct Ends {
    at_once: u32,
    one_more: u32,
    nmi_lost: u32,
    written_after_the_cut: u32,
}

/// Runs a program in all phases and compares every frame's end and RAM with what they have to be.
fn check(nmi: bool, status: bool, sample: bool, frames: u64) -> Ends {
    let rom = rom(&program(nmi, status, sample), &HANDLER);
    let mut ends = Ends::default();
    for power_on in phases() {
        let (mut console, rows) = traced(&rom, power_on);
        let mut counted = 0u8;
        let mut pending = false;
        for n in 1..=frames {
            console.run_frame([0; 2], n % 3 == 0).unwrap();
            let end = console.cycles();
            let rows = std::mem::take(&mut *rows.lock().unwrap());
            let what = format!("{power_on:?}, nmi {nmi}, status {status}, sample {sample}, frame {}", n - 1);
            assert_eq!(rows[0].place.pc == 0xD000, pending, "{what}: a pending NMI comes first");

            // The last cycle of each instruction.
            let last: Vec<u64> = rows.iter().skip(1).map(|row| row.cycle).chain([end]).collect();
            let dot = vblank(power_on, n);
            let (seen, cut) = (cycle_with(dot), cycle_with(dot - 2));
            let holds = last.iter().position(|at| *at >= seen).expect("an instruction with the cycle in it");
            let lost = nmi && rows[holds].opcode == 0x2C && last[holds] == seen;
            pending = nmi && !lost;
            let one_more = pending && last[holds] == seen;
            assert_eq!(rows.len(), holds + 1 + usize::from(one_more), "{what}: VBlank seen in {seen}, ended in {end}");
            let flags = console.bus().cpu.irq_flags;
            assert_eq!(flags.contains(IrqFlags::PREV_NMI), pending, "{what}: {flags:?}");

            // INC writes in its last cycle.
            let writes = || rows.iter().zip(&last).filter(|(row, _)| row.opcode == 0xE6 && row.place.pc < 0xD000);
            let after = writes().filter(|(_, at)| **at > cut).count();
            counted = counted.wrapping_add((writes().count() - after) as u8);
            assert_eq!(
                console.frame_ram().expect("a frame ran")[0x10],
                counted,
                "{what}: RAM at the end of cycle {cut}"
            );
            counted = counted.wrapping_add(after as u8);
            assert_eq!(console.ram()[0x10], counted, "{what}: RAM after the frame");

            ends.at_once += u32::from(!one_more && !lost);
            ends.one_more += u32::from(one_more);
            ends.nmi_lost += u32::from(lost);
            ends.written_after_the_cut += after as u32;
        }
    }
    ends
}

#[test]
fn a_frame_ends_before_its_nmi() {
    let ends = check(true, false, false, 120);
    println!("{ends:?}");
    assert!(ends.at_once > 100 && ends.one_more > 20 && ends.written_after_the_cut > 20, "{ends:?}");
}

#[test]
fn a_frame_without_nmi_ends_as_vblank_is_seen() {
    let ends = check(false, false, false, 120);
    println!("{ends:?}");
    assert!(ends.one_more == 0 && ends.written_after_the_cut > 5, "{ends:?}");
}

#[test]
fn a_frame_whose_nmi_a_read_of_2002_takes_away() {
    for nmi in [true, false] {
        let ends = check(nmi, true, false, 200);
        println!("{ends:?}");
        assert_eq!(ends.nmi_lost > 10, nmi, "{ends:?}");
    }
}

#[test]
fn a_frame_with_a_sample_playing() {
    for nmi in [true, false] {
        let ends = check(nmi, false, true, 200);
        println!("{ends:?}");
        assert_eq!(ends.one_more > 20, nmi, "{ends:?}");
    }
}

/// A planned change is in the frame's RAM if it comes before the cycle after which that is taken. In that very cycle it comes after it, and
/// the next frame's RAM has it.
#[test]
fn a_change_as_the_ram_is_taken() {
    let rom = rom(&program(true, false, false), &HANDLER);
    for power_on in phases() {
        for n in 5..=6 {
            let cut = cycle_with(vblank(power_on, n) - 2);
            for at in cut - 2..=cut + 3 {
                let mut console = Console::with_probe(rom.clone(), power_on, Hunt::default());
                (1..n).for_each(|_| console.run_frame([0; 2], false).unwrap());
                let cycle = at - console.cycles();
                console.probe_mut().plan(vec![Change { frame: n - 1, cycle, addr: 0x0600, edit: Edit::Poke(0x77) }]);
                console.run_frame([0; 2], false).unwrap();
                let what = format!("{power_on:?}, frame {}, change at {at}, RAM taken after {cut}", n - 1);
                assert_eq!(console.frame_ram().unwrap()[0x600] == 0x77, at < cut, "{what}");
                assert_eq!(console.ram()[0x600], 0x77, "{what}");
                console.run_frame([0; 2], false).unwrap();
                assert_eq!(console.frame_ram().unwrap()[0x600], 0x77, "{what}");
            }
        }
    }
}

/// A loop that starts a sample of one byte over and over: `LDA #$0F; STA $4015; LDA #$1F; STA $4015; INX; INC $10; LDA $0280,X; JMP`. So a
/// frame now and then ends with a DMA that has not begun.
const SAMPLES: [u8; 35] = [
    0xA9, 0x1E, 0x8D, 0x01, 0x20, 0xA9, 0x0F, 0x8D, 0x10, 0x40, 0xA9, 0x90, 0x8D, 0x00, 0x20, // $C000
    0xA9, 0x0F, 0x8D, 0x15, 0x40, 0xA9, 0x1F, 0x8D, 0x15, 0x40, 0xE8, 0xE6, 0x10, 0xBD, 0x80, 0x02, 0x4C, 0x0F, 0xC0,
    0xEA, // $C00F
];

/// A state that is saved at a frame's end goes on in another console, whatever that one did before, as it does where it was saved.
#[test]
fn a_restored_state_goes_on_as_if_nothing_had_been() {
    let (mut nmis, mut halts, mut aborts) = (0, 0, 0);
    // The sample timer's place against the frame moves by two cycles from run to run, until it is where it began.
    for run in 0..216 {
        let phase = phases().nth(run % 6).expect("six phases");
        let power_on =
            PowerOn { first_dmc_tick: phase.first_dmc_tick + 2 * run as u64, late_chip: run % 4 < 2, ..phase };
        let rom = rom(&SAMPLES, &HANDLER);
        let mut original = Console::power_on(rom.clone(), power_on);
        let mut other = Console::power_on(rom.clone(), PowerOn::phase(1, true));
        for frame in 0..8 {
            if frame == 5 && run % 8 == 0 {
                // Too rare to wait for: a DMA that is given up in the next frame's first cycle.
                let state = original.bus_mut();
                (state.dma.halt, state.dma.abort_at) = (true, state.cpu.cycle + 1);
            }
            let state = original.snapshot();
            for _ in 0..(frame + run as u64) % 3 {
                other.run_frame([0xFF; 2], true).unwrap();
            }
            other.restore(&state);
            assert_eq!((other.frame(), other.cycles(), other.frame_ram()), (frame, original.cycles(), None));
            for console in [&mut original, &mut other] {
                console.run_frame([frame as u8, 0], frame % 2 == 0).unwrap();
            }
            let what = format!("{power_on:?}, frame {frame}");
            assert_eq!(original.snapshot().digests(), other.snapshot().digests(), "{what}");
            assert_eq!((original.cycles(), original.pixels()), (other.cycles(), other.pixels()), "{what}");
            assert!(original.frame_ram().is_some() && original.frame_ram() == other.frame_ram(), "{what}");
            let state = state.0;
            nmis += u32::from(state.cpu.irq_flags.contains(IrqFlags::PREV_NMI));
            halts += u32::from(state.dma.sample != crate::dma::Step::Idle);
            aborts += u32::from(state.dma.abort_at == state.cpu.cycle + 1);
        }
    }
    println!("{nmis} pending NMIs, {halts} pending DMAs, {aborts} pending aborts");
    assert!(nmis > 100 && halts > 3 && aborts > 20, "{nmis} {halts} {aborts}");
}

/// The deadlines that a frame carries from one instruction to the next leave the same machine as those worked out anew for each.
#[test]
fn a_frame_is_its_instructions() {
    for power_on in phases() {
        let rom = rom(&SAMPLES, &HANDLER);
        let mut whole = Console::power_on(rom.clone(), power_on);
        let mut steps = crate::bus::Bus::new(rom.image(), Fast);
        steps.reset(crate::common::ResetKind::Hard, power_on);
        for frame in 0..60 {
            whole.run_frame([0; 2], true).unwrap();
            while steps.cpu.cycle < whole.cycles() {
                steps.clock_instr();
            }
            assert_eq!(whole.bus().digests(), steps.digests(), "{power_on:?}, frame {frame}");
        }
    }
}

#[test]
fn a_jam_ends_the_run_and_a_restore_mends_it() {
    // LDX #0; INX; BNE back; a jam
    let rom = rom(&[0xA2, 0, 0xE8, 0xD0, 0xFD, 0x02], &HANDLER);
    let mut console = Console::power_on(rom, PowerOn::default());
    let start = console.snapshot();
    let mut at = 0;
    for round in 0..2 {
        let jammed = console.run_frame([0; 2], true).unwrap_err();
        assert_eq!(jammed.to_string(), "the opcode at 7:C005 stops the CPU");
        let state = console.snapshot().digests();
        assert_eq!((console.frame(), console.pixels(), console.frame_ram()), (0, None, None));
        assert_eq!(console.run_frame([0; 2], true), Err(jammed), "and stays so");
        assert_eq!(console.snapshot().digests(), state, "nothing runs any more");
        assert!(round == 0 || console.cycles() == at);
        at = console.cycles();
        // The state knows that it is over, also in another console.
        let stopped = console.snapshot();
        console.restore(&stopped);
        assert_eq!(console.run_frame([0; 2], true), Err(jammed));
        assert_eq!(console.snapshot().digests(), stopped.digests());
        console.restore(&start);
    }
}
