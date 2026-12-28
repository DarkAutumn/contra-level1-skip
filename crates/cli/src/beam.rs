//! `nesting beam`: looks for buttons that put logic frames on top of each other, many enough to get out of level 1.
//!
//! A logic frame begins on top of the last one if that ended in the 23 cycles before an NMI, or a few more if others wait below it. Both players' buttons move the end by some thousand
//! cycles in a hundred steps or so. So the search needs a scene whose work stays so close to a frame that the buttons can always reach the window. It goes on frame by frame with some ten
//! thousand states at once, those with the most left on the stack first, until one is out (docs/nesting.md).

use crate::{
    corpus::ram,
    in_parallel, in_parallel_on,
    nesting::{BULLETS, FLAGS, FRAME_SCROLL, Lost, Ram, Runner, Scene, buttons, roots},
    options::{Failure, Options, one_pad, pads, pads_text, write, wrong},
    search::more,
};
use contra_core::{
    Console, Hunt, MachineState, Nesting, PowerOn, Rom,
    hunt::Place,
    nesting::{Handler, LogicFrame},
    programs::Random,
};
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Instant,
};

/// How a state was reached: a logic frame with these buttons, and what came before.
struct Path {
    before: Option<Arc<Path>>,
    /// The state in which it began.
    from: Node,
    pads: [u8; 2],
    frames: u8,
}

/// An input to go on from, and what its music costs.
#[derive(Default)]
struct Begun {
    pads: Vec<[u8; 2]>,
    sound: Sound,
    /// Whether it is one player's: then nothing may be written that uses the second pad or presses opposite directions.
    alone: bool,
    /// WHAT-IFS: so many cycles more in each logic frame, and so many further ends for each choice, 23 cycles from one to the next.
    extra: u64,
    knobs: u64,
}

/// A state at whose end a logic frame begins, to go on from.
#[derive(Clone)]
struct Node {
    /// The input with which its run began.
    begun: Arc<Begun>,
    state: Arc<MachineState>,
    path: Option<Arc<Path>>,
    /// Of the logic frame that begins next.
    depth: u32,
    /// With 101 bytes on the stack: whether the interrupt that comes next leaves [`ripe`] bytes.
    ripe: bool,
    /// The slack that buttons which do neither much nor little will leave from here on, but for the sound's cycles.
    middle: i64,
    /// The slack of the logic frame that begins next, if nobody touches the buttons and it was tried.
    ahead: Option<i64>,
    /// How good it is for the beam, and [`alike`].
    score: i64,
    key: u64,
}

impl Node {
    /// The same for states that are likely to go on alike: when, how much is on the stack, and what is on the screen.
    fn twins(&self) -> (u64, u32, [u8; 5]) {
        let bytes = self.state.ram();
        let scene = Scene::of(bytes);
        let jumps = bytes[more::JUMP_STATUS] | bytes[more::JUMP_STATUS + 1] << 4;
        (self.state.frame(), u32::from(Handler::stack(&self.state)), [scene.enemies, scene.bullets, scene.sounds, jumps, bytes[FRAME_SCROLL]])
    }

    /// The state from which it came so many logic frames ago, or that with which its run began.
    fn before(&self, steps: usize) -> *const MachineState {
        let mut node = self;
        for _ in 0..steps {
            let Some(path) = &node.path else { break };
            node = &path.from;
        }
        Arc::as_ptr(&node.state)
    }

    /// The buttons of all frames up to this one.
    fn pads(&self) -> Vec<[u8; 2]> {
        let (mut steps, mut path) = (Vec::new(), &self.path);
        while let Some(step) = path {
            steps.extend(std::iter::repeat_n(step.pads, usize::from(step.frames)));
            path = &step.before;
        }
        let first = self.state.frame() as usize - steps.len();
        self.begun.pads[..first].iter().copied().chain(steps.into_iter().rev()).collect()
    }
}

/// `CONTROLLER_STATE`, the buttons that each player held in the last logic frame, with the bits the other way round.
const HELD: usize = 0xF9;

/// `FRAME_COUNTER`.
const FRAME_COUNTER: usize = 0x1A;

/// The first 64 bits of the SHA-1 of RAM.
fn digest(bytes: &Ram) -> u64 {
    let digest = sha1_smol::Sha1::from(bytes).digest().bytes();
    u64::from_be_bytes(digest[..8].try_into().expect("8 bytes"))
}

/// The state after a logic frame, but for what only says which buttons were held.
fn look(bytes: &Ram) -> u64 {
    let mut bytes = *bytes;
    bytes[..8].fill(0);
    for at in [0xF1, 0xF2, 0xF5, 0xF6, HELD, HELD + 1] {
        bytes[at] = 0;
    }
    digest(&bytes)
}

/// The same for states that differ only in what the suspended handlers have left on the stack.
fn alike(bytes: &Ram) -> u64 {
    let mut bytes = *bytes;
    bytes[0x182..0x200].fill(0);
    digest(&bytes)
}

/// How well a state can be steered: the buttons do most for a player who stands, and shooting and jumping only for one who doesn't hold those already.
fn free(bytes: &Ram) -> u64 {
    let player = |player: usize| {
        let stands = bytes[more::PLAYER_STATE + player] == 1 && bytes[more::JUMP_STATUS + player] == 0;
        let held = bytes[HELD + player];
        let dry = bytes[ram::PLAYER_MODE] != 0 || bytes[more::WATER_STATE + player] == 0;
        if stands && dry { 6 + u64::from(held & 0x40 == 0) + u64::from(held & 0x80 == 0) } else { 0 }
    };
    player(0) + player(1)
}

/// About how many cycles a logic frame spends on what is on the screen now. Only differences count, and only between states that follow each other.
fn load(bytes: &Ram) -> i64 {
    let bullets = bytes[BULLETS..BULLETS + 16].iter().filter(|slot| **slot != 0).count() as i64;
    let enemies = (0..16).filter(|slot| bytes[more::ENEMY_ROUTINE + slot] != 0).map(|slot| match bytes[more::ENEMY_TYPE + slot] {
        1 => 800,
        2 => 510,
        5 => 2250 + 28 * bullets,
        _ => 1300,
    });
    enemies.sum::<i64>() + 280 * bullets
}

/// The buttons of a player that can make a difference. Never two opposite directions.
fn choices(bytes: &Ram, player: usize) -> Vec<u8> {
    let mut all = buttons();
    if bytes[more::PLAYER_STATE + player] != 1 || bytes[ram::GAME_OVER_STATUS + player] != 0 {
        // Not there yet, or dead.
        return vec![0];
    }
    if bytes[more::JUMP_STATUS + player] != 0 {
        // In the air A does nothing.
        all.retain(|buttons| buttons & 1 == 0);
    }
    all
}

/// One logic frame after a node's.
struct Child {
    node: Node,
    logic: LogicFrame,
    look: u64,
}

