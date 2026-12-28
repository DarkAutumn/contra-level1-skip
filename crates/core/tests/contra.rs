//! Contra itself, against `ckrun`: its RAM in every frame of the two inputs in `traces/`.
//!
//! These need the ROM and fail without it. There is no switch to leave them out.

use contra_core::{
    Console, Forced, Hunt, MachineState, Nesting, PowerOn, Rom,
    forced::{Marks, Nest, When},
    hunt::Place,
    nesting::{Force, Handler},
    programs::Random,
};
use std::{fs, path::Path, sync::Arc};

fn in_project(path: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    fs::read(&path).unwrap_or_else(|why| panic!("{}: {why}. Without it nothing here is tested", path.display()))
}

fn contra() -> Arc<Rom> {
    Rom::from_ines(&in_project("nes-contra-us/baserom.nes")).expect("Contra (US)")
}

fn pads(path: &str) -> Vec<[u8; 2]> {
    let text = String::from_utf8(in_project(path)).expect("text");
    let byte = |hex| u8::from_str_radix(hex, 16).expect("two hex digits");
    text.lines().map(|line| line.split_once(' ').expect("two pads")).map(|(one, two)| [byte(one), byte(two)]).collect()
}

/// `trace` is the SHA-1 of the file that `bin/ckrun baserom.nes PADS --trace FILE` writes: 2,048 bytes of RAM for each frame.
/// `machine` folds [`contra_core::MachineState::digest`] over all frames. That one comes from this core and only tells that nothing in the
/// whole machine changed.
fn check(path: &str, frames: usize, trace: &str, machine: u64) {
    let pads = pads(path);
    assert_eq!(pads.len(), frames);
    let mut console = Console::power_on(contra(), PowerOn::default());
    let (mut ram, mut all) = (sha1_smol::Sha1::new(), 0u64);
    for (frame, pads) in pads.into_iter().enumerate() {
        console.run_frame(pads, frame % 64 == 0).expect("Contra doesn't jam");
        ram.update(console.frame_ram().expect("a frame ran"));
        all = (all.rotate_left(7) ^ console.snapshot().digest()).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    assert_eq!(ram.digest().to_string(), trace, "{path}: RAM. `contra replay --compare` finds the frame");
    assert_eq!(all, machine, "{path}: the RAM is ckrun's, but something else in the machine changed: {all:#018X}");
}

#[test]
fn nobody_plays() {
    check("traces/none.pads", 6_000, "cd773166b413a990ef21f307fbd53d1197093b35", 0xF441_77FA_E112_5CCA);
}

#[test]
fn random_buttons() {
    check("traces/random.pads", 20_000, "882563879a033f8ad11ae841bf621068e088962e", 0xD141_8E3C_1A93_A453);
}

/// The game itself on the fast paths, drawn, watched, without the idle skip, the plain way, and from a copy or a file of its own state in a console that
/// has run something else. `equivalence.rs` has the same with programs that go where the game doesn't.
#[test]
fn every_way_of_running_is_the_same() {
    let rom = contra();
    let pads = pads("traces/random.pads");
    let hunt = |plain, no_skip| {
        let mut hunt = Hunt::default();
        (hunt.plain, hunt.no_skip, hunt.watch) = (plain, no_skip, Some((0x0035, 0x07FF)));
        hunt
    };
    // The start of play, and a death.
    for (first, last) in [(560, 800), (16_480, 16_600)] {
        let mut fast = Console::power_on(rom.clone(), PowerOn::default());
        for pads in &pads[..first] {
            fast.run_frame(*pads, false).unwrap();
        }
        let start = fast.snapshot();
        let mut drawn = Console::power_on(rom.clone(), PowerOn::default());
        drawn.restore(&start);
        let mut hunts = [(false, false), (false, true), (true, true)]
            .map(|(plain, no_skip)| Console::with_probe(rom.clone(), PowerOn::default(), hunt(plain, no_skip)));
        hunts.iter_mut().for_each(|console| console.restore(&start));
        let mut other = Console::power_on(rom.clone(), PowerOn::phase(2, true));
        for (frame, pads) in (first..last).zip(&pads[first..last]) {
            let state = fast.snapshot();
            let file = MachineState::from_file(&state.to_file(&rom), &rom).unwrap();
            other.run_frame([0x55, 0xAA], true).unwrap();
            other.restore(if frame % 2 == 0 { &state } else { &file });
            fast.run_frame(*pads, false).unwrap();
            drawn.run_frame(*pads, true).unwrap();
            other.run_frame(*pads, false).unwrap();
            hunts.iter_mut().for_each(|console| console.run_frame(*pads, false).unwrap());
            let want = (fast.snapshot().digests(), fast.frame_ram().copied());
            for (way, got) in [
                ("drawn", (drawn.snapshot().digests(), drawn.frame_ram().copied())),
                ("restored", (other.snapshot().digests(), other.frame_ram().copied())),
                ("watched", (hunts[0].snapshot().digests(), hunts[0].frame_ram().copied())),
                ("no skip", (hunts[1].snapshot().digests(), hunts[1].frame_ram().copied())),
                ("plain", (hunts[2].snapshot().digests(), hunts[2].frame_ram().copied())),
            ] {
                assert!(got == want, "{way}, frame {frame}");
            }
        }
        let [watched, stepped, plain] = hunts.map(|mut console| std::mem::take(&mut console.probe_mut().seen));
        assert!(watched == plain && stepped == plain, "the hooks saw something else");
        assert!(!plain.writes.is_empty() && plain.outside.count == 0 && plain.unofficial.count == 0);
    }
}

/// Buttons that put ten logic frames on top of each other. `ratnes` has the same return addresses on its stack (`scripts/chain.py`): each is
/// from an NMI that found the last logic frame at the pulls after `$1B` was cleared.
#[test]
fn logic_frames_on_top_of_each_other() {
    let rom = contra();
    let probe = Nesting::new(rom.prg());
    assert_eq!(probe.handler(), Some(Handler { end: 0xC0AB, flag: 0x1B }));
    let mut console = Console::with_probe(rom, PowerOn::default(), probe);
    for pads in pads("evidence/nesting/depth-10-bridge.pads") {
        console.run_frame(pads, false).unwrap();
    }
    let done = &console.probe().done;
    let deepest = done.iter().position(|logic| logic.depth == 10).expect("ten");
    // Before that it went up and down.
    let chain = &done[deepest - 7..=deepest];
    assert!(chain.iter().map(|logic| logic.depth).eq(3..=10), "one deeper in each logic frame");
    let interrupted: Vec<_> = chain.iter().map(|logic| logic.interrupted.pc).collect();
    assert_eq!(interrupted, [0xC0AF, 0xC0B4, 0xC0B5, 0xC0B0, 0xC0B2, 0xC0B5, 0xC0B4, 0xC0AF]);
    assert_eq!(done[deepest].outermost, 0xC05D, "the idle loop");
    assert_eq!(done[deepest + 1].depth, 0, "and all return");
}

/// The quick way to measure leaves out the picture. The game doesn't look at it: the RAM, the times and the logic frames are the same, also where frames are heavy.
#[test]
fn the_quick_way_is_exact_for_contra() {
    let rom = contra();
    let mut whole = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::new(rom.prg()));
    let mut quick = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::quick(rom.prg()));
    let mut pads = pads("evidence/nesting/depth-10-bridge.pads");
    pads.extend_from_slice(&self::pads("traces/random.pads")[2000..6000]);
    for (frame, pads) in pads.into_iter().enumerate() {
        whole.run_frame(pads, false).unwrap();
        quick.run_frame(pads, false).unwrap();
        assert!(whole.frame_ram() == quick.frame_ram() && whole.cycles() == quick.cycles(), "frame {frame}");
    }
    assert_eq!(whole.probe().done, quick.probe().done);
    assert!(whole.probe().done.iter().any(|logic| logic.lags > 0));
}

