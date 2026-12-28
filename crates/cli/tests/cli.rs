//! The tool from outside, on Contra. These need the ROM and fail without it.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder of a test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs the tool in the project's folder. Gives the exit status and what it said.
fn contra(args: &[&str]) -> (i32, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_contra")).args(args).current_dir(project()).output().unwrap();
    let said = [done.stdout, done.stderr].map(|bytes| String::from_utf8(bytes).unwrap()).concat();
    (done.status.code().expect("no signal"), said)
}

fn fine(args: &[&str]) -> String {
    let (status, said) = contra(args);
    assert_eq!(status, 0, "contra {args:?}: {said}");
    said
}

/// The names of the inputs that lie in a folder.
fn pads_of(folder: &Path) -> Vec<String> {
    let names = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names.filter(|name| name.ends_with(".pads")).collect()
}

fn sha1(path: &Path) -> String {
    sha1_smol::Sha1::from(fs::read(path).unwrap()).digest().to_string()
}

#[test]
fn a_trace_is_ckruns_and_a_difference_is_named() {
    let folder = folder("trace");
    let trace = folder.join("none.trace");
    let path = trace.to_str().unwrap();
    fine(&["replay", "traces/none.pads", "--trace", path]);
    // As in crates/core/tests/contra.rs.
    assert_eq!(sha1(&trace), "cd773166b413a990ef21f307fbd53d1197093b35");
    assert!(fine(&["replay", "traces/none.pads", "--compare", path]).contains("no difference"));

    let mut bytes = fs::read(&trace).unwrap();
    bytes[0x800 * 1234 + 0x123] ^= 0x40;
    bytes[0x800 * 1234 + 0x7FF] ^= 0x01;
    fs::write(&trace, &bytes).unwrap();
    let (status, said) = contra(&["replay", "traces/none.pads", "--compare", path]);
    let there = [bytes[0x800 * 1234 + 0x123], bytes[0x800 * 1234 + 0x7FF]];
    let [a, b] = there;
    let want =
        format!("frame 1234 differs: 0123={:02X}/{a:02X} 07FF={:02X}/{b:02X} (2 bytes, ours/theirs)", a ^ 0x40, b ^ 1);
    assert_eq!((status, said.lines().last()), (1, Some(&*want)));
    // Frames that nobody wants to compare may differ.
    fine(&["replay", "traces/none.pads", "--compare", path, "--frames", "1235-1300"]);
}

#[test]
fn a_run_goes_on_from_a_file() {
    let folder = folder("state");
    let [state, whole, part] = ["a.state", "whole", "part"].map(|name| folder.join(name).to_str().unwrap().to_owned());
    let pads = "traces/random.pads";
    let frames = ["--frames", "900-1100"];
    fine(
        &[
            &["replay", pads, "--save", "899", &state, "--digests", &whole, "--get-first", "1", "--early-chip"],
            &frames[..],
        ]
        .concat(),
    );
    let said =
        fine(&[&["replay", pads, "--from", &state, "--digests", &part, "--check", &whole], &frames[..]].concat());
    assert!(said.contains("get first 1") && said.contains("early chip"), "the state says how it began: {said}");
    assert_eq!(fs::read(&whole).unwrap(), fs::read(&part).unwrap());

    // Other buttons, so another machine: the first frame and the parts are named.
    let (status, said) =
        contra(&["replay", "traces/none.pads", "--from", &state, "--check", &whole, "--frames", "900-1100"]);
    assert_eq!(status, 1, "{said}");
    assert!(said.lines().last().unwrap().starts_with("frame 9") && said.contains(" differs in cpu"), "{said}");

    // A damaged file.
    let mut bytes = fs::read(&state).unwrap();
    bytes[5000] ^= 1;
    fs::write(&state, bytes).unwrap();
    let (status, said) = contra(&["replay", pads, "--from", &state]);
    assert!(status == 2 && said.contains("damaged"), "{said}");
}

/// What `ckrun --watch` and `--reach` say of the same run, but that it names the bank at `$8000` for places from `$C000` on.
#[test]
fn the_hooks_say_what_ckrun_says() {
    let said = fine(&[
        "replay",
        "traces/random.pads",
        "--frames",
        "0-700",
        "--watch",
        "2C-2C",
        "--reach",
        "7:C060,7:C001,2:8000",
    ]);
    let lines: Vec<_> = said.lines().filter(|line| line.starts_with("frame")).collect();
    assert_eq!(lines, HOOKS, "{said}");
    assert!(said.contains("2:8000 never runs"), "{said}");
    // What another console may do differently comes with it.
    assert!(said.starts_with("console: PPU lead 6, get first 0, first sample tick 1024, late chip\n"), "{said}");
    assert!(said.contains("\nrare: PadHeld "), "{said}");
}

/// Contra gets to its idle loop in the same frame on every console, and to its second bank in none so early.
#[test]
fn an_input_runs_on_every_console() {
    let folder = folder("consoles");
    let pads = folder.join("short.pads");
    fs::write(&pads, "00 00\n".repeat(30)).unwrap();
    let ask = ["consoles", pads.to_str().unwrap(), "--reach", "7:C057,2:8000"];
    let said = fine(&ask);
    let lines: Vec<_> = said.lines().collect();
    assert_eq!(lines.len(), 144 + 4, "{said}");
    assert!(said.contains("3 of the 1712 first ticks"), "{said}");
    assert!(lines[0].contains("late chip: the first console's RAM, frame "), "{said}");
    let kinds: std::collections::HashSet<_> = lines[..144].iter().map(|line| line.split(": ").next()).collect();
    assert_eq!(kinds.len(), 144, "two consoles are the same");
    assert!(said.contains("7:C057 runs on 144 of 144") && said.contains("2:8000 runs on 0 of 144"), "{said}");
    let flipped = fine(&[&ask[..], &["--flip", "20:01A0.3"]].concat());
    assert_eq!(flipped.matches("2:8000 never runs").count(), 144, "{flipped}");

    // One console, but for the sample timer's first tick.
    let said = fine(&[&ask[..], &["--ticks", "20", "--get-first", "1", "--early-chip"]].concat());
    let lines: Vec<_> = said.lines().collect();
    assert_eq!(lines.len(), 21 + 4, "{said}");
    let tick = |line: &str| -> u64 { line.split_once("tick ").unwrap().1.split(',').next().unwrap().parse().unwrap() };
    let ticks: Vec<_> = lines[1..21].iter().map(|line| tick(line)).collect();
    assert!(ticks.iter().all(|tick| tick % 2 == 1 && *tick < 3424) && ticks.is_sorted_by(|a, b| a < b), "{ticks:?}");
    assert!((ticks[0], ticks[19]) == (1, 1 + 2 * 1626) && lines[0].contains("tick 1023, early chip"), "{said}");
}

