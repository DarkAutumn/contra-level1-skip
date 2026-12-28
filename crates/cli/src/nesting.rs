//! `nesting`: how long the logic frames are, how close each comes to an NMI in the wrong place, and what one there does.

use crate::{
    beam,
    corpus::ram,
    in_parallel,
    options::{Failure, Options, pads, read, write, wrong},
    search::more,
};
use contra_core::{Console, MachineState, Nesting, PowerOn, Rom, hunt::Place, nesting::{Force, LogicFrame}, programs::Random};
use std::{
    collections::BTreeMap,
    fmt,
    fmt::Write as _,
    sync::Arc,
};

pub type Ram = [u8; 0x800];

/// `PLAYER_BULLET_SLOT`, 16 of them.
pub const BULLETS: usize = 0x388;
/// `FRAME_SCROLL`, the pixels that the screen moves in this frame.
pub const FRAME_SCROLL: usize = 0x68;
/// `SOUND_CODE`, of 6 slots.
const SOUNDS: usize = 0x106;

/// What the game was doing, by its RAM. Addresses are those of `contra.dbg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Title,
    Demo,
    SetUp,
    Play,
    Paused,
    /// The score after both players are game over.
    Score,
    LevelEnd,
    Reset,
    GameOver,
}

#[derive(Debug, Clone, Copy)]
pub struct Scene {
    pub kind: Kind,
    pub level: u8,
    /// Of the level, and the offset in it.
    pub screen: u16,
    /// Players that aren't game over.
    pub players: u8,
    pub enemies: u8,
    /// Enemy slots with a bullet in them.
    pub enemy_bullets: u8,
    /// The players' bullets.
    pub bullets: u8,
    pub scroll: u8,
    /// Sound slots at work.
    pub sounds: u8,
}

impl Scene {
    pub fn of(bytes: &Ram) -> Self {
        let kind = match (bytes[ram::GAME_ROUTINE], bytes[ram::LEVEL_ROUTINE]) {
            _ if bytes[ram::DEMO_MODE] != 0 => Kind::Demo,
            (5, 0..=3) => Kind::SetUp,
            (5, 4) if bytes[ram::PAUSE_STATE] != 0 => Kind::Paused,
            (5, 4) => Kind::Play,
            (5, 5) => Kind::Reset,
            (5, 6 | 7) => Kind::GameOver,
            (5, 8 | 9) => Kind::LevelEnd,
            (5, 10) => Kind::Score,
            _ => Kind::Title,
        };
        let used = |from: usize, count: usize| bytes[from..from + count].iter().filter(|byte| **byte != 0).count() as u8;
        let plays = |player: usize| bytes[ram::GAME_OVER_STATUS + player] == 0;
        let shot = |slot: &usize| bytes[more::ENEMY_ROUTINE + slot] != 0 && bytes[more::ENEMY_TYPE + slot] == 1;
        Self {
            kind,
            level: bytes[ram::CURRENT_LEVEL],
            screen: u16::from_be_bytes([bytes[more::LEVEL_SCREEN], bytes[more::LEVEL_SCREEN + 1]]),
            players: u8::from(plays(0)) + u8::from(bytes[ram::PLAYER_MODE] != 0 && plays(1)),
            enemies: used(more::ENEMY_ROUTINE, 16),
            enemy_bullets: (0..16).filter(shot).count() as u8,
            bullets: used(BULLETS, 16),
            scroll: bytes[FRAME_SCROLL],
            sounds: used(SOUNDS, 6),
        }
    }
}

/// `Play level 1 screen 0B40, 2 players, 9 enemies (3 bullets), 12 bullets, scroll 1, 3 sounds`
impl fmt::Display for Scene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { kind, level, screen, players, enemies, enemy_bullets, bullets, scroll, sounds } = self;
        write!(
            f,
            "{kind:?} level {} screen {screen:04X}, {players} players, {enemies} enemies ({enemy_bullets} bullets), {bullets} bullets, \
             scroll {scroll}, {sounds} sounds",
            level + 1
        )
    }
}