/// Runs an input whole and quick, and gives the SHA-1 of its RAM in all frames, the digest of the state at its end, and the frames in which the level's flags change.
/// The door of level 1 must never exist.
fn way_out(name: &str) -> (String, u64, Vec<(usize, [u8; 6])>) {
    let rom = contra();
    let pads = pads(name);
    assert!(pads.iter().flatten().all(|pad| pad & 0xC0 != 0xC0 && pad & 0x30 != 0x30), "two opposite directions");
    let mut whole = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::new(rom.prg()));
    let mut quick = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::quick(rom.prg()));
    let mut sha1 = sha1_smol::Sha1::new();
    let mut flags = Vec::new();
    for (frame, pads) in pads.into_iter().enumerate() {
        whole.run_frame(pads, false).unwrap();
        quick.run_frame(pads, false).unwrap();
        assert!(whole.frame_ram() == quick.frame_ram() && whole.cycles() == quick.cycles(), "frame {frame}");
        let ram = whole.frame_ram().unwrap();
        sha1.update(ram);
        // The door is an enemy of type $11.
        let door = (0..16).any(|slot| ram[0x528 + slot] == 0x11 && ram[0x4B8 + slot] != 0);
        assert!(!door || ram[0x30] != 0 || ram[0x18] != 5, "the door exists in frame {frame}");
        let now = [0x18, 0x1C, 0x2C, 0x2D, 0x30, 0x3B].map(|at| ram[at]);
        if flags.last().is_none_or(|(_, last)| *last != now) {
            flags.push((frame, now));
        }
    }
    assert_eq!(quick.probe().unsure, 0);
    assert_eq!(whole.probe().done, quick.probe().done);
    (sha1.digest().to_string(), whole.snapshot().digest(), flags)
}

