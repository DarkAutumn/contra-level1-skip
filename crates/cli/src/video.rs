//! `video`: rebuilds the buttons of a recorded game from its picture (`docs/video-replay.md`).
//!
//! The states that agree with the picture so far go on together, frame by frame. Those that differ only in time (how many cycles each frame's work took, and so the random
//! number) are kept as one class: which buttons can lead to the next picture is found with one of them, and then tried with all.

use crate::{
    corpus::{A, B, DOWN, LEFT, RIGHT, Ram, SELECT, START, UP},
    in_parallel_on,
    options::{Failure, Options, hex, pads, pads_text, read, write, wrong},
};
use contra_core::{
    bus::State,
    hunt::{Change, Edit},
    Console, MachineState, PowerOn, Probe, Rom,
    programs::Random,
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt::Write as _,
    os::unix::fs::FileExt,
    sync::Arc,
};

const WIDTH: usize = 256;
const HEIGHT: usize = 240;
const PIXELS: usize = WIDTH * HEIGHT;

/// Draws nothing and looks up nothing for the picture, which changes neither RAM nor time.
#[derive(Clone, Copy)]
struct Blind {
    /// Mesen's rule for an NMI in a taken branch, for inputs that are to run there.
    mesen: bool,
}

impl Probe for Blind {
    const ACTIVE: bool = false;

    fn blind(&self) -> bool {
        true
    }

    fn branches_like_mesen(&self) -> bool {
        self.mesen
    }
}

/// Draws, and has the same rule.
#[derive(Clone, Copy)]
struct Seeing {
    mesen: bool,
}

impl Probe for Seeing {
    const ACTIVE: bool = false;

    fn branches_like_mesen(&self) -> bool {
        self.mesen
    }
}

/// The recording as `tools/video/luma.py` writes it.
struct Recording {
    first: usize,
    /// The frames before which the recording has lost two of the console's.
    gaps: Vec<usize>,
    colors: [u8; 64],
    pixels: Vec<u8>,
}

impl Recording {
    fn read(path: &str) -> Result<Self, Failure> {
        let bad = || wrong(format!("{path}.info: not what luma.py writes"));
        let info = String::from_utf8(read(&format!("{path}.info"))?).map_err(|_| bad())?;
        let mut numbers = info.split_whitespace().map(|word| word.parse::<usize>().ok());
        let first = numbers.next().flatten().ok_or_else(bad)?;
        let colors: Option<Vec<u8>> = numbers.by_ref().take(64).map(|n| u8::try_from(n?).ok()).collect();
        let colors = colors.and_then(|colors| colors.try_into().ok()).ok_or_else(bad)?;
        let gaps = numbers.collect::<Option<_>>().ok_or_else(bad)?;
        Ok(Self { first, gaps, colors, pixels: read(path)? })
    }

    fn picture(&self, frame: usize) -> Option<&[u8]> {
        self.pixels.chunks_exact(PIXELS).nth(frame.checked_sub(self.first)?)
    }

    /// How far a picture of ours is from this frame: the squares of what the brightness of each pixel is off by, beyond the recording's own noise.
    fn distance(&self, frame: usize, ours: &[u16; PIXELS]) -> u32 {
        let theirs = self.picture(frame).expect("within the recording");
        let rows = ours.chunks_exact(WIDTH).zip(theirs.chunks_exact(WIDTH)).skip(4);
        rows.map(|(ours, theirs)| {
            let row = ours[..250].iter().zip(&theirs[..250]);
            row.map(|(ours, theirs)| {
                let off = u32::from(self.colors[usize::from(ours & 0x3F)].abs_diff(*theirs)).saturating_sub(24);
                off * off
            })
            .sum::<u32>()
        })
        .sum::<u32>()
            / 256
    }
}

impl Recording {
    /// The same for the square of 8 by 8 pixels that is off the most.
    fn worst(&self, frame: usize, ours: &[u16; PIXELS]) -> u32 {
        let theirs = self.picture(frame).expect("within the recording");
        let mut squares = [0; 32];
        let mut worst = 0;
        for (y, (ours, theirs)) in ours.chunks_exact(WIDTH).zip(theirs.chunks_exact(WIDTH)).enumerate().skip(4) {
            for (x, (ours, theirs)) in ours[..250].iter().zip(&theirs[..250]).enumerate() {
                let off = u32::from(self.colors[usize::from(ours & 0x3F)].abs_diff(*theirs)).saturating_sub(24);
                squares[x / 8] += off * off;
            }
            if y % 8 == 7 {
                worst = squares.iter().fold(worst, |worst, square| worst.max(*square));
                squares = [0; 32];
            }
        }
        worst / 256
    }
}

/// The recording's own pixels, and how the console's become them (`tools/video/forward.py`).
struct Raw {
    /// Raw 4:2:0 pictures, 320 by 240, from the recording's first frame on.
    file: std::fs::File,
    /// For each of 288 columns of brightness and 144 of colour: the first console column that counts, and the weights.
    bright: Vec<(i32, Vec<f32>)>,
    tint: Vec<(i32, Vec<f32>)>,
    colors: [[f32; 3]; 64],
}

/// A picture of the recording: 236 rows of 288 brightnesses, 118 rows of 144 for each of the two colour planes.
struct Theirs {
    bright: Vec<f32>,
    tint: [Vec<f32>; 2],
}

/// How one picture of ours stands against another: how much worse it fits the recording, and the square of the distance between the two.
#[derive(Clone, Copy, Default)]
struct Against {
    worse: f64,
    apart: f64,
}

impl Against {
    /// If the recording showed `ours`, this would be about -1, and 1 if it showed the other one.
    fn verdict(self) -> f64 {
        if self.apart == 0. { -1. } else { self.worse / self.apart }
    }

    /// Whether the recording says that it shows the other one. The two have to be far enough apart for the noise (8 a pixel) not to matter. `firm` is 0.6 if nobody asks for more.
    fn out(self, firm: f64) -> bool {
        self.apart > 25_000. * firm && self.verdict() > firm
    }
}

impl Raw {
    fn read(video: &str, forward: &str) -> Result<Self, Failure> {
        let bad = || wrong(format!("{forward}: not what forward.py writes"));
        let text = String::from_utf8(read(forward)?).map_err(|_| bad())?;
        let (mut bright, mut tint, mut colors) = (Vec::new(), Vec::new(), Vec::new());
        for line in text.lines() {
            let (kind, rest) = line.split_once(' ').ok_or_else(bad)?;
            let numbers: Vec<f32> = rest.split(' ').map(|word| word.parse().ok()).collect::<Option<_>>().ok_or_else(bad)?;
            match kind {
                "y" => bright.push((numbers[0] as i32, numbers[1..].to_vec())),
                "c" => tint.push((numbers[0] as i32, numbers[1..].to_vec())),
                _ => colors.push(numbers.try_into().map_err(|_| bad())?),
            }
        }
        let file = std::fs::File::open(video).map_err(|why| wrong(format!("{video}: {why}")))?;
        Ok(Self { file, bright, tint, colors: colors.try_into().map_err(|_| bad())? })
    }

    fn picture(&self, frame: usize) -> Theirs {
        let mut bytes = vec![0; 115_200];
        self.file.read_exact_at(&mut bytes, frame as u64 * 115_200).expect("a frame of the recording");
        let plane = |at: usize, width: usize, rows: std::ops::Range<usize>, left: usize, count: usize, zero: f32| {
            rows.flat_map(|row| bytes[at + row * width + left..][..count].iter().map(|byte| f32::from(*byte) - zero)).collect()
        };
        Theirs {
            bright: plane(0, 320, 2..238, 16, 288, 0.),
            tint: [76_800, 96_000].map(|at| plane(at, 160, 1..119, 8, 144, 128.)),
        }
    }

    /// One row of ours in one plane as the recording would have it. `of` gives the plane's value at a console column.
    fn row(weights: &[(i32, Vec<f32>)], of: impl Fn(usize) -> f32) -> Vec<f32> {
        let line: [f32; WIDTH] = std::array::from_fn(of);
        let at = |column: i32| usize::try_from(column).ok().and_then(|column| line.get(column)).copied().unwrap_or(0.);
        weights.iter().map(|(first, weights)| (*first..).zip(weights).map(|(column, weight)| weight * at(column)).sum()).collect()
    }

    fn compare(&self, theirs: &Theirs, ours: &[u16; PIXELS], other: &[u16; PIXELS]) -> Against {
        let mut sum = Against::default();
        let mut add = |a: &[f32], b: &[f32], theirs: &[f32]| {
            // The last columns lie at the picture's edge.
            for ((a, b), v) in a.iter().zip(b).zip(theirs).take(theirs.len() - 4) {
                sum.worse += f64::from((a - v) * (a - v) - (b - v) * (b - v));
                sum.apart += f64::from((a - b) * (a - b));
            }
        };
        for half in 0..HEIGHT / 2 - 2 {
            let row = |picture: &'_ [u16; PIXELS], y: usize| -> [u16; WIDTH] { picture[(half * 2 + 4 + y) * WIDTH..][..WIDTH].try_into().expect("a row") };
            let (a, b) = ([row(ours, 0), row(ours, 1)], [row(other, 0), row(other, 1)]);
            if a == b {
                continue;
            }
            let color = |pixel: u16| &self.colors[usize::from(pixel & 0x3F)];
            for y in 0..2 {
                if a[y] != b[y] {
                    let ways = [a[y], b[y]].map(|row| Self::row(&self.bright, |x| color(row[x])[0]));
                    add(&ways[0], &ways[1], &theirs.bright[(half * 2 + y) * 288..][..288]);
                }
            }
            for plane in 1..3 {
                let ways = [&a, &b].map(|rows| Self::row(&self.tint, |x| (color(rows[0][x])[plane] + color(rows[1][x])[plane]) / 2.));
                add(&ways[0], &ways[1], &theirs.tint[plane - 1][half * 144..][..144]);
            }
        }
        sum
    }

