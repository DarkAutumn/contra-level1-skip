//! The test ROMs, run by the frame loop that runs Contra, in each of the six phases in which `ckrun`
//! can switch a console on.
//!
//! They sit in `test_roms/`, each group with its author's notes. A ROM passes by what it says itself:
//! blargg's later ones leave a code at `$6000`, others write a word on the screen or play one tone.
//! Those that only show something have a digest of the picture, taken after a look at it. What a console would do
//! otherwise is under [`known_failures`] and in [`ACCURACYCOIN_FAILS`], and nowhere among the others.

use crate::{
    bus::{Bus, PowerOn},
    common::ResetKind,
    hunt::Hunt,
    input::JoypadBtn,
    probe::Fast,
};

/// What a ROM shows if it has passed.
#[derive(Clone, Copy)]
enum Want {
    /// `$6000` falls to 0 within so many frames. ROMs that ask for a press of the reset button get it.
    Status(u32),
    /// This stands on the screen after so many frames.
    Says(u32, &'static str),
    /// This is all that stands on the screen after so many frames: the first text if the CPU's first cycle is a get cycle,
    /// else the second.
    IsByCycle(u32, &'static str, &'static str),
    /// The first square channel has played one tone after so many frames. More are an error's number.
    OneTone(u32),
    /// The picture after so many frames has one of these digests.
    Shows(u32, &'static [&'static str]),
    /// As `Shows`, after each of these buttons was pressed in turn, for one frame every eight.
    Pressed(u32, &'static [JoypadBtn], &'static str),
}

/// All ROMs of [`roms!`], [`known_failures`] and AccuracyCoin, but not the fetched ones: folder and name.
pub(crate) fn names() -> Vec<String> {
    let mut names: Vec<_> = NAMES.iter().flat_map(|names| names.iter()).map(|name| (*name).to_owned()).collect();
    names.extend(["accuracycoin/AccuracyCoin".to_owned(), "apu/dmc_dma_double_2007_read".to_owned()]);
    names
}

const PASSED: &str = "Passed";

fn phases() -> impl Iterator<Item = PowerOn> {
    (0..6).map(|i| PowerOn::phase(i / 2, i % 2 == 1))
}

fn boot(rom: &[u8], ram: bool, power_on: PowerOn) -> Bus {
    let mut bus = Bus::with_test_rom(rom, ram, Fast);
    bus.reset(ResetKind::Hard, power_on);
    bus
}

/// The code at `$6000`, once the ROM has said by its mark that there is one.
fn status(bus: &Bus) -> Option<u8> {
    ([1, 2, 3].map(|i| bus.peek(0x6000 + i)) == [0xDE, 0xB0, 0x61]).then(|| bus.peek(0x6000))
}

/// Everything in the first nametable whose tile numbers are ASCII codes.
fn screen(bus: &Bus) -> String {
    let tile = |at: u16| char::from(bus.ppu_bus_peek(0x2000 + at));
    let row = |y: u16| {
        (0..32).map(|x| tile(32 * y + x)).map(|c| if c.is_ascii_graphic() { c } else { ' ' }).collect::<String>()
    };
    (0..30).map(row).map(|row| row.trim().to_owned()).filter(|row| !row.is_empty()).collect::<Vec<_>>().join("\n")
}

fn picture(bus: &Bus) -> String {
    let bytes: Vec<u8> = bus.frame().iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    sha1_smol::Sha1::from(bytes).digest().to_string()[..12].to_owned()
}

fn run(bus: &mut Bus, frames: u32) {
    for _ in 0..frames {
        bus.clock_frame();
        assert!(!bus.jammed, "the CPU has jammed");
    }
}