/// A logic frame with what the game was doing as it began.
#[derive(Debug, Clone, Copy)]
struct Measured {
    logic: LogicFrame,
    scene: Scene,
}

/// Runs an input to its end and gives its logic frames.
fn measure(rom: &Arc<Rom>, power_on: PowerOn, pads: &[[u8; 2]]) -> Result<Vec<Measured>, Failure> {
    let mut console = Console::with_probe(rom.clone(), power_on, Nesting::new(rom.prg()));
    let (mut all, mut scene) = (Vec::with_capacity(pads.len()), Scene::of(console.ram()));
    for (frame, pads) in (0..).zip(pads) {
        console.run_frame(*pads, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
        for logic in std::mem::take(&mut console.probe_mut().done) {
            all.push(Measured { logic, scene });
            scene = Scene::of(console.ram());
        }
    }
    Ok(all)
}

const COLUMNS: &str = "input\tframe\tkind\tlevel\tscreen\tplayers\tenemies\tenemy bullets\tbullets\tscroll\tsounds\twork\tlags\tlag cycles\tslack\
    \tdepth\tinterrupted\tlowest";

fn row(name: &str, Measured { logic, scene }: &Measured) -> String {
    let Scene { kind, level, screen, players, enemies, enemy_bullets, bullets, scroll, sounds } = scene;
    format!(
        "{name}\t{}\t{kind:?}\t{}\t{screen:04X}\t{players}\t{enemies}\t{enemy_bullets}\t{bullets}\t{scroll}\t{sounds}\t{}\t{}\t{}\t{}\t{}\t{}\t{:02X}",
        logic.frame,
        level + 1,
        logic.work(),
        logic.lags,
        logic.lag_cycles,
        logic.slack(),
        logic.depth,
        logic.interrupted,
        logic.lowest,
    )
}

/// `contra nesting corpus SEEDS FOLDER TABLE`: all logic frames of the inputs that `contra corpus SEEDS FOLDER` has written, as a table.
fn corpus(options: &Options, seeds: &str, folder: &str, table: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let text = String::from_utf8(read(seeds)?).map_err(|_| wrong(format!("{seeds}: not text")))?;
    let mut inputs = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let columns: Vec<_> = line.split('\t').collect();
        let phase = columns.get(3).and_then(|phase| phase.split_once('/'));
        let phase = phase.and_then(|(dots, get)| Some((dots.parse().ok().filter(|dots| *dots < 3)?, get == "1")));
        let (dots, get) = phase.ok_or_else(|| wrong(format!("{seeds}: not an input: {line}")))?;
        inputs.push((columns[0], PowerOn::phase(dots, get)));
    }
    let done = in_parallel(&inputs, |(name, power_on)| {
        measure(&rom, *power_on, &pads(&format!("{folder}/{name}.pads"))?)
    });
    let mut out = format!("{COLUMNS}\n");
    for ((name, _), measured) in inputs.iter().zip(done) {
        measured?.iter().for_each(|one| writeln!(out, "{}", row(name, one)).expect("a string takes it"));
    }
    write(table, out)
}

/// Runs logic frames from saved states.
pub struct Runner {
    pub console: Console<Nesting<true>>,
}

/// Why [`Runner::logic`] has no logic frame to give.
pub enum Lost {
    /// The CPU jammed, or no logic frame ended for 30 frames.
    Stuck,
    /// The program looked at the PPU, which draws nothing here.
    Unsure,
}

impl Runner {
    pub fn new(rom: &Arc<Rom>) -> Self {
        Self { console: Console::with_probe(rom.clone(), PowerOn::default(), Nesting::quick(rom.prg())) }
    }

    /// Goes back to a state.
    pub fn restore(&mut self, state: &MachineState) {
        self.console.probe_mut().done.clear();
        self.console.restore(state);
    }

    pub fn unsure(&self) -> bool {
        self.console.probe().unsure > 0
    }