/// Whoever looks for something that never comes about has to hear why.
#[test]
fn what_would_not_be_looked_at_is_refused() {
    let folder = folder("vacuous");
    let [state, digests] = ["a.state", "digests"].map(|name| folder.join(name).to_str().unwrap().to_owned());
    let replay = |more: &[&str]| contra(&[&["replay", "traces/random.pads"], more].concat());
    replay(&["--frames", "90-110", "--digests", &digests, "--save", "99", &state]);
    assert!(
        fine(&["replay", "traces/random.pads", "--frames", "90-110", "--check", &digests])
            .contains(" 21 compared, no difference")
    );

    // Digests of frames before those to check.
    let mut lines: Vec<_> = fs::read_to_string(&digests).unwrap().lines().map(str::to_owned).collect();
    let at = lines.iter().position(|line| line.starts_with("105 ")).unwrap();
    let last = lines[at].pop().unwrap();
    lines[at].push(if last == '0' { '1' } else { '0' });
    fs::write(&digests, lines.join("\n") + "\n").unwrap();
    for (from, status) in [("90", 1), ("100", 2)] {
        let (got, said) = replay(&["--frames", &format!("{from}-110"), "--check", &digests]);
        assert_eq!(got, status, "{said}");
    }
    lines.retain(|line| !line.starts_with('9'));
    fs::write(&digests, lines.join("\n") + "\n").unwrap();
    assert_eq!(replay(&["--frames", "100-110", "--check", &digests]).0, 1);

    // Changes in frames that don't run.
    for (when, more, status) in
        [("100", &["--from", &*state][..], 0), ("99", &["--from", &*state], 2), ("110", &[], 0), ("111", &[], 2)]
    {
        let (got, said) = replay(&[&["--frames", "100-110", "--flip", &format!("{when}:01A0.3")], more].concat());
        assert_eq!(got, status, "{when}: {said}");
    }
    let pads = folder.join("short.pads");
    fs::write(&pads, "00 00\n".repeat(5)).unwrap();
    assert_eq!(contra(&["consoles", pads.to_str().unwrap(), "--ticks", "1", "--flip", "5:01A0.3"]).0, 2);
}

/// The commands that no other test runs.
#[test]
fn the_other_commands_run() {
    let folder = folder("others");
    let pads = folder.join("short.pads");
    fs::write(&pads, "00 00\n".repeat(5)).unwrap();
    let pads = pads.to_str().unwrap();

    let said = fine(&["instructions", pads, "--frames", "3-4"]);
    let rows: Vec<Vec<_>> =
        said.lines().filter(|line| !line.starts_with('#')).map(|line| line.split(' ').collect()).collect();
    assert!(said.starts_with("# PPU lead 6, "), "{}", &said[..80]);
    assert!(rows.iter().all(|row| row.len() == 11) && rows.iter().any(|row| row[4] == "7:C060"));
    assert_eq!((rows[0][0], rows[rows.len() - 1][0]), ("3", "4"));

    assert_eq!(fine(&["bench", pads]).matches(" frames/s ").count(), 4);

    let programs = folder.join("programs");
    fine(&["programs", programs.to_str().unwrap(), "2"]);
    let file = |name: &str| programs.join(name).to_str().unwrap().to_owned();
    fine(&["replay", &file("1.pads"), "--rom", &file("1.nes"), "--other-rom"]);
    assert_eq!(contra(&["programs", programs.to_str().unwrap(), "2", "--early-chip"]).0, 2, "it would mean nothing");
}

/// `contra video agree` against a recording that is made of the tool's own pictures and has lost two of them, as the real one does.
#[test]
fn an_input_agrees_with_its_own_pictures() {
    let folder = folder("agree");
    let file = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let (pads, luma) = ("tools/video/inputs/game4.pads", file("luma"));
    let console = ["--dot-offset", "2", "--get-first", "1"];
    let with = |words: &[&str]| contra(&[words, &console].concat());
    assert_eq!(with(&["video", "draw", pads, &file("indices"), "--frames", "700-712"]).0, 0);
    let color = |index: usize| (index * 29 % 64 * 3 + 30) as u8;
    let pictures = fs::read(file("indices")).unwrap();
    // The recording's frames 100 to 110 are the console's 700 to 704 and 707 to 712.
    let kept = pictures.chunks(256 * 240).enumerate().filter(|(at, _)| !(5..7).contains(at));
    fs::write(&luma, kept.flat_map(|(_, picture)| picture.iter().map(|index| color(usize::from(*index)))).collect::<Vec<_>>()).unwrap();
    let colors: Vec<_> = (0..64).map(|index| color(index).to_string()).collect();
    fs::write(file("luma.info"), format!("100 {} 105\n", colors.join(" "))).unwrap();

    let agree = |more: &[&str]| with(&[&["video", "agree", &luma, pads, "700"], more].concat());
    let (status, said) = agree(&["--frames", "100-110"]);
    assert!(status == 0 && said.starts_with("11 of 11 pictures agree"), "{said}");
    // The scroll, from the frame of the poke on.
    let (status, said) = agree(&["--frames", "100-110", "--poke", "709:00FD=77"]);
    assert!(status == 0 && said.starts_with("107 to 110 don't agree") && said.contains("7 of 11 pictures agree"), "{said}");
    let (status, said) = with(&["video", "agree", &luma, pads, "701", "--frames", "100-103"]);
    assert!(status == 0 && !said.contains("4 of 4 pictures agree"), "a frame late: {said}");
    assert_eq!(agree(&["--frames", "100-110", "--poke", "712:003B=00"]).0, 0, "the last frame that runs");
    for refused in [&["--frames", "100-110", "--poke", "713:003B=01"][..], &["--frames", "99-110"], &["--frames", "100-111"], &["--frames", "100-110", "--flip", "705:003B.1"]] {
        assert_eq!(agree(refused).0, 2, "{refused:?}");
    }
}

