//! Every way of running the console gives the same machine, frame by frame, and every hook the same report.

use crate::{
    Console, Fast, Hunt, PowerOn, Probe, Rare, Rom,
    bus::{Bus, State},
    cpu::Status,
    digest::PARTS,
    hunt::{Change, Edit, Place, Seen},
    programs::{Random, pads, program},
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};

/// The whole RAM but for the zero page's first bytes, one of which the idle loop changes: watching that turns the skip off.
const REST: (u16, u16) = (0x0035, 0x07FF);
/// The bytes before that one.
const START: (u16, u16) = (0x0000, 0x0033);

fn hunt(plain: bool, no_skip: bool) -> Hunt {
    let mut hunt = Hunt::default();
    (hunt.plain, hunt.no_skip, hunt.watch) = (plain, no_skip, Some(REST));
    hunt
}

/// What a skip ended for.
#[derive(Debug, Clone, Copy)]
enum End {
    VblankOver,
    RamCopy,
    LengthCounters,
    Sample,
    Change,
}

/// Counts the skips of a console that is otherwise as fast as can be.
#[derive(Debug, Default)]
struct Skips {
    /// By [`End`].
    ends: [u32; 5],
    /// A cycle at whose end it wants to be called, as a planned change does.
    change: Option<u64>,
}

impl Probe for Skips {
    fn skipped(&mut self, state: &State, _: u16) {
        let now = state.cpu.cycle;
        let cycle_with = |dots: u32| (state.ppu.dots + u64::from(dots)) / 3 + 1;
        let ppu = if state.ppu.dots_to_event() < state.ppu.dots_to_vblank().saturating_sub(1) {
            (cycle_with(state.ppu.dots_to_event()), End::VblankOver)
        } else {
            (cycle_with(state.ppu.dots_to_event() - Bus::<Fast>::RAM_COPY_DOTS), End::RamCopy)
        };
        let next = state.apu.next_clock(now);
        let apu = (next, if next == state.apu.dmc.next_event() { End::Sample } else { End::LengthCounters });
        let change = (self.next_change(), End::Change);
        let (until, end) = [ppu, apu, change].into_iter().min_by_key(|(at, _)| *at).expect("three");
        // Two passes of 12 cycles are left to run, and what is left of another.
        assert!((25..=36).contains(&(until - now)), "skipped to {now}, for {end:?} in {until}");
        self.ends[end as usize] += 1;
    }

    fn next_change(&self) -> u64 {
        self.change.unwrap_or(u64::MAX)
    }

    fn change(&mut self, _: &mut State) {
        self.change = None;
    }
}

/// All that has to be equal: the machine, the RAM of the frame, and with the machine the cycle in which the frame ended.
fn compare<A: Probe, B: Probe>(a: &Console<A>, b: &Console<B>, what: &str) {
    let (x, y) = (a.snapshot().digests(), b.snapshot().digests());
    let parts: Vec<_> = (0..PARTS.len()).filter(|i| x[*i] != y[*i]).map(|i| PARTS[i]).collect();
    assert!(
        parts.is_empty(),
        "{what}: {parts:?} differ after frame {}, cycles {} and {}",
        a.frame() - 1,
        a.cycles(),
        b.cycles()
    );
    let ram = [a.frame_ram(), b.frame_ram()].map(|ram| ram.expect("a frame ran"));
    let differs = (0..0x800).find(|at| ram[0][*at] != ram[1][*at]);
    assert!(differs.is_none(), "{what}: the RAM of frame {} differs at {:04X}", a.frame() - 1, differs.unwrap_or(0));
}