    /// Which of these pictures the recording can show in this frame, going by the best of them, and the nearest verdicts on both sides.
    fn judge(&self, theirs: &Theirs, pictures: &[Box<[u16; PIXELS]>], mut best: usize, jobs: usize, firm: f64) -> (Vec<bool>, f64, f64) {
        loop {
            let against = in_parallel_on(jobs, pictures, |picture| self.compare(theirs, picture, &pictures[best]));
            let least = (0..pictures.len()).min_by(|a, b| against[*a].worse.total_cmp(&against[*b].worse)).expect("one at least");
            if against[least].worse < -1. {
                best = least;
                continue;
            }
            let far = |out: bool| against.iter().filter(move |against| against.out(firm) == out && against.apart > 25_000. * firm).map(|against| against.verdict());
            let (inside, outside) = (far(false).fold(-1., f64::max), far(true).fold(9., f64::min));
            return (against.iter().map(|against| !against.out(firm)).collect(), inside, outside);
        }
    }
}

/// A hash of whole bytes. Not for anyone who wants to find two inputs with the same one.
fn mix(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3).rotate_left(23)
}

fn hash<'a>(seed: u64, bytes: impl IntoIterator<Item = &'a u8>) -> u64 {
    bytes.into_iter().fold(seed ^ 0xCBF2_9CE4_8422_2325, |hash, byte| mix(hash, *byte))
}

/// Tables with a byte for each enemy: which count only if there is one ($04B8).
const ENEMY: [usize; 25] = [
    0x30A, 0x324, 0x33E, 0x358, 0x4B8, 0x4C8, 0x4D8, 0x4E8, 0x4F8, 0x508, 0x518, 0x528, 0x538, 0x548, 0x558, 0x568, 0x578, 0x588, 0x598,
    0x5A8, 0x5B8, 0x5C8, 0x5D8, 0x5E8, 0x4B8,
];

/// Everything in RAM that the game's course depends on, but for what only decides how long the work takes: the sound, the random number, scratch.
fn course(ram: &Ram) -> u64 {
    let mut state = hash(1, &ram[0x18..0x34]);
    state = hash(state, &ram[0x35..0xEC]);
    // Of the buttons before, only whether A, B, Select and Start are pressed anew counts.
    state = mix(state, ram[0xF9] & 0xF0);
    state = hash(state, [&ram[0x07E0], &ram[0x07E1], &ram[0x07E2], &ram[0x07E3], &ram[0x195], &ram[0x196]]);
    state = hash(state, ram[0x300..0x30A].iter().chain(&ram[0x31A..0x324]).chain(&ram[0x334..0x33E]).chain(&ram[0x34E..0x358]));
    for shot in 0..16 {
        let there = ram[0x388 + shot] != 0;
        state = mix(state, u8::from(there));
        if there {
            state = hash(state, (0x368..0x4B8).step_by(16).map(|table| &ram[table + shot]));
        }
    }
    for enemy in 0..16 {
        let there = ram[0x4B8 + enemy] != 0;
        state = mix(state, u8::from(there));
        if there {
            state = hash(state, ENEMY.iter().map(|table| &ram[table + enemy]));
        }
    }
    state
}

/// What the next picture is made of.
fn sight(ram: &Ram) -> u64 {
    let state = hash(2, &ram[0x200..0x300]);
    let state = hash(state, [0x1B, 0x20, 0x21, 0x23, 0x36, 0xFC, 0xFD, 0xFE, 0xFF].map(|at: usize| &ram[at]));
    let state = hash(state, &ram[0x7C0..0x7E0]);
    if ram[0x1B] != 0 { hash(state, ram.iter()) } else { hash(state, &ram[0x700..0x700 + usize::from(ram[0x21]).min(0xC0)]) }
}

struct Path {
    before: Option<Arc<Path>>,
    held: u8,
    /// Bytes of RAM that are set from outside before the frame.
    set: Vec<(u16, u8)>,
}

struct Node {
    state: Box<MachineState>,
    path: Option<Arc<Path>>,
    /// The sum of the distances so far, and a little for each change of the buttons.
    cost: u32,
    course: u64,
    held: u8,
}

/// Paths are long, and dropping one after the other would take a deep stack.
impl Drop for Path {
    fn drop(&mut self) {
        let mut before = self.before.take();
        while let Some(path) = before {
            match Arc::try_unwrap(path) {
                Ok(mut path) => before = path.before.take(),
                Err(_) => break,
            }
        }
    }
}

impl Node {
    /// The buttons of each frame, and what is set before it.
    fn inputs(&self) -> Vec<(u8, &[(u16, u8)])> {
        let (mut inputs, mut at) = (Vec::new(), &self.path);
        while let Some(path) = at {
            inputs.push((path.held, &path.set[..]));
            at = &path.before;
        }
        inputs.reverse();
        inputs
    }

    fn pads(&self) -> Vec<[u8; 2]> {
        self.inputs().into_iter().map(|(held, _)| [held, 0]).collect()
    }
}

struct Follow {
    rom: Arc<Rom>,
    recording: Recording,
    jobs: usize,
    mesen: bool,
    /// How many classes are kept, and how many of each.
    beam: usize,
    each: usize,
    /// How many times a frame may be run for the members of the classes.
    budget: usize,
    /// How much more than the best a state may cost.
    margin: u32,
}

/// The buttons of a step, and how many frames it takes until they change to that: 0 but where the recording has lost frames.
#[derive(Clone, Copy)]
struct Press {
    held: u8,
    late: usize,
}

/// A child before anyone knows its picture.
struct Child {
    parent: usize,
    press: Press,
    state: Box<MachineState>,
    course: u64,
    sight: u64,
    /// Tells apart those of a class: by where the frame ended and by the random number, not by buttons that do nothing.
    time: u64,
}

/// What a square of 8 by 8 pixels may be off by in a picture that is right. In all of game 4 it is 703 at most, and a sprite that is a pixel off makes 1,300 and more.
const OFF: u32 = 900;

/// The price of a button's change, in the unit of the distance.
const CHANGE: u32 = 3;

impl Follow {
    fn run(&self, nodes: &[Node], work: &[(usize, Vec<Press>)], frames: usize) -> Vec<Child> {
        let all = in_parallel_on(self.jobs, work, |(parent, pads)| {
            let node = &nodes[*parent];
            let mut console = Console::with_probe(self.rom.clone(), node.state.power_on(), Blind { mesen: self.mesen });
            let mut children = Vec::new();
            for press in pads {
                console.restore(&node.state);
                let held = |frame| if frame < press.late { node.held } else { press.held };
                if (0..frames).any(|frame| console.run_frame([held(frame), 0], false).is_err()) {
                    continue;
                }
                let ram = console.ram();
                children.push(Child {
                    parent: *parent,
                    press: *press,
                    course: course(ram),
                    sight: sight(ram),
                    time: hash(console.cycles() ^ node.state.power_on().first_dmc_tick << 40, [&ram[0x34], &ram[0x1A]]),
                    state: Box::new(console.snapshot()),
                });
            }
            children
        });
        all.into_iter().flatten().collect()
    }

    /// The distance of the next picture of each child from a frame of the recording, drawn once for all that look the same.
    fn look(&self, children: &[Child], frame: usize, seen: &mut HashMap<u64, u32>) {
        let mut new = HashSet::new();
        let new: Vec<_> = children.iter().filter(|child| !seen.contains_key(&child.sight) && new.insert(child.sight)).collect();
        let found = in_parallel_on(self.jobs, &new, |child| {
            let mut console = Console::with_probe(self.rom.clone(), child.state.power_on(), Seeing { mesen: self.mesen });
            console.restore(&child.state);
            match console.run_frame([child.press.held, 0], true) {
                Ok(()) => {
                    let pixels = console.pixels().expect("drawn");
                    // One small thing in the wrong place is far from the recording, though it says little beside the noise of a whole picture.
                    self.recording.distance(frame, pixels) + 4 * self.recording.worst(frame, pixels).saturating_sub(OFF)
                }
                Err(_) => u32::MAX / 4,
            }
        });
        seen.extend(new.iter().map(|child| child.sight).zip(found));
    }