/// The buttons that lead out of level 1 while its door has never existed. `ratnes` has the same RAM in every frame, and these SHA-1s are of its runs.
#[test]
fn buttons_alone_lead_out_of_level_1() {
    let (ram, end, flags) = way_out("evidence/skip/skip-2.pads");
    assert_eq!(ram, "63e67bca97ef43a686efb4db7b44c947997b2746");
    let out = flags.iter().position(|(_, flags)| flags[5] == 0xFF).expect("the boss counts as beaten");
    assert_eq!(flags[out - 1..=out], [(596, [5, 0, 4, 0, 0, 0]), (3444, [5, 0, 4, 0, 0, 0xFF])]);
    assert_eq!(flags.last(), Some(&(4365, [5, 0, 4, 0, 1, 0])), "play in level 2");

    let (quiet_ram, quiet_end, quiet_flags) = way_out("evidence/skip/skip-2-quiet.pads");
    assert_eq!(quiet_ram, "fbb8235d8baf69658af7413fd97669c1e15d5acb", "it holds the buttons");
    assert_eq!((quiet_end, quiet_flags), (end, flags));
}

/// FORCED, by moving the PPU's beam: where an NMI stops the end of Contra's handler, and how many bytes stay on the stack, for each cycle of the window. The write
/// to `$1B` is in cycle 0.
#[test]
fn forced_nmis_in_every_cycle_of_the_window() {
    let rom = contra();
    let pads = pads("traces/random.pads");
    let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::new(rom.prg()));
    for pads in &pads[..700] {
        console.run_frame(*pads, false).unwrap();
    }
    let start = console.snapshot();
    for slack in -3..=24 {
        console.restore(&start);
        let probe = console.probe_mut();
        probe.done.clear();
        let after = u64::try_from(5 + slack).unwrap();
        probe.force = Some(Force { place: Place { bank: 7, pc: 0xC0AB }, skip: 1, times: 1, after });
        let mut stays = None;
        for pads in &pads[700..704] {
            console.run_frame(*pads, false).unwrap();
            // The frame has ended with the edge of the NMI.
            if console.probe().done.len() == 2 {
                stays = stays.or(Some(Handler::stack(&console.snapshot())));
            }
        }
        let done = &console.probe().done;
        assert_eq!(done[1].slack(), slack);
        let (pc, stay) = match slack {
            ..=-1 => (0xC0AF, 7),
            0..=3 => (0xC0B0, 6),
            4..=5 => (0xC0B1, 6),
            6..=9 => (0xC0B2, 5),
            10..=11 => (0xC0B3, 5),
            12..=15 => (0xC0B4, 4),
            16..=19 => (0xC0B5, 3),
            _ => (done[2].outermost, 0),
        };
        assert_eq!((done[2].interrupted.pc, done[2].depth), (pc, u32::from(stay > 0)), "slack {slack}");
        assert_eq!(stays, Some(stay), "slack {slack}: bytes that the logic frame below leaves on the stack");
        assert!((0xC057..0xC060).contains(&done[2].outermost), "the idle loop at the bottom");
        assert_eq!(done[3].depth, 0, "slack {slack}: it returns");
    }
}