/// What [`expand`] found.
struct Expanded {
    /// Those with a depth.
    on: Vec<Child>,
    /// Some without.
    off: Vec<Child>,
    runs: u64,
    /// How many different ends should lie near the window.
    near: u32,
    /// The lowest stack pointer with which a lag handler began, the buttons for that, and for how many frames.
    lag: Option<(u8, [u8; 2], u8)>,
    /// The slack that each choice of the first player's buttons left, less that without any, if they were tried alone.
    steps: Vec<(u8, i64)>,
    /// [`cover`] of the first player's buttons.
    cover: i64,
    /// The least and the greatest slack that one player's buttons made.
    range: (i64, i64),
    /// Whether [`Expanded::range`] and [`Expanded::cover`] are predictions.
    predicted: bool,
    /// Buttons with which the game got stuck, and how often it looked at the PPU, so that nobody knows.
    stuck: Option<[u8; 2]>,
    unsure: u32,
}

/// What each player's buttons do to the end of a logic frame: those that make a difference, each with the slack that they left while the other pad was in its
/// base. It is the same for all states that differ in their stacks only, but for some cycles.
struct Ways {
    each: [Vec<(u8, i64)>; 2],
    base: [u8; 2],
    zero: i64,
    /// The slacks are what the buttons did before in such a stance, not what they did here.
    predicted: bool,
}

/// CPU cycles in a frame.
const FRAME: i64 = 29_780;

/// How far a logic frame's end is from where it would have to be, if it took no lag NMI: 0 if the next one begins on top of another.
const fn misses(slack: i64, depth: u32) -> i64 {
    let last = 19 + 26 * depth as i64;
    if slack < -3 { -3 - slack } else if slack > last { slack - last } else { 0 }
}

/// Where a logic frame would have ended without the lag NMIs' handlers, against the first NMI.
fn end(logic: &LogicFrame, extra: u64) -> i64 {
    if logic.lags == 0 { logic.slack() } else { FRAME - (logic.work() - logic.lag_cycles + extra) as i64 }
}

/// Tries to end the logic frame that begins at `node` where the next NMI starts another on top of it. With `walks` it looks for ends near the window instead.
///
/// What the two players do adds up, nearly. So each player's choices are tried with one of the other's, and then only those pairs that should end there.
fn expand(
    runner: &mut Runner,
    handler: Handler,
    node: &Node,
    walks: bool,
    steps: &Steps,
    known: &mut Option<Ways>,
    random: &mut Random,
) -> Expanded {
    let mut found = Expanded { on: Vec::new(), off: Vec::new(), runs: 0, near: 0, lag: None, steps: Vec::new(), cover: 0, range: (0, 0), predicted: false, stuck: None, unsure: 0 };
    let sound = &node.begun.sound;
    let mut on = BTreeMap::new();
    let alone = node.state.ram()[ram::PLAYER_MODE] == 0;
    let more = std::cell::Cell::new(node.begun.extra);
    let mut run = |pads: [u8; 2], found: &mut Expanded, keep: bool| -> Option<(u64, i64)> {
        found.runs += 1;
        let extra = more.get();
        runner.console.probe_mut().extra = extra;
        let (logic, frames) = match runner.logic(&node.state, pads) {
            Ok(done) => done,
            Err(Lost::Stuck) => {
                found.stuck = Some(pads);
                return None;
            }
            Err(Lost::Unsure) => {
                found.unsure += 1;
                return None;
            }
        };
        if logic.lags > 0 && node.depth > 0 && logic.lag_sp < found.lag.map_or(0xFF, |(sp, ..)| sp) {
            found.lag = Some((logic.lag_sp, pads, frames));
        }
        let state = runner.console.snapshot();
        let depth = handler.next_depth(&state).unwrap_or(0);
        // One player's next choices depend on whether he holds A and B now.
        let look = look(state.ram()) ^ if alone { u64::from(state.ram()[HELD] & 0xC0) } else { 0 };
        if depth > 0 || keep {
            let child = || {
                let path = Some(Arc::new(Path { before: node.path.clone(), from: node.clone(), pads, frames }));
                Child { node: Node { begun: Arc::clone(&node.begun), state: Arc::new(state), path, depth, ripe: false, middle: 0, ahead: None, score: 0, key: 0 }, logic, look }
            };
            if depth > 0 {
                on.entry((depth, look)).or_insert_with(child);
            } else {
                found.off.push(child());
            }
        }
        Some((look, end(&logic, extra)))
    };
    // Of states that differ only in their stacks, one looks for all ways to go on, the others only for those that don't fall far.
    let (depth, near) = if known.is_some() && !walks { (node.depth.min(4), 10) } else { (node.depth, 40) };
    // One player's buttons mostly do what they did before in such a stance. Only what should hit is tried then, but for some states, and for those that are deep already: there a
    // logic frame that takes too long is wanted as well.
    let expected = steps.get(&Stance::of(node.state.ram())).filter(|_| alone && !walks && known.is_none() && Handler::stack(&node.state) < 15 && random.below(16) != 0);
    let expected = expected.zip(node.ahead).map(|(steps, ahead)| Ways {
        each: [steps.iter().map(|(buttons, step)| (*buttons, ahead + step)).collect(), vec![(0, ahead)]],
        base: [0; 2],
        zero: ahead,
        predicted: true,
    });
    let near = if expected.is_some() { 15 } else { near };
    let mut tried = false;
    let shift = if let Some(ways) = expected {
        *known = Some(ways);
        0
    } else if let Some(ways) = &*known {
        let Some((_, slack)) = run(ways.base, &mut found, false) else { return found };
        slack - ways.zero
    } else {
        let sets = [0, 1].map(|player| choices(node.state.ram(), player));
        let mut try_all = |player: usize, other: u8, found: &mut Expanded, random: &mut Random| {
            let mut different = BTreeMap::new();
            for buttons in &sets[player] {
                let pads = if alone { [*buttons, 0] } else if player == 0 { [*buttons, other] } else { [other, *buttons] };
                if let Some((look, slack)) = run(pads, found, random.below(20) == 0) {
                    different.entry(look).or_insert((*buttons, slack));
                }
            }
            different.into_values().collect::<Vec<_>>()
        };
        let other = random.of(&sets[1]);
        let ones = try_all(0, other, &mut found, random);
        let Some(&(one, zero)) = ones.iter().max_by_key(|(_, slack)| *slack) else { return found };
        let twos = if alone { vec![(0, zero)] } else { try_all(1, one, &mut found, random) };
        *known = Some(Ways { each: [ones, twos], base: if alone { [one, 0] } else { [one, other] }, zero, predicted: false });
        tried = alone;
        if alone && let Some(Ways { each: [ones, _], .. }) = &*known && let Some((_, still)) = ones.iter().find(|(buttons, _)| *buttons == 0) {
            found.steps = ones.iter().map(|(buttons, slack)| (*buttons, slack - still)).collect();
        }
        0
    };
    let Some(Ways { each: [ones, twos], zero, predicted, .. }) = &*known else { return found };
    let slacks = || ones.iter().chain(twos).map(|(_, slack)| *slack + shift);
    found.predicted = *predicted;
    found.range = (slacks().min().unwrap_or(0), slacks().max().unwrap_or(0));
    let pairs = ones.iter().flat_map(|(one, first)| twos.iter().map(move |(two, second)| (first + second - zero + shift, if alone { [*one, 0] } else { [*one, *two] })));
    let mut pairs: Vec<_> = pairs.map(|(slack, pads)| (misses(slack, depth), random.word(), slack, pads)).collect();
    // Of all that should be right, those first that leave the most for the next logic frame.
    pairs.sort_unstable_by_key(|(misses, any, _, pads)| (*misses, (pads[0] & 3).count_ones() + (pads[1] & 3).count_ones(), *any));
    pairs.truncate(pairs.partition_point(|(misses, ..)| *misses < 200));
    let mut different: Vec<_> = pairs.iter().map(|(_, _, slack, _)| *slack).collect();
    different.sort_unstable();
    different.dedup();
    found.near = different.len() as u32;
    if walks && alone {
        // Anything, but often what he does already.
        let held = node.state.ram()[HELD].reverse_bits();
        let any = choices(node.state.ram(), 0);
        for n in 0..5 {
            run([if n == 0 && any.contains(&held) { held } else { random.of(&any) }, 0], &mut found, true);
        }
    } else if walks {
        // What nearly does it will be followed by what follows those that do.
        if !pairs.is_empty() {
            found.off.clear();
        }
        for _ in 0..pairs.len().min(8) {
            run(random.of(&pairs).3, &mut found, true);
        }
        // And what brings the players to where they should stand.
        if let Some((one, two)) = sound.aim {
            let ram = node.state.ram();
            let toward = |player: usize, aim: u8| match ram[more::SPRITE_X_POS + player].cmp(&aim) {
                std::cmp::Ordering::Less => 0x80,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 0x40,
            };
            let ways = [toward(0, one), toward(1, two)];
            for _ in 0..8 {
                run(ways.map(|way| way | random.of(&[0, 0, 2])), &mut found, true);
            }
        }
    } else if !tried {
        for (.., pads) in pairs.into_iter().take_while(|(misses, ..)| *misses < near).take(150) {
            run(pads, &mut found, false);
        }
    }
    if node.begun.knobs > 0 && alone && !walks {
        let should: Vec<(u8, u64)> = (1..=node.begun.knobs)
            .flat_map(|knob| ones.iter().map(move |(one, slack)| (*one, *slack, 23 * knob)))
            .filter(|(_, slack, later)| misses(slack + shift - *later as i64, node.depth) <= near)
            .map(|(one, _, later)| (one, later))
            .collect();
        for (one, later) in should {
            more.set(node.begun.extra + later);
            run([one, 0], &mut found, false);
        }
        more.set(node.begun.extra);
    }
    found.cover = cover(ones.iter().map(|(_, slack)| *slack));
    found.on = on.into_values().collect();
    let middle = i64::midpoint(found.range.0, found.range.1) + load(node.state.ram()) + sound.at(node.state.frame());
    for child in found.on.iter_mut().chain(&mut found.off) {
        child.node.middle = middle - load(child.node.state.ram());
    }
    found
}