    /// From the nodes whose next picture is `frame` - 1 to those whose next is `frame`.
    fn step(&self, nodes: &[Node], frame: usize, frames: usize, random: &mut Random) -> (Vec<Node>, u32) {
        let choices = |node: &Node| -> Vec<Press> {
            let held = match (node.state.ram()[0x18], node.state.ram()[0x2C]) {
                (0..3, _) => vec![0, START],
                (5, 4) => {
                    let ways = [0, RIGHT, LEFT, UP, DOWN, RIGHT | UP, RIGHT | DOWN, LEFT | UP, LEFT | DOWN];
                    ways.iter().flat_map(|way| [0, A, B, A | B].map(|more| way | more)).collect()
                }
                // CONTINUE or END.
                (5, 6) => vec![0, SELECT, START],
                _ => vec![0],
            };
            held.iter().flat_map(|held| (0..frames).map(|late| Press { held: *held, late })).collect()
        };
        let mut classes: Vec<Vec<usize>> = Vec::new();
        let mut place = HashMap::new();
        for (at, node) in nodes.iter().enumerate() {
            let class = *place.entry(node.course).or_insert_with(|| {
                classes.push(Vec::new());
                classes.len() - 1
            });
            classes[class].push(at);
        }
        let mut seen = HashMap::new();
        let first: Vec<_> = classes.iter().map(|class| (class[0], choices(&nodes[class[0]]))).collect();
        let mut children = self.run(nodes, &first, frames);
        self.look(&children, frame, &mut seen);
        let cost = |child: &Child, seen: &HashMap<u64, u32>| {
            let parent = &nodes[child.parent];
            parent.cost + seen[&child.sight] + CHANGE * (parent.held ^ child.press.held).count_ones()
        };
        let best = children.iter().map(|child| cost(child, &seen)).min().unwrap_or(0);
        // Which buttons are worth trying with the others of the class. What a button does may take another course with them, so there is room.
        let margin = self.margin;
        let mut good: HashMap<usize, Vec<Press>> = HashMap::new();
        for child in &children {
            if cost(child, &seen) <= best + margin {
                good.entry(child.parent).or_default().push(child.press);
            }
        }
        let mut work = Vec::new();
        for class in &classes {
            let Some(pads) = good.get(&class[0]) else { continue };
            work.extend(class[1..].iter().map(|at| (*at, pads.clone())));
        }
        let total: usize = work.iter().map(|(_, pads)| pads.len()).sum();
        if total > self.budget {
            for (at, pads) in &mut work {
                // The buttons that stay as they are, and some others.
                let keep = nodes[*at].held;
                pads.retain(|press| press.held == keep || random.below(total as u64) < self.budget as u64);
            }
        }
        let more = self.run(nodes, &work, frames);
        self.look(&more, frame, &mut seen);
        children.extend(more);
        let least = children.iter().map(|child| seen[&child.sight]).min().unwrap_or(0);
        let mut ranked: Vec<_> = children.into_iter().map(|child| (cost(&child, &seen), random.word(), child)).collect();
        ranked.sort_by_key(|(cost, chance, _)| (*cost, *chance));
        let best = ranked.first().map_or(0, |(cost, ..)| *cost);
        let mut kept: HashMap<u64, usize> = HashMap::new();
        let mut times = HashSet::new();
        let mut next = Vec::new();
        for (cost, _, child) in ranked {
            if cost > best + margin {
                break;
            }
            let known = kept.len();
            let class = kept.entry(child.course).or_insert(0);
            if (*class == 0 && known >= self.beam) || *class >= self.each || !times.insert((child.course, child.time)) {
                if *class == 0 {
                    kept.remove(&child.course);
                }
                continue;
            }
            *class += 1;
            let mut path = nodes[child.parent].path.clone();
            for frame in 0..frames {
                let held = if frame < child.press.late { nodes[child.parent].held } else { child.press.held };
                path = Some(Arc::new(Path { before: path, held, set: Vec::new() }));
            }
            next.push(Node { state: child.state, path, cost, course: child.course, held: child.press.held });
        }
        (next, least)
    }
}

/// Runs a frame with a random number and buttons of ours: puts both into RAM once the NMI's handler has read the pads and before it does anything with them. So neither time nor a sample's
/// DMA, which can make the game take the buttons of the frame before, has a say in them. Sees whether the frame's work read the random number, and how long the work took.
struct Loose<'a> {
    /// For each byte of the program, whether an instruction that names $34 may begin there, but for the idle loop's.
    sites: &'a [bool],
    value: u8,
    held: u8,
    /// The buttons before.
    old: u8,
    /// What pad 2 holds, for tests: with one player its buttons are taken for the first one's, and nobody may look at them again.
    second: u8,
    /// Whether that is still to be done.
    due: bool,
    read: bool,
    begun: u64,
    /// The cycles from the NMI until the flag says that the work is over, 0 if it isn't.
    work: u64,
}

/// `exe_game_routine` in bank 7, which the handler calls once in each frame, right after it has read the pads.
const PADS_READ: u16 = 0xC23B;

impl Loose<'_> {
    const fn set(&mut self, value: u8, held: u8) {
        (self.value, self.held) = (value, held);
    }
}

impl Probe for Loose<'_> {
    fn blind(&self) -> bool {
        true
    }

    fn frame(&mut self, state: &mut State) {
        self.old = state.wram[0xF9];
        self.due = true;
        // The NMI can have come with the end of the frame before.
        self.begun = state.cpu.cycle;
        self.read = false;
        self.work = 0;
    }

    fn forces_nmi(&mut self, state: &mut State) -> bool {
        if state.cpu.pc == PADS_READ && self.due {
            self.due = false;
            // The game has the buttons in the order in which it reads them.
            let held = self.held.reverse_bits();
            state.wram[0x34] = self.value;
            state.wram[0xF1] = held;
            state.wram[0xF5] = held & !self.old;
            state.wram[0xF9] = held;
            for at in [0xF2, 0xF6, 0xFA] {
                state.wram[at] = self.second;
            }
        }
        false
    }

    fn instruction(&mut self, state: &State) {
        let pc = usize::from(state.cpu.pc);
        let bank = if pc < 0xC000 { usize::from(state.bank) & 7 } else { 7 };
        self.read |= pc < 0x8000 || self.sites[bank << 14 | pc & 0x3FFF];
    }

    fn interrupt(&mut self, state: &State) {
        self.begun = state.cpu.cycle;
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        if addr == 0x1B && value == 0 && state.wram[0x1B] != 0 {
            self.work = state.cpu.cycle - self.begun;
        }
    }
}

/// Where an instruction may begin that names $34, alone or as half of a pointer: all bytes that could be its opcode, those in tables too.
fn sites(rom: &Rom) -> Vec<bool> {
    let prg = &rom.prg()[..];
    let mut sites: Vec<_> = prg
        .windows(3)
        .map(|code| {
            let zero_page = matches!(code[0] & 0x1F, 0x04..=0x07) || matches!(code[0] & 0x1F, 0x01 | 0x11);
            // A pointer at $33 has its upper half there.
            code[1] == 0x33 && matches!(code[0] & 0x1F, 0x01 | 0x11) || code[1] == 0x34 && zero_page || code[1..] == [0x34, 0x00] && matches!(code[0] & 0x1F, 0x0C..=0x0F)
        })
        .collect();
    sites.resize(prg.len(), false);
    // LDA $1A; ADC $34; STA $34; JMP
    let idle = prg.windows(7).position(|code| code == [0xA5, 0x1A, 0x65, 0x34, 0x85, 0x34, 0x4C]).expect("the idle loop");
    sites[idle + 2] = false;
    sites[idle + 4] = false;
    sites
}

/// Everything in RAM that later frames can depend on, but for the random number. `docs/video-replay.md` says why the rest doesn't count.
fn whole(ram: &Ram) -> [u8; 0x800] {
    let mut ram = *ram;
    // The work of a frame isn't over, so nothing is dead.
    if ram[0x1B] != 0 {
        return ram;
    }
    // $06 is no mere scratch: `create_default_soldiers` counts it up without having set it, and gives the soldiers their behaviour by it.
    ram[..0x06].fill(0);
    ram[0x07..0x18].fill(0);
    ram[0x34] = 0;
    // The upper three bits of the frame counter only stir the random number.
    ram[0x1A] &= 0x1F;
    ram[0xF1..0xF9].fill(0);
    // A new press of A, B or Start is all that the game wants to know of the buttons before.
    ram[0xF9] &= 0xD0;
    ram[0xFA] = 0;
    ram[0x197..0x200].fill(0);
    // A sprite that isn't used only gets a line below the picture. Its other three bytes are left over, and nobody but the DMA looks at them.
    for sprite in (0x200..0x300).step_by(4).filter(|sprite| ram[*sprite] == UNUSED).collect::<Vec<_>>() {
        ram[sprite + 1..sprite + 4].fill(0);
    }
    ram
}

/// What two states have to share to be taken for one: [`whole`], and all that pictures are made of.
fn key(state: &MachineState) -> u64 {
    hash(hash(0, &whole(state.ram())), state.picture_memory())
}

/// The line that the game gives to sprites it doesn't use.
const UNUSED: u8 = 0xF4;

