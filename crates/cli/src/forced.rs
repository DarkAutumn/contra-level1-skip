//! `forced`: one NMI more than the console gives, before every instruction where NMIs are on, and what comes of it. **A what-if, never a witness.**
//!
//! Each run begins at the start of a frame of a *scene*, a state of the library with the buttons that follow, serves one NMI at a *site*, and is judged twice:
//! - **At once:** as the interrupted logic frame ends, its RAM has to be what it would be with the same NMI at a place where it does no harm.
//! - **Later:** the program runs on for some 600 frames, and must neither stop, nor run what is no code, nor change a flag as it doesn't in the run without.

use crate::{
    corpus::ram,
    in_parallel_on,
    options::{Failure, Options, pads, read, write, wrong},
    search::more,
    states,
    symbols::Symbols,
};
use contra_core::{
    Console, Forced, MachineState, Nesting, PowerOn, Rom,
    forced::{End, FlagChange, Kind, Marks, Nest, Part, SOUND, Site, When, Wild},
    hunt::Place,
    nesting::Handler,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
    fs,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

type Ram = [u8; 0x800];
type Sound = [u8; SOUND.end - SOUND.start];

/// So many frames a long run goes on.
const LONG: usize = 600;
/// Without the end of a logic frame for so many frames the program hangs. Loading graphics takes 10 at most.
const STUCK: usize = 60;
/// The flags that say how far the game is. `CURRENT_LEVEL` and `BOSS_DEFEATED_FLAG` are the last two.
const FLAGS: [usize; 4] = [ram::GAME_ROUTINE, ram::LEVEL_ROUTINE, ram::CURRENT_LEVEL, more::BOSS_DEFEATED_FLAG];
/// `GRAPHICS_BUFFER_OFFSET`.
const LIST: u16 = 0x21;
/// Where in `level_boss_defeated` the `sta BOSS_DEFEATED_FLAG` is.
const DOOR: u16 = 9;
/// `RANDOM_NUM`, which the idle loop changes as long as it runs.
const RANDOM: usize = 0x34;
/// `PREVIOUS_ROM_BANK_1`.
const BANK_BEFORE_SOUND: usize = 0x7ED;
/// `SOUND_CMD_LENGTH`: the ticks that the note of each slot still lasts. `SOUND_CODE` is behind it.
const LENGTHS: std::ops::Range<usize> = 0..6;

/// `CONTROLLER_STATE`, `CONTROLLER_STATE_DIFF` and `CTRL_KNOWN_GOOD` of both players: what the game has read from the pads.
const PADS: [usize; 6] = [0xF1, 0xF2, 0xF5, 0xF6, 0xF9, 0xFA];

/// Of each place in a tick, in the handler's head and end, in `play_sound` and in a bank switch, the first so many sites of a scene get a run, and then one in
/// so many. All others of a kind that is rare do, too.
const FIRST: u32 = 12;
const THEN: u32 = 30;
/// In every so many frames each site of the game's own work.
const LOGIC_EVERY: usize = 300;
/// And each of a tick into which a busy moment of the sound was put.
const BUSY_EVERY: usize = 120;
/// In every so many frames one site in the idle loop.
const IDLE_EVERY: usize = 15;
/// One in so many runs after which only the music or only the picture differs is made a long one.
const HARMLESS_EVERY: u64 = 256;
/// As a logic frame ends, and after so many frames less one, a run is compared with the long ones before it. If it is as one of them was, it goes on like that.
const LOOKS: usize = 3;

/// What the sound was doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Music {
    /// What the scene has.
    AsItWas,
    /// As the NMI is served, the sound's cells get those of a tick that starts a sound itself. So the NMI's tick does.
    BusyNmi,
    /// The frame begins with those cells. So the tick that is interrupted does.
    BusyFrame,
}

#[derive(Debug, Clone, Copy)]
struct Job {
    scene: u16,
    /// Counted from the scene's first.
    frame: u16,
    music: Music,
    long: bool,
    site: Site,
}

/// What the table has a row for. The last is the `jsr` that called `init_APU_channels` where that runs, else 0.
type Row = (Place, Part, Kind, Music, u16);

impl Job {
    fn row(&self) -> Row {
        let caller = if self.site.part == Part::Silence { self.site.top.wrapping_sub(2) } else { 0 };
        (self.site.place, self.site.part, self.site.kind, self.music, caller)
    }
}

/// A state and what follows without a forced NMI.
struct Scene {
    name: String,
    /// The number of its first frame.
    first: u64,
    /// From there on. After them nobody presses anything.
    pads: Vec<[u8; 2]>,
    /// The frames that get NMIs: the state before each, and the handlers at work.
    frames: Vec<(MachineState, Nest)>,
    /// RAM as each frame ends, also of the [`LONG`] behind them.
    rams: Vec<Ram>,
    changes: Vec<FlagChange>,
    jobs: Vec<Job>,
    /// For each row a few sites that differ in who called.
    some: BTreeMap<Row, Vec<Job>>,
    ran: Box<[u8]>,
    /// The frame whose tick starts a sound and has the most to do besides.
    busy: Option<(usize, usize)>,
}

fn flags(ram: &Ram) -> [u8; 4] {
    FLAGS.map(|at| ram[at])
}