/// FORCED, by moving the PPU's beam: an NMI in `init_APU_channels`, called at `7:E740` when the door of level 1 has been destroyed. If the sound code of that NMI calls
/// `play_sound`, which it does where a note of slot 3 ends, and the NMI comes after `sta $07ED` and before `init_pulse_and_noise_channels` clears slot 3, then bank 1 stays
/// mapped and the game crashes. This tries the edges of that stretch and some cycles within and outside of it.
#[test]
fn a_forced_nmi_while_the_door_goes() {
    const FRAME: usize = 3967;
    let rom = contra();
    let pads = pads("crates/corpus/w1.pads");
    let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::new(rom.prg()));
    for pads in &pads[..FRAME] {
        console.run_frame(*pads, false).unwrap();
    }
    let start = console.snapshot();
    let mut crashes = |note_ends: bool, after| {
        console.restore(&start);
        if note_ends {
            // The frame's own NMI takes one, the forced one the other.
            console.poke(0x103, 2);
        }
        console.probe_mut().force = Some(Force { place: Place { bank: 7, pc: 0xE740 }, skip: 0, times: 1, after });
        pads[FRAME..FRAME + 5].iter().any(|pads| console.run_frame(*pads, false).is_err())
    };
    for after in [2, 28, 29, 60, 100, 126, 127, 160] {
        assert_eq!(crashes(true, after), (29..=126).contains(&after), "cycle {after} from `jsr`");
        assert!(!crashes(false, after), "cycle {after}, no note ends");
    }
}

/// The places are those of `contra.dbg`: `handle_sound_slots`, `play_sound`, `init_APU_channels`. That `code` says yes everywhere leaves only opcodes that aren't official.
fn marks(rom: &Rom) -> Marks {
    Marks {
        handler: Handler::find(rom.prg()).expect("Contra's"),
        tick: Place { bank: 1, pc: 0x80D5 },
        play: Place { bank: 7, pc: 0xC16B },
        silence: Place { bank: 7, pc: 0xC183 },
        code: vec![true; rom.prg().len()].into(),
        flags: [0x18, 0x2C, 0x30, 0x3B],
        list: 0x21,
    }
}

/// A console with this input behind it, up to `frame`.
fn before(name: &str, frame: usize) -> (Console<Forced>, Vec<[u8; 2]>) {
    let rom = contra();
    let marks = marks(&rom);
    let mut console = Console::with_probe(rom, PowerOn::default(), Forced::new(marks));
    let mut pads = pads(name);
    let after = pads.split_off(frame);
    pads.iter().for_each(|pads| console.run_frame(*pads, false).unwrap());
    (console, after)
}

/// FORCED: an NMI in the head of a handler, after the list for the PPU is drained and before `$1B` is set, and one in the head of its own handler, and so on. The logic
/// frames then run from the last one to the first, and none of them drains what those before it have written. In the frame in which level 1 is drawn first the list grows by
/// `$3A` with each. With four it runs over into itself, and the game hangs in the drain, with NMIs off. The stack is still far from any limit then.
#[test]
fn forced_nmis_in_one_head_on_top_of_the_other() {
    let run = |console: &mut Console<Forced>, pads: &[[u8; 2]], times| {
        console.probe_mut().begin(&Nest::default(), 0);
        // `sta PPUADDR` in `set_ppu_addr_to_nametables`.
        console.probe_mut().when = (times > 0).then_some(When::Before(Place { bank: 7, pc: 0xC101 }, times));
        pads[..100].iter().for_each(|pads| console.run_frame(*pads, false).expect("no jam"));
        assert_eq!(console.probe().wild, None);
        (console.probe().longest, console.probe().ended > 90)
    };
    let (mut console, pads) = before("crates/corpus/w1.pads", 580);
    let start = console.snapshot();
    let mut done = Vec::new();
    for times in 0..=4 {
        console.restore(&start);
        done.push(run(&mut console, &pads, times));
    }
    assert_eq!(done, [(0x3A, true), (0x74, true), (0xAE, true), (0xE8, true), (0xE8, false)]);
}