/// `contra nesting steer PADS --frames A-B`: how well the buttons could steer each logic frame of an input to the window.
pub fn steer(options: &Options, input: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let roots = roots(&rom, options.power_on()?, &pads(input)?, first, last)?;
    let handler = Nesting::new(rom.prg()).handler().ok_or_else(|| wrong("no such handler in this ROM"))?;
    let alone = roots[0].ram()[ram::PLAYER_MODE] == 0;
    let begun = Arc::new(Begun { pads: Vec::new(), sound: Sound::of(&rom, &roots[0], (last - first) as usize + 1), alone, extra: 0, knobs: 0 });
    let lines = in_parallel(&roots, |state| {
        let depth = handler.next_depth(state).unwrap_or(0);
        let node = Node { begun: Arc::clone(&begun), state: Arc::new(*state), path: None, depth, ripe: false, middle: 0, ahead: None, score: 0, key: 0 };
        let Expanded { on, runs, near, range, .. } =
            expand(&mut Runner::new(&rom), handler, &node, false, &Steps::new(), &mut None, &mut Random::new(state.frame()));
        format!(
            "{} depth {depth}: {near} near, slack {} to {}, {} go on, {runs} runs, sound {}; {}",
            state.frame(),
            range.0,
            range.1,
            on.len(),
            begun.sound.at(state.frame()),
            Scene::of(state.ram())
        )
    });
    lines.iter().for_each(|line| println!("{line}"));
    Ok(())
}

/// `contra nesting sound PADS --frames A-B`: the cycles of the sound in each frame from A to B, if nobody touches the buttons from A on.
pub fn sound(options: &Options, input: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let roots = roots(&rom, options.power_on()?, &pads(input)?, first, first + 9)?;
    let sound = Sound::of(&rom, &roots[0], (last - first) as usize + 1);
    (sound.first..=last).for_each(|frame| println!("{frame} {}", sound.at(frame)));
    Ok(())
}

/// What the beams have seen of the states of one depth.
#[derive(Default, Clone)]
struct Tally {
    /// States whose next logic frame was tried, and in how many ways.
    nodes: u64,
    runs: u64,
    /// Those from which it goes on, and why the others don't: always too early, always too late, or never at the right time.
    on: u64,
    early: u64,
    late: u64,
    gap: u64,
    /// Those from which it doesn't go on, where only the buttons were tried that should hit: nobody knows why.
    predicted: u64,
    /// The different states after it, by the depth of the next one.
    children: BTreeMap<u32, u64>,
}

/// What came of all states so far, or of some.
#[derive(Default)]
struct Found {
    tallies: BTreeMap<u32, Tally>,
    /// How often the game got stuck, and how often it looked at the PPU.
    stuck: u64,
    unsure: u64,
    /// States with 101 bytes from which the way out is open, and those after them with 105.
    ripe: u64,
    open: u64,
    /// What came of the states with 105 and 106 bytes.
    ends: BTreeMap<u8, Ends>,
    /// One player's states by whether he stands on dry ground and by the 300 cycles before the NMI in which the next logic frame ends if he does nothing: how many, from
    /// how many of them it goes on, the deeper states after them, and the sum of [`cover`].
    fits: BTreeMap<(bool, i64), [u64; 4]>,
}

/// Whether the first player stands, and not in water.
fn dry(bytes: &Ram) -> bool {
    bytes[more::PLAYER_STATE] == 1 && bytes[more::JUMP_STATUS] == 0 && bytes[more::WATER_STATE] == 0
}

impl Found {
    /// Counts what came of a state.
    fn count(&mut self, node: &Node, expanded: &Expanded) {
        self.unsure += u64::from(expanded.unsure);
        self.stuck += u64::from(expanded.stuck.is_some());
        if let Some(ahead) = node.ahead.filter(|_| expanded.cover > 0 && !expanded.predicted) {
            let fit = self.fits.entry((dry(node.state.ram()), ahead.div_euclid(300).clamp(-4, 8))).or_default();
            let deeper = expanded.on.iter().filter(|child| child.node.depth > node.depth).count() as u64;
            fit.iter_mut().zip([1, u64::from(!expanded.on.is_empty()), deeper, expanded.cover as u64]).for_each(|(all, more)| *all += more);
        }
        let tally = self.tallies.entry(node.depth).or_default();
        (tally.nodes, tally.runs) = (tally.nodes + 1, tally.runs + expanded.runs);
        let last = 19 + 26 * i64::from(node.depth);
        *(match expanded.range {
            _ if !expanded.on.is_empty() => &mut tally.on,
            _ if expanded.predicted => &mut tally.predicted,
            (least, _) if least > last => &mut tally.early,
            (_, most) if most < -3 => &mut tally.late,
            _ => &mut tally.gap,
        }) += 1;
        expanded.on.iter().for_each(|child| *tally.children.entry(child.node.depth).or_default() += 1);
    }