/// Whether stage 1 has ended, by the definition of the proof's plan.
const fn over([routine, level_routine, level, _]: &[u8; 4]) -> bool {
    *routine == 6 || *routine == 5 && (*level != 0 || matches!(*level_routine, 8 | 9))
}

/// Who changed a flag, and all four after that.
type Change = (Place, [u8; 4]);

/// All values that the flags take, one change after the other.
fn values<'a>(mut now: [u8; 4], changes: impl Iterator<Item = &'a FlagChange>) -> impl Iterator<Item = (FlagChange, [u8; 4])> {
    changes.map(move |change| {
        now[change.flag] = change.value;
        (*change, now)
    })
}

impl Scene {
    fn pads(&self, frame: usize) -> [u8; 2] {
        self.pads.get(frame).copied().unwrap_or_default()
    }

    /// Whether a site gets a run whatever the others do. `seen` counts the sites of each place.
    fn wants(seen: &mut HashMap<(Place, Kind), u32>, frame: usize, site: &Site, switches: &std::ops::Range<u16>) -> bool {
        match site.part {
            Part::Silence | Part::Lag | Part::LagTick => true,
            Part::Logic if !site.plays && !switches.contains(&site.place.pc) => frame.is_multiple_of(LOGIC_EVERY),
            Part::Head | Part::Tick | Part::Logic | Part::Window => {
                let seen = seen.entry((site.place, site.kind)).or_default();
                *seen += 1;
                *seen <= FIRST || seen.is_multiple_of(THEN)
            }
            Part::Idle => false,
        }
    }

    /// Runs the scene without a forced NMI and picks the sites.
    fn new(
        rom: &Arc<Rom>,
        marks: &Marks,
        switches: &std::ops::Range<u16>,
        (number, name): (usize, &str),
        start: &MachineState,
        pads: Vec<[u8; 2]>,
        frames: usize,
    ) -> Result<Self, Failure> {
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Forced::new(marks.clone()));
        console.restore(start);
        console.probe_mut().begin(&Nest::of(marks, start), 0);
        console.probe_mut().ran = Some(vec![0; rom.prg().len()].into());
        let mut scene = Self {
            name: name.to_owned(),
            first: start.frame(),
            pads,
            frames: Vec::with_capacity(frames),
            rams: Vec::with_capacity(frames + LONG),
            changes: Vec::new(),
            jobs: Vec::new(),
            some: BTreeMap::new(),
            ran: Box::default(),
            busy: None,
        };
        let mut seen = HashMap::new();
        for frame in 0..frames + LONG {
            let picks = frame < frames;
            if frame == frames {
                scene.ran = console.probe_mut().ran.take().expect("it was wanted");
            }
            if picks {
                scene.frames.push((console.snapshot(), console.probe().nest().clone()));
            }
            let probe = console.probe_mut();
            probe.sites = picks.then(Vec::new);
            probe.beat = false;
            console
                .run_frame(scene.pads(frame), false)
                .map_err(|jammed| wrong(format!("{name}: {jammed} without a forced NMI")))?;
            scene.rams.push(*console.frame_ram().expect("a frame ran"));
            if !picks {
                continue;
            }
            // Only a tick at the frame's beginning finds the cells as they were.
            let before = scene.frames[frame].0.ram();
            if console.probe().beat && before[ram::NMI_CHECK] == 0 {
                let sound = &before[SOUND];
                let due = LENGTHS.filter(|slot| sound[*slot] == 1 && sound[LENGTHS.end + slot] != 0).count();
                if scene.busy.is_none_or(|(most, _)| due > most) {
                    scene.busy = Some((due, frame));
                }
            }
            let mut idles = !frame.is_multiple_of(IDLE_EVERY);
            for site in console.probe_mut().sites.take().expect("they were wanted") {
                let job = Job { scene: number as u16, frame: frame as u16, music: Music::AsItWas, long: false, site };
                if Self::wants(&mut seen, frame, &site, switches) {
                    scene.jobs.push(job);
                    if site.part == Part::Silence {
                        scene.jobs.push(Job { music: Music::BusyNmi, ..job });
                    }
                }
                let some = scene.some.entry(job.row()).or_default();
                if some.len() < 4 && some.iter().all(|other| other.site.top != site.top) {
                    some.push(job);
                }
                // What comes by itself of one frame more, by which to know what is no fault of the place.
                if site.part == Part::Idle && !std::mem::replace(&mut idles, true) {
                    scene.jobs.push(Job { long: true, ..job });
                }
            }
        }
        if let Some(wild) = &console.probe().wild {
            return Err(wrong(format!("{name}: {} is no instruction by the debug file, and runs without a forced NMI", wild.place)));
        }
        scene.changes = std::mem::take(&mut console.probe_mut().changes);
        Ok(scene)
    }

    /// The sites of the ticks at some frames' beginnings, if the sound is busy then.
    fn busy_jobs(&self, number: usize, rom: &Arc<Rom>, marks: &Marks, sound: &Sound) -> Vec<Job> {
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), Forced::new(marks.clone()));
        let mut jobs = Vec::new();
        for (frame, (state, nest)) in self.frames.iter().enumerate().step_by(BUSY_EVERY) {
            console.restore(state);
            put(&mut console, sound);
            console.probe_mut().begin(nest, 0);
            console.probe_mut().sites = Some(Vec::new());
            // If it stops here, the runs of the jobs before will tell.
            _ = console.run_frame(self.pads(frame), false);
            let sites = console.probe_mut().sites.take().expect("they were wanted");
            let ticks = sites.into_iter().filter(|site| matches!(site.part, Part::Tick | Part::LagTick));
            jobs.extend(ticks.map(|site| Job {
                scene: number as u16,
                frame: frame as u16,
                music: Music::BusyFrame,
                long: false,
                site,
            }));
        }
        jobs
    }
}

