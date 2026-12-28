//! The command line, and the files it names.

use contra_core::{
    Jammed, MachineState, PowerOn, Rom,
    hunt::{Change, Edit, Place},
};
use std::{fmt, fs, ops::Range, sync::Arc};

/// Why a command didn't end well.
#[derive(Debug)]
pub enum Failure {
    /// Something differs.
    Differs(String),
    /// The command line or a file is wrong.
    Use(String),
    /// The CPU stopped.
    Jam(u64, Jammed),
}

impl Failure {
    pub const fn status(&self) -> u8 {
        match self {
            Self::Differs(_) => 1,
            Self::Use(_) => 2,
            Self::Jam(..) => 3,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Differs(what) | Self::Use(what) => f.write_str(what),
            Self::Jam(frame, jammed) => write!(f, "frame {frame}: {jammed}"),
        }
    }
}

pub fn wrong(what: impl Into<String>) -> Failure {
    Failure::Use(what.into())
}

pub fn read(path: &str) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|why| wrong(format!("{path}: {why}")))
}

pub fn write(path: &str, bytes: impl AsRef<[u8]>) -> Result<(), Failure> {
    fs::write(path, bytes).map_err(|why| wrong(format!("{path}: {why}")))
}

/// How many different first ticks the sample timer can have. It ticks every 428 cycles, the output unit takes 8 of those for a byte, and they
/// fall on every other cycle.
pub const TICKS: u64 = 428 * 8 / 2;

/// The options that say which console it is.
const CONSOLE: [&str; 7] =
    ["dot-offset", "get-first", "ppu-lead", "first-tick", "early-chip", "slow-load", "keep-late-byte"];

/// All options of all commands. [`Options::allow`] refuses those that a command has no use for.
#[derive(Default)]
pub struct Options {
    /// What is no option.
    pub words: Vec<String>,
    /// The names of the options that were given.
    given: Vec<String>,
    rom: Option<String>,
    dot_offset: Option<u16>,
    get_first: Option<bool>,
    ppu_lead: Option<u16>,
    first_tick: Option<u64>,
    pub from: Option<String>,
    pub trace: Option<String>,
    pub compare: Option<String>,
    pub digests: Option<String>,
    pub check: Option<String>,
    pub save: Option<(u64, String)>,
    /// The first and the last.
    pub frames: Option<(u64, u64)>,
    pub watch: Option<(u16, u16)>,
    pub reach: Vec<Place>,
    pub map: Option<String>,
    pub changes: Vec<Change>,
    /// How many first ticks of the sample timer `consoles` tries.
    pub ticks: Option<u64>,
    /// How `search` and `nesting beam` search.
    pub seed: Option<u64>,
    pub beam: Option<usize>,
    pub tries: Option<u64>,
    pub each: Option<usize>,
    pub limit: Option<u32>,
    pub margin: Option<u32>,
    pub firm: Option<u32>,
    pub still: Option<usize>,
    pub every: Option<usize>,
    pub before: Option<u64>,
    pub jobs: Option<usize>,
    pub style: Option<String>,
    pub to: Option<String>,
    pub after: Option<String>,
    /// When to stop.
    pub seconds: Option<u64>,
    /// Where the two players should stand, by their X.
    pub aim: Option<(u8, u8)>,
    /// What-ifs of `nesting beam`: more work in each logic frame, and further ends for each choice.
    pub made_up: Option<u64>,
    pub knobs: Option<u64>,
    /// What `table` writes and reads.
    pub seen: Option<String>,
    pub places: Option<String>,
    pub rest: Option<String>,
    pub shake: Option<u64>,
}

pub fn hex(text: &str) -> Option<u16> {
    // `from_str_radix` would take a sign.
    text.bytes().all(|c| c.is_ascii_hexdigit()).then(|| u16::from_str_radix(text, 16).ok())?
}

fn decimal<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.bytes().all(|c| c.is_ascii_digit()).then(|| text.parse().ok())?
}

fn range<T: PartialOrd>(text: &str, number: impl Fn(&str) -> Option<T>) -> Option<(T, T)> {
    let (from, to) = text.split_once('-')?;
    Some((number(from)?, number(to)?)).filter(|(from, to)| from <= to)
}

fn place(text: &str) -> Option<Place> {
    let (bank, pc) = text.split_once(':')?;
    let (bank, pc) = (decimal(bank).filter(|bank| *bank < 8)?, hex(pc)?);
    // Below $8000 there are no banks, and the upper half is always the last.
    let right = match pc {
        0..0x8000 => 0,
        0x8000..0xC000 => bank,
        _ => 7,
    };
    (bank == right).then_some(Place { bank, pc })
}