/// `contra quiet` takes away a press that does nothing and leaves those on which the run depends.
#[test]
fn a_quiet_input_does_the_same() {
    let folder = folder("quiet");
    let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let input = fs::read_to_string(project().join("evidence/nesting/depth-10-bridge.pads")).unwrap();
    let mut lines: Vec<_> = input.lines().take(700).map(str::to_owned).collect();
    // Select, in play.
    let select = 650;
    let (one, two) = lines[select].split_once(' ').unwrap();
    lines[select] = format!("{:02X} {two}", u8::from_str_radix(one, 16).unwrap() | 4);
    fs::write(path("loud.pads"), lines.join("\n") + "\n").unwrap();
    assert!(fine(&["quiet", &path("loud.pads"), &path("quiet.pads")]).contains(" presses taken away, "));
    let quiet = fs::read_to_string(path("quiet.pads")).unwrap();
    let pads = |line: &str| line.split(' ').map(|pad| u8::from_str_radix(pad, 16).unwrap()).collect::<Vec<_>>();
    assert_eq!(quiet.lines().count(), lines.len());
    assert!(quiet.lines().zip(&lines).all(|(quiet, loud)| pads(quiet).iter().zip(pads(loud)).all(|(quiet, loud)| quiet & !loud == 0)), "a new press");
    assert_eq!(pads(quiet.lines().nth(select).unwrap())[0] & 4, 0, "Select does nothing");
    assert!(quiet.lines().any(|line| pads(line)[0] & 8 != 0), "without Start there would be no game");
    let end = |name: &str| {
        let digests = path(&format!("{name}.digests"));
        fine(&["replay", &path(name), "--digests", &digests]);
        fs::read_to_string(digests).unwrap().lines().last().unwrap().to_owned()
    };
    assert_eq!(end("quiet.pads"), end("loud.pads"), "the whole machine at the end");
}

/// Files that a small search for nested logic frames writes, with what is in them.
#[test]
fn a_beam_is_the_same_on_any_number_of_threads() {
    let folder = folder("beam");
    let input = project().join("evidence/nesting/bytes-101-screen3.pads");
    let beam = |name: &str, more: &[&str]| {
        let out = folder.join(name);
        let ask = ["nesting", "beam", input.to_str().unwrap(), out.to_str().unwrap(), "--frames", "3418-3420", "--beam", "4"];
        let said = fine(&[&ask[..], more].concat());
        let mut files: Vec<_> = fs::read_dir(out).unwrap().map(|file| file.unwrap()).collect();
        files.sort_by_key(|file| file.file_name());
        let files: Vec<_> = files.iter().map(|file| (file.file_name(), fs::read(file.path()).unwrap())).collect();
        // The seconds differ.
        let said: Vec<String> = said.lines().map(|line| line.split_once(" s  ").map_or(line, |(_, line)| line).to_owned()).collect();
        (files, said)
    };
    let one = beam("one", &["--jobs", "1"]);
    assert!(one.0.len() >= 10, "{} files", one.0.len());
    assert!(one == beam("four", &["--jobs", "4"]), "the threads made a difference");
    assert!(one != beam("other", &["--jobs", "4", "--seed", "2"]), "the seed made none");
    let (files, said) = beam("cut", &["--seconds", "0"]);
    assert!(files.is_empty() && said[0].starts_with("stopped by --seconds before frame 3418, "), "{said:?}");
}

/// One player has the first pad alone, and no opposite directions.
#[test]
fn one_player_has_one_pad() {
    let folder = folder("one-pad");
    let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let text = fs::read_to_string(project().join("evidence/one-player/one-pad-2.pads")).unwrap();
    // Two links end this input. From some frames before, the search has to find such a thing again.
    let start: Vec<&str> = text.lines().collect();
    let write = |name: &str, line: usize, pads: &str| {
        let mut lines = start.clone();
        lines[line] = pads;
        fs::write(path(name), lines.join("\n") + "\n").unwrap();
    };
    write("one.pads", 700, start[700]);
    write("two.pads", 700, "00 20");
    write("opposite.pads", 700, "C0 00");
    write("four.pads", 700, "00 00 04 00");
    fs::copy(project().join("evidence/one-player/links-4-two-pads.pads"), path("old.pads")).unwrap();
    let last = start.len() - 1;
    let frames = format!("{}-{}", last - 12, last);
    let one = path("one.pads");
    let ask = |input: &str, out: &str| contra(&["nesting", "beam", &path(input), &path(out), "--frames", &frames, "--beam", "20", "--jobs", "2"]);
    for (input, why) in [
        ("two.pads", "the second pad"),
        ("old.pads", "the second pad"),
        ("opposite.pads", "opposite directions"),
        ("four.pads", "not two bytes"),
    ] {
        for (status, said) in [ask(input, "none"), contra(&["search", &path("none.pads"), "--after", &path(input), "--to", "busy1"])] {
            assert!(status == 2 && said.contains(why), "{status} {said}");
        }
    }
    let (status, said) = ask("one.pads", "out");
    assert_eq!(status, 0, "{said}");
    let files: Vec<_> = fs::read_dir(folder.join("out")).unwrap().map(|file| file.unwrap().path()).filter(|path| path.extension().is_some_and(|end| end == "pads")).collect();
    assert!(!files.is_empty(), "no chain");
    // The what-ifs find chains, but no pad can do them, so none is written.
    for what_if in [["--made-up", "1"], ["--knobs", "2"]] {
        let out = path(&format!("made-up{}", what_if[0]));
        let mut args = vec!["nesting", "beam", &one, &out, "--frames", &frames, "--beam", "20", "--jobs", "2"];
        args.extend(what_if);
        let (status, said) = contra(&args);
        assert!(status == 0 && said.contains("MADE UP: ") && said.contains(" bytes, depth "), "{status} {said}");
        assert_eq!(fs::read_dir(&out).map_or(0, |files| files.count()), 0, "{what_if:?} wrote files");
    }
    for file in files {
        for line in fs::read_to_string(file).unwrap().lines() {
            let held = u8::from_str_radix(line.strip_suffix(" 00").expect("the second pad"), 16).unwrap();
            assert!(held & 0xC0 != 0xC0 && held & 0x30 != 0x30, "{line}");
        }
    }
}

/// The commands about logic frames, on few frames.
#[test]
fn logic_frames_are_measured() {
    let folder = folder("nesting");
    let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let line = fs::read_to_string(project().join("crates/corpus/seeds.tsv")).unwrap().lines().nth(1).unwrap().to_owned();
    fs::write(path("seeds.tsv"), line + "\n").unwrap();
    fs::copy(project().join("evidence/nesting/depth-10-bridge.pads"), path("c01.pads")).unwrap();
    fine(&["nesting", "corpus", &path("seeds.tsv"), folder.to_str().unwrap(), &path("table.tsv")]);
    let table = fs::read_to_string(path("table.tsv")).unwrap();
    let rows: Vec<Vec<_>> = table.lines().map(|line| line.split('\t').collect()).collect();
    let column = |name: &str| rows[0].iter().position(|column| *column == name).unwrap();
    let (kind, depth) = (column("kind"), column("depth"));
    assert!(rows.iter().all(|row| row.len() == rows[0].len()));
    let deepest = rows[1..].iter().max_by_key(|row| row[depth].parse::<u32>().unwrap()).unwrap();
    assert_eq!((deepest[depth], deepest[kind], deepest[column("interrupted")]), ("10", "Play", "7:C0AF"));

    let said = fine(&["nesting", "forced", &path("c01.pads"), "--frames", "1500-1510", "--ticks", "1"]);
    assert!(said.starts_with("FORCED: ") && said.contains("\ndepth 3: ") && said.contains("1 Unwound"), "{said}");
    let said = fine(&["nesting", "steer", &path("c01.pads"), "--frames", "1780-1781"]);
    assert!(said.contains("1780 depth ") && said.contains(" go on, "), "{said}");
    let said = fine(&["nesting", "spread", &path("c01.pads"), "--frames", "1780-1780"]);
    assert!(said.contains(" different, slack "), "{said}");
    assert_eq!(fine(&["nesting", "sound", &path("c01.pads"), "--frames", "1780-1783"]).lines().count(), 4);
    for bad in [&["nesting"][..], &["nesting", "corpus"], &["nesting", "forced", &path("c01.pads")]] {
        assert_eq!(contra(bad).0, 2, "{bad:?}");
    }
}