fn check(rom: &[u8], want: Want, power_on: PowerOn) {
    let mut bus = boot(rom, matches!(want, Want::Status(_)), power_on);
    match want {
        Want::Status(frames) => {
            let mut asked = 0;
            for _ in 0..frames {
                run(&mut bus, 1);
                match status(&bus) {
                    Some(0x81) if asked < 10 => asked += 1,
                    Some(0x81) => {
                        asked = 0;
                        bus.reset(ResetKind::Soft, power_on);
                    }
                    Some(0) => return,
                    Some(code) if code < 0x80 => panic!("code {code}\n{}", screen(&bus)),
                    _ => (),
                }
            }
            panic!("no result\n{}", screen(&bus));
        }
        Want::Says(frames, text) => {
            run(&mut bus, frames);
            assert!(screen(&bus).contains(text), "no \"{text}\" on the screen\n{}", screen(&bus));
        }
        Want::IsByCycle(frames, get, put) => {
            run(&mut bus, frames);
            assert_eq!(screen(&bus), if power_on.first_get { get } else { put });
        }
        Want::OneTone(frames) => {
            let (mut tones, mut playing) = (0, false);
            for _ in 0..frames {
                run(&mut bus, 1);
                let plays = bus.apu.pulse1.counter > 0;
                tones += u32::from(plays && !playing);
                playing = plays;
            }
            assert_eq!(tones, 1);
        }
        Want::Shows(frames, digests) => {
            run(&mut bus, frames);
            assert!(digests.contains(&&*picture(&bus)), "another picture: {}\n{}", picture(&bus), screen(&bus));
        }
        Want::Pressed(frames, buttons, digest) => {
            run(&mut bus, frames);
            for button in buttons {
                bus.pads[0] = button.bit();
                run(&mut bus, 1);
                bus.pads[0] = 0;
                run(&mut bus, 7);
            }
            run(&mut bus, frames);
            assert_eq!(picture(&bus), digest, "another picture\n{}", screen(&bus));
        }
    }
}

