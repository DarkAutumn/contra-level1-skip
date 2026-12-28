//! `replay` and `instructions`.

use crate::options::{Failure, Options, pads, read, write, wrong};
use contra_core::{
    Console, Fast, Hunt, MachineState, PowerOn, Probe, Rare,
    digest::PARTS,
    hunt::{Seen, Tally},
};
use std::{
    fmt::{self, Write as _},
    fs::File,
    io::{BufWriter, Write},
    ops::Range,
    time::Instant,
};

const RAM: usize = 0x800;

/// How a console was switched on, for whoever wants to repeat a finding.
pub fn describe(power_on: PowerOn) -> String {
    let PowerOn { ppu_lead, first_get, first_dmc_tick, late_chip, slow_load, keeps_late_byte } = power_on;
    format!(
        "PPU lead {ppu_lead}, get first {}, first sample tick {first_dmc_tick}, {} chip{}{}",
        u8::from(first_get),
        if late_chip { "late" } else { "early" },
        if slow_load { ", slow load" } else { "" },
        if keeps_late_byte { ", keeps a late byte" } else { "" }
    )
}

/// One line of a digest file: the frame, then the first 32 bits of each part's digest.
fn digest_line(frame: u64, state: &MachineState) -> String {
    let mut line = frame.to_string();
    for digest in state.digests() {
        write!(line, " {:08x}", digest >> 32).expect("a string takes it");
    }
    line
}

/// What is wanted of each frame.
struct Job<'a> {
    pads: Vec<[u8; 2]>,
    draw: bool,
    /// The first and the last frame that are written or compared.
    frames: (u64, u64),
    trace: Option<BufWriter<File>>,
    compare: Option<Vec<u8>>,
    digests: Option<BufWriter<File>>,
    /// The lines of a digest file by frame.
    check: Option<Vec<(u64, String)>>,
    save: Option<&'a (u64, String)>,
}

impl<'a> Job<'a> {
    fn new(options: &'a Options, input: &str, first: u64) -> Result<Self, Failure> {
        let mut pads = pads(input)?;
        let frames = options.frames.unwrap_or((first, u64::MAX));
        pads.truncate(usize::try_from(frames.1.saturating_add(1)).unwrap_or(usize::MAX));
        let end = pads.len() as u64;
        if first >= end || frames.0 >= end || frames.0 < first {
            return Err(wrong(format!("no such frames: the run has {first} to {}", end.saturating_sub(1))));
        }
        let create = |path: &Option<String>| {
            let open = |path: &String| File::create(path).map_err(|why| wrong(format!("{path}: {why}")));
            path.as_ref().map(open).transpose().map(|file| file.map(BufWriter::new))
        };
        let compare = options.compare.as_deref().map(read).transpose()?;
        if let Some(trace) = &compare
            && (trace.len() % RAM != 0 || trace.len() < pads.len() * RAM)
        {
            let frames = trace.len() / RAM;
            return Err(wrong(format!(
                "--compare: the trace has {frames} whole frames, and the run ends with {}",
                end - 1
            )));
        }
        let check = options.check.as_deref().map(digest_file).transpose()?;
        // A line that is never looked at would pass for one without a difference.
        if let Some((frame, _)) = check.iter().flatten().find(|(frame, _)| !(frames.0..end).contains(frame)) {
            return Err(wrong(format!("--check: frame {frame} is not among those to check")));
        }
        if let Some((frame, _)) = options.save.as_ref().filter(|(frame, _)| !(first..end).contains(frame)) {
            return Err(wrong(format!("--save: frame {frame} is not in this run")));
        }
        Ok(Self {
            pads,
            draw: options.has("draw"),
            frames,
            trace: create(&options.trace)?,
            compare,
            digests: create(&options.digests)?,
            check,
            save: options.save.as_ref(),
        })
    }