const HOOKS: &[&str] = &[
    "frame 0 runs 7:C001",
    "frame 3 runs 7:C060",
    "frame 390 7:CE7B 002C 00>01",
    "frame 391 7:CE7B 002C 01>02",
    "frame 592 7:CEC2 002C 02>03",
    "frame 640 7:CE7B 002C 03>04",
];

/// A bit flipped by hand shows as a change of RAM in its frame and nowhere before.
#[test]
fn a_flip_comes_in_its_frame() {
    let folder = folder("flip");
    let trace = folder.join("trace");
    let path = trace.to_str().unwrap();
    let run = ["replay", "traces/none.pads", "--frames", "0-60"];
    fine(&[&run[..], &["--trace", path]].concat());
    // The stack never gets down to $01A0.
    for (when, frame) in [("50", 50), ("50.100", 50), ("50.99999", 51)] {
        let (status, said) = contra(&[&run[..], &["--compare", path, "--flip", &format!("{when}:01A0.3")]].concat());
        assert_eq!(
            (status, said.lines().last().unwrap()),
            (1, &*format!("frame {frame} differs: 01A0=08/00 (1 bytes, ours/theirs)"))
        );
    }
    let (_, said) = contra(&[&run[..], &["--compare", path, "--poke", "7:01A0=5a"]].concat());
    assert_eq!(said.lines().last().unwrap(), "frame 7 differs: 01A0=5A/00 (1 bytes, ours/theirs)");
}