    fn add(&mut self, other: Self) {
        let Self { tallies, stuck, unsure, ripe, open, ends, fits } = other;
        for (at, fit) in fits {
            self.fits.entry(at).or_default().iter_mut().zip(fit).for_each(|(all, more)| *all += more);
        }
        for (depth, Tally { nodes, runs, on, early, late, gap, predicted, children }) in tallies {
            let all = self.tallies.entry(depth).or_default();
            (all.nodes, all.runs, all.on) = (all.nodes + nodes, all.runs + runs, all.on + on);
            (all.early, all.late, all.gap) = (all.early + early, all.late + late, all.gap + gap);
            all.predicted += predicted;
            children.into_iter().for_each(|(depth, count)| *all.children.entry(depth).or_default() += count);
        }
        for (bytes, Ends { count, places }) in ends {
            let all = self.ends.entry(bytes).or_default();
            all.count.iter_mut().zip(count).for_each(|(all, more)| *all += more);
            places.into_iter().for_each(|(place, count)| *all.places.entry(place).or_default() += count);
        }
        (self.stuck, self.unsure) = (self.stuck + stuck, self.unsure + unsure);
        (self.ripe, self.open) = (self.ripe + ripe, self.open + open);
    }

    /// All numbers so far.
    fn tell(&self) -> String {
        let mut out = String::new();
        let mut say = |line: String| out += &(line + "\n");
        say(format!(
            "stuck {} times, not sure {} times, {} states with 101 bytes from which the way out is open, {} with 105",
            self.stuck, self.unsure, self.ripe, self.open
        ));
        for (bytes, Ends { count: [nothing, jams, starts, others, past, unsure], places }) in &self.ends {
            let mut places: Vec<_> = places.iter().collect();
            places.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
            let places: Vec<_> = places.iter().take(8).map(|(place, count)| format!("{place} {count}")).collect();
            say(format!(
                "{bytes} bytes: {nothing} harmless, {jams} jams, {starts} new starts, {others} others, {past} past level 1, {unsure} not sure. Jams at {}",
                places.join(", ")
            ));
        }
        for ((dry, ahead), [nodes, on, deeper, cover]) in &self.fits {
            let mean = |sum: &u64| *sum as f64 / *nodes as f64;
            say(format!(
                "{} {:5}: {nodes} states, {:.2} go on, {:.2} deeper states after each, {:.0} cycles covered",
                if *dry { "dry, ahead" } else { "wet or in the air, ahead" }, ahead * 300, mean(on), mean(deeper), mean(cover)
            ));
        }
        for (depth, tally) in &self.tallies {
            let Tally { nodes, runs, on, early, late, gap, predicted, children } = tally;
            let all: u64 = children.values().sum();
            let up: u64 = children.range(depth + 1..).map(|(_, count)| count).sum();
            let mut to = String::new();
            children.iter().for_each(|(to_depth, count)| write!(to, " {count} at {to_depth}").expect("a string takes it"));
            say(format!(
                "depth {depth}: {nodes} states, {runs} runs; {on} go on, {early} always end too early, {late} too late, {gap} never in time, {predicted} not with the buttons that should hit; \
                 {:.2} different states after each, {:.2} deeper:{to}",
                all as f64 / *nodes as f64,
                up as f64 / *nodes as f64,
            ));
        }
        out
    }
}

/// What comes of a chain that has overwritten its own return addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// All returns, or the chain goes on.
    Nothing,
    Jam,
    /// The title again.
    Start,
    /// The level routine isn't that of play any more, or the demo is on, and it isn't one of the next.
    Other,
    /// Level 1 counts as finished, or a later level, or the end.
    Past,
    /// It looked at the PPU, which draws nothing here.
    Unsure,
}

impl End {
    const fn of(bytes: &Ram) -> Self {
        let (game, demo, level) = (bytes[ram::GAME_ROUTINE], bytes[ram::DEMO_MODE], bytes[ram::LEVEL_ROUTINE]);
        match (game, demo, level) {
            (6.., ..) => Self::Past,
            (0..5, ..) => Self::Start,
            (5, 0, 8 | 9) => Self::Past,
            _ if demo == 0 && (bytes[ram::CURRENT_LEVEL] != 0 || bytes[more::BOSS_DEFEATED_FLAG] != 0) => Self::Past,
            // 10 is what follows if both players are game over.
            (5, 0, 4 | 10) => Self::Nothing,
            _ => Self::Other,
        }
    }
}

/// How often each [`End`] came, and where the CPU jammed.
#[derive(Default)]
struct Ends {
    count: [u64; 6],
    places: BTreeMap<String, u64>,
}

/// How many ways to go on are tried from a state with 105 or 106 bytes on the stack, where the last handler returns into RAM, if the known way out isn't open.
const ENDS: usize = 60;

/// With 105 bytes on the stack the last handler returns to `$0003`, and an RTS at `$000A` goes on where the P that an interrupt has saved twice says. If that
/// interrupt came at 101 bytes, with this P and at `$C0B0`, it goes to `$A5B6`, and X is the screen's number. If that is 3, `DEC $38,X` makes the game believe that the
/// boss is beaten.
fn ripe(bytes: &Ram) -> bool {
    bytes[0x197..0x19A] == [0xB5, 0xA5, 0xB0]
}

/// From so many bytes one step can lead to 101.
fn near_the_end(bytes: u8) -> bool {
    matches!(bytes, 94..=98 | 101)
}

/// The cycles of the sound in each frame, from one on. The music goes on with every NMI, whatever the players do, and every sixth of its steps can cost some thousand.
#[derive(Default)]
pub struct Sound {
    /// Where the players should stand, by their X, if that matters.
    aim: Option<(u8, u8)>,
    first: u64,
    cycles: Vec<i64>,
}

impl Sound {
    /// As it is while nobody touches the buttons, for so many frames after a state.
    pub fn of(rom: &Arc<Rom>, state: &MachineState, frames: usize) -> Self {
        const HANDLE_SOUND_SLOTS: Place = Place { bank: 1, pc: 0x80D5 };
        let spent = Arc::new(AtomicI64::new(0));
        let mut hunt = Hunt::default();
        let (mut since, sum) = (None, Arc::clone(&spent));
        hunt.trace = Some(Box::new(move |row| match since {
            None if row.place == HANDLE_SOUND_SLOTS => since = Some((row.cycle, row.sp)),
            Some((cycle, sp)) if row.sp > sp => {
                sum.fetch_add((row.cycle - cycle) as i64, Ordering::Relaxed);
                since = None;
            }
            _ => (),
        }));
        let mut console = Console::with_probe(rom.clone(), PowerOn::default(), hunt);
        console.restore(state);
        let cycles = (0..frames).map_while(|_| {
            // Whoever dies ends the music.
            console.poke(more::NEW_LIFE_INVINCIBILITY as u16, 0x40);
            console.run_frame([0; 2], false).ok().map(|()| spent.swap(0, Ordering::Relaxed))
        });
        Self { aim: None, first: state.frame(), cycles: cycles.collect() }
    }