    /// The first frame that runs, and the one after the last.
    fn frames_run(&self, start: Option<&MachineState>) -> Range<u64> {
        start.map_or(0, MachineState::frame)..self.pads.len() as u64
    }

    /// Runs to the end or to the first difference, and calls `after` after each frame. Gives a line about the run.
    fn run<P: Probe>(
        &mut self,
        console: &mut Console<P>,
        mut after: impl FnMut(&mut Console<P>),
    ) -> Result<String, Failure> {
        let cannot = |why: std::io::Error| wrong(format!("can't write: {why}"));
        if let Some(out) = &mut self.digests {
            writeln!(out, "# {}\n# frame {}", describe(console.snapshot().power_on()), PARTS.join(" "))
                .map_err(cannot)?;
        }
        let start = Instant::now();
        let first = console.frame();
        let mut checks = self.check.iter().flatten().peekable();
        let mut compared = 0;
        for (frame, pads) in (0..).zip(&self.pads).skip(first as usize) {
            let ran = console.run_frame(*pads, self.draw);
            after(console);
            ran.map_err(|jammed| Failure::Jam(frame, jammed))?;
            if self.save.is_some_and(|(at, _)| *at == frame) {
                let path = &self.save.expect("it is there").1;
                write(path, console.snapshot().to_file(console.rom()))?;
            }
            if !(self.frames.0..=self.frames.1).contains(&frame) {
                continue;
            }
            let ram = console.frame_ram().expect("a frame ran");
            if let Some(trace) = &mut self.trace {
                trace.write_all(ram).map_err(cannot)?;
            }
            if let Some(out) = &mut self.digests {
                writeln!(out, "{}", digest_line(frame, &console.snapshot())).map_err(cannot)?;
            }
            let check = checks.next_if(|(at, _)| *at == frame);
            compared += u64::from(self.compare.is_some() || check.is_some());
            if let Some(trace) = &self.compare {
                same_ram(frame, ram, &trace[frame as usize * RAM..][..RAM])?;
            }
            if let Some((_, want)) = check {
                let got = digest_line(frame, &console.snapshot());
                if got != *want {
                    let parts: Vec<_> =
                        got.split(' ').zip(want.split(' ')).skip(1).zip(PARTS).filter(|((a, b), _)| a != b).collect();
                    let parts: Vec<_> = parts.into_iter().map(|(_, part)| part).collect();
                    return Err(Failure::Differs(format!("frame {frame} differs in {}", parts.join(", "))));
                }
            }
        }
        for file in [&mut self.trace, &mut self.digests].into_iter().flatten() {
            file.flush().map_err(cannot)?;
        }
        let ran = console.frame() - first;
        let speed = ran as f64 / start.elapsed().as_secs_f64();
        let compared = match compared {
            0 => String::new(),
            compared => format!(", {compared} compared, no difference"),
        };
        Ok(format!("{ran} frames, {speed:.0} frames/s{compared}"))
    }
}

/// The lines of a digest file with their frames.
fn digest_file(path: &str) -> Result<Vec<(u64, String)>, Failure> {
    let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
    let line = |line: &str| {
        let words: Vec<&str> = line.split(' ').collect();
        let frame = words[0].parse().ok().filter(|_| words.len() == PARTS.len() + 1);
        frame
            .map(|frame| (frame, line.to_owned()))
            .ok_or_else(|| wrong(format!("{path}: not a line of digests: {line}")))
    };
    let lines = text.lines().filter(|text| !text.starts_with('#')).map(line).collect::<Result<Vec<_>, _>>()?;
    if lines.is_empty() || !lines.is_sorted_by(|(a, _), (b, _)| a < b) {
        return Err(wrong(format!("{path}: no digests, or not in order")));
    }
    Ok(lines)
}