#[test]
fn a_jam_and_wrong_use_have_their_own_status() {
    let folder = folder("jam");
    let rom = folder.join("jam.nes");
    let mut file = vec![0x4E, 0x45, 0x53, 0x1A, 2, 0, 0x21, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    file.resize(16 + 0x8000, 0xEA);
    file[16 + 0x4100] = 0x02;
    file[16 + 0x7FFC..][..2].copy_from_slice(&[0x00, 0xC0]);
    fs::write(&rom, file).unwrap();
    let path = rom.to_str().unwrap();
    let (status, said) = contra(&["replay", "traces/none.pads", "--rom", path, "--other-rom"]);
    assert_eq!((status, said.lines().last()), (3, Some("frame 0: the opcode at 7:C100 stops the CPU")));

    let (status, said) = contra(&["consoles", "traces/none.pads", "--rom", path, "--other-rom"]);
    assert_eq!((status, said.matches("7:C100 stops the CPU").count()), (3, 144 + 1), "{said}");

    let bad_pads = folder.join("bad.pads");
    fs::write(&bad_pads, "00 00\n0 00\n").unwrap();
    let replay = |more: &[&str]| contra(&[&["replay", "traces/none.pads"], more].concat());
    for (what, (status, said)) in [
        ("another ROM", replay(&["--rom", path])),
        ("no ROM", replay(&["--rom", "nowhere.nes"])),
        ("no command", contra(&[])),
        ("no input", contra(&["replay"])),
        ("two inputs", replay(&["traces/random.pads"])),
        ("a line that is no buttons", contra(&["replay", bad_pads.to_str().unwrap()])),
        ("an unknown option", replay(&["--trce", "x"])),
        ("an option without its value", replay(&["--trace"])),
        ("an option twice", replay(&["--stack", "--stack"])),
        ("an option of another command", contra(&["bench", "traces/none.pads", "--stack"])),
        ("a phase that isn't", replay(&["--dot-offset", "3"])),
        ("a lead that isn't", replay(&["--ppu-lead", "343"])),
        ("two leads", replay(&["--ppu-lead", "7", "--dot-offset", "1"])),
        ("a tick that isn't", replay(&["--first-tick", "1023"])),
        ("one console of all", contra(&["consoles", "traces/none.pads", "--early-chip"])),
        ("RAM that isn't", replay(&["--watch", "7F0-800"])),
        ("a range the wrong way", replay(&["--watch", "20-10"])),
        ("a bank that isn't", replay(&["--reach", "8:8000"])),
        ("a place that isn't", replay(&["--reach", "3:C000"])),
        ("a bit that isn't", replay(&["--flip", "3:0010.8"])),
        ("a poke outside RAM", replay(&["--poke", "3:0800=1"])),
        ("a signed number", replay(&["--poke", "+3:0010=1"])),
        ("frames that aren't", replay(&["--frames", "6000-6001"])),
        ("a frame to save that isn't", replay(&["--save", "6000", "x"])),
        ("a trace that is no trace", replay(&["--compare", "traces/none.pads"])),
        ("digests that are none", replay(&["--check", "traces/none.pads"])),
    ] {
        assert_eq!(status, 2, "{what}: {said}");
        assert!(!said.contains("panicked"), "{what}: {said}");
    }
}

/// Digests of the whole machine, for 60 frames at four places. A difference names the frame and the part. To make them anew after a change that is meant:
/// `contra replay` with these arguments and `--digests FILE`.
#[test]
fn goldens() {
    for (name, args) in [
        ("start", &["traces/none.pads", "--frames", "0-59"][..]),
        ("play", &["traces/random.pads", "--frames", "700-759"]),
        ("death", &["traces/random.pads", "--frames", "16500-16559"]),
        (
            "early",
            &["traces/random.pads", "--frames", "5000-5059", "--dot-offset", "1", "--get-first", "1", "--early-chip"],
        ),
    ] {
        let golden = format!("{}/tests/goldens/{name}.digests", env!("CARGO_MANIFEST_DIR"));
        let said = fine(&[&["replay"], args, &["--check", &golden]].concat());
        assert!(said.contains("no difference"), "{name}: {said}");
    }
}

/// All that changes the flags on the way from power-on to level 2, for one player and for two: routine, demo, level routine, end sequence, level, boss
/// defeated. The places are those of the direct stores in `nes-contra-us`, by `contra.dbg`.
const PATH: &[&str] = &[
    "7:C8B7 001C 00>01", // load_intro_graphics
    "7:C305 0018 00>01", // increment_game_routine
    "7:C30E 0018 01>03", // set_game_routine_index_to_a: Start
    "7:C2CD 001C 01>00", // game_routine_03
    "7:C305 0018 03>04",
    "7:C305 0018 04>05",
    "7:CE7B 002C 00>01", // inc_level_routine_index
    "7:CE7B 002C 01>02",
    "7:CEC2 002C 02>03", // level_routine_02
    "7:CE7B 002C 03>04",
    "7:EAF3 003B 00>01", // level_boss_defeated
    "7:CF27 002C 04>08", // set_a_as_current_level_routine
    "7:D01C 002C 08>09", // level_routine_08
    "3:BE30 003B 01>81", // the sequence after level 1
    "3:BE72 002D 00>01", // set_delay_adv_routine
    "3:BE72 002D 01>02",
    "3:BF7A 003B 81>02",
    "7:CF27 002C 09>05",
    "7:CF2B 002D 02>00",
    "7:CF4D 0030 00>01", // level_routine_05
    "7:CF67 002C 05>00", // level_routine_05_exit
    "7:CE65 003B 02>00", // level_routine_00
    "7:CE7B 002C 00>01",
    "7:CE7B 002C 01>02",
    "7:CEC2 002C 02>03",
    "7:CE7B 002C 03>04",
];

#[test]
fn the_way_through_level_1_is_the_known_one() {
    let flags = [" 0018 ", " 001C ", " 002C ", " 002D ", " 0030 ", " 003B "];
    for name in ["w1", "w2"] {
        // In two goes: the idle loop changes $34, and has to run pass by pass if that is watched.
        for (range, flags) in [("18-33", &flags[..5]), ("3B-3B", &flags[5..])] {
            let said = fine(&["replay", &format!("crates/corpus/{name}.pads"), "--watch", range]);
            let of = |write: &str| flags.iter().any(|flag| write.contains(flag));
            // `frame 3972 7:EAF3 003B 00>01`. A write by an interrupt would have a word more.
            let writes = said.lines().filter_map(|line| Some(line.strip_prefix("frame ")?.split_once(' ')?.1));
            let writes: Vec<_> = writes.filter(|write| of(write)).collect();
            let path: Vec<_> = PATH.iter().copied().filter(|write| of(write)).collect();
            assert_eq!(writes, path, "{name}");
        }
    }
}

/// Every place that may change one of the flags: the direct stores of `nes-contra-us`, by `contra.dbg`, and `clear_memory_3`, which clears many bytes with
/// `STA $00,X` when a game begins or ends.
const WRITERS: &[(&str, &[&str])] = &[
    ("0018", &["7:C00F", "7:C305", "7:C30E", "4:BB92"]),
    ("001C", &["7:C2CD", "7:C451", "7:C8B7", CLEARS]),
    ("002C", &["7:CE7B", "7:CEC2", "7:CF27", "7:CF67", "7:CFAF", "7:D01C", CLEARS]),
    ("002D", &["7:CF2B", "7:CF69", "3:BE72", "4:B98C", "4:BA40", CLEARS]),
    ("0030", &["7:C433", "7:CF4D", "7:CF5C", "4:B8CC", "4:BB90", CLEARS]),
    ("003B", &["7:CE65", "7:CF14", "7:EAF3", "3:BE30", "3:BF7A", CLEARS]),
];
const CLEARS: &str = "7:C483";

/// Off that path too, with deaths, CONTINUE, END and the demo, nobody else changes the flags. A store of the value that is there already isn't seen, here or above.
#[test]
fn only_known_places_change_the_flags() {
    let folder = folder("writers");
    let file = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let inputs = ["c01\t1\tone", "c09\t9\ttwo", "c18\t18\tone,end", "c27\t27\tone,demo"];
    let table: String = inputs.iter().zip([5900, 4200, 4300, 2400]).map(|(a, n)| format!("{a}\t0/0\t{n}\n")).collect();
    fs::write(folder.join("seeds.tsv"), table).unwrap();
    // It writes them, and then says that four are too few for a corpus.
    assert_eq!(contra(&["corpus", &file("seeds.tsv"), folder.to_str().unwrap()]).0, 1);
    let mut seen = std::collections::BTreeSet::new();
    for name in ["c01", "c09", "c18", "c27"] {
        for range in ["18-33", "3B-3B"] {
            let said = fine(&["replay", &file(&format!("{name}.pads")), "--watch", range]);
            for write in said.lines().filter_map(|line| Some(line.strip_prefix("frame ")?.split_once(' ')?.1)) {
                let Some((_, places)) = WRITERS.iter().find(|(flag, _)| write.contains(&format!(" {flag} "))) else {
                    continue;
                };
                // `7:CFAF 002C 06>00`, and after the place there would be a word more for an interrupt.
                let words: Vec<_> = write.split(' ').collect();
                assert!(words.len() == 3 && places.contains(&words[0]), "{name}: {write}");
                seen.insert(write.to_owned());
            }
        }
    }
    for write in ["7:CFAF 002C 06>00", "7:C483 002C 06>00", "7:C483 002C 04>00", "7:CF27 002C 04>0A"] {
        assert!(seen.contains(write), "{write} is not among {seen:?}");
    }
}

/// The first frames of `p1.pads` in which all of the wall is there.
const WALL: usize = 3784;

/// The search destroys the door from a place before it, in the same way however many threads it has.
#[test]
fn a_search_gets_there_the_same_way_on_any_number_of_threads() {
    let folder = folder("search");
    let file = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let input = fs::read_to_string(project().join("crates/corpus/p1.pads")).unwrap();
    let (before, first) = (file("before.pads"), WALL + 50);
    let start: String = input.lines().take(first).map(|line| format!("{line}\n")).collect();
    fs::write(&before, &start).unwrap();
    let search = |out: &str, more: &[&str]| {
        let out = file(out);
        let ask = ["search", &out, "--after", &before, "--to", "door", "--beam", "24", "--tries", "6"];
        let said = fine(&[&ask[..], more].concat());
        assert!(said.contains(&format!("frame {first}: play begins")), "{said}");
        fs::read_to_string(out).unwrap()
    };
    let found = search("one.pads", &["--jobs", "1"]);
    assert!(found == search("seven.pads", &["--jobs", "7"]), "the threads made a difference");
    assert!(found != search("other.pads", &["--jobs", "3", "--seed", "2"]), "the seed made none");
    assert!(found.starts_with(&start));
    let said = fine(&["replay", &file("one.pads"), "--reach", "7:E740,7:D54A"]);
    assert!(said.contains(" runs 7:E740\n"), "boss_defeated_routine: {said}");
    assert!(said.contains("7:D54A never runs"), "kill_player: {said}");

    for (what, more) in [
        ("a goal that isn't", &["--to", "door,nowhere"][..]),
        ("a part of the wall far from it", &["--to", "door"]),
        ("a style of the corpus alone", &["--style", "wild"]),
        ("a game of one with two players", &["--after", "crates/corpus/w2.pads"]),
        ("no states", &["--beam", "0"]),
    ] {
        let (status, said) = contra(&[&["search", &file("wrong.pads")][..], more].concat());
        assert_eq!(status, 2, "{what}: {said}");
    }
}

/// The states come out as the table says, and one goes on as the input that made it.
#[test]
fn the_states_are_what_the_table_says() {
    let folder = folder("states");
    let table = "crates/corpus/states.tsv";
    println!("{}", fine(&["states", table, folder.to_str().unwrap()]));
    let file = |name: String| folder.join(name).to_str().unwrap().to_owned();
    let text = fs::read_to_string(project().join(table)).unwrap();
    let line: Vec<_> = text.lines().find(|line| line.starts_with("wall-all\t")).unwrap().split('\t').collect();
    let [name, input, frame] = line[..3] else { unreachable!() };
    let frame: u64 = frame.parse().unwrap();
    let (pads, digests) = (file(format!("{input}.pads")), file("digests".to_owned()));
    let frames = format!("{}-{}", frame + 1, frame + 60);
    fine(&["replay", &pads, "--frames", &frames, "--digests", &digests]);
    let state = file(format!("{name}.state"));
    let said = fine(&["replay", &pads, "--from", &state, "--frames", &frames, "--check", &digests]);
    assert!(said.contains(" 60 compared, no difference"), "{said}");

    // A table whose line says something else.
    let wrong = file("states.tsv".to_owned());
    fs::copy(project().join("crates/corpus/seeds.tsv"), folder.join("seeds.tsv")).unwrap();
    let corpus = project().join("crates/corpus");
    pads_of(&corpus).iter().for_each(|name| _ = fs::copy(corpus.join(name), folder.join(name)).unwrap());
    let changed = line.join("\t").replace(" door 32/", " door 31/");
    fs::write(&wrong, format!("{changed}\n")).unwrap();
    let out = file("again".to_owned());
    let (status, said) = contra(&["states", &wrong, &out]);
    assert!(status == 1 && said.contains("wall-all is no longer what it was"), "{said}");
    fs::write(&wrong, line.join("\t").replace(&format!("\t{frame}\t"), "\t99999\t")).unwrap();
    assert_eq!(contra(&["states", &wrong, &out]).0, 2, "a frame that isn't");
}

/// One NMI more at a few places of one frame: what is harmless, and what isn't. In frame 4118 of `p1` a sound ends
/// (`a_forced_nmi_before_the_sounds_jump` in the core's tests).
#[test]
fn a_forced_nmi_is_judged() {
    let folder = folder("forced");
    let corpus = project().join("crates/corpus");
    for name in ["seeds.tsv"].into_iter().map(str::to_owned).chain(pads_of(&corpus)) {
        fs::copy(corpus.join(&name), folder.join(&name)).unwrap();
    }
    let [table, states, out] = ["states.tsv", "states", "out"].map(|name| folder.join(name).to_str().unwrap().to_owned());
    fs::write(&table, "a-sound-ends\tp1\t4117\tBefore the wall\n").unwrap();
    fine(&["states", &table, &states, "--update"]);
    let places = "7:C064,7:C101,7:C0B2,7:D371,1:80EB,1:8495,1:849F";
    let forced = |jobs| {
        let said = fine(&["forced", &table, &states, &out, "--frames", "0-0", "--tries", "1", "--jobs", jobs, "--reach", places]);
        (said, ["places.tsv", "examples.tsv", "not-forced.tsv"].map(|name| fs::read_to_string(Path::new(&out).join(name)).unwrap()))
    };
    let (said, files) = forced("3");
    assert!(said.starts_with("FORCED: a what-if."), "{said}");
    assert!(forced("1").1 == files, "the same on any number of threads");
    let [rows, examples, not_forced] = files;

    let head: Vec<_> = rows.lines().next().unwrap().split('\t').collect();
    let row = |place: &str| -> Vec<&str> {
        rows.lines().find(|line| line.starts_with(place)).unwrap_or_else(|| panic!("no {place}: {rows}")).split('\t').collect()
    };
    let said_of = |place: &str| {
        let row = row(place);
        let bad = |name: &&str| ["jam", "stuck", "wild", "flags", "stage 1 ended", "leaks", "music differs", "stack pointer differs"].contains(name);
        let not_zero: Vec<_> = head.iter().zip(&row).filter(|(name, count)| bad(name) && **count != "0").map(|(name, _)| *name).collect();
        (row[2], row[4], not_zero)
    };
    assert_eq!(said_of("7:C064"), ("Head", "Whole", vec![]));
    assert_eq!(said_of("7:C101"), ("Head", "Whole", vec![]));
    assert_eq!(said_of("7:C0B2"), ("Window", "Whole", vec![]));
    assert_eq!(said_of("7:D371"), ("Logic", "Tick", vec![]));
    // The tick that is interrupted goes on with the last slot of the one on top.
    assert_eq!(said_of("1:80EB").0, "Tick");
    assert_eq!(said_of("1:849F"), ("Tick", "Tick", vec!["jam", "wild", "flags", "stage 1 ended"]));
    let end = examples.lines().find(|line| line.starts_with("1:849F") && line.contains("\tends\t")).expect("an example");
    assert!(end.contains("$18=05 $2C=08 $30=00 $3B=00 in frame 4118 by 1:91E3"), "{end}");
    assert!(not_forced.lines().any(|line| line.starts_with("7:CBC9\twrite_cpu_graphics_buffer_to_ppu\t0\t")), "the drain runs with NMIs off");
}

/// The corpus comes out as it is written down, button for button and byte for byte, more than 500,000 frames, whose RAM was that of `ratnes`
/// (`scripts/compare.py ratnes corpus`). So a change that is not meant is seen here without `ratnes`.
#[test]
fn the_corpus_is_what_ratnes_ran() {
    let folder = folder("corpus");
    println!("{}", fine(&["corpus", "crates/corpus/seeds.tsv", folder.to_str().unwrap()]));
}

/// `contra table` with this claim and these facts, on w2: two players, 5,157 frames.
fn table(folder: &Path, claim: &str, facts: &str, rest: &str, more: &[&str]) -> (i32, String) {
    table_on("crates/corpus/w2.pads", folder, claim, facts, rest, more)
}

fn table_on(pads: &str, folder: &Path, claim: &str, facts: &str, rest: &str, more: &[&str]) -> (i32, String) {
    let [claim, facts, rest] = [("a.claim", claim), ("table.set", facts), ("rest.set", rest)].map(|(name, text)| {
        let path = folder.join(name);
        fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    });
    contra(&[&["table", &claim, &facts, pads, "--rest", &rest], more].concat())
}

/// The files that the proof rests on can be read, and hold in a one-player game up to the door, which has no hit points left there.
#[test]
fn the_proofs_own_table_holds_up_to_the_door() {
    for claim in ["proof/t1.claim", "proof/t2.claim", "proof/t3.claim"] {
        let said = fine(&["table", claim, "proof/table.set", "crates/corpus/w1.pads", "--rest", "proof/rest.set"]);
        assert!(said.contains("the table holds from frame 2, first stop: stop E740, in frame 3967\n"), "{said}");
        assert!(said.contains(" 0 broken facts"), "{said}");
    }
}

/// A pair counts only while none of its conditions holds, and a write to a condition's byte can break it.
#[test]
fn a_condition_frees_a_pair() {
    let folder = folder("unless");
    let run = |facts: &str| table(&folder, "", facts, "", &[]);
    // Select makes $22 1 while $18 is 1, and $30 stays 0.
    let (status, said) = run("pair 0022 0030 {00:*;01-FF:01-FF}\n");
    assert_eq!((status, said.contains(" at 7:C3DB (") && said.contains(" with 01 00")), (1, true), "{said}");
    // Start makes $18 3, and that breaks it, though neither byte of the pair is written.
    let while_1 = "set 1 00,01\npair 0022 0030 {00:*;01-FF:01-FF} unless 0018=1\n";
    for facts in [while_1, "pair 0022 0030 {00:*;01-FF:01-FF} unless 0031={FF} 0018={00,01}\n"] {
        let (status, said) = run(facts);
        assert_eq!((status, said.contains(" at 7:C30E (set_game_routine_index_to_a) with 01 00")), (1, true), "{said}");
    }
    let (status, said) = run("pair 0022 0030 {00:*;01-FF:01-FF} unless 0018={00,01} 0018={02-FF}\n");
    assert_eq!((status, said.contains(" 0 broken facts")), (0, true), "{said}");

    for wrong in ["pair 0022 0030 {00:*} unless", "pair 0022 0030 {00:*} unless 0018=1", "pair 0022 0030 {00:*} unless 0018={0}", "pair 0022 0030 {00:*} if 0018={00}", "fact 0018={10-0F}", "fact 0018={+5}"] {
        let (status, said) = run(wrong);
        assert_eq!((status, said.contains("not a line of a table")), (2, true), "{wrong}: {said}");
    }
}

/// What holds at rest is laid to whoever wrote last to one of the bytes, not to the writer of the last one named.
#[test]
fn a_when_is_broken_by_its_last_writer() {
    let folder = folder("when");
    // $61 is 30 from 7:DBA7 on, before the level is drawn. Long before, Start has made $18 3 and later 5.
    let (status, said) = table(&folder, "", "", "when 0018=05 0061=30 | 0022=00\n", &[]);
    assert_eq!((status, said.contains("broken: rest when 0022, ") && said.contains(" at 7:DBA7 (config_horizontal_scrolling) with 01 00")), (1, true), "{said}");
    for holds in ["when 0018=05 0061=30 | 0022=01\n", "when 0018=07 | 0022=00\n"] {
        let (status, said) = table(&folder, "", "", holds, &[]);
        assert_eq!((status, said.contains(" 0 broken facts")), (0, true), "{said}");
    }
}

/// Made-up states find that a fact doesn't follow from the others: which one, by whom, and from which byte.
#[test]
fn made_up_states_refute_what_play_does_not() {
    let folder = folder("shake");
    let shake = ["--shake", "600", "--jobs", "3"];
    let on = |facts: &str, rest: &str, more: &[&str]| table_on("crates/corpus/p1.pads", &folder, "", facts, rest, &[&shake, more].concat());
    // With one player $38=1 ends the game: 7:CF27 stores 0A to $2C. In this input nobody loses his last life. Of the rest of RAM only $38 is made up.
    let only = "still 0000-0037\nstill 0039-07FF\n";
    let (status, said) = on("fact 002C={~0A}\n", only, &[]);
    assert_eq!(status, 0, "{said}");
    let found: Vec<_> = said.lines().filter(|line| line.starts_with("fact 002C at 7:CF27 (")).collect();
    assert_eq!(found.len(), 1, "{said}");
    assert!(found[0].contains(" with 0038="), "{said}");
    let of = |said: &str, what: &str| {
        let line = said.lines().find(|line| line.contains(" came to rest again, ")).unwrap_or_else(|| panic!("{said}")).to_owned();
        line.split(", ").find_map(|part| part.strip_suffix(what)?.trim().parse::<u64>().ok()).unwrap_or_else(|| panic!("{line}"))
    };
    assert!(of(&said, "came to rest again") > 0);

    // A fact at rest whose second byte nobody writes: it's still $2C's writer.
    let (_, said) = on("", &format!("{only}pair 002C 07BF {{0A:01-FF;~0A:*}}\n"), &[]);
    assert!(said.lines().any(|line| line.starts_with("rest pair 002C 07BF at 7:CF27 (")), "{said}");

    // Nothing is made up, so nothing can break; nor if a fact keeps $38 as play has it.
    for (facts, rest) in [("fact 002C={~0A}\n", "still 0000-07FF\n"), ("fact 002C={~0A}\nfact 0038={00}\n", only)] {
        let (status, said) = on(facts, rest, &[]);
        assert_eq!((status, said.lines().any(|line| line.starts_with("fact 002C at "))), (0, false), "{said}");
    }

    // An input that ends before the game waits for the first time gives no state.
    let pads = folder.join("short.pads");
    fs::write(&pads, "00 00\n".repeat(4)).unwrap();
    let (status, said) = table_on(pads.to_str().unwrap(), &folder, "", "", "", &shake);
    assert_eq!((status, said.contains("no state to shake")), (2, true), "{said}");
}

#[test]
fn a_deep_interrupt_is_a_stop() {
    let folder = folder("deep");
    let on = |low: &str| table(&folder, &format!("deep C060 {low}\n"), "", "", &[]).1;
    // The first interrupt that comes while a frame's work isn't done finds S at EF, and none later finds it lower.
    let list = fine(&["instructions", "crates/corpus/w2.pads", "--frames", "4-4"]);
    assert!(list.lines().any(|line| line.starts_with("4 ") && line.contains(" 7:C060 ") && line.ends_with(" EF")), "{list}");
    assert!(on("F0").contains("first stop: deep, in frame 4\n"));
    assert!(on("EF").contains("first stop: none in 5157 frames\n"));
}

/// The lists of values and of places, against what `contra replay` sees.
#[test]
fn the_values_and_places_of_a_run_are_listed() {
    let folder = folder("seen");
    let [seen, places] = ["seen", "places"].map(|name| folder.join(name).to_str().unwrap().to_owned());
    let facts = "relation 0 00-04:00,01 05:01\npair 0018 0022 0\npair 0018 0022 {00-05:*} unless 0018={00-04}\n";
    let (status, said) = table(&folder, "", facts, "", &["--seen", &seen, "--places", &places]);
    assert_eq!(status, 0, "{said}");
    let seen = fs::read_to_string(seen).unwrap();
    let line = |start: &str| seen.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("{start}: {seen}"));
    assert_eq!(line("seen 0018 "), "seen 0018 00-01,03-05");
    assert_eq!(line("seen 0022 "), "seen 0022 00-01");
    assert_eq!(line("related 0 05:"), "related 0 05:01 of 01");
    // While its condition holds, a pair's values say nothing.
    assert_eq!(seen.lines().filter(|line| line.starts_with("related 1 ")).collect::<Vec<_>>(), ["related 1 05:01 of *"]);

    let places = fs::read_to_string(places).unwrap();
    assert!(places.lines().any(|line| line == "7:C30E\tset_game_routine_index_to_a\t-"), "{places}");
    // The loop that clears $28 to $EF, or from $40 on.
    assert!(places.lines().any(|line| line.starts_with("7:C483\t") && line.ends_with("\t28-EF")), "{places}");
}