    fn at(&self, frame: u64) -> i64 {
        let cycles = frame.checked_sub(self.first).and_then(|at| self.cycles.get(at as usize));
        cycles.copied().unwrap_or(1000)
    }

    /// How badly the next logic frames could be steered if all but the sound stayed as it is: the cycles beyond 1,000 to either side. One that can't be is enough to
    /// end a chain, so the worst counts, and those far off a little less.
    fn far(&self, node: &Node) -> u64 {
        let frame = node.state.frame();
        let off = |ahead: u64| (node.middle - self.at(frame + ahead)).unsigned_abs().saturating_sub(1000) * (24 - ahead) / 24;
        let (worst, all) = (0..14).map(off).fold((0, 0), |(worst, all), off| (off.max(worst), all + off));
        worst + all / 14
    }
}

/// An input that got somewhere else, or may have.
struct WayOut {
    name: String,
    pads: Vec<[u8; 2]>,
    /// See [`Begun::alone`].
    alone: bool,
    /// [`FLAGS`] at its end, how many frames that is after the chain, and why it is no further.
    flags: [u8; 6],
    frames: usize,
    why: String,
}

/// Lets the game go on from a state with so much on the stack that return addresses are overwritten, and looks what comes of it within a few frames.
fn finish(runner: &mut Runner, Child { node, look, .. }: &Child, found: &mut Found, random: &mut Random) -> Vec<WayOut> {
    let bytes = node.state.ram();
    let mut sets = [0, 1].map(|player| choices(bytes, player));
    if node.begun.alone {
        sets[1] = vec![0];
    }
    let stack = Handler::stack(&node.state);
    let open = stack == 105 && ripe(bytes);
    // Where the way out is open each pair of buttons is tried.
    let pairs: Vec<[u8; 2]> = if open {
        sets[0].iter().flat_map(|one| sets[1].iter().map(|two| [*one, *two])).collect()
    } else {
        (0..ENDS).map(|_| [random.of(&sets[0]), random.of(&sets[1])]).collect()
    };
    found.open += u64::from(open);
    let ends = found.ends.entry(stack).or_default();
    let mut out = Vec::new();
    for pair in pairs {
        let mut pads: Vec<[u8; 2]> = vec![pair];
        runner.restore(&node.state);
        let mut end = End::Nothing;
        for _ in 0..5 {
            let ran = runner.console.run_frame(pair, false);
            end = match ran {
                _ if runner.unsure() => End::Unsure,
                Err(jammed) => {
                    *ends.places.entry(jammed.place.to_string()).or_default() += 1;
                    End::Jam
                }
                Ok(()) => End::of(runner.console.ram()),
            };
            if end != End::Nothing {
                break;
            }
            pads.push(pair);
        }
        ends.count[end as usize] += 1;
        if !matches!(end, End::Past | End::Other | End::Unsure) {
            continue;
        }
        // Is it still so later, and where does it lead?
        let mut why = String::new();
        for _ in 0..1200 {
            pads.push([0; 2]);
            if let Err(jammed) = runner.console.run_frame([0; 2], false) {
                why = jammed.to_string();
                break;
            }
        }
        if runner.unsure() {
            why += " It looked at the PPU: not sure";
        }
        let name = format!("{end:?}-{stack}-{}-{look:016x}-{:02X}{:02X}", node.state.frame(), pair[0], pair[1]);
        let (flags, frames) = (FLAGS.map(|at| runner.console.ram()[at]), pads.len());
        out.push(WayOut { name, pads: node.pads().into_iter().chain(pads).collect(), alone: node.begun.alone, flags, frames, why });
    }
    out
}

/// What is written into the folder, and what is said on the way.
struct Writer<'a> {
    folder: &'a str,
    rom: &'a Rom,
    begun: Instant,
    /// The most bytes left on the stack, and the lowest address pushed to.
    deepest: u8,
    lowest: u8,
    stuck: u32,
    /// How many states were written, by the bytes on the stack, and by [`Node::twins`].
    saved: HashMap<u8, u32>,
    saved_twins: HashMap<(u64, u32, [u8; 5]), u32>,
    /// How many of each kind of [`WayOut`], by the first letter of the name.
    ways_out: HashMap<char, u32>,
    /// The lowest stack pointer with which a lag handler began on top of a chain.
    lag_sp: u8,
    /// Nothing is written: no pad can do it.
    made_up: bool,
}

/// Whatever is written of one player's game is checked once more.
fn one_pad_if(alone: bool, name: &str, pads: &[[u8; 2]]) -> Result<(), Failure> {
    if alone { one_pad(name, pads) } else { Ok(()) }
}

impl Writer<'_> {
    /// Writes the buttons that lead to a state, up to its last frame, and the state.
    fn save(&self, name: &str, node: &Node) -> Result<(), Failure> {
        if self.made_up {
            return Ok(());
        }
        let pads = node.pads();
        one_pad_if(node.begun.alone, name, &pads)?;
        write(&format!("{}/{name}.pads", self.folder), pads_text(&pads))?;
        write(&format!("{}/{name}.state", self.folder), node.state.to_file(self.rom))
    }

    fn seconds(&self) -> u64 {
        self.begun.elapsed().as_secs()
    }

    /// A lag handler began with this stack pointer, in the logic frame that begins at a state, with these buttons for so many frames.
    fn lag(&mut self, (sp, pads, frames, node): &(u8, [u8; 2], u8, Node)) -> Result<(), Failure> {
        if *sp >= self.lag_sp || self.made_up {
            return Ok(());
        }
        self.lag_sp = *sp;
        let name = format!("lag-{sp:02X}-{:03}-{}-{:016x}", Handler::stack(&node.state), node.state.frame(), look(node.state.ram()));
        println!("{:6} s  {name}: a lag handler begins with S={sp:02X} on {} bytes", self.seconds(), Handler::stack(&node.state));
        let pads: Vec<_> = node.pads().into_iter().chain(std::iter::repeat_n(*pads, usize::from(*frames))).collect();
        one_pad_if(node.begun.alone, &name, &pads)?;
        write(&format!("{}/{name}.pads", self.folder), pads_text(&pads))
    }

    /// The game got stuck with these buttons after a state.
    fn stuck(&mut self, node: &Node, pads: [u8; 2]) -> Result<(), Failure> {
        self.stuck += 1;
        if self.stuck > 50 {
            return Ok(());
        }
        let name = format!("stuck-{:03}-{}-{:016x}", Handler::stack(&node.state), node.state.frame(), look(node.state.ram()));
        println!("{:6} s  {name} with {} after it", self.seconds(), pads_text(&[pads]).trim_end());
        self.save(&name, node)
    }

    /// Writes a state if it is worth it.
    fn note(&mut self, Child { node, logic, look }: &Child) -> Result<(), Failure> {
        let (stack, frame) = (Handler::stack(&node.state), node.state.frame());
        if logic.lowest < self.lowest {
            self.lowest = logic.lowest;
            println!("{:6} s  lowest push 01{:02X}, in the logic frame before {look:016x}", self.seconds(), logic.lowest);
        }
        let record = stack > self.deepest;
        if record {
            self.deepest = stack;
            println!("{:6} s  {stack} bytes, depth {} in frame {frame}: {}", self.seconds(), node.depth, Scene::of(node.state.ram()));
        }
        if stack >= 40 || record {
            let twins = self.saved_twins.entry(node.twins()).or_default();
            *twins += 1;
            let count = self.saved.entry(stack).or_default();
            if record || (*twins <= 1 && *count < 100) || (stack >= 88 && *twins <= 4 && *count < 1000) {
                *count += 1;
                return self.save(&format!("{stack:03}-{:02}-{frame}-{look:016x}", node.depth), node);
            }
        }
        Ok(())
    }

    fn way_out(&mut self, WayOut { name, pads, alone, flags, frames, why }: &WayOut) -> Result<(), Failure> {
        one_pad_if(*alone, name, pads)?;
        let count = self.ways_out.entry(name.chars().next().unwrap_or_default()).or_default();
        *count += 1;
        if *count > 1000 || self.made_up {
            return Ok(());
        }
        println!("{:6} s  {name}: {frames} frames later $18 $1C $2C $2D $30 $3B are {flags:02X?} {why}", self.seconds());
        write(&format!("{}/{name}.pads", self.folder), pads_text(pads))
    }
}