/// Runs a program in every way there is, and gives back what the hooks saw, and the skips by what ended them.
fn all_ways(rom: &Arc<Rom>, power_on: PowerOn, pads: &[[u8; 2]], what: &str) -> (Seen, [u32; 5]) {
    let mut fast = Console::power_on(rom.clone(), power_on);
    let mut drawn = Console::power_on(rom.clone(), power_on);
    let mut skips = Console::with_probe(rom.clone(), power_on, Skips::default());
    let (rows, mut hunt_with_trace) = (Arc::new(AtomicU64::new(0)), Hunt::default());
    let count = rows.clone();
    hunt_with_trace.trace = Some(Box::new(move |_| _ = count.fetch_add(1, Ordering::Relaxed)));
    let mut traced = Console::with_probe(rom.clone(), power_on, hunt_with_trace);
    let ways =
        [(false, false, REST), (false, true, REST), (true, true, REST), (false, false, START), (true, true, START)];
    let mut hunts = ways.map(|(plain, no_skip, watch)| {
        let mut hunt = hunt(plain, no_skip);
        hunt.watch = Some(watch);
        Console::with_probe(rom.clone(), power_on, hunt)
    });
    for pads in pads {
        fast.run_frame(*pads, false).unwrap();
        drawn.run_frame(*pads, true).unwrap();
        compare(&fast, &drawn, &format!("{what}, drawn"));
        skips.run_frame(*pads, false).unwrap();
        compare(&fast, &skips, &format!("{what}, skips counted"));
        traced.run_frame(*pads, false).unwrap();
        compare(&fast, &traced, &format!("{what}, traced"));
        for (console, way) in hunts.iter_mut().zip(ways) {
            console.run_frame(*pads, false).unwrap();
            compare(&fast, console, &format!("{what}, (plain, no skip, watched) {way:X?}"));
        }
    }
    assert!(rows.load(Ordering::Relaxed) > 0, "{what}: the trace has nothing");
    let [skipped, stepped, plain, start, start_plain] =
        hunts.map(|mut console| std::mem::take(&mut console.probe_mut().seen));
    for (seen, plain, how) in
        [(&skipped, &plain, "skip"), (&stepped, &plain, "no skip"), (&start, &start_plain, "skip, first bytes")]
    {
        assert_eq!(seen.writes.len(), plain.writes.len(), "{what}: writes seen with {how}");
        assert!(seen == plain, "{what}: the hooks saw something else with {how}");
        assert!(!seen.writes.is_empty(), "{what}: nothing was written with {how}");
    }
    (plain, skips.probe().ends)
}

/// Synthetic programs, each in one of the six phases and some on an early chip.
#[test]
fn programs_run_the_same_in_every_way() {
    let threads: Vec<_> = (0..4)
        .map(|n| {
            std::thread::spawn(move || {
                let (mut rare, mut unofficial, mut ends) = ([0; Rare::ALL.len()], 0, [0; 5]);
                for seed in (n..48).step_by(4) {
                    let rom = Rom::other(&program(seed)).expect("a program");
                    let phase = PowerOn::phase(seed as u16 / 4 % 3, seed / 12 % 2 == 1);
                    let power_on = PowerOn {
                        late_chip: seed % 5 != 4,
                        slow_load: seed % 7 == 6,
                        keeps_late_byte: seed % 3 == 0,
                        ..phase
                    };
                    let (seen, skips) = all_ways(&rom, power_on, &pads(seed, 120), &format!("seed {seed}"));
                    (0..rare.len()).for_each(|i| rare[i] += seen.rare[i].count);
                    (0..ends.len()).for_each(|i| ends[i] += skips[i]);
                    unofficial += seen.unofficial.count;
                }
                (rare, unofficial, ends)
            })
        })
        .collect();
    // The programs are of use only as long as they get into the corners, and the skip only if it comes.
    let (mut rare, mut unofficial, mut ends) = ([0; Rare::ALL.len()], 0, [0; 5]);
    for thread in threads {
        let (r, u, e) = thread.join().unwrap();
        (0..rare.len()).for_each(|i| rare[i] += r[i]);
        (0..ends.len()).for_each(|i| ends[i] += e[i]);
        unofficial += u;
    }
    println!("{:?}, {unofficial} unofficial, skips {ends:?}", Rare::ALL.iter().zip(rare).collect::<Vec<_>>());
    assert!(rare.iter().all(|count| *count > 0), "{rare:?} of {:?}", Rare::ALL);
    assert!(unofficial > 0);
    assert!(
        ends[..End::Change as usize].iter().all(|count| *count > 100),
        "skips ended {ends:?} times by {:?}",
        End::Change
    );
}