macro_rules! roms {
    ($($dir:ident { $($(#[$note:meta])* $rom:ident: $want:expr,)* })*) => {
    $(
        mod $dir {
            use super::{*, Want::*};
            $($(#[$note])* #[test]
            fn $rom() {
                let rom = include_bytes!(concat!("../test_roms/", stringify!($dir), "/", stringify!($rom), ".nes"));
                for power_on in phases() {
                    println!("{power_on:?}");
                    check(rom, $want, power_on);
                }
            })*
        }
    )*
    /// All of them, by folder.
    const NAMES: &[&[&str]] = &[$(&[$(concat!(stringify!($dir), "/", stringify!($rom))),*]),*];
    };
}

roms! {
    cpu {
        branch_backward: Says(30, "PASSED"),
        branch_basics: Says(30, "PASSED"),
        branch_forward: Says(30, "PASSED"),
        dummy_writes_oam: Status(400),
        dummy_writes_ppumem: Status(300),
        exec_space_apu: Status(350),
        exec_space_ppuio: Status(60),
        /// Prints a table for whoever looks at it, and code 0.
        flag_concurrency: Shows(870, &["17c25873ab83"]),
        instr_abs: Status(150),
        instr_abs_xy: Status(450),
        instr_basics: Status(40),
        instr_branches: Status(60),
        instr_brk: Status(40),
        instr_imm: Status(120),
        instr_imp: Status(120),
        instr_ind_x: Status(200),
        instr_ind_y: Status(200),
        instr_jmp_jsr: Status(40),
        instr_misc_abs_x_wrap: Status(40),
        instr_misc_branch_wrap: Status(40),
        instr_misc_dummy_reads: Status(90),
        instr_misc_dummy_reads_apu: Status(200),
        instr_rti: Status(40),
        instr_rts: Status(40),
        instr_special: Status(40),
        instr_stack: Status(200),
        instr_timing_1: Status(1200),
        instr_timing_2_branch: Status(200),
        instr_zp: Status(150),
        instr_zp_xy: Status(350),
        int_branch_delays_irq: Status(500),
        int_cli_latency: Status(40),
        int_irq_and_dma: Status(100),
        int_nmi_and_brk: Status(150),
        int_nmi_and_irq: Status(180),
        nestest: Pressed(10, &[JoypadBtn::Start], "b48815548a4a"),
        overclock: Shows(100, &["fd4aa92aff4e"]),
        ram_after_reset: Status(400),
        regs_after_reset: Status(400),
        sprdma_and_dmc_dma: Status(200),
        sprdma_and_dmc_dma_512: Status(200),
        timing_test: Says(630, "PASSED"),
    }
    ppu {
        color: Shows(12, &["cfaef1b0de13"]),
        ntsc_torture: Shows(10, &["632e2a387cd1"]),
        oam_read: Status(50),
        oam_stress: Status(2000),
        open_bus: Status(300),
        palette: Pressed(10, &[JoypadBtn::Left], "223330d57850"),
        palette_ram: Says(30, "$01"),
        /// Its picture changes a little from frame to frame.
        scanline: Shows(20, &["2fe03ee78806", "3e1fc251f34d"]),
        spr_hit_alignment: Status(70),
        spr_hit_basics: Status(70),
        spr_hit_corners: Status(50),
        spr_hit_double_height: Status(50),
        spr_hit_edge_timing: Says(80, "PASSED"),
        spr_hit_flip: Status(50),
        spr_hit_left_clip: Status(60),
        spr_hit_right_edge: Status(50),
        spr_hit_screen_bottom: Status(60),
        spr_hit_timing_basics: Says(80, "PASSED"),
        spr_hit_timing_order: Says(80, "PASSED"),
        spr_overflow_basics: Says(30, "PASSED"),
        spr_overflow_details: Says(40, "PASSED"),
        spr_overflow_emulator: Says(30, "PASSED"),
        spr_overflow_obscure: Says(40, "PASSED"),
        spr_overflow_timing: Says(170, "PASSED"),
        sprite_ram: Says(30, "$01"),
        tv: Shows(10, &["515f316251c6"]),
        vbl_nmi_basics: Status(180),
        vbl_nmi_clear_timing: Says(140, "PASSED"),
        vbl_nmi_control: Status(60),
        vbl_nmi_disable: Says(130, "PASSED"),
        vbl_nmi_even_odd_frames: Says(120, "PASSED"),
        vbl_nmi_even_odd_timing: Status(180),
        vbl_nmi_frame_basics: Says(200, "PASSED"),
        vbl_nmi_off_timing: Status(260),
        vbl_nmi_on_timing: Status(240),
        vbl_nmi_set_time: Status(220),
        vbl_nmi_suppression: Says(190, "PASSED"),
        vbl_nmi_timing: Says(130, "PASSED"),
        vbl_timing: Says(180, "PASSED"),
        vram_access: Says(30, "$01"),
    }
    apu {
        clock_jitter: Says(30, "$01"),
        dmc: Status(800),
        dmc_basics: Status(50),
        dmc_buffer_retained: OneTone(600),
        /// One of the two results that its author lists.
        dmc_dma_2007_read: Says(40, "5E3DF9C4"),
        dmc_dma_2007_write: Says(40, PASSED),
        dmc_dma_4016_read: Says(30, PASSED),
        dmc_dma_read_write_2007: Says(30, PASSED),
        dmc_latency: OneTone(600),
        dmc_rates: Status(60),
        dmc_status: OneTone(600),
        dmc_status_irq: OneTone(600),
        dpcmletterbox: Shows(2300, &["fcb3137fc034"]),
        irq_flag: Says(30, "$01"),
        irq_flag_timing: Says(30, "$01"),
        irq_timing: Says(30, "$01"),
        len_ctr: Says(40, "$01"),
        len_halt_timing: Says(30, "$01"),
        len_reload_timing: Says(30, "$01"),
        len_table: Says(30, "$01"),
        len_timing: Status(150),
        len_timing_mode0: Says(40, "$01"),
        len_timing_mode1: Says(40, "$01"),
        noise: Status(1300),
        reset_4015_cleared: Status(100),
        reset_4017_timing: Status(100),
        reset_4017_written: Status(100),
        reset_irq_flag_cleared: Status(100),
        reset_len_ctrs_enabled: Status(100),
        reset_timing: Says(30, "$01"),
        reset_works_immediately: Status(100),
        square: Status(1100),
        test_1: Says(20, "TEST PASSED"),
        /// As on a console, where it passed on one side of the APU's clock and failed on the other:
        /// <https://forums.nesdev.org/viewtopic.php?t=11174>. It doesn't say what failed.
        test_2: IsByCycle(20, "TEST PASSED", "TEST FAILED"),
        test_3: Says(20, "TEST PASSED"),
        test_4: Says(20, "TEST PASSED"),
        test_5: Says(20, "TEST PASSED"),
        /// As `test_2`.
        test_6: IsByCycle(20, "TEST PASSED", "TEST FAILED"),
        test_7: Says(20, "TEST PASSED"),
        test_8: Says(20, "TEST PASSED"),
        test_9: Says(20, "TEST PASSED"),
        test_10: Says(20, "TEST PASSED"),
        triangle: Status(700),
    }
}

/// What these ROMs show here and would not show on a console. Pinned, so that a change is seen.
mod known_failures {
    use super::*;

    /// Two reads of `$2007` in a row: a PPU takes the second only in part, and what it gives depends on the chip. Its author lists five
    /// results, and `D84F6815` is none of them. Here each read is a read of its own. Contra never reads `$2007`, and the hunt has
    /// to report it if a crashed game does.
    #[test]
    fn dmc_dma_double_2007_read() {
        for power_on in phases() {
            let mut bus = boot(include_bytes!("../test_roms/apu/dmc_dma_double_2007_read.nes"), false, power_on);
            run(&mut bus, 30);
            assert_eq!(screen(&bus), "22 33 44 55 66\n33 44 55 66 77\nD84F6815");
        }
    }
}

/// Every ROM that fetch-test-roms.sh gets is one that a test runs, for NROM, and none has a bank of Contra's in it.
#[test]
fn the_roms_in_git_are_test_roms() {
    #[rustfmt::skip]
    const CONTRA_BANKS: [&str; 8] = [
        "67fb282a0b0297b57ec3650474cb1a3557b40c3c",
        "0e6260379156ce91b78241b9e369a38f4002ca0a",
        "ec0f287776c7d89c1eec9f0fd3beee52b6fefc4e",
        "f0b0a9ea2f063dfb5ddd9eec1cbb2cec9849a0fc",
        "af5ffbebe6a4227630a48994628eece590537db1",
        "22ef22d9351f654972681203d2e8060d953a4808",
        "1f5a3bd587bda4d61d5497e89aba367d5c1c902f",
        "73a61b47638ff93af0adc67d85ac74f70b63c91f",
    ];
    let mut names = names();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("test_roms");
    let mut found = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("the test ROMs") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.extend((path != root.join("fetched")).then_some(path));
            } else if path.extension().is_some_and(|extension| extension == "nes") {
                let rom = std::fs::read(&path).expect("a ROM");
                assert_eq!((&rom[..4], rom[6] >> 4, rom[7] >> 4), (&b"NES\x1A"[..], 0, 0), "{path:?} is for NROM");
                for bank in rom[16..].chunks(0x4000) {
                    let hash = sha1_smol::Sha1::from(bank).digest().to_string();
                    assert!(!CONTRA_BANKS.contains(&&*hash), "{path:?} has a bank of Contra's");
                }
                let name = path.strip_prefix(&root).expect("below the root").with_extension("");
                found.push(name.to_str().expect("a name").to_owned());
            } else {
                assert!(
                    ["txt", "tsv", ""].contains(&path.extension().map_or("", |e| e.to_str().unwrap_or("?"))),
                    "what is {path:?}?"
                );
            }
        }
    }
    names.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, names);
}

/// AccuracyCoin's tests that this console fails, and the code that each gives.
///
/// Why RAM can't show them as long as Contra runs as it was written: the PPU's failures reach the CPU only through bits 5 and 6 of `$2002`
/// and through `$2004` and `$2007`. Contra throws away what it reads from `$2002` but for bit 7, and never reads the other two. It never
/// reads `$4015` either, and lets no IRQ in. **A game that has crashed can do all of that.** So the hunt has to report such reads, and to try
/// what changes if those bits of `$2002` are 0.
const ACCURACYCOIN_FAILS: &[(&str, u8)] = &[
    // The flag can be read for two cycles even if `$4017` keeps it down. What the test looks at after that, up to the cycle in which
    // the IRQ comes, is not reached. Through `$4015`.
    ("APU Tests / Frame Counter IRQ", 0x4E),
    // DMA for a sample at an address like `$C015` while the CPU reads `$4015`: bit 5 of what the CPU gets comes from the bus inside
    // the CPU, and here from the one outside, which DMA has just used. Through `$4015`.
    ("CPU Behavior 2 / Internal Data Bus", 0x0A),
    // The board has CHR RAM.
    ("PPU Behavior / CHR ROM is not writable", 0x06),
    // The sprites that the last lines of a picture found are fetched on its pre-render line and drawn on line 0. That happens in every
    // frame of every game, Contra's too, and can set the bit for sprite 0. Through bit 6.
    ("Advanced Sprite Evaluation / Sprites On Scanline 0", 0x0A),
    // Sprites after a write to `$2001`, `$2003` or `$2004` in the middle of the picture. Through bits 5 and 6, and `$2004`.
    ("Sprite Evaluation / Arbitrary Sprite zero", 0x0A),
    ("Sprite Evaluation / Misaligned OAM behavior", 0x06),
    ("Sprite Evaluation / OAM Corruption", 0x0A),
    ("Advanced Sprite Evaluation / Stale Sprite Shift Regs", 0x0E),
    ("Advanced Sprite Evaluation / Frozen OAM2 Increment", 0x0A),
    ("Advanced Sprite Evaluation / Misaligned OAM2 Address", 0x0E),
    // What `$2004` and `$2007` give while the picture is drawn. Through these.
    ("PPU Misc. / Address $2004 behavior", 0x12),
    ("PPU Misc. / $2004 Stress Test", 0x0A),
    ("PPU Misc. / $2007 Stress Test", 0x0A),
    // The background's fetches as rendering goes off and on, and as `$2007` is read or `$2006` written between two of them. Through bit 6
    // and `$2007`.
    ("Advanced Background Evaluation / Stale BG Shift Registers", 0x0E),
    ("Advanced Background Evaluation / BG Serial In", 0x0A),
    ("Advanced Background Evaluation / ALE + Read", 0x0A),
    ("Advanced Background Evaluation / Hybrid Addresses", 0x0A),
];

/// Tests that a console can pass in several ways, and the code for ours. All others give 1.
const ACCURACYCOIN_KINDS: &[(&str, u8)] = &[
    // The high byte is ANDed with A and X.
    ("Unofficial Instructions: SH* / $93 SHA indirect,Y", 0x05),
    ("Unofficial Instructions: SH* / $9F SHA absolute,Y", 0x05),
    ("Unofficial Instructions: SH* / $9B SHS absolute,Y", 0x05),
    // A sample's first DMA comes two APU cycles after the write to `$4015`, not three.
    ("APU Registers and DMA tests / DMA + $2002 Read", 0x05),
    ("CPU Behavior 2 / DMA Landing on Write", 0x05),
    // The pads count reads in a row as one, as on the NES and the AV Famicom.
    ("APU Registers and DMA tests / DMA + $4016 Read", 0x05),
    ("APU Tests / Controller Clocking", 0x05),
    // Sprite DMA from a page whose addresses hit the pads' clocks them. Consoles differ.
    ("APU Tests / APU Register Activation", 0x09),
    // Revision G of the PPU.
    ("PPU Behavior / PPU Read Buffer", 0x41),
];

/// The one that tells an early chip from a late one, with the codes of both.
const ACCURACYCOIN_CHIP: (&str, [u8; 2]) = ("APU Registers and DMA tests / Implicit DMA Abort", [0x09, 0x05]);

/// The codes with [`PowerOn::slow_load`]. The first two are the tests' own for such a CPU. The others fail, since they count on the usual one to
/// find their place, and nobody has said what they give on a console that has the other.
const ACCURACYCOIN_SLOW: &[(&str, u8)] = &[
    ("APU Registers and DMA tests / DMA + $2002 Read", 0x09),
    ("CPU Behavior 2 / DMA Landing on Write", 0x09),
    ("APU Registers and DMA tests / Explicit DMA Abort", 0x0A),
    ("APU Registers and DMA tests / Implicit DMA Abort", 0x0A),
    ("APU Tests / Delta Modulation Channel", 0x4A),
];

/// AccuracyCoin's 147 tests, all in one run, on late and early chips. `test_roms/accuracycoin/tests.tsv` says where it keeps their
/// results: 1 in the low two bits for passed, 2 for failed, and a code above them.
#[test]
fn accuracycoin() {
    let rom = include_bytes!("../test_roms/accuracycoin/AccuracyCoin.nes");
    let table = include_str!("../test_roms/accuracycoin/tests.tsv");
    let tests: Vec<_> = table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_once('\t').expect("address and name"))
        .collect();
    assert!(
        ACCURACYCOIN_FAILS.iter().chain(ACCURACYCOIN_KINDS).all(|(name, _)| tests.iter().any(|(_, test)| test == name))
    );
    assert!(
        ACCURACYCOIN_FAILS.iter().all(|(_, code)| code & 3 == 2)
            && ACCURACYCOIN_KINDS.iter().all(|(_, code)| code & 3 == 1)
    );
    let slow = PowerOn { slow_load: true, ..PowerOn::default() };
    let keeps = PowerOn { keeps_late_byte: true, ..PowerOn::default() };
    for power_on in phases().flat_map(|p| [p, PowerOn { late_chip: false, ..p }]).chain([slow, keeps]) {
        println!("{power_on:?}");
        let mut bus = boot(rom, false, power_on);
        run(&mut bus, 30);
        bus.pads[0] = JoypadBtn::Start.bit();
        run(&mut bus, 2);
        bus.pads[0] = 0;
        run(&mut bus, 4470);
        assert_eq!((usize::from(bus.peek(0x37)), tests.len()), (147, 147), "all have run");
        for (addr, name) in &tests {
            let listed = ACCURACYCOIN_FAILS.iter().chain(ACCURACYCOIN_KINDS).find(|(test, _)| test == name);
            let slow = ACCURACYCOIN_SLOW.iter().find(|(test, _)| power_on.slow_load && test == name);
            let want = match slow.or(listed) {
                Some((_, code)) => *code,
                None if *name == ACCURACYCOIN_CHIP.0 => ACCURACYCOIN_CHIP.1[usize::from(power_on.late_chip)],
                None => 0x01,
            };
            let got = bus.peek(u16::from_str_radix(addr, 16).expect("hex"));
            assert_eq!(got, want, "{name}: {got:02X}, not {want:02X}");
        }
    }
}