/// Whether a wide beam may have one more state: not too much to try in all, and not too many alike.
#[derive(Default)]
struct Mixture {
    /// The runs that are left.
    left: usize,
    /// How many there are that differ only in their stacks, in all and with as many bytes.
    alike: HashMap<(u64, Option<u8>), usize>,
    /// How many sets of those have as much work ahead: they often end their chains together.
    ahead: HashMap<i64, usize>,
    /// The runs for those that were one state some logic frames ago. All of them can end at once, so no family may take a beam for itself.
    families: HashMap<(usize, *const MachineState), usize>,
    /// The runs for those with about as many bytes: the highest may all end at once, and then the next ones must be many.
    levels: HashMap<u8, usize>,
}

impl Mixture {
    /// About the runs for the first of a set, and for each other one.
    const RUNS: [usize; 2] = [80, 10];

    /// A family goes back so many logic frames, and may have so many thousandths of all runs.
    const FAMILIES: [(usize, usize); 3] = [(3, 40), (6, 100), (12, 250)];

    fn takes(&mut self, node: &Node, width: usize) -> bool {
        let key = node.key;
        let known = self.alike.get(&(key, None)).copied().unwrap_or(0);
        let runs = Self::RUNS[usize::from(known > 0)];
        let bytes = Handler::stack(&node.state);
        if self.left < runs || known >= 60 || self.alike.get(&(key, Some(bytes))).is_some_and(|count| *count >= 6) {
            return false;
        }
        let families = Self::FAMILIES.map(|(steps, share)| ((steps, node.before(steps)), share * width * Self::RUNS[0] / 1000));
        if families.iter().any(|(family, most)| self.families.get(family).is_some_and(|runs| runs >= most)) {
            return false;
        }
        let level = self.levels.entry(bytes / 6).or_default();
        if bytes > 0 && *level >= width * Self::RUNS[0] / 5 {
            return false;
        }
        if let (0, Some(ahead)) = (known, node.ahead) {
            let count = self.ahead.entry(ahead / 4).or_default();
            if *count >= 2 + width / 60 {
                return false;
            }
            *count += 1;
        }
        self.left -= runs;
        *level += runs;
        families.iter().for_each(|(family, _)| *self.families.entry(*family).or_default() += runs);
        *self.alike.entry((key, None)).or_default() += 1;
        *self.alike.entry((key, Some(bytes))).or_default() += 1;
        true
    }
}

/// How good a state is for a wide beam: many bytes on the stack, a next logic frame that can end in time, and players who can act.
fn score(node: &Node, any: i64) -> i64 {
    let sound = &node.begun.sound;
    // From 104 bytes on the handler returns into RAM: that has been tried.
    let stack = match i64::from(Handler::stack(&node.state)) {
        // Four bytes more, and the end of the chain is worth a try.
        101 if node.ripe => 150,
        104.. => -100,
        stack => stack,
    };
    let far = sound.far(node).min(2000) as i64;
    let ram = node.state.ram();
    // The way out needs an instruction of three bytes at `$0007`, which is 63 less the tiles drawn: 38 of them will do. With seven soldiers that is five bullets at most, and
    // both players ducked.
    let shots = if (70..104).contains(&stack) { 150 * (i64::from(Scene::of(ram).bullets) - 5).max(0) } else { 0 };
    let away = sound.aim.map_or(0, |(one, two)| i64::from(ram[more::SPRITE_X_POS].abs_diff(one)) + i64::from(ram[more::SPRITE_X_POS + 1].abs_diff(two)));
    // The buttons mostly make a logic frame longer than it is without them, by up to some 3,000 cycles. From here most chains went on.
    let missed = node.ahead.map_or(0, |ahead| match ahead {
        -900..600 => 600 - ahead,
        600..1800 => 0,
        1800.. => 1000 + 4 * (ahead - 1800),
        _ => 5000,
    });
    let far = if node.ahead.is_some() { 2 * far + missed.min(5000) } else { far };
    stack * 200 + free(ram) as i64 * 60 - far - shots - away.min(100) * 15 + any
}

/// How many logic frames [`outlook`] looks ahead for a scene.
pub const AHEAD: usize = 12;

/// At how many places of the NMI, by the cycle, one of these ends would be in the window, not counting those far from the middle one.
fn cover(slacks: impl Iterator<Item = i64>) -> i64 {
    let mut all: Vec<i64> = slacks.collect();
    all.sort_unstable();
    let Some(&middle) = all.get(all.len() / 2) else { return 0 };
    all.retain(|slack| (slack - middle).abs() < 1500);
    all.windows(2).map(|pair| (pair[1] - pair[0]).min(23)).sum::<i64>() + 23
}

/// [`cover`] of all that one player can press in the logic frame that begins at a state.
pub fn steers(runner: &mut Runner, state: &MachineState) -> i64 {
    let ends: Vec<i64> = choices(state.ram(), 0).into_iter().filter_map(|buttons| runner.logic(state, [buttons, 0]).ok()).map(|(logic, _)| end(&logic, 0)).collect();
    cover(ends.into_iter())
}

/// The values that a tenth, three tenths, a half, seven and nine tenths of all lie below.
fn tenths(mut all: Vec<i64>) -> Vec<i64> {
    all.sort_unstable();
    [1, 3, 5, 7, 9].iter().filter_map(|tenth| all.get(all.len() * tenth / 10).copied()).collect()
}

