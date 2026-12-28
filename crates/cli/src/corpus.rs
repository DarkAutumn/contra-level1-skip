//! `corpus`: inputs that are made by playing, always the same for the same seed, and what they reach in the game.
//!
//! A made-up player looks at the game's RAM to choose the buttons. So it can start a game, go on after a game over and
//! take back a pause, which buttons at random would do seldom or, worse, once for good. The buttons are what gets compared
//! with `ckrun`, and how they were chosen doesn't matter for that.
//!
//! It never gets to the end of a level. Inputs that do were found by `contra search` and lie beside the table as files, with the style `file`.

use crate::{
    in_parallel,
    options::{Failure, Options, pads, pads_text, read, write, wrong},
};
use contra_core::{
    Console, Fast, PowerOn, Probe, Rom,
    programs::{self, Random},
};
use std::{fmt::Write as _, fs, path::Path, sync::Arc};

pub const A: u8 = 0x01;
pub const B: u8 = 0x02;
pub const SELECT: u8 = 0x04;
pub const START: u8 = 0x08;
pub const UP: u8 = 0x10;
pub const DOWN: u8 = 0x20;
pub const LEFT: u8 = 0x40;
pub const RIGHT: u8 = 0x80;

/// The few bytes of Contra's RAM that the player and the measuring look at.
pub mod ram {
    /// 5 while a level is being played.
    pub const GAME_ROUTINE: usize = 0x18;
    /// Not 0 while an NMI's handler is at work.
    pub const NMI_CHECK: usize = 0x1B;
    pub const DEMO_MODE: usize = 0x1C;
    /// Whether two players are chosen.
    pub const PLAYER_MODE: usize = 0x22;
    pub const KONAMI_CODE_STATUS: usize = 0x24;
    pub const PAUSE_STATE: usize = 0x25;
    /// 4 in play, 6 and 7 on the game over screen with and without a choice.
    pub const LEVEL_ROUTINE: usize = 0x2C;
    pub const CURRENT_LEVEL: usize = 0x30;
    /// Player 1's, then player 2's.
    pub const NUM_LIVES: usize = 0x32;
    /// The same.
    pub const GAME_OVER_STATUS: usize = 0x38;
    /// How much of the code for 30 lives is there, or `$FF` after a wrong button.
    pub const KONAMI_CODE_NUM_CORRECT: usize = 0x3F;
    /// 0 for CONTINUE, 1 for END.
    pub const CONT_END_SELECTION: usize = 0x6B;
}

pub type Ram = [u8; 0x800];

/// How a game is played.
#[derive(Default, Clone, Copy)]
pub struct Style {
    pub two: bool,
    /// Enters the code for 30 lives.
    pub code: bool,
    /// Pauses now and then.
    pause: bool,
    /// Chooses END after a game over.
    end: bool,
    /// Lets the demo run for a while first.
    demo: bool,
    /// Any buttons but Start, for a few frames each, opposite directions too.
    wild: bool,
}

impl Style {
    pub fn parse(text: &str) -> Option<Self> {
        let mut style = Self::default();
        for word in text.split(',') {
            match word {
                "one" => (),
                "two" => style.two = true,
                "code" => style.code = true,
                "pause" => style.pause = true,
                "end" => style.end = true,
                "demo" => style.demo = true,
                "wild" => style.wild = true,
                _ => return None,
            }
        }
        Some(style)
    }
}

/// `button` for two frames of every `every`: the game acts on buttons that weren't held in the frame before.
const fn tap(frame: u64, button: u8, every: u64) -> u8 {
    if frame % every < 2 { button } else { 0 }
}

/// What player 1 holds in this frame to get from the title to the first level.
pub fn title(style: Style, frame: u64, ram: &Ram) -> u8 {
    const CODE: [u8; 10] = [UP, UP, DOWN, DOWN, LEFT, RIGHT, LEFT, RIGHT, B, A];
    let entered = usize::from(ram[ram::KONAMI_CODE_NUM_CORRECT]);
    if style.code && ram[ram::KONAMI_CODE_STATUS] == 0 && entered < CODE.len() {
        return if ram[ram::GAME_ROUTINE] == 1 { tap(frame, CODE[entered], 4) } else { 0 };
    }
    if style.two && ram[ram::PLAYER_MODE] == 0 { tap(frame, SELECT, 16) } else { tap(frame, START, 32) }
}

struct Player {
    style: Style,
    random: Random,
    frame: u64,
    /// What each player holds, and for how many frames more.
    held: [(u8, u64); 2],
    /// Frames to wait on a screen or in a pause.
    wait: u64,
}