/// FORCED: an NMI in the sound's own tick, whose handler runs a tick on top of it. Both keep an address in `$E4/$E5`, and the lower one jumps through it. In this frame, with one
/// player before the wall of level 1, a sound ends: `1:8495` and `1:849A` put the address of `mute_noise_channel` there, `1:849F` jumps. After an NMI in between, `$E4/$E5` is
/// `$91DD`, a table of volumes. An NMI before the first store or after the jump does no harm.
///
/// With X = 5, which the tick on top has left in `$0120`, the table runs as `ORA $06; SLO $06; ORA $04; SLO ($FF,X)`. The last one, at `1:91E3`, takes its address from
/// `$04/$05`, which `draw_sprites` left as `2C 00`: its place in the OAM buffer and a counter that has run out. So `$2C` is shifted from 04 to 08, and the level counts as
/// over. Soon after the CPU jams. **`SLO` is not an official opcode:** a model without those stops at `1:91DF`, with `$2C` still 04.
#[test]
fn a_forced_nmi_before_the_sounds_jump() {
    let (mut console, pads) = before("crates/corpus/p1.pads", 4118);
    let (start, nest) = (console.snapshot(), Nest::default());
    let probe = console.probe_mut();
    probe.begin(&nest, 0);
    probe.sites = Some(Vec::new());
    console.run_frame(pads[0], false).unwrap();
    let sites = console.probe_mut().sites.take().unwrap();
    let jump = sites.iter().position(|site| site.place == Place { bank: 1, pc: 0x849F }).expect("a sound ends");
    let mut ends = Vec::new();
    for site in &sites[jump - 6..=jump + 3] {
        console.restore(&start);
        console.probe_mut().begin(&nest, 0);
        console.probe_mut().when = Some(When::At(site.cycle));
        let jams = pads[..60].iter().any(|pads| console.run_frame(*pads, false).is_err());
        let over = console.probe().changes.iter().any(|change| (change.flag, change.value) == (1, 8));
        assert_eq!(jams, console.probe().wild.is_some(), "{}", site.place);
        assert!(jams || !over);
        ends.push((site.place.pc, jams, over));
    }
    assert_eq!(
        ends,
        [
            (0x8491, false, false),
            (0x8492, false, false),
            (0x8495, false, false),
            (0x8497, true, false),
            (0x849A, true, false),
            (0x849C, true, true),
            (0x849F, true, true),
            (0x86A6, false, false),
            (0x86A8, false, false),
            (0x86AB, false, false),
        ]
    );
}

/// FORCED: an NMI right after the handler's head has switched NMIs off (`sta PPUCTRL` at `7:C11F`). Its own handler switches them on, so they are on as the lower one goes on, up to
/// the next store there. That comes before anything is taken from the list for the PPU, and a second NMI in between does no harm.
#[test]
fn a_forced_nmi_that_leaves_nmis_on() {
    for frame in [581, 700] {
        let (mut console, pads) = before("crates/corpus/w1.pads", frame);
        let start = console.snapshot();
        let first = When::Before(Place { bank: 7, pc: 0xC122 }, 1);
        let probe = console.probe_mut();
        probe.begin(&Nest::default(), 0);
        (probe.when, probe.sites) = (Some(first), Some(Vec::new()));
        pads[..3].iter().for_each(|pads| console.run_frame(*pads, false).unwrap());
        let mut sites = console.probe_mut().sites.take().unwrap();
        // The sprites' DMA, the colours and the list. No NMI can come there otherwise.
        sites.retain(|site| matches!(site.place.pc, 0xC072..0xC07E | 0xCBC9..0xCCB8));
        assert!(sites.len() > 15 && sites.iter().all(|site| site.place.pc < 0xCBF4 || site.place.pc >= 0xCC1C), "{sites:?}");
        for site in sites {
            console.restore(&start);
            let probe = console.probe_mut();
            probe.begin(&Nest::default(), 0);
            (probe.when, probe.then) = (Some(first), Some(When::At(site.cycle)));
            pads[..60].iter().for_each(|pads| console.run_frame(*pads, false).expect("no jam"));
            let probe = console.probe();
            assert_eq!(probe.served.map(|served| served.cycle), Some(site.cycle));
            assert!(probe.wild.is_none() && probe.ended > 55, "{}", site.place);
        }
    }
}