/// Whoever breaks a fact is named, whether it takes one write or two, or shows only once the game waits.
#[test]
fn a_false_fact_is_named_with_its_writer() {
    let folder = folder("false-fact");
    let (status, said) = table(&folder, "", "set 1 00\nfact 0018=1\n", "", &[]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("broken: fact 0018, ") && said.contains(" at 7:C305 (increment_game_routine) with 01 00"), "{said}");

    // The two are equal but between their two writes.
    let equal: String = (0..=0x20).map(|value| format!(" {value:02X}:{value:02X}")).collect();
    let equal = format!("relation 0{equal}\npair 0060 0062 0\n");
    let (status, said) = table(&folder, "", &equal, "", &[]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("broken: pair 0060 0062, ") && said.contains(" at 7:DBF4 (init_lvl_nametable_animation) with 00 01"), "{said}");
    let (status, said) = table(&folder, "", "", &equal, &[]);
    assert_eq!((status, said.contains(" 0 broken facts")), (0, true), "{said}");

    // Written long before the game waits, and only by one.
    let (status, said) = table(&folder, "", "", "set 1 00\nfact 0061=1\n", &[]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("broken: rest fact 0061, ") && said.contains(" at 7:DBA7 (config_horizontal_scrolling) with 30 00"), "{said}");
}