impl Player {
    fn new(style: Style, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let wait = if style.demo { 1500 + random.below(2500) } else { 0 };
        Self { style, random, frame: 0, held: [(0, 0); 2], wait }
    }

    const fn tap(&self, button: u8, every: u64) -> u8 {
        tap(self.frame, button, every)
    }

    /// The buttons of the next frame, for a game with this RAM.
    fn next(&mut self, ram: &Ram) -> [u8; 2] {
        self.frame += 1;
        let waits = self.wait > 0;
        self.wait = self.wait.saturating_sub(1);
        if ram[ram::GAME_ROUTINE] != 5 || ram[ram::DEMO_MODE] != 0 {
            return if waits { [0, 0] } else { [title(self.style, self.frame, ram), 0] };
        }
        if ram[ram::PAUSE_STATE] != 0 {
            return if waits { [0, 0] } else { [self.tap(START, 8), 0] };
        }
        match ram[ram::LEVEL_ROUTINE] {
            4 => {
                if self.style.pause && self.random.below(500) == 0 {
                    self.wait = 10 + self.random.below(150);
                    // For one frame. The game is paused in the next.
                    return [START, 0];
                }
                [self.play(0), if self.style.two { self.play(1) } else { 0 }]
            }
            6 | 7 if waits => [0, 0],
            6 if self.style.end && ram[ram::CONT_END_SELECTION] == 0 => [self.tap(SELECT, 32), 0],
            6 | 7 => [self.tap(START, 32), 0],
            _ => {
                // The screens between take no buttons. What is held as play begins is.
                self.wait = 20 + self.random.below(200);
                [self.play(0), if self.style.two { self.play(1) } else { 0 }]
            }
        }
    }

    fn play(&mut self, player: usize) -> u8 {
        let (mut buttons, mut left) = self.held[player];
        if left == 0 {
            (buttons, left) = if self.style.wild {
                (self.random.byte() & !START, 1 + self.random.below(20))
            } else {
                const MOVES: [u8; 14] = [
                    RIGHT,
                    RIGHT,
                    RIGHT,
                    RIGHT,
                    RIGHT | A,
                    RIGHT | A,
                    RIGHT | A,
                    RIGHT | UP,
                    RIGHT | DOWN,
                    A,
                    DOWN,
                    UP,
                    LEFT,
                    0,
                ];
                (self.random.of(&MOVES), 4 + self.random.below(40))
            };
        }
        self.held[player] = (buttons, left - 1);
        // Everyone shoots all the time. A jump needs a new press, too.
        let shoots = if self.frame & 2 == 0 { B } else { 0 };
        if self.style.wild { buttons } else { (buttons | shoots) & if left & 15 == 1 { !A } else { 0xFF } }
    }
}

/// What an input reaches, by the RAM of its frames.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Reached {
    /// Frames of play: a level at work, no demo, no pause.
    play: u32,
    demo: u32,
    paused: u32,
    /// Of each player.
    deaths: [u32; 2],
    game_overs: u32,
    continues: u32,
    /// Levels finished.
    levels: u32,
    /// Frames of play after the first level.
    later: u32,
    /// Frames whose handler was still at work as the next VBlank began.
    long: u32,
    /// Which values [`ram::LEVEL_ROUTINE`] had, by bit.
    routines: u32,
}

impl Reached {
    fn frame(&mut self, was: &Ram, is: &Ram) {
        let in_level = is[ram::GAME_ROUTINE] == 5 && was[ram::GAME_ROUTINE] == 5;
        self.demo += u32::from(is[ram::DEMO_MODE] != 0);
        self.long += u32::from(is[ram::NMI_CHECK] != 0);
        if !in_level || is[ram::DEMO_MODE] != 0 {
            return;
        }
        let paused = is[ram::PAUSE_STATE] != 0;
        self.paused += u32::from(paused);
        let routine = is[ram::LEVEL_ROUTINE];
        self.play += u32::from(routine == 4 && !paused);
        self.later += u32::from(routine == 4 && !paused && is[ram::CURRENT_LEVEL] > 0);
        self.routines |= 1 << (routine & 31);
        for player in 0..2 {
            let (lives, over) = (ram::NUM_LIVES + player, ram::GAME_OVER_STATUS + player);
            let last = was[over] == 0 && is[over] == 1;
            self.deaths[player] +=
                u32::from(was[ram::LEVEL_ROUTINE] == 4 && (is[lives].wrapping_add(1) == was[lives] || last));
        }
        self.game_overs += u32::from(matches!(routine, 6 | 7) && routine != was[ram::LEVEL_ROUTINE]);
        self.continues += u32::from(routine == 0 && was[ram::LEVEL_ROUTINE] == 6);
        self.levels += u32::from(is[ram::CURRENT_LEVEL] == was[ram::CURRENT_LEVEL].wrapping_add(1));
    }