fn put(console: &mut Console<Forced>, sound: &Sound) {
    (SOUND.start as u16..).zip(sound).for_each(|(at, value)| console.poke(at, *value));
}

/// What came of a run.
#[derive(Debug, Default)]
struct Verdict {
    /// An opcode that stops the CPU, there.
    jam: Option<Place>,
    /// No logic frame ends any more.
    stuck: bool,
    wild: Option<Wild>,
    /// The first change of the flags that the run without the NMI doesn't have: another instruction, or another value of any of the four.
    flags: Option<(FlagChange, [u8; 4])>,
    /// The first values that say that stage 1 has ended, if the door hasn't been destroyed before in the same run.
    ends: Option<(FlagChange, [u8; 4])>,
    /// Cells of the game that differ as the interrupted logic frame ends.
    leaks: Vec<u16>,
    /// Cells of the [`picture`] do.
    picture: bool,
    /// The game has read other buttons, since a sample's DMA fell into a read at another time. Then nothing is compared.
    pads: bool,
    /// The PPU's next NMI came to another place, or to another logic frame, since all is a little later, or while the forced one began, which takes both for one. Or
    /// the run to compare with stopped. Then nothing is compared either.
    other_time: bool,
    /// The sound's cells differ then.
    garbled: bool,
    /// The stack pointer does.
    unbalanced: bool,
    /// Later all RAM was as in the run without.
    same: bool,
    long: bool,
    /// The most bytes in the list for the PPU.
    longest: u8,
}

/// With which run the end of a logic frame is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Other {
    Plain,
    TickOver,
    Idle,
}

/// How a long run went on.
struct Later {
    jam: Option<Place>,
    stuck: bool,
    same: bool,
    wild: Option<Wild>,
    changes: Vec<FlagChange>,
    longest: u8,
}

/// Which frame of the scene comes next, the machine without the [`free`] cells, and the handlers at work.
type Point = (usize, u64, Nest);

struct Runner<'a> {
    console: Console<Forced>,
    /// For the runs to compare with.
    second: Console<Forced>,
    scenes: &'a [Scene],
    sound: &'a Sound,
    handler: Handler,
    /// The store that says that the boss is defeated, [`DOOR`].
    door: Place,
    /// The ends of the runs to compare with, for the last frame that was asked for.
    others: HashMap<(Other, usize), Vec<End>>,
    of: Option<(u16, u16, Music)>,
    /// The long runs from the last frame, and how many changes of the flags came before each point.
    later: HashMap<Point, (Rc<Later>, usize)>,
    later_of: (u16, u16),
}

/// Goes to the job's frame.
fn begin(console: &mut Console<Forced>, scene: &Scene, sound: &Sound, job: &Job, when: Option<When>) {
    let (state, nest) = &scene.frames[usize::from(job.frame)];
    console.restore(state);
    if job.music == Music::BusyFrame {
        put(console, sound);
    }
    let probe = console.probe_mut();
    probe.begin(nest, 4);
    probe.when = when;
}

/// Runs frames from number `frame` on, counted from the job's, until so many logic frames have ended. Gives the next frame and whether they did, or
/// where the CPU stopped.
fn until(console: &mut Console<Forced>, scene: &Scene, job: &Job, mut frame: usize, ended: usize) -> (usize, Result<bool, Place>) {
    while console.probe().ends.len() < ended {
        if frame >= STUCK {
            return (frame, Ok(false));
        }
        if let Err(jammed) = console.run_frame(scene.pads(usize::from(job.frame) + frame), false) {
            return (frame, Err(jammed.place));
        }
        frame += 1;
    }
    (frame, Ok(true))
}

/// A cell in which two runs may differ whatever happens: the stack, and what the sound uses only within a tick. The part of the stack in use is not told from the free
/// one: the stack pointer is compared, what lies above it isn't.
const fn free(at: usize) -> bool {
    matches!(at, 0x186..0x190 | 0x197..0x200 | 0xE0..0xF0 | 0x120..0x124) || at == BANK_BEFORE_SOUND
}

/// The list for the PPU and what the handler's head uses to give it: `PPU_READY`, `GRAPHICS_BUFFER_OFFSET`, `NUM_PALETTES_TO_LOAD`, and scratch.
const fn picture(at: usize) -> bool {
    matches!(at, 0x700..0x7C0 | 0x08 | 0x09 | 0x20 | 0x21 | 0x36)
}

impl<'a> Runner<'a> {
    fn new(rom: &Arc<Rom>, marks: &Marks, scenes: &'a [Scene], sound: &'a Sound, door: Place) -> Self {
        let [console, second] =
            [(); 2].map(|()| Console::with_probe(rom.clone(), PowerOn::default(), Forced::new(marks.clone())));
        Self { console, second, scenes, sound, handler: marks.handler, door, others: HashMap::new(), of: None, later: HashMap::new(), later_of: (0, 0) }
    }