/// Says which of the bytes that [`whole`] leaves out makes a difference to the next frame, and ends the program: the merging is wrong.
fn blame(console: &mut Console<Loose<'_>>, node: &Wide, held: u8, value: Option<u8>, key: &[u8; 0x800]) -> ! {
    for addr in (0..0x200).filter(|addr| *addr != 0x34) {
        for change in [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0xFF] {
            if addr == 0xF9 && change & 0xD0 != 0 || addr >= 0x1F0 {
                continue;
            }
            console.restore(&node.state);
            console.probe_mut().set(value.unwrap_or(0), held);
            let old = console.ram()[usize::from(addr)];
            let mut other = *console.ram();
            other[usize::from(addr)] ^= change;
            if whole(&other) != whole(node.state.ram()) {
                continue;
            }
            console.poke(addr, old ^ change);
            console.run_frame([held, 0], false).expect("Contra doesn't stop");
            let now = whole(console.ram());
            let differ: Vec<_> = (0..0x800).filter(|at| now[*at] != key[*at]).map(|at| format!("{at:03X}")).collect();
            if !differ.is_empty() {
                println!("${addr:03X} with {change:02X} flipped (it is {old:02X}), buttons {held:02X}, changes {}", differ.join(" "));
            }
        }
    }
    for high in 0..8 {
        console.restore(&node.state);
        console.probe_mut().set(value.unwrap_or(0), held);
        let frame = console.ram()[0x1A];
        console.poke(0x1A, frame & 0x1F | high << 5);
        console.run_frame([held, 0], false).expect("Contra doesn't stop");
        if whole(console.ram()) != *key {
            println!("the frame counter's upper bits as {high} make a difference");
        }
    }
    for value in 0..=255 {
        console.restore(&node.state);
        console.probe_mut().set(value, held);
        console.run_frame([held, 0], false).expect("Contra doesn't stop");
        if whole(console.ram()) != *key && !console.probe().read {
            println!("the random number {value:02X} makes a difference though nothing has read it");
        }
    }
    panic!("a byte that shouldn't matter does");
}

/// Makes up what [`whole`] leaves out, but for the random number, and for the end of the stack, where the NMI may have begun to push.
fn disturb(console: &mut Console<Loose<'_>>, random: &mut Random) {
    let (old, frame) = (console.ram()[0xF9], console.ram()[0x1A]);
    console.poke(0x1A, frame & 0x1F | random.word() as u8 & 0xE0);
    for addr in (0x00..0x06).chain(0x07..0x18).chain([0x34]).chain(0xF1..0xF9).chain([0xFA]).chain(0x197..0x1F0) {
        console.poke(addr, random.word() as u8);
    }
    for sprite in (0x200..0x300u16).step_by(4) {
        if console.ram()[usize::from(sprite)] == UNUSED {
            (1..4).for_each(|byte| console.poke(sprite + byte, random.word() as u8));
        }
    }
    console.poke(0xF9, old & 0xD0 | random.word() as u8 & 0x2F);
}

struct Wide {
    state: Box<MachineState>,
    path: Option<Arc<Path>>,
}

/// Whether the game runs a level, with all that it did in the last frame behind it.
fn plays(ram: &Ram) -> bool {
    [ram[0x18], ram[0x1B], ram[0x2C]] == [5, 0, 4]
}

/// `contra video all LUMA VIDEO FORWARD NODES OUT --frames A-B`: every course that the game can take without the recording showing something else, whatever the random number is in each frame and
/// whatever the buttons are, opposite directions too. A course is out as soon as
/// another one fits a picture better by far, or if even the best of all is off by more than `--limit` in one square. To wait for a second picture that speaks against it can't be afforded: the game moves
/// much in every other picture only, so the wrong ones are all right again in the next one, and after 40 pictures of play there were 17,668 courses in place of 87. Fails if none is left.
fn all(options: &Options) -> Result<(), Failure> {
    let [_, luma, video, forward, start, out] = options.allow(&["frames", "beam", "jobs", "limit", "after", "firm", "still", "every"])?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames is missing"))?;
    let rom = options.rom()?;
    let jobs = options.jobs.unwrap_or(6);
    let limit = options.limit.unwrap_or(900);
    let firm = f64::from(options.firm.unwrap_or(60)) / 100.;
    let most = options.beam.unwrap_or(20_000);
    let recording = Recording::read(luma)?;
    let sites = sites(&rom);
    let raw = Raw::read(video, forward)?;
    // A run that is known to agree: it has to stay among the courses.
    let witness = options.after.as_deref().map(pads).transpose()?;
    let mut run = Console::with_probe(rom.clone(), options.power_on()?, Blind { mesen: false });
    let mut nodes: Vec<Wide> = Vec::new();
    let mut known = HashSet::new();
    let starts = if start.ends_with(".states") {
        states_from(&rom, start)?.into_iter().map(|state| Wide { state, path: None }).collect()
    } else {
        let nodes = nodes_from(options, &rom, start, jobs)?;
        nodes.iter().map(|node| Wide { state: node.state.clone(), path: node.path.clone() }).collect::<Vec<_>>()
    };
    for node in starts {
        if known.insert(key(&node.state)) {
            nodes.push(node);
        }
    }
    println!("{} courses at the start", nodes.len());
    // A new press of Start is looked at before all else, and pauses, so the directions beside it say nothing. Select isn't asked for in play, so once is enough.
    let every: Vec<u8> = (0..=255).filter(|held| held & 0x0C == 0).collect();
    let choices: Vec<u8> = every.iter().copied().chain([START, START | A, START | B, START | A | B, 0x04]).collect();
    // In a pause the next press ends it, and that frame already runs with the directions.
    let paused: Vec<u8> = every.iter().flat_map(|held| [*held, held | START]).collect();
    let (mut tests, mut compared) = (0u64, 0);
    let (mut longest, mut longest_played, mut dropped, mut differ) = (0, (0, 0), 0, vec![false; 0x800]);
    let mut end = None;
    'frames: for frame in first as usize + 1..=last as usize {
        if options.still == Some(frame) {
            println!("{frame} is taken for {} once more", frame - 1);
            continue;
        }
        let steps = if recording.gaps.contains(&frame) { 3 } else { 1 };
        for step in 1..=steps {
            let runs = in_parallel_on(jobs, &nodes, |node| {
                let probe = Loose { sites: &sites, value: 0, held: 0, old: 0, second: 0, due: false, read: false, begun: 0, work: 0 };
                let mut console = Console::with_probe(rom.clone(), node.state.power_on(), probe);
                let (mut children, mut found, mut work, mut read) = (Vec::new(), HashSet::new(), (0, u64::MAX), false);
                let mut random = Random::new(hash(frame as u64, node.state.ram()));
                let mut tested = 0;
                let playing = plays(node.state.ram());
                let choices = match (playing, node.state.ram()[0x25]) {
                    (true, 0) => &choices[..],
                    (true, _) => &paused[..],
                    // Before play the game reads the pads, but only what is held when it begins counts.
                    _ if node.state.ram()[0x18] == 5 => &[0, A, B, A | B],
                    _ if node.state.ram()[0x18] < 3 => &[0, START],
                    _ => &[0],
                };
                for held in choices {
                    // Now and then the same once more with all that merging leaves out made up. That may change nothing.
                    let test = node.state.ram()[0x1B] == 0 && random.below(16) == 0;
                    for value in 0..=255 {
                        console.restore(&node.state);
                        console.probe_mut().set(value, *held);
                        console.run_frame([*held, 0], false).expect("Contra doesn't stop");
                        assert!(!playing || !console.probe().due, "the game takes the buttons once in each frame");
                        // Not if the work goes on into the next frame, as when a level is loaded: then all of RAM still counts.
                        if test && value & 0x1F == 0 && console.ram()[0x1B] == 0 {
                            let (key, read) = (whole(console.ram()), console.probe().read);
                            console.restore(&node.state);
                            console.probe_mut().set(if read { value } else { random.word() as u8 }, *held | if playing { random.word() as u8 & 0x04 } else { 0 });
                            console.probe_mut().second = if playing { random.word() as u8 } else { 0 };
                            disturb(&mut console, &mut random);
                            console.run_frame([*held, 0], false).expect("Contra doesn't stop");
                            console.probe_mut().second = 0;
                            let now = whole(console.ram());
                            if now != key {
                                let differ: Vec<_> = (0..0x800).filter(|at| now[*at] != key[*at]).map(|at| format!("{at:03X}")).collect();
                                println!("frame {frame}, buttons {held:02X}, $1A {:02X}: it changes {}", node.state.ram()[0x1A], differ.join(" "));
                                blame(&mut console, node, *held, read.then_some(value), &key);
                            }
                            tested += 1;
                        }
                        work = (work.0.max(console.probe().work), work.1.min(console.probe().work));
                        if playing {
                            // Out of a pause, whoever holds Start on can do nothing that those can't who have let go: only a new press counts.
                            let ram = console.ram();
                            let old = ram[0xF9] & if ram[0x25] == 0 { 0xC0 } else { 0xD0 };
                            console.poke(0xF9, old);
                        }
                        let state = console.snapshot();
                        let key = key(&state);
                        if found.insert(key) {
                            children.push((key, hash(sight(state.ram()), state.picture_memory()), *held, Box::new(state)));
                        }
                        read |= console.probe().read;
                        if !console.probe().read {
                            break;
                        }
                    }
                }
                (children, work, read, tested)
            });
            tests += runs.iter().map(|(.., tested)| tested).sum::<u64>();
            let work = runs.iter().fold((0, u64::MAX), |all, (_, work, ..)| (all.0.max(work.0), all.1.min(work.1)));
            let read = runs.iter().filter(|(_, _, read, _)| *read).count();
            longest = longest.max(work.0);
            for ((_, work, ..), _) in runs.iter().zip(&nodes).filter(|(_, node)| plays(node.state.ram())) {
                longest_played = longest_played.max((work.0, frame));
            }
            let mut merged: HashMap<u64, usize> = HashMap::new();
            let mut children = Vec::new();
            // Some of those that were taken for one, and some whose pictures are taken for the same: their next pictures have to be the same.
            let mut random = Random::new(frame as u64);
            let mut pairs: Vec<(usize, Box<MachineState>)> = Vec::new();
            for (at, (found, ..)) in runs.into_iter().enumerate() {
                for (key, sight, held, state) in found {
                    if let Some(other) = merged.get(&key) {
                        let (_, _, _, other): &(usize, u64, u8, Box<MachineState>) = &children[*other];
                        for (byte, (a, b)) in other.ram().iter().zip(state.ram()).enumerate() {
                            differ[byte] |= a != b;
                        }
                        if random.below(8) == 0 {
                            pairs.push((merged[&key], state));
                        }
                    } else {
                        merged.insert(key, children.len());
                        children.push((at, sight, held, state));
                    }
                }
            }
            let tried = children.len();
            if step == steps {
                let mut looks = HashMap::new();
                for (at, (_, sight, _, state)) in children.iter().enumerate() {
                    let first = *looks.entry(*sight).or_insert(at);
                    if first != at && random.below(8) == 0 {
                        pairs.push((first, state.clone()));
                    }
                }
                let looks: Vec<_> = looks.into_iter().collect();
                // The buttons say nothing about the picture of the frame in which they are pressed.
                let next = |state: &MachineState| {
                    let mut console = Console::power_on(rom.clone(), state.power_on());
                    console.restore(state);
                    console.run_frame([0; 2], true).expect("Contra doesn't stop");
                    Box::new(*console.pixels().expect("drawn"))
                };
                let same = in_parallel_on(jobs, &pairs, |(first, state)| next(&children[*first].3) == next(state));
                assert!(same.iter().all(|same| *same), "frame {frame}: two courses that were taken for one look different");
                compared += same.len();
                let drawn = in_parallel_on(jobs, &looks, |(_, at)| {
                    let pixels = next(&children[*at].3);
                    let (worst, distance) = (recording.worst(frame, &pixels), recording.distance(frame, &pixels));
                    (pixels, worst, distance)
                });
                let least = drawn.iter().map(|(_, worst, _)| *worst).min().unwrap_or(0);
                let best = (0..drawn.len()).min_by_key(|at| drawn[*at].2).expect("one at least");
                let pictures: Vec<_> = drawn.into_iter().map(|(picture, ..)| picture).collect();
                let (fits, inside, outside) = raw.judge(&raw.picture(frame), &pictures, best, jobs, firm);
                // The judge only knows which is best. If that is far off, no course has this picture.
                let good: HashSet<u64> = (0..looks.len()).filter(|at| least <= limit && fits[*at]).map(|at| looks[at].0).collect();
                let views = looks.len();
                children.retain(|(_, sight, ..)| good.contains(sight));
                print!("{frame} off {least}, {} of {} pictures, {inside:.2} in, {outside:.2} out; ", good.len(), views);
                if children.is_empty() {
                    write(&format!("{out}-{}.states", frame - 1), states_file(&rom, &nodes))?;
                    println!("{tried} tried, 0 courses");
                    end = Some(frame);
                    break 'frames;
                }
            }
            if frame % 100 == 0 && step == steps {
                println!("{tests} runs with made-up values went the same way so far, {compared} pairs had the same picture");
            }
            if children.len() > most {
                dropped += children.len() - most;
                children.truncate(most);
            }
            nodes = children
                .into_iter()
                .map(|(at, _, held, state)| Wide { state, path: Some(Arc::new(Path { before: nodes[at].path.clone(), held, set: Vec::new() })) })
                .collect();
            if let Some(witness) = &witness {
                while run.frame() < nodes[0].state.frame() {
                    let held = witness.get(run.frame() as usize).copied().unwrap_or_default();
                    run.run_frame(held, false).expect("Contra doesn't stop");
                }
                let mut key = whole(run.ram());
                if !nodes.iter().any(|node| whole(node.state.ram()) == key) {
                    key[0x1A] = 0;
                    let other = whole(nodes[0].state.ram());
                    let differ: Vec<_> = (0..0x800).filter(|at| key[*at] != other[*at]).map(|at| format!("{at:03X}")).collect();
                    print!("THE WITNESS IS OUT, it differs from the first in {}; ", differ.join(" "));
                }
            }
            let ram = nodes[0].state.ram();
            println!(
                "{}: {tried} tried, {} courses, {read} read $34, work {} to {}, scroll {:02X}{:02X}, at {:02X} {:02X}, {} pause, $3B set in {}, dropped {dropped}",
                nodes[0].state.frame(),
                nodes.len(),
                work.1,
                work.0,
                ram[0x64],
                ram[0x65],
                ram[0x334],
                ram[0x31A],
                nodes.iter().filter(|node| node.state.ram()[0x25] != 0).count(),
                nodes.iter().filter(|node| node.state.ram()[0x3B] != 0).count(),
            );
        }
        if frame % options.every.unwrap_or(100) == 0 || frame == last as usize {
            write(&format!("{out}-{frame}.states"), states_file(&rom, &nodes))?;
        }
    }
    let differ: Vec<_> = (0..0x800).filter(|byte| differ[*byte]).map(|byte| format!("{byte:03X}")).collect();
    let ways = |byte: usize| nodes.iter().map(|node| whole(node.state.ram())[byte]).collect::<BTreeSet<_>>();
    for (byte, ways) in (0..0x800).map(|byte| (byte, ways(byte))).filter(|(_, ways)| ways.len() > 1) {
        println!("${byte:03X} is one of {ways:02X?}");
    }
    println!("{tests} runs with made-up values in the bytes that merging leaves out went the same way");
    println!("{compared} pairs of courses that were taken for one, or whose pictures were, had the same picture");
    println!("the longest work: {longest} cycles, in play {} in {}; {dropped} dropped; bytes that differed among those taken for one: {}", longest_played.0, longest_played.1, differ.join(" "));
    match end {
        Some(frame) => Err(Failure::Differs(format!("frame {frame}: no course is left"))),
        None => Ok(()),
    }
}