    fn columns(&self) -> String {
        let Self { play, demo, paused, deaths: [one, two], game_overs, continues, levels, later, long, routines } =
            self;
        format!(
            "{play}\t{demo}\t{paused}\t{one}\t{two}\t{game_overs}\t{continues}\t{levels}\t{later}\t{long}\t{routines:04X}"
        )
    }
}

const COLUMNS: &str = "# name\tseed\tstyle\tphase\tframes\tSHA-1 of the pads\tSHA-1 of the RAM trace\
    \tplay\tdemo\tpaused\tdeaths of 1\tdeaths of 2\tgame overs\tcontinues\tlevels\tplay after level 1\tlong frames\t$2C";
/// Those that say how to make an input. The rest is what came out.
const GIVEN: usize = 5;

pub struct Input {
    pub name: String,
    /// The columns that say how to make it.
    given: String,
    seed: u64,
    style: Style,
    /// The buttons, if nobody has to make them up.
    pads: Option<Vec<[u8; 2]>>,
    power_on: PowerOn,
    frames: u64,
}

impl Input {
    fn parse(line: &str) -> Option<Self> {
        let columns: Vec<_> = line.split('\t').take(GIVEN).collect();
        let [name, seed, style, phase, frames] = columns[..] else { return None };
        let (dots, get) = phase.split_once('/')?;
        let (dots, get) = (dots.parse().ok().filter(|dots| *dots < 3)?, get.parse::<u8>().ok().filter(|get| *get < 2)?);
        let name = Some(name).filter(|name| name.bytes().all(|c| c.is_ascii_alphanumeric()) && !name.is_empty())?;
        let file = style == "file";
        Some(Self {
            name: name.to_owned(),
            given: columns.join("\t"),
            seed: seed.parse().ok()?,
            style: if file { Style::default() } else { Style::parse(style)? },
            pads: file.then(Vec::new),
            power_on: PowerOn::phase(dots, get == 1),
            frames: frames.parse().ok()?,
        })
    }

    /// An input of its own, in the first phase.
    pub fn file(path: &str) -> Result<Self, Failure> {
        let pads = pads(path)?;
        let name = Path::new(path).file_stem().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let frames = pads.len() as u64;
        Ok(Self { name, given: String::new(), seed: 0, style: Style::default(), pads: Some(pads), power_on: PowerOn::phase(0, false), frames })
    }

    pub const fn frames(&self) -> u64 {
        self.frames
    }

    /// The inputs of the table `seeds`, and their lines.
    pub fn all(seeds: &str) -> Result<(Vec<Self>, Vec<String>), Failure> {
        let text = String::from_utf8(read(seeds)?).map_err(|_| wrong(format!("{seeds}: not text")))?;
        let lines: Vec<_> = text.lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
        let input = |line: &String| {
            let mut input = Self::parse(line).ok_or_else(|| wrong(format!("{seeds}: not an input: {line}")))?;
            if let Some(given) = &mut input.pads {
                let file = Path::new(seeds).with_file_name(format!("{}.pads", input.name));
                *given = pads(&file.to_string_lossy())?;
                if given.len() as u64 != input.frames {
                    return Err(wrong(format!("{seeds}: {} has {} frames", input.name, given.len())));
                }
            }
            Ok(input)
        };
        Ok((lines.iter().map(input).collect::<Result<_, _>>()?, lines))
    }

    /// Plays the first `frames` frames, and calls `after` with the console and the buttons after each.
    pub fn run(
        &self,
        rom: &Arc<Rom>,
        frames: u64,
        after: impl FnMut(&Console, [u8; 2]) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        self.run_with(rom, frames, Fast, after)
    }