    /// The ends of the run to compare with, if it has one with the number `at`, counted from 0.
    fn other(&mut self, job: &Job, other: Other, before: usize, at: usize) -> Option<&[End]> {
        let of = Some((job.scene, job.frame, job.music));
        if self.of != of {
            self.others.clear();
            self.of = of;
        }
        if !self.others.contains_key(&(other, before)) {
            let when = match other {
                Other::Plain => None,
                Other::TickOver => Some(When::TickOver(job.site.cycle)),
                Other::Idle => Some(When::Idle(job.site.cycle)),
            };
            let scene = &self.scenes[usize::from(job.scene)];
            begin(&mut self.second, scene, self.sound, job, when);
            _ = until(&mut self.second, scene, job, 0, at + 1);
            let ends = std::mem::take(&mut self.second.probe_mut().ends);
            self.others.insert((other, before), ends);
        }
        Some(&*self.others[&(other, before)]).filter(|ends| ends.len() > at)
    }

    /// Compares the end of the interrupted logic frame, or of the one that comes from the NMI.
    fn compare(&mut self, job: &Job, ends: &[End], verdict: &mut Verdict) {
        let Site { cycle, place, part, kind, .. } = job.site;
        let handler = self.handler;
        let before = ends.iter().filter(|end| end.cycle <= cycle).count();
        let (other, at) = match (part, kind) {
            (Part::Idle, _) => return,
            // The logic frame on top ends first.
            (Part::Head, _) => (Other::Idle, before + 1),
            (Part::Window, _) => (Other::Idle, before),
            (Part::Tick | Part::LagTick, Kind::Tick) => (Other::TickOver, before),
            _ => (Other::Plain, before),
        };
        // Else the number of ticks isn't the same, or their order against the sounds that the game starts.
        let sound = other != Other::Plain || kind == Kind::Nothing;
        let Some(wants) = self.other(job, other, before, at) else {
            // The other run stopped or hung.
            verdict.other_time = true;
            return;
        };
        let (got, want) = (&ends[at], &wants[at]);
        let buttons = |(got, want): (&End, &End)| PADS.iter().any(|at| got.ram[*at] != want.ram[*at]);
        verdict.pads = ends[before..=at].iter().zip(&wants[before..=at]).any(buttons);
        // A handler suspended in the window is one more at work, and the NMI is in it. Else the PPU's own NMI came elsewhere.
        let window = usize::from(part == Part::Window);
        // The plain run has one NMI less.
        let plain = u32::from(other == Other::Plain);
        verdict.other_time = got.nmis != (want.nmis.0 + plain, want.nmis.1 + window);
        // The one below has still to pull what is left, and to return.
        let below = if part == Part::Window { 3 + handler.left(place.pc).expect("in the window") } else { 0 };
        if verdict.pads || verdict.other_time {
            return;
        }
        verdict.unbalanced = got.sp.wrapping_add(below) != want.sp;
        for (cell, _) in got.ram.iter().zip(&want.ram[..]).enumerate().filter(|(cell, (got, want))| got != want && !free(*cell)) {
            if SOUND.contains(&cell) {
                verdict.garbled |= sound;
            } else if picture(cell) {
                verdict.picture = true;
            } else if cell != RANDOM || other != Other::Idle {
                verdict.leaks.push(cell as u16);
            }
        }
    }

    fn judge(&mut self, job: &Job) -> Verdict {
        let mut verdict = Verdict::default();
        let scene = &self.scenes[usize::from(job.scene)];
        begin(&mut self.console, scene, self.sound, job, Some(When::At(job.site.cycle)));
        if job.music == Music::BusyNmi {
            self.console.probe_mut().sound = Some(Box::new(*self.sound));
        }
        // Up to the site first, to know how many logic frames have ended by then.
        let ended = 1 + usize::from(job.site.part == Part::Head);
        let mut frame = 0;
        let mut done;
        loop {
            let before = self.console.probe().ends.iter().filter(|end| end.cycle <= job.site.cycle).count();
            (frame, done) = until(&mut self.console, scene, job, frame, before + ended);
            let after = self.console.probe().ends.iter().filter(|end| end.cycle > job.site.cycle).count();
            if done != Ok(true) || after >= ended {
                break;
            }
        }
        match done {
            Err(place) => verdict.jam = Some(place),
            Ok(false) => verdict.stuck = true,
            Ok(true) => {
                assert!(self.console.probe().served.is_some(), "the site is there: {job:?}");
                if self.console.probe().wild.is_none() {
                    let ends = std::mem::take(&mut self.console.probe_mut().ends);
                    self.compare(job, &ends, &mut verdict);
                }
            }
        }
        let wild = self.console.probe().wild.is_some();
        // Whether nobody has to have been here before.
        let wants = job.long
            || wild
            || verdict.unbalanced
            || !verdict.leaks.is_empty()
            || (usize::from(job.frame).is_multiple_of(LOGIC_EVERY) && !verdict.garbled && !verdict.picture)
            || job.site.cycle.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32 & (HARMLESS_EVERY - 1) == 0;
        if done == Ok(true) {
            self.go_on(job, frame, wants, &mut verdict);
        }
        let probe = self.console.probe_mut();
        verdict.wild = probe.wild.take();
        verdict.longest = probe.longest;
        let start = flags(scene.frames[usize::from(job.frame)].0.ram());
        let first = scene.first + u64::from(job.frame);
        let known: BTreeSet<_> =
            values(start, scene.changes.iter().filter(|change| change.frame >= first)).map(|(change, now)| (change.place, now)).collect();
        verdict.flags = values(start, probe.changes.iter()).find(|(change, now)| !known.contains(&(change.place, *now)));
        // Once the door is destroyed the stage may end. In a run with `BOSS_DEFEATED_FLAG` set or the stage over at its start there is nothing to ask.
        verdict.ends = values(start, probe.changes.iter())
            .take_while(|(change, _)| change.place != self.door)
            .find(|(_, now)| over(now))
            .filter(|_| !over(&start) && start[3] == 0);
        verdict
    }