/// `FRAME[.CYCLE]:ADDR`, and what comes after the address and `mark`.
fn change(text: &str, mark: char, edit: impl Fn(&str) -> Option<Edit>) -> Option<Change> {
    let (when, what) = text.split_once(':')?;
    let (frame, cycle) = when.split_once('.').unwrap_or((when, "0"));
    let (addr, value) = what.split_once(mark)?;
    let addr = hex(addr).filter(|addr| *addr < 0x800)?;
    Some(Change { frame: decimal(frame)?, cycle: decimal(cycle)?, addr, edit: edit(value)? })
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let mut this = Self::default();
        while let Some(arg) = args.next() {
            let Some(name) = arg.strip_prefix("--") else {
                this.words.push(arg);
                continue;
            };
            let mut value = || args.next().ok_or_else(|| wrong(format!("--{name} needs a value")));
            let bad = |value: &str| wrong(format!("--{name} {value}: see contra help"));
            macro_rules! parse {
                ($with:expr) => {{
                    let text = value()?;
                    #[allow(clippy::redundant_closure_call)]
                    ($with)(&*text).ok_or_else(|| bad(&text))?
                }};
            }
            match name {
                "rom" => this.rom = Some(value()?),
                "dot-offset" => this.dot_offset = Some(parse!(|v| decimal(v).filter(|n| *n < 3))),
                "get-first" => this.get_first = Some(parse!(|v| decimal::<u8>(v).filter(|n| *n < 2)) == 1),
                "ppu-lead" => this.ppu_lead = Some(parse!(decimal)),
                "first-tick" => this.first_tick = Some(parse!(decimal)),
                "ticks" => this.ticks = Some(parse!(|v| decimal(v).filter(|n| (1..=TICKS).contains(n)))),
                "seed" => this.seed = Some(parse!(decimal)),
                "beam" => this.beam = Some(parse!(|v| decimal(v).filter(|n| *n > 0))),
                "tries" => this.tries = Some(parse!(|v| decimal(v).filter(|n| *n > 0))),
                "each" => this.each = Some(parse!(|v| decimal(v).filter(|n| *n > 0))),
                "limit" => this.limit = Some(parse!(decimal)),
                "margin" => this.margin = Some(parse!(decimal)),
                "before" => this.before = Some(parse!(decimal)),
                "firm" => this.firm = Some(parse!(decimal)),
                "still" => this.still = Some(parse!(decimal)),
                "every" => this.every = Some(parse!(|v| decimal(v).filter(|n| *n > 0))),
                "made-up" => this.made_up = Some(parse!(|v| decimal(v).filter(|n| *n <= 4000))),
                "knobs" => this.knobs = Some(parse!(|v| decimal(v).filter(|n| *n <= 40))),
                "jobs" => this.jobs = Some(parse!(|v| decimal(v).filter(|n| *n > 0))),
                "style" => this.style = Some(value()?),
                "to" => this.to = Some(value()?),
                "after" => this.after = Some(value()?),
                "seconds" => this.seconds = Some(parse!(decimal)),
                "aim" => {
                    let byte = |v: &str| u8::try_from(hex(v)?).ok();
                    this.aim = Some(parse!(|v: &str| v.split_once(',').and_then(|(a, b)| Some((byte(a)?, byte(b)?)))));
                }
                "from" => this.from = Some(value()?),
                "trace" => this.trace = Some(value()?),
                "compare" => this.compare = Some(value()?),
                "digests" => this.digests = Some(value()?),
                "check" => this.check = Some(value()?),
                "save" => this.save = Some((parse!(decimal), value()?)),
                "frames" => this.frames = Some(parse!(|v| range(v, decimal))),
                "watch" => this.watch = Some(parse!(|v| range(v, hex).filter(|(_, to)| *to < 0x800))),
                "reach" => this.reach.extend(parse!(|v: &str| v.split(',').map(place).collect::<Option<Vec<_>>>())),
                "seen" => this.seen = Some(value()?),
                "places" => this.places = Some(value()?),
                "rest" => this.rest = Some(value()?),
                "shake" => this.shake = Some(parse!(decimal)),
                "map" => this.map = Some(value()?),
                "poke" => {
                    let byte = |v: &str| Some(Edit::Poke(u8::try_from(hex(v)?).ok()?));
                    this.changes.push(parse!(|v| change(v, '=', byte)));
                }
                "flip" => {
                    let bit = |v: &str| Some(Edit::Flip(1 << decimal::<u8>(v).filter(|bit| *bit < 8)?));
                    this.changes.push(parse!(|v| change(v, '.', bit)));
                }
                "other-rom" | "early-chip" | "slow-load" | "keep-late-byte" | "stack" | "rare" | "vblank-only"
                | "mesen-branches" | "draw" | "no-skip" | "plain" | "update" | "list" | "no-shrink" => (),
                _ => return Err(wrong(format!("there is no --{name}. See contra help"))),
            }
            if this.has(name) && !matches!(name, "poke" | "flip" | "reach") {
                return Err(wrong(format!("--{name} is there twice")));
            }
            this.given.push(name.to_owned());
        }
        Ok(this)
    }

    /// Whether the option was given.
    pub fn has(&self, name: &str) -> bool {
        self.given.iter().any(|given| given == name)
    }

    /// Refuses a change that would not come, since its frame doesn't run.
    pub fn changes_within(&self, frames: Range<u64>) -> Result<(), Failure> {
        match self.changes.iter().find(|change| !frames.contains(&change.frame)) {
            Some(Change { frame, .. }) => Err(wrong(format!(
                "a change is planned for frame {frame}, and the run has {} to {}",
                frames.start,
                frames.end - 1
            ))),
            None => Ok(()),
        }
    }

    /// Refuses other numbers of words, and all options but these and those that say which ROM and which console it is.
    pub fn allow<const N: usize>(&self, names: &[&str]) -> Result<[&str; N], Failure> {
        self.only(&[names, &CONSOLE].concat())
    }

    /// Refuses other numbers of words, and all options but these and those that name the ROM.
    pub fn only<const N: usize>(&self, names: &[&str]) -> Result<[&str; N], Failure> {
        if let Some(name) =
            self.given.iter().find(|name| !names.contains(&&***name) && !matches!(&***name, "rom" | "other-rom"))
        {
            return Err(wrong(format!("--{name} has no meaning here. See contra help")));
        }
        let words: Vec<&str> = self.words.iter().map(String::as_str).collect();
        words
            .try_into()
            .map_err(|words: Vec<_>| wrong(format!("{} names given, {N} wanted. See contra help", words.len())))
    }

    pub fn rom(&self) -> Result<Arc<Rom>, Failure> {
        let path = self.rom.as_deref().unwrap_or("nes-contra-us/baserom.nes");
        let file = read(path)?;
        let rom = if self.has("other-rom") { Rom::other(&file) } else { Rom::from_ines(&file) };
        rom.map_err(|why| wrong(format!("{path}: {why}")))
    }

    /// How the console is switched on.
    pub fn power_on(&self) -> Result<PowerOn, Failure> {
        if self.has("ppu-lead") && self.has("dot-offset") {
            return Err(wrong("--ppu-lead and --dot-offset say the same thing"));
        }
        let mut power_on = PowerOn::phase(self.dot_offset.unwrap_or(0), self.get_first.unwrap_or(false));
        power_on.ppu_lead = self.ppu_lead.unwrap_or(power_on.ppu_lead);
        power_on.first_dmc_tick = self.first_tick.unwrap_or(power_on.first_dmc_tick);
        power_on.late_chip = !self.has("early-chip");
        power_on.slow_load = self.has("slow-load");
        power_on.keeps_late_byte = self.has("keep-late-byte");
        power_on.validate().map_err(wrong)?;
        Ok(power_on)
    }

    /// The state of `--from`. It says itself how its console was switched on.
    pub fn start(&self, rom: &Rom) -> Result<Option<MachineState>, Failure> {
        let Some(path) = &self.from else { return Ok(None) };
        for name in CONSOLE {
            if self.has(name) {
                return Err(wrong(format!("--{name} and --from exclude each other: the state has its own")));
            }
        }
        MachineState::from_file(&read(path)?, rom).map(Some).map_err(|why| wrong(format!("{path}: {why}")))
    }
}