    /// Runs the logic frame that begins next, with the same buttons to its end. Gives it and how many frames it took.
    pub fn logic(&mut self, from: &MachineState, pads: [u8; 2]) -> Result<(LogicFrame, u8), Lost> {
        self.restore(from);
        for frames in 1..30 {
            let ran = self.console.run_frame(pads, false);
            if self.unsure() {
                return Err(Lost::Unsure);
            }
            ran.map_err(|_| Lost::Stuck)?;
            if let Some(logic) = self.console.probe_mut().done.pop() {
                return Ok((logic, frames));
            }
        }
        Err(Lost::Stuck)
    }
}

/// `contra nesting spread PADS --frames A-B`: what each choice of buttons makes of the logic frames that begin there.
fn spread(options: &Options, input: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let states = roots(&rom, options.power_on()?, &pads(input)?, first, last)?;
    let lines = in_parallel(&states, |state| {
        let mut runner = Runner::new(&rom);
        let mut works = BTreeMap::new();
        let mut hits = 0;
        let alone = state.ram()[ram::PLAYER_MODE] == 0;
        for pads in 0..if alone { 0x40 } else { 0x1000u16 } {
            let [one, two] = [pads & 63, pads >> 6].map(|bits| (bits & 3 | (bits & 0x3C) << 2) as u8);
            if alone && !buttons().contains(&one) {
                continue;
            }
            if let Ok((logic, _)) = runner.logic(state, [one, two]) {
                *works.entry(logic.slack()).or_insert(0) += 1;
                hits += u32::from((-3..20).contains(&logic.slack()));
            }
        }
        let slacks: Vec<i64> = works.keys().copied().collect();
        let list = if options.has("list") { format!(": {works:?}") } else { String::new() };
        format!("{} {} different, slack {} to {}, {hits} hits{list}", state.frame(), slacks.len(), slacks[0], slacks[slacks.len() - 1])
    });
    lines.iter().for_each(|line| println!("{line}"));
    Ok(())
}

/// All that a pad can hold but Start, which would pause the game, and Select, which does nothing. No two opposite directions.
pub fn buttons() -> Vec<u8> {
    const WAYS: [u8; 9] = [0x00, 0x80, 0x40, 0x10, 0x20, 0x90, 0xA0, 0x50, 0x60];
    WAYS.into_iter().flat_map(|way| (0..4).map(move |shoots| way | shoots)).collect()
}

/// The bytes that say how far the game is: `GAME_ROUTINE_INDEX`, `DEMO_MODE`, `LEVEL_ROUTINE_INDEX`, `END_LEVEL_ROUTINE_INDEX`, `CURRENT_LEVEL`, `BOSS_DEFEATED_FLAG`.
pub const FLAGS: [usize; 6] =
    [ram::GAME_ROUTINE, ram::DEMO_MODE, ram::LEVEL_ROUTINE, more::END_LEVEL_ROUTINE, ram::CURRENT_LEVEL, more::BOSS_DEFEATED_FLAG];

/// How a run went on whose NMIs came where they were put.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    /// Back in the idle loop, and the game goes on.
    Unwound,
    /// The CPU ran an opcode that stops it.
    Jammed,
    /// No logic frame ended for 30 frames.
    Stuck,
    /// [`FLAGS`] changed to this.
    Flags([u8; 6]),
}