    /// Runs on to the end, or to where all is as if nothing had been, or as in a run before. Unless `wants`, only the last is tried.
    fn go_on(&mut self, job: &Job, from: usize, wants: bool, verdict: &mut Verdict) {
        let scene = &self.scenes[usize::from(job.scene)];
        if self.later_of != (job.scene, job.frame) {
            self.later.clear();
            self.later_of = (job.scene, job.frame);
        }
        let (mut ended, mut since) = (self.console.probe().ended, from);
        let mut points = Vec::new();
        for frame in from..LONG {
            if frame - from < LOOKS && self.console.probe().wild.is_none() {
                let point = (frame, self.console.snapshot().digest_without(free), self.console.probe().nest().clone());
                if let Some((later, before)) = self.later.get(&point) {
                    let Later { jam, stuck, same, wild, changes, longest } = &**later;
                    (verdict.jam, verdict.stuck, verdict.same, verdict.long) = (*jam, *stuck, *same, true);
                    let probe = self.console.probe_mut();
                    probe.wild.clone_from(wild);
                    probe.changes.extend(&changes[*before..]);
                    probe.longest = probe.longest.max(*longest);
                    return;
                }
                points.push((point, self.console.probe().changes.len()));
            } else if !wants {
                return;
            }
            let at = usize::from(job.frame) + frame;
            if let Err(jammed) = self.console.run_frame(scene.pads(at), false) {
                verdict.jam = Some(jammed.place);
                break;
            }
            let now = self.console.probe().ended;
            if now != ended {
                (ended, since) = (now, frame);
            } else if frame - since > STUCK {
                verdict.stuck = true;
                break;
            }
            let ram = self.console.frame_ram().expect("a frame ran");
            if self.console.probe().wild.is_none()
                && ram.iter().zip(&scene.rams[at][..]).enumerate().all(|(cell, (is, was))| is == was || free(cell))
            {
                verdict.same = true;
                break;
            }
        }
        verdict.long = true;
        let probe = self.console.probe();
        let later = Rc::new(Later {
            jam: verdict.jam,
            stuck: verdict.stuck,
            same: verdict.same,
            wild: probe.wild.clone(),
            changes: probe.changes.clone(),
            longest: probe.longest,
        });
        self.later.extend(points.into_iter().map(|(point, before)| (point, (later.clone(), before))));
    }
}

/// What came of all runs of a row.
#[derive(Debug, Default)]
struct Tally {
    runs: u32,
    long: u32,
    same: u32,
    jam: u32,
    stuck: u32,
    wild: u32,
    flags: u32,
    /// In so many of them the game goes on for the rest of the run.
    survived: u32,
    /// In so many, stage 1 ended.
    ends: u32,
    /// The same as `flags`, but one more frame from the idle loop leads there too.
    chance: u32,
    leaks: u32,
    picture: u32,
    pads: u32,
    other_time: u32,
    garbled: u32,
    unbalanced: u32,
    cells: BTreeSet<u16>,
    longest: u8,
    /// The first of each kind that is bad.
    examples: BTreeMap<&'static str, String>,
}

impl Tally {
    fn add(&mut self, other: Self) {
        for (sum, more) in [
            (&mut self.runs, other.runs),
            (&mut self.long, other.long),
            (&mut self.same, other.same),
            (&mut self.jam, other.jam),
            (&mut self.stuck, other.stuck),
            (&mut self.wild, other.wild),
            (&mut self.flags, other.flags),
            (&mut self.survived, other.survived),
            (&mut self.ends, other.ends),
            (&mut self.chance, other.chance),
            (&mut self.leaks, other.leaks),
            (&mut self.picture, other.picture),
            (&mut self.pads, other.pads),
            (&mut self.other_time, other.other_time),
            (&mut self.garbled, other.garbled),
            (&mut self.unbalanced, other.unbalanced),
        ] {
            *sum += more;
        }
        self.cells.extend(other.cells);
        self.longest = self.longest.max(other.longest);
        for (what, example) in other.examples {
            self.examples.entry(what).or_insert(example);
        }
    }