/// `ckrun`'s way to say that two RAMs differ, with the first 16 addresses, ours before theirs.
fn same_ram(frame: u64, ours: &[u8; RAM], theirs: &[u8]) -> Result<(), Failure> {
    if ours == theirs {
        return Ok(());
    }
    let differ: Vec<_> = ours.iter().zip(theirs).enumerate().filter(|(_, (a, b))| a != b).collect();
    let list: String = differ.iter().take(16).map(|(at, (a, b))| format!(" {at:04X}={a:02X}/{b:02X}")).collect();
    Err(Failure::Differs(format!("frame {frame} differs:{list} ({} bytes, ours/theirs)", differ.len())))
}

/// Prints a line. If whoever reads has seen enough, as `head` has, the rest goes nowhere. The run goes on, since its exit status still counts.
pub fn say(out: &mut impl Write, line: fmt::Arguments<'_>) {
    _ = writeln!(out, "{line}");
}

/// `contra replay`.
pub fn replay(options: &Options) -> Result<(), Failure> {
    const LOOKS: [&str; 5] = ["watch", "reach", "map", "stack", "rare"];
    const CHANGES: [&str; 6] = ["poke", "flip", "vblank-only", "mesen-branches", "no-skip", "plain"];
    let own = ["from", "trace", "compare", "digests", "check", "save", "frames", "draw"];
    let [input] = options.allow(&[&own[..], &LOOKS, &CHANGES].concat())?;
    let rom = options.rom()?;
    let (start, power_on) = (options.start(&rom)?, options.power_on()?);
    let mut job = Job::new(options, input, start.as_ref().map_or(0, MachineState::frame))?;
    if !LOOKS.iter().chain(&CHANGES).any(|name| options.has(name)) {
        let mut console = Console::with_probe(rom, power_on, Fast);
        start.iter().for_each(|state| console.restore(state));
        let out = &mut std::io::stdout();
        say(out, format_args!("console: {}", describe(console.snapshot().power_on())));
        let summary = job.run(&mut console, |_| ())?;
        say(out, format_args!("{summary}"));
        return Ok(());
    }

    options.changes_within(job.frames_run(start.as_ref()))?;
    let mut hunt = Hunt::default();
    hunt.watch = options.watch;
    (hunt.plain, hunt.no_skip) = (options.has("plain"), options.has("no-skip"));
    hunt.vblank_only = options.has("vblank-only");
    hunt.mesen_branches = options.has("mesen-branches");
    hunt.plan(options.changes.clone());
    let mut console = Console::with_probe(rom, power_on, hunt);
    start.iter().for_each(|state| console.restore(state));
    let mut out = BufWriter::new(std::io::stdout());
    say(&mut out, format_args!("console: {}", describe(console.snapshot().power_on())));
    let mut waiting = options.reach.clone();
    let result = job.run(&mut console, |console| {
        let seen = &mut console.probe_mut().seen;
        for write in seen.writes.drain(..) {
            say(&mut out, format_args!("{} {:04X} {:02X}>{:02X}", write.at, write.addr, write.old, write.new));
        }
        waiting.retain(|place| {
            let first = seen.first_run(*place);
            first.inspect(|frame| say(&mut out, format_args!("frame {frame} runs {place}"))).is_none()
        });
    });
    waiting.iter().for_each(|place| say(&mut out, format_args!("{place} never runs")));
    let seen = &console.probe().seen;
    if options.has("stack") {
        match seen.depth {
            Some(depth) => say(
                &mut out,
                format_args!(
                    "lowest push at 01{:02X}, first in {}. Wrapped: {}",
                    depth.lowest,
                    depth.at,
                    tell(depth.wrapped)
                ),
            ),
            None => say(&mut out, format_args!("nothing was pushed")),
        }
    }
    // Each of these can go another way on another console, so they belong to everything that was found.
    say(&mut out, format_args!("rare: {}", rare(seen)));
    if let Some(path) = &options.map {
        write(path, map(seen))?;
    }
    // A sign that the game has left its own code, so nobody should have to ask for it.
    for (what, tally) in
        [("opcodes that are not official", seen.unofficial), ("accesses where nothing answers", seen.outside)]
    {
        if tally.count > 0 {
            say(&mut out, format_args!("{what}: {}", tell(tally)));
        }
    }
    if let Some((addr, frame)) = seen.code_outside.iter().min_by_key(|(_, frame)| **frame) {
        say(
            &mut out,
            format_args!(
                "code ran at {} addresses outside the ROM, first in frame {frame} at {addr:04X}",
                seen.code_outside.len()
            ),
        );
    }
    if let Ok(summary) = &result {
        say(&mut out, format_args!("{summary}"));
    }
    result.map(|_| ())
}