/// With [`Hunt::vblank_only`] the fast paths are as right as without.
#[test]
fn programs_that_get_only_vblank_from_2002() {
    let mut other = 0;
    for seed in 0..12 {
        let rom = Rom::other(&program(seed)).expect("a program");
        let mut runs = [(false, true), (true, true), (false, false)].map(|(plain, vblank_only)| {
            let mut hunt = hunt(plain, plain);
            hunt.vblank_only = vblank_only;
            Console::with_probe(rom.clone(), PowerOn::default(), hunt)
        });
        for pads in pads(seed, 60) {
            runs.iter_mut().for_each(|run| run.run_frame(pads, false).unwrap());
            compare(&runs[0], &runs[1], &format!("seed {seed}, only VBlank"));
        }
        assert!(runs[0].probe().seen == runs[1].probe().seen, "seed {seed}: the hooks saw something else");
        other += u32::from(runs[0].snapshot().digest() != runs[2].snapshot().digest());
    }
    assert!(other > 0, "no program looks at the other bits");
}

/// The idle skip from states that no program would get to by itself: any registers, any place of the picture, any time to the
/// sample channel's next request.
#[test]
fn the_idle_skip_is_right_from_any_state() {
    let rom = Rom::other(&program(0)).expect("a program");
    let mut start = Console::power_on(rom.clone(), PowerOn::default());
    for pads in pads(0, 20) {
        start.run_frame(pads, false).unwrap();
    }
    let start = start.snapshot();
    let mut fast = Bus::new(rom.image(), Skips::default());
    let mut slow = Bus::new(rom.image(), hunt(false, true));
    let idle = fast.idle.expect("the program has the loop");
    let mut random = Random::new(7);
    for trial in 0..4000 {
        let mut state = start.0;
        let cpu = &mut state.cpu;
        (cpu.acc, cpu.x, cpu.y, cpu.sp) = (random.byte(), random.byte(), random.byte(), random.byte());
        cpu.status = Status::from_bits_truncate(random.byte()) - Status::B;
        cpu.pc = idle.pc + random.of(&[0, 2, 4, 6]);
        cpu.irq_flags = Default::default();
        cpu.cycle += random.below(2);
        let now = cpu.cycle;
        state.dma = Default::default();
        let any = random.byte();
        state.wram[usize::from(idle.frame)] = random.of(&[0, 1, 255, any]);
        state.wram[usize::from(idle.stir)] = random.of(&[0, 255, any ^ 0x5A]);
        state.bank = random.byte() & 7;
        state.ppu.dots = 3 * now - 1;
        (state.ppu.scanline, state.ppu.cycle) = match trial % 100 {
            // Where the RAM of the frame is due before its first cycle, and just before that.
            0 => (241, 0),
            1 => (240, 340),
            2 => (240, 339),
            _ => (random.below(262) as u16, random.below(341) as u16),
        };
        state.ppu.nmi_pending = false;
        state.ppu.ctrl_nmi_enabled = random.below(4) > 0;
        state.apu.clock = now;
        state.apu.frame_irq_falls_at = 0;
        let counter = &mut state.apu.frame_counter;
        (counter.step, counter.mode, counter.inhibit_irq) = (0, random.byte() & 1, random.below(2) == 0);
        (counter.cycle, counter.irq_pending) = (random.below(7457) as u32, false);
        let dmc = &mut state.apu.dmc;
        dmc.period = crate::apu::dmc::Dmc::period(random.byte());
        dmc.tick = now + 1 + random.below(u64::from(dmc.period));
        (dmc.last_tick, dmc.bits_remaining) = (now, 1 + random.byte() % 8);
        (dmc.start_at, dmc.stop_at, dmc.loaded_at, dmc.irq_pending) = (0, 0, 0, false);
        dmc.bytes_remaining = random.of(&[0, 1, 3, 200]);
        dmc.buffer_empty = dmc.bytes_remaining == 0;
        dmc.irq_enabled = random.below(2) == 0;
        fast.state = state;
        slow.state = state;
        fast.after_change();
        slow.after_change();
        fast.probe.change = (trial % 4 == 0).then(|| now + random.below(20_000));
        for frame in 0..2 {
            fast.clock_frame();
            slow.clock_frame();
            let (a, b) = (crate::MachineState(fast.state), crate::MachineState(slow.state));
            assert_eq!(a.digests(), b.digests(), "trial {trial}, frame {frame}");
            assert!(fast.frame_ram == slow.frame_ram, "trial {trial}, frame {frame}: RAM of the frame");
        }
    }
    println!("skips {:?}", fast.probe.ends);
    assert!(fast.probe.ends.iter().all(|count| *count > 100), "skips ended {:?} times", fast.probe.ends);
}