    /// `chances` are the flags' values that one frame more leads to in this scene.
    fn take(&mut self, job: &Job, scene: &Scene, verdict: Verdict, chances: &BTreeSet<Change>, symbols: &Symbols) {
        let run = || format!("{} frame {} cycle {}", scene.name, scene.first + u64::from(job.frame), job.site.cycle);
        let named = |place: Place| match place.offset() {
            Some(_) => format!("{place} {}", symbols.routine(place)),
            None => place.to_string(),
        };
        let values = |(change, [a, b, c, d]): &(FlagChange, [u8; 4])| {
            let place = named(change.place);
            format!("$18={a:02X} $2C={b:02X} $30={c:02X} $3B={d:02X} in frame {} by {place}", change.frame)
        };
        let mut found = |count: &mut u32, what, text: &dyn Fn() -> String| {
            *count += 1;
            self.examples.entry(what).or_insert_with(|| format!("{}: {}", run(), text()));
        };
        if let Some(place) = verdict.jam {
            found(&mut self.jam, "jam", &|| format!("the opcode at {} stops the CPU", named(place)));
        }
        if verdict.stuck {
            found(&mut self.stuck, "stuck", &|| format!("no logic frame ends for {STUCK} frames"));
        }
        if let Some(wild) = &verdict.wild {
            let before = || wild.before.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
            found(&mut self.wild, "wild", &|| match wild.unofficial {
                Some(opcode) => format!("opcode {opcode:02X} at {}, after {}", named(wild.place), before()),
                None => format!("no instruction begins at {}, after {}", named(wild.place), before()),
            });
        }
        if let Some((change, now)) = verdict.flags {
            if chances.contains(&(change.place, now)) && verdict.wild.is_none() {
                self.chance += 1;
            } else {
                found(&mut self.flags, "flags", &|| values(&(change, now)));
                if verdict.jam.is_none() && !verdict.stuck {
                    found(&mut self.survived, "flags, and goes on", &|| values(&(change, now)));
                }
            }
        }
        if let Some(end) = &verdict.ends {
            found(&mut self.ends, "ends", &|| values(end));
        }
        if !verdict.leaks.is_empty() {
            let cells = || verdict.leaks.iter().take(12).map(|cell| format!("{cell:04X}")).collect::<Vec<_>>().join(" ");
            found(&mut self.leaks, "leak", &|| format!("{} cells differ: {}", verdict.leaks.len(), cells()));
        }
        if verdict.picture {
            found(&mut self.picture, "picture", &|| "the list for the PPU or what belongs to it differs".to_owned());
        }
        self.pads += u32::from(verdict.pads);
        self.other_time += u32::from(verdict.other_time);
        if verdict.garbled {
            found(&mut self.garbled, "garbled", &|| "the sound's cells differ".to_owned());
        }
        if verdict.unbalanced {
            found(&mut self.unbalanced, "unbalanced", &|| "the stack pointer differs".to_owned());
        }
        self.runs += 1;
        self.long += u32::from(verdict.long);
        self.same += u32::from(verdict.same);
        self.cells.extend(&verdict.leaks);
        self.longest = self.longest.max(verdict.longest);
    }

    const fn is_bad(&self) -> bool {
        self.jam + self.stuck + self.wild + self.flags + self.unbalanced > 0
    }
}

const COLUMNS: &str = "place\troutine\tat work\tcalled at\tNMI does\tsound\truns\tlong runs\tsame again\tjam\tstuck\twild\tflags\tflags, and goes on\tstage 1 ended\tflags by chance\
    \tleaks\tpicture differs\tother buttons read\tother time of the next NMI\tmusic differs\tstack pointer differs\tlongest list\tcells that leaked";

fn line((place, part, kind, music, caller): &Row, tally: &Tally, symbols: &Symbols) -> String {
    let Tally { runs, long, same, jam, stuck, wild, flags, survived, ends, chance, leaks, picture, pads, other_time, garbled, .. } = tally;
    let Tally { unbalanced, cells, longest, .. } = tally;
    let cells: Vec<_> = cells.iter().map(|cell| format!("{cell:04X}")).collect();
    format!(
        "{place}\t{}\t{part:?}\t{caller:04X}\t{kind:?}\t{music:?}\t{runs}\t{long}\t{same}\t{jam}\t{stuck}\t{wild}\t{flags}\t{survived}\t{ends}\t{chance}\t{leaks}\t{picture}\t{pads}\t{other_time}\t{garbled}\t{unbalanced}\
         \t{longest:02X}\t{}",
        symbols.routine(*place),
        cells.join(" ")
    )
}

/// The long runs of a row and those with a busy sound: a few, spread evenly over the scenes.
fn spread(scenes: &mut [Scene], each: usize) -> Vec<Job> {
    let mut all: BTreeMap<Row, Vec<Job>> = BTreeMap::new();
    for scene in scenes {
        for (row, some) in std::mem::take(&mut scene.some) {
            all.entry(row).or_default().extend(some);
        }
    }
    let mut jobs = Vec::new();
    for ((_, part, kind, ..), some) in all {
        let count = some.len().min(each);
        for at in 0..count {
            let job = some[at * some.len() / count];
            jobs.push(Job { long: true, ..job });
            // The game's work and the shell of a lag NMI's handler don't touch the sound's cells, so others can be put there.
            if kind == Kind::Tick && matches!(part, Part::Logic | Part::Lag) {
                jobs.push(Job { music: Music::BusyNmi, long: at == 0, ..job });
            }
        }
    }
    jobs
}