/// The rare things that happened.
pub fn rare(seen: &Seen) -> String {
    let happened = Rare::ALL.into_iter().filter(|what| seen.rare[*what as usize].count > 0);
    let list: Vec<_> = happened.map(|what| format!("{what:?} {}", tell(seen.rare[what as usize]))).collect();
    if list.is_empty() { "nothing".to_owned() } else { list.join("; ") }
}

fn tell(tally: Tally) -> String {
    if tally.count == 0 { "never".to_owned() } else { format!("{} times, first in {}", tally.count, tally.first) }
}

/// Every place that ran, in order, with the first frame.
fn map(seen: &Seen) -> String {
    let mut map = String::new();
    for (offset, frame) in seen.first_run.iter().enumerate().filter(|(_, frame)| **frame != Seen::NEVER) {
        let (bank, at) = (offset >> 14, offset & 0x3FFF);
        writeln!(map, "{bank}:{:04X} {frame}", at + if bank == 7 { 0xC000 } else { 0x8000 })
            .expect("a string takes it");
    }
    for (addr, frame) in &seen.code_outside {
        writeln!(map, "0:{addr:04X} {frame}").expect("a string takes it");
    }
    map
}

/// `contra instructions`.
pub fn instructions(options: &Options) -> Result<(), Failure> {
    let [input] = options.allow(&["from", "frames"])?;
    let frames = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let rom = options.rom()?;
    let (start, power_on) = (options.start(&rom)?, options.power_on()?);
    let first = start.as_ref().map_or(0, MachineState::frame);
    let pads = pads(input)?;
    if frames.0 < first || frames.1 >= pads.len() as u64 {
        return Err(wrong(format!("no such frames: the run has {first} to {}", pads.len().saturating_sub(1))));
    }
    // Up to the first frame that is wanted the fast way, and from there with the hook.
    let mut fast = Console::power_on(rom.clone(), power_on);
    start.iter().for_each(|state| fast.restore(state));
    for frame in first..frames.0 {
        fast.run_frame(pads[frame as usize], false).map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    let mut hunt = Hunt::default();
    let mut out = BufWriter::new(std::io::stdout());
    writeln!(out, "# {}\n# frame cycle line dot place opcode a x y p s", describe(fast.snapshot().power_on()))
        .map_err(|why| wrong(why.to_string()))?;
    let (send, rows) = std::sync::mpsc::channel();
    hunt.trace = Some(Box::new(move |row| send.send(*row).expect("the receiver is there")));
    let mut console = Console::with_probe(rom, power_on, hunt);
    rows.try_iter().for_each(drop);
    console.restore(&fast.snapshot());
    for frame in frames.0..=frames.1 {
        let ran = console.run_frame(pads[frame as usize], false);
        for row in rows.try_iter() {
            let contra_core::TraceRow { place, opcode, a, x, y, p, sp, cycle, scanline, dot } = row;
            let line = writeln!(
                out,
                "{frame} {cycle} {scanline} {dot} {place} {opcode:02X} {a:02X} {x:02X} {y:02X} {p:02X} {sp:02X}"
            );
            // The reader may have seen enough.
            if line.is_err() {
                return Ok(());
            }
        }
        ran.map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    Ok(())
}