/// The better of [`outlook_with`] if he touches nothing, and if he goes on to hold what he holds now. The slack is that without buttons.
pub fn outlook(runner: &mut Runner, state: &MachineState, most: i64, quiet: Option<&Sound>) -> (i64, i64) {
    let still = outlook_with(runner, state, most, quiet, [0; 2], AHEAD);
    match state.ram()[HELD].reverse_bits() & 0xF3 {
        0 => still,
        held => (still.0.min(outlook_with(runner, state, most, quiet, [held, 0], AHEAD).0), still.1),
    }
}

/// What each choice of one player's buttons adds to the slack that he leaves without any, by what decides that ([`Stance::of`]). From earlier logic frames.
type Steps = HashMap<Stance, Vec<(u8, i64)>>;

/// What decides how much work one player's buttons make: whether he holds A and B already, how he stands, his gun, his bullets, whether he is at the left edge, and
/// which half of the bullets is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Stance([u8; 7]);

impl Stance {
    fn of(bytes: &Ram) -> Self {
        let bullets = bytes[BULLETS..BULLETS + 16].iter().filter(|slot| **slot != 0).count() as u8;
        let edge = u8::from(bytes[more::SPRITE_X_POS] < 0x1A);
        Self([bytes[HELD] & 0xC0, bytes[more::JUMP_STATUS], bytes[more::WATER_STATE], bytes[more::CURRENT_WEAPON], bullets, edge, bytes[FRAME_COUNTER] & 1])
    }
}

/// How badly one player could steer the next logic frames, if he touches nothing before: the cycles by which each lies beyond the reach of his buttons, the near ones
/// more. One frame counts for `most` at most. With `quiet` each sound call is taken as one of 950 cycles. Also the slack of the first. A dead player steers nothing.
fn outlook_with(runner: &mut Runner, state: &MachineState, most: i64, quiet: Option<&Sound>, pads: [u8; 2], count: usize) -> (i64, i64) {
    runner.restore(state);
    let extra = runner.console.probe().extra;
    let (mut ends, mut dead) = (Vec::new(), 0);
    for _ in 0..3 * count {
        if ends.len() >= count || runner.console.run_frame(pads, false).is_err() {
            break;
        }
        ends.extend(runner.console.probe_mut().done.drain(..).map(|logic| end(&logic, extra) + quiet.map_or(0, |sound| sound.at(logic.frame) - 950)));
        dead += i64::from(runner.console.ram()[more::PLAYER_STATE] != 1);
    }
    // Measured: most chains go on if the next logic frame ends so near the NMI by itself.
    let far = |slack: i64| if slack < -300 { -300 - slack } else { (slack - 400).max(0) }.min(most);
    let all: i64 = (0..count).map(|at| ends.get(at).map_or(most, |slack| far(*slack)) * (count + 4 - at) as i64).sum();
    (all / (2 * count) as i64 + 300 * dead, ends.first().copied().unwrap_or(0))
}

/// What came of a set of states that differ in their stacks only.
struct Tried {
    found: Found,
    /// The slacks that could be reached from those that don't go on, where they were measured.
    missing: Vec<(i64, i64)>,
    /// How many don't go on, also those with predicted slacks only.
    dead: usize,
    stuck: Vec<(Node, [u8; 2])>,
    children: Vec<Child>,
    ways_out: Vec<WayOut>,
    steps: Option<(Stance, Vec<(u8, i64)>)>,
    /// The lowest of [`Expanded::lag`], and the state before it.
    lag: Option<(u8, [u8; 2], u8, Node)>,
}

/// Tries to go on from each state of a set.
fn try_all(runner: &mut Runner, handler: Handler, steps: &Steps, set: &[(Node, u64)]) -> Tried {
    let mut tried = Tried { found: Found::default(), missing: Vec::new(), dead: 0, stuck: Vec::new(), children: Vec::new(), ways_out: Vec::new(), steps: None, lag: None };
    let (mut ways, mut aheads, mut outlooks) = (None, HashMap::new(), HashMap::new());
    let alone = set[0].0.state.ram()[ram::PLAYER_MODE] == 0;
    for (node, seed) in set {
        let mut random = Random::new(*seed);
        let expanded = expand(runner, handler, node, false, steps, &mut ways, &mut random);
        tried.found.count(node, &expanded);
        if let Some((sp, pads, frames)) = expanded.lag.filter(|(sp, ..)| *sp < tried.lag.as_ref().map_or(0xFF, |(sp, ..)| *sp)) {
            tried.lag = Some((sp, pads, frames, node.clone()));
        }
        tried.stuck.extend(expanded.stuck.map(|pads| (node.clone(), pads)));
        let steers = expanded.cover;
        if !expanded.steps.is_empty() {
            tried.steps = Some((Stance::of(node.state.ram()), expanded.steps));
        }
        let mut children = expanded.on;
        if node.depth == 0 {
            children.extend(expand(runner, handler, node, true, steps, &mut ways, &mut random).off);
        } else if children.is_empty() {
            tried.missing.extend((!expanded.predicted).then_some(expanded.range));
            tried.dead += 1;
        }
        for child in &mut children {
            let stack = Handler::stack(&child.node.state);
            runner.console.probe_mut().extra = child.node.begun.extra;
            if matches!(stack, 105 | 106) {
                tried.ways_out.extend(finish(runner, child, &mut tried.found, &mut random));
            }
            let node = &mut child.node;
            node.key = alike(node.state.ram());
            if alone {
                let (far, ahead) = *outlooks.entry(node.key).or_insert_with(|| outlook_with(runner, &node.state, 4000, None, [0; 2], if node.depth > 0 { 2 } else { 5 }));
                node.ahead = Some(ahead);
                if stack == 101 && runner.logic(&node.state, [0; 2]).is_ok() {
                    node.ripe = ripe(runner.console.ram());
                    tried.found.ripe += u64::from(node.ripe);
                }
                let stack = if node.ripe { 150 } else if stack >= 104 { -100 } else { i64::from(stack) };
                // Which buttons should bring the next logic frame to the window, if they do what they did before.
                let hits = steps.get(&Stance::of(node.state.ram())).map_or(1, |steps| steps.iter().filter(|(_, step)| misses(ahead + step, node.depth) <= 3).count() as i64);
                node.score = 700 * hits.min(4) + stack * 200 + free(node.state.ram()) as i64 * 60 - far + 4 * steers + if dry(node.state.ram()) { 2000 } else { 0 } + random.below(300) as i64;
                continue;
            }
            let mut ahead = |node: &Node| runner.logic(&node.state, [0; 2]).ok().map(|(logic, _)| end(&logic, node.begun.extra));
            if stack == 101 {
                // What the interrupt that comes next will save shows in the stack after it.
                node.ahead = ahead(node);
                node.ripe = ripe(runner.console.ram());
                tried.found.ripe += u64::from(node.ripe);
            } else if node.depth > 0 {
                node.ahead = *aheads.entry(node.key).or_insert_with(|| ahead(node));
            }
            node.score = score(node, random.below(600) as i64);
        }
        tried.children.append(&mut children);
    }
    tried
}