    /// The same with something watching.
    pub fn run_with<P: Probe>(
        &self,
        rom: &Arc<Rom>,
        frames: u64,
        probe: P,
        mut after: impl FnMut(&Console<P>, [u8; 2]) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let mut console = Console::with_probe(rom.clone(), self.power_on, probe);
        let mut player = Player::new(self.style, self.seed);
        for frame in 0..frames.min(self.frames) {
            let buttons = match &self.pads {
                Some(pads) => pads[frame as usize],
                // Before the first frame, the RAM is all zero.
                None => player.next(console.frame_ram().unwrap_or(&[0; 0x800])),
            };
            console.run_frame(buttons, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
            after(&console, buttons)?;
        }
        Ok(())
    }

    /// Plays it. Gives the buttons, the SHA-1 of the RAM trace, and what was reached.
    fn play(&self, rom: &Arc<Rom>) -> Result<(String, String, Reached), Failure> {
        let (mut pads, mut trace, mut reached) = (Vec::new(), sha1_smol::Sha1::new(), Reached::default());
        let mut was = [0; 0x800];
        self.run(rom, self.frames, |console, buttons| {
            pads.push(buttons);
            let is = console.frame_ram().expect("a frame ran");
            trace.update(is);
            reached.frame(&was, is);
            was = *is;
            Ok(())
        })?;
        Ok((pads_text(&pads), trace.digest().to_string(), reached))
    }
}

/// What the whole corpus has to reach to be worth its name.
fn enough(all: &[(Style, Reached)]) -> Result<(), Failure> {
    let count = |what: &dyn Fn(&(Style, Reached)) -> bool| all.iter().filter(|one| what(one)).count();
    for (what, least, found) in [
        ("inputs", 30, all.len()),
        ("inputs in which both players die", 10, count(&|(_, r)| r.deaths[0] > 0 && r.deaths[1] > 0)),
        ("inputs with a game over", 20, count(&|(_, r)| r.game_overs > 0)),
        ("inputs with a continue", 15, count(&|(_, r)| r.continues > 0)),
        ("inputs with a pause", 5, count(&|(_, r)| r.paused > 0)),
        ("inputs with 1,000 frames of the demo", 2, count(&|(_, r)| r.demo > 1000)),
        ("inputs that use up the continues", 2, count(&|(_, r)| r.routines & 0x80 != 0)),
        ("inputs in which END is chosen", 2, count(&|(style, r)| style.end && r.game_overs > r.continues)),
        ("inputs with 4,000 frames of play", 20, count(&|(_, r)| r.play >= 4000)),
        ("inputs that finish level 1", 2, count(&|(_, r)| r.levels > 0 && r.routines & 0x320 == 0x320)),
        ("inputs with 300 frames of play after it", 2, count(&|(_, r)| r.later >= 300)),
    ] {
        println!("{found} {what}, at least {least} wanted");
        if found < least {
            return Err(Failure::Differs(format!("the corpus doesn't reach enough: {found} {what}")));
        }
    }
    Ok(())
}

/// `contra corpus`.
pub fn corpus(options: &Options) -> Result<(), Failure> {
    let [seeds, folder] = options.only(&["update"])?;
    let rom = options.rom()?;
    let (inputs, lines) = Input::all(seeds)?;
    fs::create_dir_all(folder).map_err(|why| wrong(format!("{folder}: {why}")))?;

    let done = in_parallel(&inputs, |input| {
        let (pads, trace, reached) = input.play(&rom)?;
        write(&format!("{folder}/{}.pads", input.name), &pads)?;
        let pads = sha1_smol::Sha1::from(&pads).digest();
        Ok((format!("{}\t{pads}\t{trace}\t{}", input.given, reached.columns()), reached))
    });

    let (mut out, mut all, mut differ) = (format!("{COLUMNS}\n"), Vec::new(), 0);
    for ((result, line), input) in done.into_iter().zip(lines).zip(&inputs) {
        let (now, reached) = result?;
        writeln!(out, "{now}").expect("a string takes it");
        all.push((input.style, reached));
        if now != line {
            differ += 1;
            println!("{} is no longer what it was:\n  was {line}\n  is  {now}", input.name);
        }
    }
    if options.has("update") {
        write(seeds, out)?;
    } else if differ > 0 {
        return Err(Failure::Differs(format!("{differ} inputs changed. --update writes them down")));
    }
    enough(&all)
}

/// `contra programs`.
pub fn programs(options: &Options) -> Result<(), Failure> {
    let [folder, count] = options.only(&[])?;
    let count: u64 = count.parse().map_err(|_| wrong(format!("{count} is no number")))?;
    fs::create_dir_all(folder).map_err(|why| wrong(format!("{folder}: {why}")))?;
    for seed in 0..count {
        write(&format!("{folder}/{seed}.nes"), programs::program(seed))?;
        write(&format!("{folder}/{seed}.pads"), pads_text(&programs::pads(seed, 400)))?;
    }
    Ok(())
}