/// The states one after the other, each behind the length of its file.
fn states_file(rom: &Rom, nodes: &[Wide]) -> Vec<u8> {
    let mut file = Vec::new();
    for node in nodes {
        let state = node.state.to_file(rom);
        file.extend((state.len() as u32).to_le_bytes());
        file.extend(state);
    }
    file
}

fn states_from(rom: &Rom, path: &str) -> Result<Vec<Box<MachineState>>, Failure> {
    let file = read(path)?;
    let mut rest = &file[..];
    let mut states = Vec::new();
    while let Some((length, more)) = rest.split_first_chunk() {
        let (state, more) = more.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(|| wrong(format!("{path}: cut short")))?;
        states.push(Box::new(MachineState::from_file(state, rom).map_err(|why| wrong(format!("{path}: {why}")))?));
        rest = more;
    }
    Ok(states)
}

/// The options that make such a CPU, as the first line of a NODES file: `cpu --early-chip --mesen-branches`, or `cpu` alone for the usual one.
fn kind_of_cpu(on: &PowerOn, mesen: bool) -> String {
    let switches = [(!on.late_chip, " --early-chip"), (on.slow_load, " --slow-load"), (on.keeps_late_byte, " --keep-late-byte"), (mesen, " --mesen-branches")];
    switches.iter().filter(|(given, _)| *given).fold("cpu".to_owned(), |line, (_, name)| line + name)
}

/// The nodes as text: how the console was switched on, the cost, and the buttons, `BUTTONS*FRAMES`. `ADDR=VALUE` between them is a byte of RAM set from outside before the next frame.
///
/// The first line has the options that say which CPU it is and which rule for branches it has.
fn nodes_text(nodes: &[Node], mesen: bool) -> String {
    let mut text = kind_of_cpu(&nodes[0].state.power_on(), mesen);
    text.push('\n');
    for node in nodes {
        let on = node.state.power_on();
        _ = write!(text, "{} {} {} {} ", on.ppu_lead, u8::from(on.first_get), on.first_dmc_tick, node.cost);
        for run in node.inputs().chunk_by(|a, b| a.0 == b.0 && b.1.is_empty()) {
            for (addr, value) in run[0].1 {
                _ = write!(text, "{addr:04X}={value:02X} ");
            }
            _ = write!(text, "{:02X}*{} ", run[0].0, run.len());
        }
        text.push('\n');
    }
    text
}