/// `contra forced TABLE DIR OUT`.
pub fn forced(options: &Options) -> Result<(), Failure> {
    let [table, folder, out] = options.only(&["frames", "tries", "jobs", "reach"])?;
    let (skipped, last) = options.frames.unwrap_or((0, 599));
    if skipped != 0 || last >= u64::from(u16::MAX) {
        return Err(wrong("--frames 0-N: the frames of each state that get NMIs"));
    }
    let (each, threads) = (options.tries.unwrap_or(2) as usize, options.jobs.unwrap_or(6));
    let rom = options.rom()?;
    let symbols = Symbols::read("nes-contra-us/contra.dbg")?;
    let handler = Nesting::new(rom.prg()).handler().ok_or_else(|| wrong("no such handler in this ROM"))?;
    let marks = Marks {
        handler,
        tick: symbols.find("handle_sound_slots")?,
        play: symbols.find("play_sound")?,
        silence: symbols.find("init_APU_channels")?,
        code: symbols.code.clone(),
        flags: FLAGS.map(|at| at as u16),
        list: LIST,
    };
    let door = symbols.find("level_boss_defeated")?;
    let door = Place { pc: door.pc + DOOR, ..door };
    let switches = symbols.find("load_bank_number")?.pc..symbols.find("play_sound")?.pc;

    let entries = states::entries(table)?;
    let numbered: Vec<_> = entries.iter().enumerate().collect();
    let scene = |(number, entry): &(usize, &states::Entry)| {
        let state = format!("{folder}/{}.state", entry.name);
        let state = MachineState::from_file(&read(&state)?, &rom).map_err(|why| wrong(format!("{state}: {why}")))?;
        let mut pads = pads(&format!("{folder}/{}.pads", entry.input))?;
        let pads = pads.split_off(pads.len().min(state.frame() as usize));
        Scene::new(&rom, &marks, &switches, (*number, &entry.name), &state, pads, last as usize + 1)
    };
    let mut scenes = in_parallel_on(threads, &numbered, scene).into_iter().collect::<Result<Vec<_>, _>>()?;
    let busiest = scenes.iter().enumerate().filter_map(|(at, scene)| scene.busy.map(|(due, frame)| (due, std::cmp::Reverse(at), frame))).max();
    println!("FORCED: a what-if. No console gives these NMIs.");
    let mut jobs = spread(&mut scenes, each);
    scenes.iter_mut().for_each(|scene| jobs.append(&mut scene.jobs));
    let mut sound: Sound = [0; SOUND.end - SOUND.start];
    if let Some((_, std::cmp::Reverse(at), frame)) = busiest {
        println!("busy sound: {} frame {}", scenes[at].name, scenes[at].first + frame as u64);
        sound.copy_from_slice(&scenes[at].frames[frame].0.ram()[SOUND]);
        let numbers: Vec<_> = (0..scenes.len()).collect();
        let busy = in_parallel_on(threads, &numbers, |number| scenes[*number].busy_jobs(*number, &rom, &marks, &sound));
        jobs.extend(busy.into_iter().flatten());
    } else {
        println!("busy sound: none, no tick here starts a sound");
        jobs.retain(|job| job.music == Music::AsItWas);
    }
    // What only idles tells what comes by chance. The others in the order in which runs to compare with can be used again.
    jobs.sort_by_key(|job| (job.site.part != Part::Idle, job.scene, job.frame, job.music, job.site.cycle, !job.long));
    jobs.dedup_by_key(|job| (job.scene, job.frame, job.music, job.site.cycle));

    if !options.reach.is_empty() {
        jobs.retain(|job| job.site.part == Part::Idle || options.reach.contains(&job.site.place));
    }
    println!("{} runs", jobs.len());

    let idle = jobs.partition_point(|job| job.site.part == Part::Idle);
    let none = vec![BTreeSet::new(); scenes.len()];
    let over = AtomicUsize::new(0);
    let run = |jobs: &[Job], chances: &[BTreeSet<Change>]| {
        let chunks: Vec<_> = jobs.chunks(500).collect();
        in_parallel_on(threads, &chunks, |chunk| {
            let mut runner = Runner::new(&rom, &marks, &scenes, &sound, door);
            let (mut rows, mut led): (BTreeMap<Row, Tally>, _) = (BTreeMap::new(), Vec::new());
            for job in *chunk {
                let verdict = runner.judge(job);
                led.extend(verdict.flags.filter(|_| verdict.wild.is_none()).map(|(change, now)| (job.scene, (change.place, now))));
                let (scene, chances) = (&scenes[usize::from(job.scene)], &chances[usize::from(job.scene)]);
                rows.entry(job.row()).or_default().take(job, scene, verdict, chances, &symbols);
            }
            let (all, before) = (jobs.len(), over.fetch_add(chunk.len(), Ordering::Relaxed));
            if before * 20 / all != (before + chunk.len()) * 20 / all {
                eprintln!("{} of {all} runs", before + chunk.len());
            }
            (rows, led)
        })
    };
    let mut rows: BTreeMap<Row, Tally> = BTreeMap::new();
    let mut add = |done: BTreeMap<Row, Tally>| done.into_iter().for_each(|(row, tally)| rows.entry(row).or_default().add(tally));
    let mut chances = none.clone();
    for (done, led) in run(&jobs[..idle], &none) {
        add(done);
        led.into_iter().for_each(|(scene, now)| _ = chances[usize::from(scene)].insert(now));
    }
    over.store(0, Ordering::Relaxed);
    for (done, _) in run(&jobs[idle..], &chances) {
        add(done);
    }

    fs::create_dir_all(out).map_err(|why| wrong(format!("{out}: {why}")))?;
    let mut text = format!("{COLUMNS}\n");
    let mut examples = "place\troutine\tat work\tcalled at\tNMI does\tsound\twhat\tthe first\n".to_owned();
    for (row, tally) in &rows {
        writeln!(text, "{}", line(row, tally, &symbols)).expect("a string takes it");
        let (place, part, kind, music, caller) = row;
        for (what, example) in &tally.examples {
            writeln!(examples, "{place}\t{}\t{part:?}\t{caller:04X}\t{kind:?}\t{music:?}\t{what}\t{example}", symbols.routine(*place)).expect("a string takes it");
        }
    }
    write(&format!("{out}/places.tsv"), text)?;
    write(&format!("{out}/examples.tsv"), examples)?;
    write(&format!("{out}/not-forced.tsv"), not_forced(&scenes, &rows, &symbols))?;
    summary(&scenes, &rows, &symbols);
    Ok(())
}