/// Fiskbit's programs that count the cycles which the sample channel's DMA takes from the CPU, against what they gave on consoles.
/// The two "stop" programs come from <https://forums.nesdev.org/viewtopic.php?p=275734#p275734>, and
/// <https://forums.nesdev.org/viewtopic.php?p=283380#p283380> has two RP2A03Gs of 1987 and 1989 without the four cycles and
/// two of 1991 with them. The "start" program is from <https://forums.nesdev.org/viewtopic.php?p=249890#p249890>.
mod fetched {
    use super::*;

    fn rom(name: &str) -> Vec<u8> {
        let path = format!("{}/test_roms/fetched/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(&path).unwrap_or_else(|_| panic!("{path} is missing: run crates/core/fetch-test-roms.sh"))
    }

    /// Both "stop" programs show a table: for each place of the write to `$4015` the cycles that were lost, and those on a
    /// late chip. An early one differs where a sample's only byte comes as the output cycle ends.
    fn lost(name: &str, late: [u8; 12], early: [u8; 12]) {
        let rom = rom(name);
        // What becomes of a late byte shows in neither.
        let keeps = [true, false].map(|late_chip| PowerOn { keeps_late_byte: true, late_chip, ..PowerOn::default() });
        for power_on in phases().flat_map(|p| [p, PowerOn { late_chip: false, ..p }]).chain(keeps) {
            println!("{power_on:?}");
            let mut bus = boot(&rom, false, power_on);
            run(&mut bus, 400);
            let got: Vec<u8> = (4..16).map(|row| bus.nametable(0x2000 + 32 * row + 12)).collect();
            assert_eq!(got, if power_on.late_chip { late } else { early });
        }
    }

    #[test]
    fn dmc_dma_explicit_stop() {
        let table = [4, 4, 4, 4, 3, 4, 1, 1, 0, 0, 0, 0];
        lost("dmc_dma_explicit_stop_test.nes", table, table);
    }

    #[test]
    fn dmc_dma_implicit_stop() {
        let late = [0, 0, 0, 0, 4, 4, 1, 1, 0, 0, 0, 0];
        lost("dmc_dma_implicit_stop_test.nes", late, [0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0]);
    }

    /// The ways in which the start program is run. It puts itself on one half of the APU's cycle, so the one in which the console starts
    /// changes nothing. But a test that comes a cycle later finds the halves the other way round.
    const PLACES: [(bool, bool); 3] = [(false, false), (true, false), (false, true)];

    /// One of the start program's 15 tests: A goes on to the next, Start to the frames of one half of the APU's cycle,
    /// Right makes it a cycle later.
    fn start(rom: &[u8], test: usize, half: usize, late_chip: bool, (first_get, later): (bool, bool)) -> Bus {
        let mut bus = boot(rom, false, PowerOn { late_chip, ..PowerOn::phase(0, first_get) });
        run(&mut bus, 30);
        let half = if later { 3 - half } else { half };
        let presses = [(JoypadBtn::A, test), (JoypadBtn::Start, half), (JoypadBtn::Right, usize::from(later))];
        for button in presses.into_iter().flat_map(|(button, times)| std::iter::repeat_n(button, times)) {
            bus.pads[0] = button.bit();
            run(&mut bus, 2);
            bus.pads[0] = 0;
            run(&mut bus, 2);
        }
        run(&mut bus, 10);
        bus
    }

    /// The cycles for which the picture is grey: a bar in lines 77 to 81 with a white dot at either end.
    fn bar(bus: &Bus) -> usize {
        let mut dots = 0;
        for line in bus.frame().chunks(256).skip(77).take(5) {
            let colour = |x: usize| line[x] & 0x3F;
            let grey = |x: &usize| colour(*x) == 0;
            if let (Some(first), Some(last)) = ((1..255).find(grey), (1..255).rfind(grey)) {
                dots += (first - 1..=last + 1).filter(|x| matches!(colour(*x), 0x00 | 0x30)).count();
            }
        }
        dots / 3
    }

    /// How long the bar is, and by how much it is longer now and then, for both halves. The table is the readme's, from an AV Famicom
    /// with an RP2A03H. A Famicom with a first RP2A03 gave the same but for the four cycles, which never came.
    #[test]
    fn dmc_dma_start_bars() {
        let rom = rom("dmc_dma_start_test_v2.nes");
        type Bar = (usize, &'static [usize]);
        #[rustfmt::skip]
        const TABLE: [(usize, [Bar; 2]); 10] = [
            (0x0, [(13, &[]), (13, &[])]),
            (0x1, [(16, &[1, 4]), (16, &[1, 4])]),
            (0x2, [(16, &[1, 4]), (16, &[4])]),
            (0x3, [(16, &[1, 4]), (17, &[1, 4])]),
            (0x4, [(17, &[1, 4]), (16, &[1, 4])]),
            (0x5, [(8, &[]), (11, &[4])]),
            (0x8, [(17, &[1, 4]), (17, &[4])]),
            (0x9, [(17, &[4]), (17, &[1, 4])]),
            (0xA, [(17, &[4]), (17, &[4])]),
            (0xB, [(17, &[4]), (18, &[4])]),
        ];
        let check = &|(test, halves): (usize, [Bar; 2]), place| {
            for (half, (solid, longer)) in (1..).zip(halves) {
                // Once is enough for the early chip.
                for late_chip in [true, false].into_iter().take(if place == PLACES[0] { 2 } else { 1 }) {
                    let mut bus = start(&rom, test, half, late_chip, place);
                    let mut seen = std::collections::BTreeSet::new();
                    for _ in 0..720 {
                        run(&mut bus, 1);
                        seen.insert(bar(&bus));
                    }
                    seen.remove(&0); // every other picture has no bar
                    let want = std::iter::once(0)
                        .chain(longer.iter().copied())
                        .filter(|n| late_chip || *n != 4)
                        .map(|n| solid + n);
                    assert!(
                        seen.iter().copied().eq(want),
                        "test {test:X} half {half} late chip {late_chip} {place:?}: {seen:?}, want {solid} and {longer:?} more"
                    );
                }
            }
        };
        std::thread::scope(|scope| {
            for row in TABLE {
                scope.spawn(move || PLACES.into_iter().for_each(|place| check(row, place)));
            }
        });
    }

    /// The program's test 7 against its test 6: what the DMA of a sample's first byte, and one right after it, add to a sprite DMA in which
    /// they fall. The readme has 2 cycles, and 2 more now and then in one half or 4 more in the other. The bars are longer than a line,
    /// so this counts cycles, from the write that makes the picture grey to the one that ends it.
    #[test]
    fn dmc_dma_start_in_a_sprite_dma() {
        let rom = rom("dmc_dma_start_test_v2.nes");
        for place in PLACES {
            let lengths = |test: usize, half: usize, late_chip: bool| {
                let bus = start(&rom, test, half, late_chip, place);
                let mut watched = Bus::with_test_rom(&rom, false, Hunt::default());
                watched.state = bus.state;
                watched.after_change();
                let (send, rows) = std::sync::mpsc::channel();
                watched.probe.trace = Some(Box::new(move |row| send.send(*row).unwrap()));
                let mut seen = std::collections::BTreeSet::new();
                for _ in 0..720 {
                    watched.clock_frame();
                    let rows: Vec<_> = rows.try_iter().collect();
                    for code in rows.windows(5) {
                        // STX $2001; LDX $8000 or STY $4015; STY $4014; STA $2001; JMP
                        if matches!(
                            code.iter().map(|row| row.opcode).collect::<Vec<_>>()[..],
                            [0x8E, 0xAE | 0x8C, 0x8C, 0x8D, 0x4C]
                        ) {
                            seen.insert(code[4].cycle - code[1].cycle);
                        }
                    }
                }
                seen
            };
            for half in [1, 2] {
                let without = lengths(6, half, true);
                assert_eq!(without.len(), 1, "always the same without a sample");
                let base = without.first().expect("one") + 2;
                for late_chip in [true, false] {
                    // The second DMA is what an early chip doesn't have, so neither length can come there. The readme
                    // speaks only of the four cycles.
                    let mut want = vec![base];
                    want.extend(late_chip.then_some(base + 2 * half as u64));
                    let seen: Vec<_> = lengths(7, half, late_chip).into_iter().collect();
                    assert_eq!(seen, want, "half {half}, late chip {late_chip}, {place:?}");
                }
            }
        }
    }

    /// The bits that a pad loses if DMA falls on the instruction that reads it: the program counts at `$E0` the frames with one or more,
    /// at `$E1` those with two or more.
    #[test]
    fn dmc_dma_start_bits() {
        let rom = rom("dmc_dma_start_test_v2.nes");
        let table =
            [(0xC, [("all", "few"), ("none", "none")]), (0xD, [("none", "none"); 2]), (0xE, [("none", "none"); 2])];
        for ((test, want), place) in table.into_iter().flat_map(|row| PLACES.map(|place| (row, place))) {
            for (half, want) in want.into_iter().enumerate() {
                let mut bus = start(&rom, test, half + 1, true, place);
                let before = [0xE0, 0xE1].map(|at| bus.peek(at));
                run(&mut bus, 240);
                let how_often = |i: usize| match bus.peek(0xE0 + i as u16).wrapping_sub(before[i]) {
                    0 => "none",
                    1..=12 => "few",
                    119.. => "all",
                    _ => "some",
                };
                assert_eq!((how_often(0), how_often(1)), want, "test {test:X} half {}", half + 1);
            }
        }
    }
}