/// What a planned change does and when, the same in every way of running: before the first cycle of its frame, or at the end of any other, or
/// at the frame's end if that comes sooner. In the loop it is tried in every cycle of two passes, so that it falls into each part of the
/// passes that a skip leaves.
#[test]
fn a_planned_change_comes_at_its_cycle() {
    let rom = Rom::other(&program(0)).expect("a program");
    let pads = pads(0, 12);
    let idle = Bus::new(rom.image(), Fast).idle.expect("the program has the loop");
    let frame_byte = u16::from(idle.frame);
    let mut before = Console::power_on(rom.clone(), PowerOn::default());
    for pads in &pads[..9] {
        before.run_frame(*pads, false).unwrap();
    }
    let (state, start) = (before.snapshot(), before.cycles());
    before.run_frame(pads[9], false).unwrap();
    let length = before.cycles() - start;
    // The handler copies the sprites from about cycle 60 on.
    let special = [0, 1, 2, 60, 61, 300, 301, 302, 303, 560, length - 1, length, length + 1, 40_000, u64::MAX];
    for cycle in special.into_iter().chain(29_000..29_024) {
        let changes = vec![
            Change { frame: 9, cycle, addr: frame_byte, edit: Edit::Poke(0x81) },
            Change { frame: 9, cycle, addr: frame_byte, edit: Edit::Flip(0x03) },
            Change { frame: 9, cycle, addr: 0x0201, edit: Edit::Flip(0xFF) },
            Change { frame: 10, cycle: 500, addr: 0x0600, edit: Edit::Poke(0x77) },
        ];
        let mut runs = [(false, false), (false, true), (true, true)].map(|(plain, no_skip)| {
            let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt(plain, no_skip));
            console.probe_mut().plan(changes.clone());
            console.restore(&state);
            console
        });
        // Another, that goes on from a snapshot after the frame. It has the change of that frame, whenever that came.
        let mut later = Console::with_probe(rom.clone(), PowerOn::default(), hunt(false, false));
        later.probe_mut().plan(changes.clone());
        for (frame, pads) in (9..).zip(&pads[9..]) {
            runs.iter_mut().for_each(|run| run.run_frame(*pads, false).unwrap());
            compare(&runs[0], &runs[2], &format!("change at cycle {cycle}"));
            compare(&runs[1], &runs[2], &format!("change at cycle {cycle}, no skip"));
            if frame == 9 {
                later.restore(&runs[0].snapshot());
                assert_eq!(later.ram()[0x201], !before.ram()[0x201], "change at cycle {cycle}");
                if cycle >= 29_000 {
                    assert_eq!(later.ram()[usize::from(frame_byte)], 0x82, "the poke comes before the flip");
                }
            } else {
                later.run_frame(*pads, false).unwrap();
                compare(&later, &runs[2], &format!("change at cycle {cycle}, from a snapshot after it"));
            }
        }
        assert_eq!(runs[0].ram()[0x600], 0x77);
    }
}

/// A flip is there for the first read after its cycle and not before.
#[test]
fn a_flip_is_seen_from_the_next_cycle_on() {
    let rom = Rom::other(&program(0)).expect("a program");
    // LDA in the idle loop reads the byte in its third cycle.
    for cycle in 29_000..29_012 {
        let mut hunt = Hunt::default();
        hunt.plan(vec![Change { frame: 3, cycle, addr: 0x001A, edit: Edit::Flip(0x80) }]);
        let (send, rows) = std::sync::mpsc::channel();
        hunt.trace = Some(Box::new(move |row| send.send(*row).unwrap()));
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt);
        for _ in 0..3 {
            console.run_frame([0; 2], false).unwrap();
        }
        rows.try_iter().for_each(drop);
        let start = console.cycles();
        console.run_frame([0; 2], false).unwrap();
        let rows: Vec<_> = rows.try_iter().collect();
        for pair in rows.windows(2).filter(|pair| pair[0].opcode == 0xA5 && pair[0].cycle > start + 28_900) {
            // `cycle` is the last before the instruction.
            let read = pair[0].cycle + 3 - start;
            assert_eq!(pair[1].a & 0x80 != 0, read > cycle, "read in cycle {read}, flipped at the end of {cycle}");
        }
    }
}