/// Instructions that no run reached with NMIs on, by routine.
fn not_forced(scenes: &[Scene], rows: &BTreeMap<Row, Tally>, symbols: &Symbols) -> String {
    let had: BTreeSet<_> = rows.keys().map(|(place, ..)| *place).collect();
    let ran = |place: Place| scenes.iter().fold(0, |ran, scene| ran | scene.ran[place.offset().expect("in the program")]);
    let mut routines: Vec<(&str, Place, [u32; 3])> = Vec::new();
    for place in symbols.instructions() {
        let name = symbols.routine(place);
        if routines.last().is_none_or(|(last, first, _)| *last != name || first.bank != place.bank) {
            routines.push((name, place, [0; 3]));
        }
        let counts = &mut routines.last_mut().expect("just put there").2;
        counts[if had.contains(&place) { 0 } else if ran(place) != 0 { 1 } else { 2 }] += 1;
    }
    let mut text = "first place\troutine\tforced\tran only where no NMI can come\tnever ran\n".to_owned();
    for (name, place, [forced, off, never]) in routines.into_iter().filter(|(_, _, [_, off, never])| off + never > 0) {
        writeln!(text, "{place}\t{name}\t{forced}\t{off}\t{never}").expect("a string takes it");
    }
    text
}

/// Rows of the table put together: their places and what came of all their runs.
type Group = (BTreeSet<Place>, Tally);

/// The table for reading: what was at work, and each routine with something bad.
fn summary(scenes: &[Scene], rows: &BTreeMap<Row, Tally>, symbols: &Symbols) {
    let places: BTreeSet<_> = rows.keys().map(|(place, ..)| *place).collect();
    let all = symbols.instructions().count();
    println!("{} scenes, {} of the program's {all} instructions with an NMI before them", scenes.len(), places.len());
    let mut parts: BTreeMap<(Part, Kind, Music), Group> = BTreeMap::new();
    let mut routines: BTreeMap<(Part, Kind, Music, u16, u8, &str), Group> = BTreeMap::new();
    for ((place, part, kind, music, caller), tally) in rows {
        let copy = || Tally { cells: tally.cells.clone(), examples: BTreeMap::new(), ..*tally };
        let of = parts.entry((*part, *kind, *music)).or_default();
        of.0.insert(*place);
        of.1.add(copy());
        if tally.is_bad() || !tally.cells.is_empty() {
            let of = routines.entry((*part, *kind, *music, *caller, place.bank, symbols.routine(*place))).or_default();
            of.0.insert(*place);
            of.1.add(copy());
        }
    }
    let counts = |tally: &Tally| {
        let Tally { runs, long, same, jam, stuck, wild, flags, survived, ends, chance, leaks, picture, pads, other_time, garbled, .. } = tally;
        let Tally { unbalanced, longest, .. } = tally;
        format!(
            "{runs} runs, {long} long, {same} same again; jam {jam}, stuck {stuck}, wild {wild}, flags {flags} (goes on {survived}, stage 1 ended {ends}; by chance {chance}), stack {unbalanced}, \
             leaks {leaks}, picture {picture}, not compared {pads} + {other_time}, music {garbled}; list {longest:02X}"
        )
    };
    for ((part, kind, music), (places, tally)) in &parts {
        println!("{part:?}, NMI does {kind:?}, sound {music:?}: {} places, {}", places.len(), counts(tally));
    }
    println!("\ninit_APU_channels, by the call:");
    let mut callers: BTreeMap<(u16, Music), Tally> = BTreeMap::new();
    for ((_, part, _, music, caller), tally) in rows {
        if *part == Part::Silence {
            callers.entry((*caller, *music)).or_default().add(Tally { cells: tally.cells.clone(), examples: BTreeMap::new(), ..*tally });
        }
    }
    for ((caller, music), tally) in &callers {
        println!("{caller:04X}, sound {music:?}: {}", counts(tally));
    }
    println!("\nRoutines with something other than a tick or a frame more:");
    for ((part, kind, music, caller, _, name), (places, tally)) in &routines {
        let (first, last) = (places.first().expect("one"), places.last().expect("one"));
        let cells: Vec<_> = tally.cells.iter().take(16).map(|cell| format!("{cell:04X}")).collect();
        println!(
            "{part:?}/{caller:04X}/{kind:?}/{music:?} {first}-{:04X} {name}, {} places: {}; cells {} {}",
            last.pc,
            places.len(),
            counts(tally),
            tally.cells.len(),
            cells.join(" ")
        );
    }
}