/// Each line says how its console is switched on, and the first one which CPU it has: that has to be the CPU of the options. A file without such a line is for the usual CPU.
fn nodes_from(options: &Options, rom: &Arc<Rom>, path: &str, jobs: usize) -> Result<Vec<Node>, Failure> {
    let bad = |line: usize| wrong(format!("{path}, line {}: not what follow writes", line + 1));
    let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
    let (usual, mesen) = (options.power_on()?, options.has("mesen-branches"));
    // The input of `--after` has its own start.
    if !options.has("after") && ["dot-offset", "get-first", "ppu-lead", "first-tick"].iter().any(|name| options.has(name)) {
        return Err(wrong(format!("{path}: each line says itself how the console starts")));
    }
    let (theirs, ours) = (text.lines().next().filter(|line| line.starts_with("cpu")).unwrap_or("cpu"), kind_of_cpu(&usual, mesen));
    if theirs != ours {
        return Err(wrong(format!("{path} was made with `{theirs}`, and the options say `{ours}`")));
    }
    let lines: Vec<(usize, Vec<&str>)> = text.lines().map(|line| line.split_whitespace().collect()).enumerate().filter(|(at, _)| *at > 0 || !text.starts_with("cpu")).collect();
    let console = |at: usize, words: &[&str]| {
        let number = |word: usize| words.get(word).and_then(|word| word.parse::<u64>().ok()).ok_or_else(|| bad(at));
        let on = PowerOn { ppu_lead: number(0)? as u16, first_get: number(1)? != 0, first_dmc_tick: number(2)?, ..usual };
        on.validate().map_err(wrong)?;
        Ok((Console::with_probe(rom.clone(), on, Blind { mesen }), number(3)? as u32))
    };
    let play = |at: usize, words: &[&str], console: &mut Console<Blind>, path: &mut Option<Arc<Path>>| {
        let (mut last, mut set) = (path.as_ref().map_or(0, |path| path.held), Vec::new());
        for run in words {
            if let Some((addr, value)) = run.split_once('=') {
                let addr = hex(addr).filter(|addr| *addr < 0x800).ok_or_else(|| bad(at))?;
                let value = u8::from_str_radix(value, 16).map_err(|_| bad(at))?;
                console.poke(addr, value);
                set.push((addr, value));
                continue;
            }
            let (held, times) = run.split_once('*').ok_or_else(|| bad(at))?;
            last = u8::from_str_radix(held, 16).map_err(|_| bad(at))?;
            for _ in 0..times.parse::<u64>().map_err(|_| bad(at))? {
                let frame = console.frame();
                console.run_frame([last, 0], false).map_err(|jammed| Failure::Jam(frame, jammed))?;
                *path = Some(Arc::new(Path { before: path.take(), held: last, set: std::mem::take(&mut set) }));
            }
        }
        if set.is_empty() { Ok(last) } else { Err(bad(at)) }
    };
    // Late in a recording the nodes have almost all of their frames in common, and these are run once. The last run of buttons is left to each node.
    let Some((top, first)) = lines.first() else { return Err(wrong(format!("{path}: empty"))) };
    let common = lines.iter().map(|(_, words)| words.iter().zip(first).skip(4).take_while(|(a, b)| a == b && !a.contains('=')).count()).min().unwrap_or(0);
    let common = if lines.iter().all(|(_, words)| words.get(..3) == first.get(..3)) { common.min(first.len().saturating_sub(5)) } else { 0 };
    let (mut shared, _) = console(*top, first)?;
    let mut trunk = None;
    play(*top, &first[4..4 + common], &mut shared, &mut trunk)?;
    let shared = shared.snapshot();
    let nodes = in_parallel_on(jobs, &lines, |(at, words)| {
        let (mut console, cost) = console(*at, words)?;
        if common > 0 {
            console.restore(&shared);
        }
        let mut path = trunk.clone();
        let last = play(*at, &words[4 + common..], &mut console, &mut path)?;
        let state = Box::new(console.snapshot());
        Ok(Node { course: course(state.ram()), state, path, cost, held: last })
    });
    nodes.into_iter().collect()
}

/// `contra video follow LUMA NODES OUT --frames A-B`: goes on from the states of NODES, whose next picture is the recording's frame A.
fn follow(options: &Options) -> Result<(), Failure> {
    let [_, luma, start, out] = options.allow(&["frames", "beam", "tries", "jobs", "seed", "each", "margin", "mesen-branches"])?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames is missing"))?;
    let rom = options.rom()?;
    let jobs = options.jobs.unwrap_or(6);
    let search = Follow {
        rom: rom.clone(),
        recording: Recording::read(luma)?,
        jobs,
        mesen: options.has("mesen-branches"),
        margin: options.margin.unwrap_or(6000),
        beam: options.beam.unwrap_or(200),
        each: options.each.unwrap_or(40),
        budget: options.tries.unwrap_or(6000) as usize,
    };
    if search.recording.picture(last as usize).is_none() || (first as usize) < search.recording.first {
        return Err(wrong(format!("{luma} doesn't have all these frames")));
    }
    let mut nodes = nodes_from(options, &rom, start, jobs)?;
    let mut random = Random::new(options.seed.unwrap_or(1));
    for frame in first as usize + 1..=last as usize {
        let frames = if search.recording.gaps.contains(&frame) { 3 } else { 1 };
        let (next, least) = search.step(&nodes, frame, frames, &mut random);
        if next.is_empty() {
            return Err(Failure::Differs(format!("frame {frame}: nobody is left")));
        }
        nodes = next;
        let classes: HashSet<_> = nodes.iter().map(|node| node.course).collect();
        let ram = nodes[0].state.ram();
        println!(
            "{frame} {}: {least}, sum {}, {} states in {} classes, best {:02X}, $1A {:02X}, $34 {:02X}, scroll {:02X}{:02X}, at {:02X} {:02X}, soldiers {:02X}/{:02X}",
            nodes[0].state.frame(),
            nodes[0].cost,
            nodes.len(),
            classes.len(),
            nodes[0].held,
            ram[0x1A],
            ram[0x34],
            ram[0x64],
            ram[0x65],
            ram[0x334],
            ram[0x31A],
            ram[0x7A],
            ram[0x196],
        );
        if frame % 100 == 0 || frame == last as usize {
            write(&format!("{out}-{frame}.nodes"), nodes_text(&nodes, search.mesen))?;
            write(&format!("{out}.pads"), pads_text(&nodes[0].pads()))?;
        }
    }
    Ok(())
}

/// `contra video inside STATES NODES`: whether the runs of NODES, which `follow` found on their own consoles, end in courses that are among STATES, which `all` found at the same frame.
fn inside(options: &Options) -> Result<(), Failure> {
    let [_, states, nodes] = options.allow(&["jobs", "mesen-branches"])?;
    let rom = options.rom()?;
    let states = states_from(&rom, states)?;
    let known: HashSet<_> = states.iter().map(|state| whole(state.ram())).collect();
    let nodes = nodes_from(options, &rom, nodes, options.jobs.unwrap_or(6))?;
    let out: Vec<_> = nodes.iter().map(|node| whole(node.state.ram())).filter(|key| !known.contains(key)).collect();
    println!("{} courses, {} runs, {} of them outside", known.len(), nodes.len(), out.len());
    for key in out.iter().take(5) {
        let near = known.iter().map(|other| (0..0x800).filter(|at| key[*at] != other[*at]).collect::<Vec<_>>()).min_by_key(Vec::len);
        println!("the nearest differs in {}", near.iter().flatten().map(|at| format!("{at:03X}")).collect::<Vec<_>>().join(" "));
    }
    if out.is_empty() { Ok(()) } else { Err(Failure::Differs("a run is outside".to_owned())) }
}