/// The buttons of each frame: a line of two bytes in hexadecimal.
pub fn pads(path: &str) -> Result<Vec<[u8; 2]>, Failure> {
    let bad = |line: usize| wrong(format!("{path}, line {}: not two bytes in hexadecimal", line + 1));
    let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
    let byte = |text: &str| hex(text).filter(|_| text.len() == 2).map(|byte| byte as u8);
    let line = |(line, text): (usize, &str)| {
        let (one, two) = text.trim_end().split_once(' ').ok_or_else(|| bad(line))?;
        Ok([byte(one).ok_or_else(|| bad(line))?, byte(two).ok_or_else(|| bad(line))?])
    };
    text.lines().enumerate().map(line).collect()
}

/// Refuses an input for one player that uses the second pad, which the game would take together with the first, or opposite directions, which a normal pad can't press.
pub fn one_pad(name: &str, pads: &[[u8; 2]]) -> Result<(), Failure> {
    for (line, [one, two]) in (1..).zip(pads) {
        if *two != 0 {
            return Err(wrong(format!("{name}, line {line}: the second pad is used, and one player has only the first")));
        }
        if one & 0xC0 == 0xC0 || one & 0x30 == 0x30 {
            return Err(wrong(format!("{name}, line {line}: opposite directions, which a normal pad can't press")));
        }
    }
    Ok(())
}

/// The same as a file.
pub fn pads_text(pads: &[[u8; 2]]) -> String {
    pads.iter().map(|[one, two]| format!("{one:02X} {two:02X}\n")).collect()
}