/// A frame ends before a pending NMI and not after it, so a state that is saved there has the NMI still to come.
#[test]
fn the_next_frame_begins_with_the_nmi() {
    let rom = Rom::other(&program(0)).expect("a program");
    let mut hunt = Hunt::default();
    let (send, rows) = std::sync::mpsc::channel();
    hunt.trace = Some(Box::new(move |row| send.send(*row).unwrap()));
    let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt);
    for frame in 0..60 {
        console.run_frame([0; 2], false).unwrap();
        let rows: Vec<_> = rows.try_iter().collect();
        if frame > 3 {
            assert_eq!(rows[0].place, Place { bank: 7, pc: 0xD000 }, "frame {frame}");
        }
        let file = console.snapshot().to_file(&rom);
        let state = crate::MachineState::from_file(&file, &rom).unwrap();
        console.restore(&state);
    }
}

/// With [`Hunt::vblank_only`] a program gets nothing from `$2002` but bit 7, and nothing else changes.
#[test]
fn only_vblank_from_2002() {
    // LDA #$1E; STA $2001; then LDA $2002; STA $10 for ever. The sprite bits get set by sprites on line 1 that hit and are too many.
    let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 2, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    file.resize(16 + 0x8000, 0);
    let code = [0xA9, 0x1E, 0x8D, 0x01, 0x20, 0xAD, 0x02, 0x20, 0x05, 0x10, 0x85, 0x10, 0x4C, 0x05, 0xC0];
    file[16 + 0x4000..][..code.len()].copy_from_slice(&code);
    file[16 + 0x7FFC..][..2].copy_from_slice(&[0x00, 0xC0]);
    let rom = Rom::other(&file).expect("a program");
    let [all, only] = [false, true].map(|vblank_only| {
        let mut hunt = Hunt::default();
        hunt.vblank_only = vblank_only;
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt);
        for _ in 0..4 {
            console.run_frame([0; 2], false).unwrap();
        }
        console.ram()[0x10]
    });
    assert_eq!((all & 0xE0, only), (0xA0, 0x80));
}

/// Every test ROM, on the fast paths and the plain way. None has the idle loop.
#[test]
fn test_roms_run_the_same_in_every_way() {
    let names = &crate::test_roms::names();
    let next = &AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let file =
                        std::fs::read(format!("{}/test_roms/{name}.nes", env!("CARGO_MANIFEST_DIR"))).expect("a ROM");
                    let power_on = PowerOn::phase(name.len() as u16 % 3, name.len() % 2 == 0);
                    let mut fast = Bus::with_test_rom(&file, true, Fast);
                    let mut plain = Bus::with_test_rom(&file, true, hunt(true, true));
                    fast.reset(crate::common::ResetKind::Hard, power_on);
                    plain.reset(crate::common::ResetKind::Hard, power_on);
                    for frame in 0..100u64 {
                        // Start, so that the ones with a menu begin.
                        let pads = [if frame % 40 == 30 { 0x08 } else { 0 }, 0];
                        (fast.pads, plain.pads) = (pads, pads);
                        fast.clock_frame();
                        plain.clock_frame();
                        assert_eq!(fast.digests(), plain.digests(), "{name}, frame {frame}, of {PARTS:?}");
                        assert!(
                            fast.test_ram == plain.test_ram && fast.frame_ram == plain.frame_ram,
                            "{name}, frame {frame}: RAM"
                        );
                        assert!(fast.frame == plain.frame, "{name}, frame {frame}: the picture");
                    }
                }
            });
        }
    });
}