#[test]
fn a_claims_stops_and_goals_are_seen() {
    let folder = folder("claim");
    let stop = "stop C3D6 0022=~00\n";
    let (status, said) = table(&folder, stop, "", "", &[]);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("first stop: stop C3D6 0022=~00, in frame 33\n"), "{said}");
    assert!(table(&folder, "", "", "", &[]).1.contains("first stop: none in 5157 frames"));

    // The first logic frame begins with S=FC, and none with less. S is for stops alone.
    assert!(table(&folder, "stop C060 S=00-FC 001B=00\n", "", "", &[]).1.contains("first stop: stop C060 S=00-FC 001B=00, in frame 3\n"));
    assert!(table(&folder, "stop C060 S=00-FB 001B=00\n", "", "", &[]).1.contains("first stop: none in 5157 frames"));
    assert!(table(&folder, "goal S=00\n", "", "", &[]).1.contains("not a line of a claim: goal S=00"));

    let (status, said) = table(&folder, &format!("{stop}show 0018=01 | 0022=02\n"), "", "", &[]);
    assert_eq!((status, said.contains("BUT WHAT IT HAS TO SHOW FAILS")), (1, true), "{said}");
    // After the stop nothing counts.
    assert_eq!(table(&folder, &format!("{stop}goal 0018=03\n"), "", "", &[]).0, 0);
    let (status, said) = table(&folder, "goal 0018=03\n", "", "", &[]);
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("first in frame 33 at 7:C30E (set_game_routine_index_to_a) with 00 03"), "{said}");
}