/// Not forced, but made up: any bytes in the cells of the sound, `$0100-$0185`. The ticks of 20 frames after that run only what is code, and end. The game's cells are the same at
/// the end of the first logic frame. Later ones can't be compared: a tick of another length leaves the idle loop another time, and so the game another `RANDOM_NUM`.
#[test]
fn whatever_lies_in_the_sounds_cells() {
    let game = |at: &usize| !matches!(at, 0x100..0x190 | 0x197..0x200 | 0xE0..0xF0 | 0x7ED);
    let mut random = Random::new(1);
    for (name, frame) in [("w1", 1300), ("w2", 1500), ("demos", 3700)] {
        let (mut console, pads) = before(&format!("crates/corpus/{name}.pads"), frame);
        let start = console.snapshot();
        let run = |console: &mut Console<Forced>| {
            console.probe_mut().begin(&Nest::default(), 1);
            pads[..20].iter().for_each(|pads| console.run_frame(*pads, false).expect("no jam"));
            let probe = console.probe_mut();
            assert!(probe.wild.is_none() && probe.ended > 15, "{:?}, {} logic frames", probe.wild, probe.ended);
            probe.ends.pop().expect("one was kept").ram
        };
        let plain = run(&mut console);
        for turn in 0..150 {
            console.restore(&start);
            // The places in the streams alone, all but which sounds play, or everything.
            let cells = match turn % 3 {
                0 => 0x112..0x11E,
                1 => 0x10C..0x186,
                _ => 0x100..0x186,
            };
            cells.for_each(|cell| console.poke(cell, random.byte()));
            if turn % 3 < 2 {
                // Every note ends now.
                (0x100..0x106).for_each(|cell| console.poke(cell, 1));
            }
            let ram = run(&mut console);
            let differ: Vec<_> = (0..0x800).filter(game).filter(|at| ram[*at] != plain[*at]).collect();
            assert!(differ.is_empty(), "{name}, turn {turn}: {differ:04X?}");
        }
    }
}

#[test]
fn another_rom_is_refused() {
    let good = in_project("nes-contra-us/baserom.nes");
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut rom = good.clone();
        change(&mut rom);
        Rom::from_ines(&rom).expect_err("another ROM").to_string()
    };
    assert!(refused(&|rom| rom[0] = b'X').contains("not an iNES file"));
    assert!(refused(&|rom| rom.truncate(10)).contains("not an iNES file"));
    assert!(refused(&|rom| rom[0x1_2345] ^= 1).contains("not Contra (US)"));
    for change in [
        &(|rom: &mut Vec<u8>| rom[6] = 0x11) as &dyn Fn(&mut Vec<u8>), // another mapper
        &|rom| rom[6] |= 4,                                            // a trainer
        &|rom| rom[5] = 1,                                             // CHR ROM
        &|rom| rom[4] = 4,                                             // fewer banks than there are
        &|rom| rom.truncate(0x1_0010),
        &|rom| rom.push(0),
    ] {
        assert!(refused(change).contains("not Contra's board"));
    }
    // What the header says about anything else doesn't matter.
    let mut other = good.clone();
    (other[6], other[7]) = (0x20, 0x08);
    assert!(Rom::from_ines(&other).is_ok());
}