/// `contra video steps STATES PADS OUT`: steps for `ratnes` to repeat (`tools/video/steps.py`). A console plays PADS up to the frame of STATES. Then its RAM is replaced by that of each
/// state, and it runs three frames with made-up buttons, `--tries` times (4). OUT gets the number of the frame, 4 bytes, and for each step the buttons of the three frames for both pads, the RAM
/// before, and the RAM of each of the three frames as `--trace` has it.
fn steps(options: &Options) -> Result<(), Failure> {
    let [_, states, input, out] = options.allow(&["tries", "seed"])?;
    let (rom, pads) = (options.rom()?, pads(input)?);
    let states = states_from(&rom, states)?;
    let first = states[0].frame();
    let mut console = Console::power_on(rom.clone(), options.power_on()?);
    while console.frame() < first {
        let frame = console.frame();
        console.run_frame(pads[frame as usize], false).map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    let base = console.snapshot();
    let mut random = Random::new(options.seed.unwrap_or(1) ^ first << 20);
    let mut file = (first as u32).to_le_bytes().to_vec();
    for state in states.iter().filter(|state| (state.ram()[0x1A] ^ base.ram()[0x1A]) & 0x1F == 0) {
        for _ in 0..options.tries.unwrap_or(4) {
            console.restore(&base);
            let mut ram = *state.ram();
            // The idle loop may be half through a pass that adds $1A to $34, so these two stay as they are.
            for addr in [0x1A, 0x34] {
                ram[addr] = base.ram()[addr];
            }
            // The NMI may have come with the end of the last frame, and what it has pushed belongs to this console.
            ram[0x1F0..0x200].copy_from_slice(&base.ram()[0x1F0..0x200]);
            (0..0x800).for_each(|addr| console.poke(addr, ram[usize::from(addr)]));
            let held: [[u8; 2]; 3] = std::array::from_fn(|_| [random.word() as u8, if random.below(4) == 0 { random.word() as u8 } else { 0 }]);
            file.extend(held.iter().flatten());
            file.extend(ram);
            for held in held {
                let frame = console.frame();
                console.run_frame(held, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
                file.extend(console.frame_ram().expect("a frame ran"));
            }
        }
    }
    write(out, file)
}

/// `contra video bytes VIDEO FORWARD PADS --poke FRAME:ADDR=VALUE --frames A-B`: which other bytes of RAM, set to which values before the same frame, give pictures that the recording can
/// show in its frames A to B. PADS with the poke is known to agree. A shows what FRAME makes. Nothing may be missing in the recording from A to B. With `--before F` the other bytes are set
/// before frame F, not FRAME; what they do to the pictures before A isn't looked at.
fn bytes(options: &Options) -> Result<(), Failure> {
    let [_, video, forward, input] = options.allow(&["frames", "jobs", "poke", "before"])?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames is missing"))?;
    let [Change { frame, addr, edit: Edit::Poke(value), .. }] = options.changes[..] else { return Err(wrong("one --poke is needed")) };
    let (rom, pads) = (options.rom()?, pads(input)?);
    let raw = Raw::read(video, forward)?;
    let held = |frame: u64| pads.get(frame as usize).copied().unwrap_or_default();
    let mut console = Console::power_on(rom.clone(), options.power_on()?);
    let before = options.before.unwrap_or(frame);
    let (mut state, mut known) = (console.snapshot(), console.snapshot());
    while console.frame() < frame.max(before) {
        console.run_frame(held(console.frame()), false).map_err(|jammed| Failure::Jam(frame, jammed))?;
        if console.frame() == frame {
            known = console.snapshot();
        }
        if console.frame() == before {
            state = console.snapshot();
        }
    }
    // The frame whose picture is `first`.
    let begin = frame + 1;
    let play = |state: &MachineState, addr: u16, value: u8, each: &mut dyn FnMut(usize, &[u16; PIXELS]) -> bool| {
        let mut console = Console::power_on(rom.clone(), state.power_on());
        console.restore(state);
        console.poke(addr, value);
        while console.frame() < begin {
            if console.run_frame(held(console.frame()), false).is_err() {
                return;
            }
        }
        for shown in first..=last {
            if console.run_frame(held(console.frame()), true).is_err() || !each(shown as usize, console.pixels().expect("drawn")) {
                return;
            }
        }
    };
    let mut good = Vec::new();
    play(&known, addr, value, &mut |shown, picture| {
        good.push((raw.picture(shown), Box::new(*picture)));
        true
    });
    let all: Vec<u16> = (0..0x800).collect();
    // For each value of each byte, how many frames agree.
    let agree = in_parallel_on(options.jobs.unwrap_or(6), &all, |addr| {
        let mut agree = [0; 0x100];
        for (value, agree) in agree.iter_mut().enumerate() {
            play(&state, *addr, value as u8, &mut |shown, picture| {
                let (theirs, good) = &good[shown - first as usize];
                let fits = !raw.compare(theirs, picture, good).out(0.6);
                *agree += usize::from(fits);
                fits
            });
        }
        agree
    });
    let was = state.ram();
    for (addr, agree) in agree.iter().enumerate() {
        for run in (0..=0xFF).collect::<Vec<usize>>().chunk_by(|a, b| agree[*a] == agree[*b]) {
            if agree[run[0]] > 0 {
                println!("${addr:03X}={:02X}-{:02X} (was {:02X}): {} of {} pictures agree", run[0], run[run.len() - 1], was[addr], agree[run[0]], good.len());
            }
        }
    }
    Ok(())
}

/// `contra video draw PADS OUT --frames A-B`: the pictures of these frames, a byte for each pixel: the palette's index.
fn draw(options: &Options) -> Result<(), Failure> {
    let [_, input, out] = options.allow(&["frames", "from", "mesen-branches"])?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames is missing"))?;
    let pads = pads(input)?;
    let rom = options.rom()?;
    let mut console = Console::with_probe(rom.clone(), options.power_on()?, Seeing { mesen: options.has("mesen-branches") });
    if let Some(state) = options.start(&rom)? {
        console.restore(&state);
    }
    let mut pictures = Vec::new();
    while console.frame() <= last {
        let frame = console.frame();
        let held = pads.get(frame as usize).copied().unwrap_or_default();
        console.run_frame(held, frame >= first).map_err(|jammed| Failure::Jam(frame, jammed))?;
        if let Some(pixels) = console.pixels() {
            pictures.extend(pixels.iter().map(|pixel| (pixel & 0x3F) as u8));
        }
    }
    write(out, pictures)
}

/// `contra video agree LUMA PADS START --frames A-B`: which of the recording's frames A to B an input agrees with. START is the console's frame whose picture is A. A picture agrees if no square
/// of 8 by 8 pixels is off by more than `--limit` (900).
fn agree(options: &Options) -> Result<(), Failure> {
    let [_, luma, input, start] = options.allow(&["frames", "limit", "poke", "mesen-branches", "list"])?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames is missing"))?;
    let start = start.parse::<u64>().map_err(|_| wrong("START is no number"))?;
    let limit = options.limit.unwrap_or(OFF);
    let (pads, recording) = (pads(input)?, Recording::read(luma)?);
    if (first as usize) < recording.first || recording.picture(last as usize).is_none() {
        return Err(wrong(format!("{luma} doesn't have all these frames")));
    }
    let lost = recording.gaps.iter().filter(|gap| (first as usize + 1..=last as usize).contains(gap)).count() as u64;
    options.changes_within(0..start + (last - first + 1) + 2 * lost)?;
    let mut console = Console::with_probe(options.rom()?, options.power_on()?, Seeing { mesen: options.has("mesen-branches") });
    let mut run = |draws: bool| {
        let frame = console.frame();
        for change in options.changes.iter().filter(|change| change.frame == frame) {
            let Edit::Poke(value) = change.edit else { return Err(wrong("only --poke has a meaning here")) };
            console.poke(change.addr, value);
        }
        let held = pads.get(frame as usize).copied().unwrap_or_default();
        console.run_frame(held, draws).map_err(|jammed| Failure::Jam(frame, jammed))?;
        Ok(console.pixels().copied())
    };
    for _ in 0..start {
        run(false)?;
    }
    let mut wrong_ones: Vec<(usize, u32)> = Vec::new();
    let mut offs = Vec::new();
    for frame in first as usize..=last as usize {
        if frame > first as usize && recording.gaps.contains(&frame) {
            run(false)?;
            run(false)?;
        }
        let worst = recording.worst(frame, &run(true)?.expect("drawn"));
        if options.has("list") {
            println!("{frame} {worst}");
        }
        offs.push(worst);
        if worst > limit {
            wrong_ones.push((frame, worst));
        }
    }
    for run in wrong_ones.chunk_by(|a, b| a.0 + 1 == b.0) {
        let most = run.iter().map(|(_, worst)| worst).max().expect("one at least");
        println!("{} to {} don't agree, off by up to {most}", run[0].0, run[run.len() - 1].0);
    }
    offs.sort_unstable();
    let at = |part: usize| offs[(offs.len() - 1) * part / 1000];
    println!("{} of {} pictures agree. Half are off by {} or less, 99 % by {}, all by {}", offs.len() - wrong_ones.len(), offs.len(), at(500), at(990), at(1000));
    Ok(())
}

/// `contra video`.
pub fn video(options: &Options) -> Result<(), Failure> {
    match options.words.first().map(String::as_str) {
        Some("draw") => draw(options),
        Some("follow") => follow(options),
        Some("all") => all(options),
        Some("agree") => agree(options),
        Some("bytes") => bytes(options),
        Some("inside") => inside(options),
        Some("steps") => steps(options),
        _ => Err(wrong("contra video draw, follow, all, inside, bytes, steps or agree")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contra_core::Fast;
    use std::path::{Path as File, PathBuf};

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    /// A folder of a test's own, empty.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("contra-video-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Brightness and the two colour planes, made up, but far apart for colours next to each other.
    fn tone(color: usize) -> [f32; 3] {
        [(color * 29 % 64 * 3 + 30) as f32, (color % 8) as f32 * 20. - 70., (color / 8) as f32 * 20. - 70.]
    }

    /// A recording that shows each console column in the video columns nearest to it, and nothing else.
    fn film(folder: &File, pictures: &[Box<[u16; PIXELS]>]) {
        let line = |kind, count: usize, scale: f32| (0..count).map(|x| format!("{kind} {} 1\n", ((x as f32 + 0.5) * scale) as i32)).collect::<String>();
        let colors: String = (0..64).map(|color| tone(color).map(|part| part.to_string()).join(" ")).map(|tone| format!("p {tone}\n")).collect();
        write(folder.join("forward").to_str().unwrap(), line("y", 288, 7. / 8.) + &line("c", 144, 7. / 4.) + &colors).unwrap();
        let bright: Vec<_> = (0..64).map(|color| tone(color)[0].to_string()).collect();
        write(folder.join("luma.info").to_str().unwrap(), format!("0 {}\n", bright.join(" "))).unwrap();
        write(folder.join("luma").to_str().unwrap(), pictures.iter().flat_map(|picture| picture.map(|pixel| tone(usize::from(pixel & 0x3F))[0] as u8)).collect::<Vec<_>>()).unwrap();
        std::fs::write(folder.join("video"), []).unwrap();
        let raw = Raw::read(folder.join("video").to_str().unwrap(), folder.join("forward").to_str().unwrap()).unwrap();
        let mut video = Vec::new();
        for picture in pictures {
            let color = |x: usize, y: usize| raw.colors[usize::from(picture[y * WIDTH + x] & 0x3F)];
            let mut file = vec![0; 115_200];
            for y in 0..236 {
                let row = Raw::row(&raw.bright, |x| color(x, y + 4)[0]);
                row.iter().zip(&mut file[(y + 2) * 320 + 16..]).for_each(|(value, byte)| *byte = value.round() as u8);
            }
            for y in 0..118 {
                for plane in 1..3 {
                    let row = Raw::row(&raw.tint, |x| (color(x, y * 2 + 4)[plane] + color(x, y * 2 + 5)[plane]) / 2.);
                    let at = 76_800 + (plane - 1) * 19_200 + (y + 1) * 160 + 8;
                    row.iter().zip(&mut file[at..]).for_each(|(value, byte)| *byte = (value + 128.).round() as u8);
                }
            }
            video.extend(file);
        }
        write(folder.join("video").to_str().unwrap(), video).unwrap();
    }

    /// The first `before` frames of the rebuilt game, then ten more in which he pauses and goes on `length` frames later. The state before them, and the ten pictures.
    fn pause(length: usize) -> (String, Vec<Box<[u16; PIXELS]>>) {
        const BEFORE: usize = 700;
        let rom = Rom::from_ines(&read(&format!("{ROOT}/nes-contra-us/baserom.nes")).unwrap()).unwrap();
        let mut console = Console::<Fast>::power_on(rom, PowerOn::phase(2, true));
        let pads = pads(&format!("{ROOT}/tools/video/inputs/game4.pads")).unwrap();
        for pads in &pads[..BEFORE] {
            console.run_frame(*pads, false).unwrap();
        }
        assert!(plays(console.ram()) && console.ram()[0x25] == 0);
        let on = console.snapshot().power_on();
        let pads: Vec<_> = pads[..BEFORE].iter().map(|pads| format!("{:02X}*1", pads[0])).collect();
        let node = format!("{} {} {} 0 {}\n", on.ppu_lead, u8::from(on.first_get), on.first_dmc_tick, pads.join(" "));
        let mut pictures = Vec::new();
        for frame in 0..12 {
            let start = frame == 4 || length > 0 && frame == 4 + length;
            console.run_frame([RIGHT | if start { START } else { 0 }, 0], true).unwrap();
            pictures.push(Box::new(*console.pixels().unwrap()));
        }
        (node, pictures)
    }

    fn pass(folder: &File, node: &str, frames: usize) -> Result<(), Failure> {
        let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
        write(&path("start.nodes"), node).unwrap();
        let words = ["all", &path("luma"), &path("video"), &path("forward"), &path("start.nodes"), &path("out"), "--frames", &format!("0-{}", frames - 1), "--jobs", "4"];
        let words = words.map(str::to_owned).into_iter().chain(["--rom".to_owned(), format!("{ROOT}/nes-contra-us/baserom.nes")]);
        all(&Options::parse(words)?)
    }

    /// Pauses stop the picture for two frames at least. One that stops for a single one is no pause.
    #[test]
    fn a_picture_that_stands_for_one_frame_ends_the_pass_and_one_for_two_does_not() {
        let (node, pictures) = pause(2);
        let same = |a: usize, b: usize| pictures[a] == pictures[b];
        assert!(!same(3, 4) && same(4, 5) && same(5, 6) && !same(6, 7), "a pause of two frames");
        let two = folder("two");
        film(&two, &pictures);
        pass(&two, &node, pictures.len()).unwrap();

        let mut pictures = pictures;
        pictures.remove(5);
        let one = folder("one");
        film(&one, &pictures);
        let why = pass(&one, &node, pictures.len()).unwrap_err();
        assert!(matches!(&why, Failure::Differs(what) if what.contains("no course is left")), "{why}");
        for folder in [one, two] {
            std::fs::remove_dir_all(folder).unwrap();
        }
    }

    #[test]
    fn what_merging_leaves_out() {
        let mut ram = [0; 0x800];
        ram[0x200] = 0x40;
        ram[0x204] = UNUSED;
        let counts = |at: usize, value: u8, ram: &Ram| {
            let mut other = *ram;
            other[at] ^= value;
            whole(&other) != whole(ram)
        };
        for (at, value) in [(0x05, 1), (0x07, 1), (0x17, 1), (0x34, 1), (0x1A, 0x20), (0xF1, 1), (0xF9, 0x2F), (0xFA, 1), (0x197, 1), (0x1FF, 1), (0x205, 1)] {
            assert!(!counts(at, value, &ram), "${at:03X}");
            let mut working = ram;
            working[0x1B] = 1;
            assert!(counts(at, value, &working), "${at:03X} while a frame's work isn't over");
        }
        for (at, value) in [(0x06, 1), (0x18, 1), (0x1A, 0x10), (0x25, 1), (0x3B, 1), (0xF9, 0x10), (0x196, 1), (0x201, 1), (0x204, 1), (0x300, 1)] {
            assert!(counts(at, value, &ram), "${at:03X}");
        }
    }

    /// The recording shows something between two pictures. The one that it is further from goes out only when the other one is much nearer.
    #[test]
    fn a_picture_goes_out_only_if_another_is_far_nearer() {
        let folder = folder("judge");
        let ours: Box<[u16; PIXELS]> = Box::new([0x0F; PIXELS]);
        let mut other = ours.clone();
        for y in 100..132 {
            other[y * WIDTH + 100..][..16].fill(0x30);
        }
        let pictures = [ours, other];
        film(&folder, &pictures);
        let raw = Raw::read(folder.join("video").to_str().unwrap(), folder.join("forward").to_str().unwrap()).unwrap();
        let ends = [raw.picture(0), raw.picture(1)];
        let blend = |part: f32| {
            let mix = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a + (b - a) * part).collect::<Vec<_>>();
            Theirs { bright: mix(&ends[0].bright, &ends[1].bright), tint: [0, 1].map(|plane| mix(&ends[0].tint[plane], &ends[1].tint[plane])) }
        };
        for (part, fits) in [(0., [true, false]), (0.1, [true, false]), (0.3, [true, true]), (0.5, [true, true]), (0.7, [true, true]), (0.9, [false, true]), (1., [false, true])] {
            assert_eq!(raw.judge(&blend(part), &pictures, 0, 1, 0.6).0, fits, "{part}");
        }
        assert_eq!(raw.judge(&blend(0.85), &pictures, 0, 1, 0.8).0, [true, true], "one that has to be surer");
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn options(words: &[&str]) -> Options {
        let rom = format!("{ROOT}/nes-contra-us/baserom.nes");
        Options::parse(words.iter().map(|word| (*word).to_owned()).chain(["--rom".to_owned(), rom])).unwrap()
    }

    /// Nodes that are loaded together have their common beginning run once. That changes nothing, whatever they have in common.
    #[test]
    fn nodes_together_are_what_each_is_alone() {
        const CPU: &str = "cpu --early-chip --mesen-branches";
        let folder = folder("nodes");
        let path = folder.join("some.nodes").to_str().unwrap().to_owned();
        let options = options(&["follow", "--early-chip", "--mesen-branches"]);
        let rom = options.rom().unwrap();
        let load = |lines: &[&str]| {
            write(&path, format!("{CPU}\n{}\n", lines.join("\n"))).unwrap();
            nodes_from(&options, &rom, &path, 3).unwrap()
        };
        let begins = "00*19 08*10 00*4 08*2 00*565 80*20";
        let one = ["7 1 427 5", begins, "81*3 80*9"].join(" ");
        // The next is the first one's beginning, the next has a byte set, in a common run and as the last thing before one, and the last ends in another way.
        let same_start = [one.clone(), format!("7 1 427 6 {begins}"), format!("7 1 427 7 {begins} 003B=01 0034=07 81*3"), format!("7 1 427 8 {begins} 82*1")];
        let other_start = [one.clone(), format!("7 1 429 9 {begins}")];
        for lines in [&same_start[..], &other_start, &same_start[..1], &[one.clone(), one]] {
            let lines: Vec<_> = lines.iter().map(String::as_str).collect();
            let together = load(&lines);
            let text = nodes_text(&together, true);
            assert_eq!(text.lines().map(str::trim_end).collect::<Vec<_>>(), [&[CPU], &lines[..]].concat(), "as they were written");
            for (node, line) in together.iter().zip(&lines) {
                let alone = &load(&[line])[0];
                assert_eq!(node.state.to_file(&rom), alone.state.to_file(&rom), "{line}");
                assert_eq!((node.inputs(), node.cost, node.held, node.course), (alone.inputs(), alone.cost, alone.held, alone.course), "{line}");
            }
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The CPU of the options is the one that runs, and nodes of another one are refused.
    #[test]
    fn nodes_run_only_on_their_own_cpu() {
        let folder = folder("cpu");
        let path = folder.join("some.nodes").to_str().unwrap().to_owned();
        let load = |first: &str, words: &[&str]| {
            write(&path, format!("{first}7 1 427 0 00*700\n")).unwrap();
            let options = options(words);
            nodes_from(&options, &options.rom().unwrap(), &path, 1)
        };
        assert!(load("", &["follow"]).unwrap()[0].state.power_on().late_chip, "a file without the line is for the usual CPU");
        assert!(!load("cpu --early-chip\n", &["follow", "--early-chip"]).unwrap()[0].state.power_on().late_chip);
        for (first, words) in [
            ("", &["follow", "--early-chip"][..]),
            ("", &["follow", "--mesen-branches"]),
            ("cpu --early-chip --mesen-branches\n", &["follow", "--early-chip"]),
            ("cpu --early-chip --mesen-branches\n", &["follow"]),
            ("cpu\n", &["follow", "--first-tick", "427"]),
        ] {
            assert!(matches!(load(first, words), Err(Failure::Use(_))), "{first:?} with {words:?}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