/// A run that ends before RAM is cleared says nothing of the table.
#[test]
fn a_table_that_never_began_to_hold_fails() {
    let folder = folder("never");
    let pads = folder.join("short.pads");
    fs::write(&pads, "00 00\n").unwrap();
    let none = folder.join("none");
    fs::write(&none, "").unwrap();
    let [pads, none] = [&pads, &none].map(|path| path.to_str().unwrap());
    let (status, said) = contra(&["table", none, none, pads]);
    assert_eq!((status, said.contains("THE TABLE NEVER BEGAN TO HOLD")), (1, true), "{said}");
    assert!(fine(&["table", none, none, "crates/corpus/w2.pads"]).contains("the table holds from frame "));
}

/// The longest ways through the handler, against the cycles that `contra instructions` lists.
#[test]
fn the_handlers_time_is_the_listings() {
    let folder = folder("handler");
    let (_, said) = table(&folder, "", "", "", &[]);
    for (to, busy) in [("C090", false), ("C09A", false), ("C0D1", true)] {
        let line = said.lines().find(|line| line.contains(&format!("from an NMI to {to}"))).unwrap_or_else(|| panic!("{said}"));
        let words: Vec<_> = line.split(' ').collect();
        let [cycles, frame]: [u64; 2] = [words[2], words[words.len() - 1]].map(|word| word.parse().unwrap());
        let list = fine(&["instructions", "crates/corpus/w2.pads", "--frames", &format!("{}-{}", frame - 1, frame + 1)]);
        let rows: Vec<Vec<_>> = list.lines().filter(|line| !line.starts_with('#')).map(|line| line.split(' ').collect()).collect();
        let (mut began, mut longest) = (None, 0);
        for (i, row) in rows.iter().enumerate() {
            let now: u64 = row[1].parse().unwrap();
            if row[4] == "7:C060" {
                // `bne` at C06B goes to C0B6 if a frame runs over.
                let over = rows[i..].iter().skip_while(|row| row[4] != "7:C06B").nth(1).is_some_and(|row| row[4] == "7:C0B6");
                began = Some((now, over));
            } else if row[4] == format!("7:{to}")
                && let Some((from, over)) = began
                && over == busy
            {
                longest = longest.max(now - from);
            }
        }
        assert_eq!(longest, cycles, "{line}");
    }
}