/// `contra nesting beam PADS[,PADS..] FOLDER --frames A-B`: looks for logic frames on top of each other, frame by frame, from those that begin in A to B, and for a
/// way out of level 1.
///
/// It is the same search on any number of threads. `--seconds` only cuts it off after some frame.
pub fn beam(options: &Options, input: &str, folder: &str) -> Result<(), Failure> {
    let rom = options.rom()?;
    let (first, last) = options.frames.ok_or_else(|| wrong("--frames A-B is missing"))?;
    let (width, jobs) = (options.beam.unwrap_or(100), options.jobs.unwrap_or(6));
    let handler = Nesting::new(rom.prg()).handler().ok_or_else(|| wrong("no such handler in this ROM"))?;
    std::fs::create_dir_all(folder).map_err(|why| wrong(format!("{folder}: {why}")))?;
    let inputs: Vec<&str> = input.split(',').collect();
    let power_on = options.power_on()?;
    let started = in_parallel_on(jobs, &inputs, |input| {
        let pads = pads(input)?;
        let states = roots(&rom, power_on, &pads, first, last)?;
        let sound = Sound { aim: options.aim, ..Sound::of(&rom, &states[0], 4000) };
        let alone = states[0].ram()[ram::PLAYER_MODE] == 0;
        if alone {
            one_pad(input, &pads)?;
        }
        Ok((Arc::new(Begun { pads, sound, alone, extra: options.made_up.unwrap_or(0), knobs: options.knobs.unwrap_or(0) }), states))
    });
    let mut starts = Vec::new();
    for started in started {
        let (begun, states) = started?;
        starts.extend(states.into_iter().map(|state| (Arc::clone(&begun), state)));
    }
    let mut random = Random::new(options.seed.unwrap_or(1));
    let mut frames: BTreeMap<u64, Vec<Node>> = BTreeMap::new();
    let mut runner = Runner::new(&rom);
    for (begun, state) in starts {
        let depth = handler.next_depth(&state).unwrap_or(0);
        let key = alike(state.ram());
        let mut node = Node { begun, state: Arc::new(state), path: None, depth, ripe: false, middle: 2300, ahead: None, score: 0, key };
        node.ripe = Handler::stack(&node.state) == 101 && runner.logic(&node.state, [0; 2]).is_ok() && ripe(runner.console.ram());
        node.score = score(&node, random.below(600) as i64);
        frames.entry(state.frame()).or_default().push(node);
    }
    let mut found = Found::default();
    let mut writer = Writer {
        folder,
        rom: &rom,
        begun: Instant::now(),
        deepest: 0,
        lowest: 0xC0,
        stuck: 0,
        saved: HashMap::new(),
        saved_twins: HashMap::new(),
        ways_out: HashMap::new(),
        lag_sp: 0xE8,
        made_up: options.made_up.is_some() || options.knobs.is_some(),
    };
    let mut told = 0;
    if writer.made_up {
        println!("MADE UP: {} cycles more in each logic frame, {} further ends for each choice", options.made_up.unwrap_or(0), options.knobs.unwrap_or(0));
    }
    let mut steps = Steps::new();
    while let Some((frame, mut order)) = frames.pop_first() {
        if options.seconds.is_some_and(|seconds| writer.seconds() >= seconds) {
            println!("stopped by --seconds before frame {frame}, with {} states to go on from", order.len());
            break;
        }
        // Of equals the first, and the order in which they were found doesn't depend on the threads.
        order.sort_by_key(|node| std::cmp::Reverse(node.score));
        let count = order.len();
        // States without a depth are where chains begin. Once they are long, a tenth is enough for new ones.
        let runs = width * Mixture::RUNS[0];
        let long = order.iter().any(|node| Handler::stack(&node.state) >= 30);
        let [mut nested, mut ending, mut fresh] = [runs, runs, if !long { runs } else if order[0].state.ram()[ram::PLAYER_MODE] == 0 { runs / 3 } else { runs / 10 }].map(|left| Mixture { left, ..Mixture::default() });
        let mut sets: Vec<Vec<(Node, u64)>> = Vec::new();
        let mut places = HashMap::new();
        for node in order {
            let takes = if near_the_end(Handler::stack(&node.state)) {
                // All of them, for each has other registers on its stack.
                let takes = ending.left >= Mixture::RUNS[1];
                ending.left -= if takes { Mixture::RUNS[1] } else { 0 };
                takes
            } else {
                (if node.depth > 0 { &mut nested } else { &mut fresh }).takes(&node, width)
            };
            if takes {
                let place = *places.entry(node.key).or_insert_with(|| {
                    sets.push(Vec::new());
                    sets.len() - 1
                });
                sets[place].push((node, random.word()));
            }
        }
        let tried = in_parallel_on(jobs, &sets, |set| try_all(&mut Runner::new(&rom), handler, &steps, set));
        let (mut missing, mut dead) = (Vec::new(), 0);
        let goes = tried.iter().map(|tried| tried.found.tallies.values().map(|tally| tally.on).sum::<u64>()).sum::<u64>();
        for tried in tried {
            found.add(tried.found);
            steps.extend(tried.steps);
            missing.extend(tried.missing);
            dead += tried.dead;
            if let Some(lag) = &tried.lag {
                writer.lag(lag)?;
            }
            tried.stuck.iter().try_for_each(|(node, pads)| writer.stuck(node, *pads))?;
            tried.ways_out.iter().try_for_each(|way_out| writer.way_out(way_out))?;
            for child in tried.children {
                if child.node.depth > 0 {
                    writer.note(&child)?;
                } else if child.node.state.frame() > last + 8 {
                    // No chain can begin any more.
                    continue;
                }
                frames.entry(child.node.state.frame()).or_default().push(child.node);
            }
        }
        if writer.seconds() >= told + 60 {
            told = writer.seconds();
            // Not part of what the search says, since it comes by the clock.
            eprint!("{}", found.tell());
        }
        let nodes = || sets.iter().flatten().map(|(node, _)| node);
        let players = |node: &Node| format!("{:02X?}", &node.state.ram()[more::SPRITE_X_POS..more::SPRITE_X_POS + 2]);
        println!(
            "{:6} s  frame {frame}, sound {}: {count} states, {} tried in {} sets, at most {} bytes, at rest in {} cycles; {} don't go on, with slacks of {} to {}. \
             Players at {}; {} go on, without buttons {:?} cycles before the NMI (tenths), {}",
            writer.seconds(),
            nodes().next().map_or(0, |node| node.begun.sound.at(frame)),
            nodes().count(),
            sets.len(),
            nodes().map(|node| Handler::stack(&node.state)).max().unwrap_or(0),
            nodes().map(|node| node.middle).max().unwrap_or(0),
            dead,
            missing.iter().map(|(least, _)| *least).min().unwrap_or(0),
            missing.iter().map(|(_, most)| *most).max().unwrap_or(0),
            nodes().next().map_or_else(String::new, players),
            goes,
            tenths(nodes().filter_map(|node| node.ahead).collect()),
            nodes().next().map_or_else(String::new, |node| Scene::of(node.state.ram()).to_string()),
        );
    }
    print!("{}", found.tell());
    Ok(())
}