/// `contra nesting forced PADS --frames A-B --seed N --ticks M`: **NMIs that are put where they would have to come**, up to 40 deep, from M states for each depth.
/// It shows what each depth would do, not that buttons can get there.
fn forced(options: &Options, input: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let handler = Nesting::new(rom.prg()).handler().ok_or_else(|| wrong("no such handler in this ROM"))?;
    let roots = roots(&rom, options.power_on()?, &pads(input)?, first, last)?;
    let end = Place { bank: 7, pc: handler.end };
    let cases: Vec<(u32, u64)> = (1..=40).flat_map(|depth| (0..options.ticks.unwrap_or(24)).map(move |n| (depth, n))).collect();
    let results = in_parallel(&cases, |(depth, n)| {
        let mut random = Random::new(options.seed.unwrap_or(1) + u64::from(*depth) * 1000 + n);
        let state = random.of(&roots);
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Nesting::new(rom.prg()));
        console.restore(&state);
        let flags = |ram: &Ram| FLAGS.map(|at| ram[at]);
        let start = flags(state.ram());
        let (mut held, mut lowest, mut reached, mut logics, mut quiet) = ([0; 2], 0xFFu8, 0, 0, 0);
        let outcome = loop {
            if reached < *depth && logics < *depth {
                // Anywhere after the flag is cleared and before the RTI is over.
                console.probe_mut().force = Some(Force { place: end, skip: 0, times: 1, after: 2 + random.below(23) });
            }
            if random.below(4) == 0 {
                held = [any_buttons(&mut random), any_buttons(&mut random)];
            }
            if console.run_frame(held, false).is_err() {
                break Outcome::Jammed;
            }
            quiet += 1;
            for logic in std::mem::take(&mut console.probe_mut().done) {
                (lowest, reached, logics, quiet) = (lowest.min(logic.lowest), reached.max(logic.depth), logics + 1, 0);
            }
            if logics >= *depth {
                console.probe_mut().force = None;
            }
            let now = flags(console.ram());
            if now != start {
                break Outcome::Flags(now);
            }
            if quiet > 30 {
                break Outcome::Stuck;
            }
            if logics > *depth + 60 {
                break Outcome::Unwound;
            }
        };
        (*depth, reached, lowest, outcome)
    });
    println!("FORCED: the NMIs were put there. From {} states", roots.len());
    let mut table: BTreeMap<u32, (u8, BTreeMap<Outcome, u32>)> = BTreeMap::new();
    for (depth, _, lowest, outcome) in results {
        let row = table.entry(depth).or_insert((0xFF, BTreeMap::new()));
        row.0 = row.0.min(lowest);
        *row.1.entry(outcome).or_default() += 1;
    }
    for (depth, (lowest, outcomes)) in table {
        let list: Vec<_> = outcomes.iter().map(|(outcome, count)| format!("{count} {outcome:02X?}")).collect();
        println!("depth {depth}: lowest push 01{lowest:02X}: {}", list.join(", "));
    }
    Ok(())
}

pub fn any_buttons(random: &mut Random) -> u8 {
    random.of(&buttons())
}

/// The states of an input at which a logic frame begins, from frame `first` to `last`.
pub fn roots(rom: &Arc<Rom>, power_on: PowerOn, pads: &[[u8; 2]], first: u64, last: u64) -> Result<Vec<MachineState>, Failure> {
    let mut console = Console::with_probe(rom.clone(), power_on, Nesting::new(rom.prg()));
    let mut roots = Vec::new();
    for (frame, pads) in (0..=last).zip(pads) {
        if frame >= first && console.probe_mut().done.pop().is_some() {
            roots.push(console.snapshot());
        }
        console.probe_mut().done.clear();
        console.run_frame(*pads, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    if roots.is_empty() { Err(wrong("no logic frame begins there")) } else { Ok(roots) }
}

/// `contra nesting`.
pub fn nesting(options: &Options) -> Result<(), Failure> {
    match options.words.first().map(String::as_str) {
        Some("corpus") => {
            let [_, seeds, folder, table] = options.only(&[])?;
            corpus(options, seeds, folder, table)
        }
        Some("spread") => {
            let [_, input] = options.allow(&["frames", "list"])?;
            spread(options, input)
        }
        Some("forced") => {
            let [_, input] = options.allow(&["frames", "ticks", "seed"])?;
            forced(options, input)
        }
        Some("steer") => {
            let [_, input] = options.allow(&["frames"])?;
            beam::steer(options, input)
        }
        Some("sound") => {
            let [_, input] = options.allow(&["frames"])?;
            beam::sound(options, input)
        }
        Some("beam") => {
            let [_, input, folder] = options.allow(&["frames", "seconds", "jobs", "seed", "beam", "aim", "made-up", "knobs"])?;
            beam::beam(options, input, folder)
        }
        _ => Err(wrong("contra nesting needs corpus, spread, forced, steer, sound or beam. See contra help")),
    }
}
