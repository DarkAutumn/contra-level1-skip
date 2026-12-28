//! `search`: finds buttons that take the game to a place that random play doesn't reach, such as the end of level 1.
//!
//! A beam search. Each round lets every state of the beam go on in many ways, with made-up buttons for a few frames, and keeps the best of what comes
//! out. Whoever dies is dropped. The buttons of a try follow from the seed, the round, and the place in the beam alone, and results are put
//! in order before they are compared. So the outcome is the same however many threads there are and whichever is first.

use crate::{
    beam::{Sound, outlook, steers},
    nesting::Runner,
    corpus::{self, A, B, DOWN, LEFT, RIGHT, Ram, Style, UP, ram},
    in_parallel_on,
    options::{Failure, Options, hex, one_pad, pads, pads_text, write, wrong},
};
use contra_core::{Console, MachineState, Probe, Rom, bus::State, programs::Random};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

/// Frames in a round.
const ROUND: usize = 24;
/// How many rounds are remembered, to go back to when everyone dies.
const MEMORY: usize = 16;

/// More of Contra's RAM: what is needed to see how far the game is. From `nes-contra-us/contra.dbg`.
pub mod more {
    /// 1 once the last level's screen has scrolled to its end by itself.
    pub const BOSS_AUTO_SCROLL_COMPLETE: usize = 0x84;
    pub const INDOOR_SCREEN_CLEARED: usize = 0x37;
    pub const BOSS_DEFEATED_FLAG: usize = 0x3B;
    /// Which part of the sequence after a level.
    pub const END_LEVEL_ROUTINE: usize = 0x2D;
    /// The number of the screen, then the pixels scrolled in it.
    pub const LEVEL_SCREEN: usize = 0x64;
    pub const WALL_CORE_REMAINING: usize = 0x86;
    /// 2 for a dead player. Player 1's, then player 2's, as for the next four.
    pub const PLAYER_STATE: usize = 0x90;
    /// Not 0 for a player in a jump.
    pub const JUMP_STATUS: usize = 0xA0;
    /// While it isn't 0 nothing hurts the player.
    pub const NEW_LIFE_INVINCIBILITY: usize = 0xAE;
    /// Not 0 for a player in water.
    pub const WATER_STATE: usize = 0xB2;
    /// In bits 0 to 3, 3 for the spread gun.
    pub const CURRENT_WEAPON: usize = 0xAA;
    pub const SPRITE_Y_POS: usize = 0x31A;
    pub const SPRITE_X_POS: usize = 0x334;
    /// Of 16 enemies, as all that follow.
    pub const ENEMY_X_POS: usize = 0x33E;
    pub const ENEMY_Y_POS: usize = 0x324;
    pub const ENEMY_ROUTINE: usize = 0x4B8;
    pub const ENEMY_TYPE: usize = 0x528;
    pub const ENEMY_HP: usize = 0x578;
    pub const ENEMY_ATTRIBUTES: usize = 0x5A8;
    pub const ENEMY_VAR_2: usize = 0x5C8;
}

/// A weapon that lies there to be taken, and the pill box and the capsule that hold one. Which one it is, is in bits 0 to 2 of the attributes.
const ITEM: u8 = 0x00;
const PILL_BOX: u8 = 0x02;
const CAPSULE: u8 = 0x03;
const SPREAD: u8 = 3;
const SOLDIER: u8 = 0x05;
const SNIPER: u8 = 0x06;
const TURRET: u8 = 0x10;
const DOOR: u8 = 0x11;
/// In levels 2 and 4.
const CORE: u8 = 0x14;

/// The slots with an enemy of this type.
fn enemies(ram: &Ram, kind: u8) -> impl Iterator<Item = usize> {
    (0..16).filter(move |slot| ram[more::ENEMY_ROUTINE + slot] != 0 && ram[more::ENEMY_TYPE + slot] == kind)
}

/// Something at the wall that can be shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The turrets left and right of the door.
    Left,
    Right,
    Sniper,
    Door,
}

impl Part {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Sniper, Self::Door];

    /// Its place among the enemies, if it is there. The turrets are told apart by the door, whose slot stays in use while it explodes.
    pub fn slot(self, ram: &Ram) -> Option<usize> {
        let door = enemies(ram, DOOR).next();
        match self {
            Self::Door => door,
            Self::Sniper => enemies(ram, SNIPER).next(),
            Self::Left | Self::Right => door.and_then(|door| {
                let left = |slot: usize| ram[more::ENEMY_X_POS + slot] < ram[more::ENEMY_X_POS + door];
                enemies(ram, TURRET).find(|slot| left(*slot) == (self == Self::Left))
            }),
        }
    }

    /// How often it still has to be hit, or 0 if it is gone.
    pub fn hp(self, ram: &Ram) -> u8 {
        self.slot(ram).map_or(0, |slot| ram[more::ENEMY_HP + slot])
    }
}

/// A place in the game to get to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// This screen of level 1, counted from 0.
    At(u8),
    /// All players have the spread gun.
    Spread,
    /// After so many rounds, long logic frames: many enemies and bullets.
    Busy(u64),
    /// After so many rounds, one player who stands on dry ground, and logic frames so close to a frame that his buttons can reach the NMI in each of the next ones.
    Ready(u64),
    /// After so many rounds, logic frames of about so many cycles, with everyone on the ground and no scrolling. Enemies have to live for that, so
    /// nobody shoots much. The last number is where the scroll is to stop, 256 for each screen. Soldiers come one by one while nothing
    /// scrolls, and in groups while it does. So a crowd needs a scroll just before.
    Steady(u64, i32, Option<i32>),
    /// So many soldiers walking, all of them at least at this X, once the scroll has come to this place, 256 for each screen. If the last part is true, the player also has
    /// to stand on dry ground. They come from the right, three at once only if it scrolls in that very frame, and walk out on the left. So a crowd needs some of the
    /// way left when each group comes, and has to be complete before the first are gone.
    Crowd(u8, i32, u8, bool),
    /// The end of level 1, where nothing scrolls any more.
    Wall,
    /// This part of the wall is destroyed.
    Destroyed(Part),
    /// Play in this level, counted as the game does, from 0. Nobody has to do anything for it once the door is open.
    Level(u8),
    /// This screen of level 2, counted from 0.
    Screen(u8),
}

impl Goal {
    fn parse(text: &str) -> Option<Self> {
        fn number<T: std::str::FromStr + PartialOrd>(text: &str, name: &str, least: T, most: T) -> Option<T> {
            text.strip_prefix(name)?.parse().ok().filter(|number| (least..=most).contains(number))
        }
        Some(match text {
            "spread" => Self::Spread,
            "wall" => Self::Wall,
            "left" => Self::Destroyed(Part::Left),
            "right" => Self::Destroyed(Part::Right),
            "sniper" => Self::Destroyed(Part::Sniper),
            "door" => Self::Destroyed(Part::Door),
            "level2" => Self::Level(1),
            _ if text.starts_with("crowd") => {
                let parts: Vec<_> = text.split('@').collect();
                let ([count, place, edge], dry) = match parts[..] {
                    [count, place, edge] => ([count, place, edge], false),
                    [count, place, edge, "dry"] => ([count, place, edge], true),
                    _ => return None,
                };
                let place = hex(place).filter(|_| place.len() == 4)?;
                Self::Crowd(number(count, "crowd", 1, 7)?, i32::from(place), number(edge, "", 8, 200)?, dry)
            }
            _ => number(text, "screen", 1, 5)
                .map(Self::Screen)
                .or_else(|| number(text, "at", 1, 11).map(Self::At))
                .or_else(|| number(text, "busy", 1, 1000).map(Self::Busy))
                .or_else(|| number(text, "ready", 1, 1000).map(Self::Ready))
                .or_else(|| {
                    let mut parts = text.split('@');
                    let rounds = number(parts.next()?, "steady", 1, 1000)?;
                    let cycles = number(parts.next()?, "", 1, 100_000)?;
                    let place = |end: &str| hex(end).filter(|_| end.len() == 4).map(i32::from);
                    let end = match parts.next() {
                        Some(end) => Some(place(end)?),
                        None => None,
                    };
                    parts.next().is_none().then_some(Self::Steady(rounds, cycles, end))
                })?,
        })
    }

    fn reached(self, ram: &Ram, players: usize) -> bool {
        match self {
            Self::At(screen) => ram[more::LEVEL_SCREEN] >= screen,
            Self::Spread => spreads(ram, players) == players,
            // It is the rounds that count.
            Self::Busy(_) | Self::Ready(_) | Self::Steady(..) => false,
            Self::Crowd(count, place, edge, dry) => {
                let there = |slot: &usize| ram[more::ENEMY_ROUTINE + slot] == 3 && ram[more::ENEMY_X_POS + slot] >= edge;
                scroll(ram) >= place && (!dry || stands_dry(ram)) && walkers(ram).filter(there).count() >= usize::from(count)
            }
            Self::Wall => ram[more::BOSS_AUTO_SCROLL_COMPLETE] != 0 && Part::ALL.iter().all(|part| part.hp(ram) > 0),
            Self::Destroyed(Part::Door) => ram[more::BOSS_DEFEATED_FLAG] != 0,
            Self::Destroyed(part) => part.hp(ram) == 0,
            Self::Level(level) => ram[ram::CURRENT_LEVEL] >= level && ram[ram::LEVEL_ROUTINE] == 4,
            Self::Screen(screen) => ram[ram::CURRENT_LEVEL] == 1 && ram[more::LEVEL_SCREEN] >= screen,
        }
    }

    /// Whether a part of the wall is gone that is a goal only later, or the door before another part. Before the wall there are none yet.
    fn spoiled(self, later: &[Self], ram: &Ram) -> bool {
        let gone = |goal: &Self| matches!(goal, Self::Destroyed(part) if part.hp(ram) == 0);
        match self {
            Self::Destroyed(Part::Door) => later.iter().any(gone),
            Self::Destroyed(_) => later.iter().any(gone) || Part::Door.hp(ram) == 0,
            Self::Busy(_) | Self::Ready(_) => ram[more::BOSS_DEFEATED_FLAG] != 0,
            Self::Steady(_, _, end) => {
                let at = i32::from(ram[more::LEVEL_SCREEN]) * 256 + i32::from(ram[more::LEVEL_SCREEN + 1]);
                ram[more::BOSS_DEFEATED_FLAG] != 0 || end.is_some_and(|end| at > end)
            }
            // Past the place there is no way left for another group.
            Self::Crowd(_, place, ..) => scroll(ram) > place + 40,
            _ => false,
        }
    }

    /// Whether the scroll at the end of level 1 is over and a part of the wall was shot on the way, so that the goal can't be reached any more.
    fn too_late(self, ram: &Ram) -> bool {
        self == Self::Wall && ram[more::BOSS_AUTO_SCROLL_COMPLETE] != 0 && !self.reached(ram, 1)
    }

    /// How near it is. More is nearer. `work` says how long the logic frames are.
    fn score(self, ram: &Ram, players: usize, work: i32) -> i32 {
        let screen = i32::from(ram[more::LEVEL_SCREEN]);
        let pixels = i32::from(ram[more::LEVEL_SCREEN + 1]);
        // The game scrolls only if the last player isn't at the left edge.
        let progress = 2 * (screen * 256 + pixels)
            + (0..players).map(|player| i32::from(ram[more::SPRITE_X_POS + player])).sum::<i32>();
        match self {
            Self::At(_) | Self::Wall => progress,
            // A spread gun is worth a long way, and so is one that can be had soon.
            Self::Spread => progress + 1500 * spreads(ram, players) as i32 + spread_near(ram, players),
            Self::Busy(_) | Self::Ready(_) => work,
            Self::Crowd(count, place, edge, dry) => {
                // At 2 pixels a frame against the scroll, who will still be there? Who is further right lasts longer.
                let way = 2 * (place - scroll(ram)).max(0);
                let last = |slot: usize| i32::from(ram[more::ENEMY_X_POS + slot]) - way.min(160) - i32::from(edge);
                let left: Vec<_> = walkers(ram).map(last).filter(|left| *left >= 0).collect();
                let crowd = left.iter().map(|left| 1000 + (*left).min(100)).sum::<i32>() - if dry && !stands_dry(ram) { 1500 } else { 0 };
                let missing = i32::from(count) - left.len() as i32;
                if missing <= 0 {
                    crowd + 5000 - 20 * way
                } else {
                    // It waits 60 pixels before the place, and the way left is worth the more the more of them are missing.
                    crowd + 10 * (120 - (way - 120).abs()) - 10 * missing * (100 - way).max(0)
                }
            }
            Self::Steady(_, cycles, end) => {
                let jumps = (0..players).filter(|player| ram[more::JUMP_STATUS + player] != 0).count();
                let at = screen * 256 + pixels;
                // It scrolls when someone is far enough to the right.
                let right = (0..players).map(|player| ram[more::SPRITE_X_POS + player]).max().unwrap_or(0);
                let way = match end {
                    Some(end) if end > at => 14 * (end - at) + 7 * (0xFF - i32::from(right)),
                    Some(_) => 0,
                    None => 8 * at,
                };
                // Whoever is there now makes work for the next few hundred frames.
                let crowd = if end.is_some() { 700 * enemies(ram, SOLDIER).count() as i32 } else { 0 };
                crowd - (work - cycles).abs() - way - 500 * jumps as i32
            }
            Self::Destroyed(part) => -i32::from(part.hp(ram)),
            Self::Level(_) => 0,
            Self::Screen(_) => {
                // A core can have two layers of armour, and each layer has its own HP.
                let armour: i32 = enemies(ram, CORE)
                    .map(|slot| {
                        let layers = ram[more::ENEMY_VAR_2 + slot] as i8;
                        i32::from(ram[more::ENEMY_HP + slot].min(16)) + 16 * i32::from(layers.max(0))
                    })
                    .sum();
                let open = ram[more::INDOOR_SCREEN_CLEARED] != 0;
                let left = if open { 0 } else { 256 * i32::from(ram[more::WALL_CORE_REMAINING].min(8)) + armour };
                4096 * screen + 512 * pixels - left
            }
        }
    }

    /// What a player may do, the likely ones more than once.
    const fn moves(self) -> &'static [u8] {
        match self {
            Self::Wall | Self::At(_) | Self::Spread => &[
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
                LEFT | A,
                0,
            ],
            _ => &[
                RIGHT,
                RIGHT,
                RIGHT | A,
                RIGHT | UP,
                RIGHT | DOWN,
                LEFT,
                LEFT | A,
                LEFT | UP,
                A,
                DOWN,
                UP,
                UP,
                UP | A,
                0,
                0,
            ],
        }
    }
}

/// How far level 1 has scrolled.
fn scroll(ram: &Ram) -> i32 {
    i32::from(ram[more::LEVEL_SCREEN]) * 256 + i32::from(ram[more::LEVEL_SCREEN + 1])
}

/// The soldiers that walk or are about to.
fn walkers(ram: &Ram) -> impl Iterator<Item = usize> {
    enemies(ram, SOLDIER).filter(|slot| matches!(ram[more::ENEMY_ROUTINE + slot], 2..=4))
}

/// Whether player 1 stands on dry ground.
const fn stands_dry(ram: &Ram) -> bool {
    ram[more::JUMP_STATUS] == 0 && ram[more::WATER_STATE] == 0
}

/// How many players have the spread gun.
fn spreads(ram: &Ram, players: usize) -> usize {
    (0..players).filter(|player| ram[more::CURRENT_WEAPON + player] & 0x0F == SPREAD).count()
}

/// How near the next spread gun is to someone who has none: up to 1000 if it lies there, less if it is still in its box.
fn spread_near(ram: &Ram, players: usize) -> i32 {
    let holds = |slot: &usize| ram[more::ENEMY_ATTRIBUTES + slot] & 7 == SPREAD;
    let lies = enemies(ram, ITEM).filter(holds).flat_map(|slot| {
        (0..players).filter(|player| ram[more::CURRENT_WEAPON + player] & 0x0F != SPREAD).map(move |player| {
            1000 - i32::from(ram[more::ENEMY_X_POS + slot].abs_diff(ram[more::SPRITE_X_POS + player]))
                - i32::from(ram[more::ENEMY_Y_POS + slot].abs_diff(ram[more::SPRITE_Y_POS + player]))
        })
    });
    let boxed = enemies(ram, PILL_BOX).chain(enemies(ram, CAPSULE)).any(|slot| holds(&slot));
    lies.max().unwrap_or(if boxed { 300 } else { 0 })
}

/// Whether someone died, or the game stands still.
fn lost(ram: &Ram, players: usize) -> bool {
    ram[ram::PAUSE_STATE] != 0
        || (0..players).any(|player| ram[more::PLAYER_STATE + player] == 2 || ram[ram::GAME_OVER_STATUS + player] != 0)
}

/// Measures the game's logic frames: from the NMI that starts one to the last write that says it is over. The game does all its work in there.
#[derive(Default, Clone, Copy)]
struct Load {
    /// When the last one began, and when it was over if it is.
    begun: Option<u64>,
    over: u64,
    /// Those that another one has followed, and the cycles of all.
    count: u64,
    cycles: u64,
}

impl Probe for Load {
    fn interrupt(&mut self, state: &State) {
        // Otherwise the NMI came while one is at work, and only plays the sound.
        if state.wram[ram::NMI_CHECK] == 0 {
            if let Some(begun) = self.begun.filter(|begun| *begun < self.over) {
                self.count += 1;
                self.cycles += self.over - begun;
            }
            self.begun = Some(state.cpu.cycle);
        }
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        // `INC $1B` near the start writes the old 0 back before the 1, so only the last one counts.
        if usize::from(addr) == ram::NMI_CHECK && value == 0 {
            self.over = state.cpu.cycle;
        }
    }
}

/// The buttons since the start, each round behind the one before it.
struct Path {
    before: Option<Arc<Path>>,
    pads: Vec<[u8; 2]>,
}

struct Node {
    state: MachineState,
    path: Option<Arc<Path>>,
    /// Its rank. The second part is made up, so that no place in the beam is better than another.
    score: (i32, u64),
    /// The mean length of the logic frames lately, in cycles, and what is known of the last.
    work: i32,
    load: Load,
    reached: bool,
}

impl Node {
    fn pads(&self) -> Vec<[u8; 2]> {
        let (mut rounds, mut at) = (Vec::new(), &self.path);
        while let Some(path) = at {
            rounds.push(&path.pads);
            at = &path.before;
        }
        rounds.into_iter().rev().flatten().copied().collect()
    }
}

/// One player's buttons in a round. Whoever shoots taps, since a held button fires only once with most weapons. Without `always`, only one move in four has shots.
fn buttons(random: &mut Random, moves: &[u8], always: bool) -> [u8; ROUND] {
    let (mut held, mut left, mut shoots) = (0, 0, true);
    std::array::from_fn(|frame| {
        if left == 0 {
            (held, left) = (random.of(moves), 4 + random.below(28));
            shoots = always || random.below(4) == 0;
            // A jump needs a new press.
            left -= 1;
            return held & !A;
        }
        left -= 1;
        held | if shoots && frame & 2 == 0 { B } else { 0 }
    })
}

/// Where the players are, roughly. A beam whose states are all at one place is a beam of one.
fn place(ram: &Ram) -> [u8; 4] {
    [more::SPRITE_X_POS, more::SPRITE_X_POS + 1, more::SPRITE_Y_POS, more::SPRITE_Y_POS + 1].map(|at| ram[at] >> 4)
}

/// The best `size` of them, the best first. No place gets more than a quarter while others have someone.
fn best(mut nodes: Vec<Node>, size: usize) -> Vec<Node> {
    nodes.sort_by_key(|node| Reverse(node.score));
    let mut seen = HashSet::new();
    nodes.retain(|node| seen.insert(node.state.digest()));
    let mut crowd = HashMap::new();
    let (mut kept, rest): (Vec<_>, Vec<_>) = nodes.into_iter().partition(|node| {
        let here: &mut usize = crowd.entry(place(node.state.ram())).or_default();
        *here += 1;
        *here <= size.div_ceil(4)
    });
    kept.truncate(size);
    let free = size - kept.len();
    kept.extend(rest.into_iter().take(free));
    kept.sort_by_key(|node| Reverse(node.score));
    kept
}

/// How to search.
struct Search {
    rom: Arc<Rom>,
    players: usize,
    seed: u64,
    beam: usize,
    tries: u64,
    jobs: usize,
}

impl Search {
    /// Goes on from `node` in as many ways as wanted, and gives those that nobody dies in.
    fn expand(&self, node: &Node, goal: Goal, later: &[Goal], seed: u64) -> Result<Vec<Node>, Failure> {
        let mut children = self.go_on(node, goal, later, seed, usize::MAX)?;
        children.retain(|child| !goal.too_late(child.state.ram()));
        // Whoever gets there about to be hit is no use to the next goal, nor to anyone who goes on from the input.
        let mut lives = Ok(());
        children.retain(|child| {
            !child.reached
                || self.lives(child, goal, later, 4).unwrap_or_else(|why| {
                    lives = Err(why);
                    false
                })
        });
        lives.map(|()| children)
    }

    /// Whether someone finds a way to live for so many rounds more.
    fn lives(&self, node: &Node, goal: Goal, later: &[Goal], rounds: u32) -> Result<bool, Failure> {
        if rounds == 0 {
            return Ok(true);
        }
        // Three of them say enough, and all would be a great many.
        for child in self.go_on(node, goal, later, node.score.1, 3)? {
            if self.lives(&child, goal, later, rounds - 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Goes on from `node` in as many ways as wanted, but stops with so many that nobody died in.
    fn go_on(&self, node: &Node, goal: Goal, later: &[Goal], seed: u64, most: usize) -> Result<Vec<Node>, Failure> {
        let mut console = Console::with_probe(self.rom.clone(), node.state.power_on(), Load::default());
        let mut random = Random::new(seed);
        // Between levels nobody asks for the buttons.
        let idle = node.state.ram()[ram::LEVEL_ROUTINE] != 4;
        let mut children = Vec::new();
        'tries: for _ in 0..if idle { 1 } else { self.tries } {
            let mut held = [[0; ROUND]; 2];
            if !idle {
                held[..self.players]
                    .fill_with(|| buttons(&mut random, goal.moves(), !matches!(goal, Goal::Steady(..) | Goal::Crowd(..))));
            }
            let rank = random.word();
            let pads: Vec<_> = (0..ROUND).map(|frame| [held[0][frame], held[1][frame]]).collect();
            console.restore(&node.state);
            *console.probe_mut() = Load { count: 0, cycles: 0, ..node.load };
            for pads in &pads {
                let frame = console.frame();
                console.run_frame(*pads, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
                if lost(console.ram(), self.players) || goal.spoiled(later, console.ram()) {
                    continue 'tries;
                }
            }
            let (state, ram, load) = (console.snapshot(), console.ram(), *console.probe());
            let mean = load.cycles.checked_div(load.count).map_or(node.work, |mean| mean as i32);
            let work = (2 * node.work + mean) / 3;
            let (score, reached) = ((goal.score(ram, self.players, work), rank), goal.reached(ram, self.players));
            let path = Some(Arc::new(Path { before: node.path.clone(), pads }));
            children.push(Node { state, path, score, work, load, reached });
            if children.len() == most {
                break;
            }
        }
        Ok(children)
    }

    /// From `beam` to `goal`: everyone who gets there first, the best first. `round` counts on over all goals, so that no two rounds have the same buttons.
    ///
    /// When everyone dies it goes back, by 1 round, then 2, 4, up to 16, and stays at 16 until the goal is reached. A good round alone must not start that over: the
    /// round after a step back usually is one, and the search would never get out of a trap that is more than a round deep. Starting over once the search
    /// is past the last trap would be better, but `w2.pads` and `p3.pads` would come out different.
    fn reach(&self, goal: Goal, later: &[Goal], beam: Vec<Node>, round: &mut u64) -> Result<Vec<Node>, Failure> {
        const PATIENCE: u64 = 1500;
        if matches!(goal, Goal::Destroyed(_)) && Part::Door.hp(beam[0].state.ram()) == 0 {
            return Err(wrong(format!("{goal:?} needs the wall. Put wall before it in --to")));
        }
        let mut beams = VecDeque::from([beam]);
        let begin = *round;
        let music = matches!(goal, Goal::Ready(_)).then(|| Sound::of(&self.rom, &beams[0][0].state, 6000));
        let end = begin + PATIENCE;
        let (mut back, mut hopeless) = (1, 0);
        while *round < end {
            *round += 1;
            let beam: Vec<_> = beams.back().expect("one is always kept").iter().enumerate().collect();
            let expanded = in_parallel_on(self.jobs, &beam, |(at, node)| {
                let seed = Random::new(self.seed ^ *round << 40).word() ^ (*at as u64) << 20;
                self.expand(node, goal, later, seed)
            });
            let mut children: Vec<_> = expanded.into_iter().collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();
            if children.iter().any(|child| child.reached) {
                return Ok(best(children.into_iter().filter(|child| child.reached).collect(), self.beam));
            }
            if let Goal::Ready(rounds) = goal {
                let late = *round - begin + 20 > rounds;
                let states: Vec<_> = children.iter().map(|child| &child.state).collect();
                let scores = in_parallel_on(self.jobs, &states, |state| {
                    let (far, _) = outlook(&mut Runner::new(&self.rom), state, 30_000, music.as_ref());
                    let ram = state.ram();
                    let dry = ram[more::JUMP_STATUS] == 0 && ram[more::WATER_STATE] == 0;
                    let steers = if late && dry { 10 * steers(&mut Runner::new(&self.rom), state) as i32 } else { 0 };
                    steers + (if dry { 6000 } else { 0 }) + 300 * enemies(ram, SOLDIER).count() as i32 - far as i32
                });
                children.iter_mut().zip(scores).for_each(|(child, score)| child.score.0 = score);
            }
            let beam = best(children, self.beam);
            if matches!(goal, Goal::Busy(rounds) | Goal::Ready(rounds) | Goal::Steady(rounds, ..) if *round - begin >= rounds)
                && !beam.is_empty()
            {
                return Ok(beam);
            }
            let Some(first) = beam.first() else {
                // The next rounds have other buttons. That doesn't help if someone is about to be hit already.
                println!("round {round}: everyone is dead, back by {back}");
                hopeless = if beams.len() == 1 { hopeless + 1 } else { 0 };
                if hopeless == 20 {
                    return Err(Failure::Differs(format!("{goal:?}: nobody survives what comes at the start")));
                }
                beams.truncate(beams.len().saturating_sub(back).max(1));
                back = (2 * back).min(MEMORY);
                continue;
            };
            if round.is_multiple_of(20) {
                let last = beam.last().expect("not empty");
                println!(
                    "round {round}: frame {}, {} states, scores {} to {}",
                    first.state.frame(),
                    beam.len(),
                    last.score.0,
                    first.score.0
                );
            }
            beams.push_back(beam);
            if beams.len() > MEMORY {
                beams.pop_front();
            }
        }
        Err(Failure::Differs(format!("{goal:?} not reached in {PATIENCE} rounds. Try another seed or more states")))
    }
}

/// From power-on, or from the end of `before`, to the first frame of play.
fn start(options: &Options, rom: &Arc<Rom>, style: Style, before: &[[u8; 2]]) -> Result<Node, Failure> {
    let mut console = Console::power_on(rom.clone(), options.power_on()?);
    let mut pads = Vec::new();
    loop {
        let (frame, ram) = (console.frame(), console.ram());
        let given = before.get(frame as usize);
        let plays = ram[ram::GAME_ROUTINE] == 5 && ram[ram::DEMO_MODE] == 0;
        if given.is_none() && plays && ram[ram::LEVEL_ROUTINE] == 4 {
            break;
        }
        if frame > before.len() as u64 + 3000 {
            return Err(wrong("no game begins"));
        }
        let held = given.copied().unwrap_or_else(|| [if plays { 0 } else { corpus::title(style, frame, ram) }, 0]);
        pads.push(held);
        console.run_frame(held, false).map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    let players = 1 + usize::from(style.two);
    if usize::from(console.ram()[ram::PLAYER_MODE]) + 1 != players || lost(console.ram(), players) {
        return Err(wrong("--after ends with other players than --style says, or with a dead one"));
    }
    let path = Some(Arc::new(Path { before: None, pads }));
    Ok(Node { state: console.snapshot(), path, score: (0, 0), work: 0, load: Load::default(), reached: false })
}

/// `contra search`.
pub fn search(options: &Options) -> Result<(), Failure> {
    let [out] = options.allow(&["seed", "beam", "tries", "jobs", "style", "to", "after"])?;
    let style = match &options.style {
        Some(text) => Style::parse(text)
            .filter(|_| text.split(',').all(|word| matches!(word, "one" | "two" | "code")))
            .ok_or_else(|| wrong("--style takes one, two and code"))?,
        None => Style::default(),
    };
    let to = options.to.as_deref().unwrap_or("wall,door,level2");
    let goals = to.split(',').map(|text| Goal::parse(text).ok_or_else(|| wrong(format!("--to {text}: no such place"))));
    let goals = goals.collect::<Result<Vec<_>, _>>()?;
    let before = options.after.as_deref().map(pads).transpose()?.unwrap_or_default();
    let search = Search {
        rom: options.rom()?,
        players: 1 + usize::from(style.two),
        seed: options.seed.unwrap_or(1),
        beam: options.beam.unwrap_or(120),
        tries: options.tries.unwrap_or(10),
        jobs: options.jobs.unwrap_or(6),
    };

    if let (false, Some(path)) = (style.two, &options.after) {
        one_pad(path, &before)?;
    }
    let mut beam = vec![start(options, &search.rom, style, &before)?];
    println!("frame {}: play begins", beam[0].state.frame());
    let mut round = 0;
    for (at, goal) in goals.iter().enumerate() {
        beam = search.reach(*goal, &goals[at + 1..], beam, &mut round)?;
        let first = &beam[0];
        println!(
            "frame {}, round {round}: {goal:?} reached by {}, screen {:02X}:{:02X}, {} cycles a logic frame, scores {} to {}",
            first.state.frame(),
            beam.len(),
            first.state.ram()[more::LEVEL_SCREEN],
            first.state.ram()[more::LEVEL_SCREEN + 1],
            first.work,
            beam.last().map_or(0, |last| last.score.0),
            first.score.0
        );
        // What is there is worth keeping if a later goal is too hard.
        write(out, pads_text(&beam[0].pads()))?;
    }
    println!("SHA-1 of the pads: {}", sha1_smol::Sha1::from(pads_text(&beam[0].pads())).digest());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use contra_core::PowerOn;

    /// RAM with these enemies: slot, routine, type, HP, X.
    fn wall(enemies: &[(usize, u8, u8, u8, u8)]) -> Ram {
        let mut ram = [0; 0x800];
        for (slot, routine, kind, hp, x) in enemies {
            for (base, value) in
                [(more::ENEMY_ROUTINE, routine), (more::ENEMY_TYPE, kind), (more::ENEMY_HP, hp), (more::ENEMY_X_POS, x)]
            {
                ram[base + slot] = *value;
            }
        }
        ram
    }

    fn hps(ram: &Ram) -> [u8; 4] {
        Part::ALL.map(|part| part.hp(ram))
    }

    /// The parts are found by what they are and where they stand, in whichever slots. What an empty slot still says doesn't count.
    #[test]
    fn the_parts_of_the_wall_are_told_apart() {
        let turrets = [(3, 2, TURRET, 7, 0xB0), (9, 2, TURRET, 16, 0x98)];
        assert_eq!(
            hps(&wall(&[turrets[0], turrets[1], (0, 2, DOOR, 32, 0xA1), (15, 1, SNIPER, 1, 0xA4)])),
            [16, 7, 1, 32]
        );
        assert_eq!(hps(&wall(&[turrets[0], (9, 0, TURRET, 16, 0x98), (12, 2, DOOR, 5, 0xA1)])), [0, 7, 0, 5]);
        assert_eq!(hps(&wall(&[turrets[0], turrets[1], (12, 0, DOOR, 32, 0xA1)])), [0; 4], "no door, no wall");
    }

    #[test]
    fn a_goal_is_not_reached_by_losing_another() {
        let goal = |text| Goal::parse(text).unwrap();
        let (door, sniper) = ((12, 2, DOOR, 32, 0xA1), (2, 3, SNIPER, 1, 0xA4));
        let (left, right) = ((5, 2, TURRET, 16, 0x98), (6, 2, TURRET, 16, 0xB0));
        let no_left = wall(&[door, sniper, right]);
        assert!(goal("left").reached(&no_left, 1) && !goal("left").spoiled(&[goal("right"), goal("door")], &no_left));
        assert!(goal("left").spoiled(&[goal("right")], &wall(&[door, sniper])), "the other turret went with it");
        assert!(goal("left").spoiled(&[], &wall(&[left, right, sniper])), "the door went first");
        assert!(goal("door").spoiled(&[goal("sniper")], &wall(&[door, left, right])));
        assert!(!goal("wall").spoiled(&[goal("left"), goal("door")], &wall(&[])), "nothing is there yet");
        let mut early = wall(&[door, left, right]);
        assert!(!goal("wall").too_late(&early), "it still scrolls, and the sniper may come");
        early[more::BOSS_AUTO_SCROLL_COMPLETE] = 1;
        assert!(goal("wall").too_late(&early) && !goal("left").too_late(&early), "the sniper died on the way");

        let mut ram = wall(&[door, sniper, left, right]);
        assert!(!goal("wall").reached(&ram, 1), "it still scrolls");
        ram[more::BOSS_AUTO_SCROLL_COMPLETE] = 1;
        assert!(goal("wall").reached(&ram, 1) && !goal("door").reached(&ram, 1));
        assert!(!goal("wall").too_late(&ram));
        // The door's HP can be 0 a moment before the game takes note.
        ram[more::ENEMY_HP + 12] = 0;
        assert!(!goal("door").reached(&ram, 1));
        ram[more::BOSS_DEFEATED_FLAG] = 1;
        assert!(goal("door").reached(&ram, 1));
        assert!(
            ["", "walls", "screen0", "screen6", "screen", "screen-1"].iter().all(|text| Goal::parse(text).is_none())
        );
    }

    #[test]
    fn nearer_scores_more() {
        let score = |goal: Goal, set: &[(usize, u8)]| {
            let mut ram = wall(&[(12, 2, DOOR, 32, 0xA1), (4, 3, CORE, 5, 0x80)]);
            ram[more::ENEMY_VAR_2 + 4] = 3;
            ram[more::WALL_CORE_REMAINING] = 1;
            set.iter().for_each(|(at, value)| ram[*at] = *value);
            goal.score(&ram, 2, 0)
        };
        let wall = |set: &[(usize, u8)]| score(Goal::Wall, set);
        let (screen, pixels, x) = (more::LEVEL_SCREEN, more::LEVEL_SCREEN + 1, more::SPRITE_X_POS);
        // Scrolling on counts even if it takes everyone back to the left edge of the picture.
        let far = [(screen, 2), (pixels, 0xFF), (x, 0x80), (x + 1, 0x80)];
        assert!(wall(&[(screen, 3), far[2], far[3]]) > wall(&far) && wall(&far) > wall(&far[..3]));
        let door = Goal::Destroyed(Part::Door);
        assert!(score(door, &[(more::ENEMY_HP + 12, 31)]) > score(door, &[]));

        // In level 2: a layer of armour less, though the next has more HP; no core; the way is open; the next screen.
        let (hp, layers) = (more::ENEMY_HP + 4, more::ENEMY_VAR_2 + 4);
        let steps: [&[(usize, u8)]; 6] = [
            &[],
            &[(hp, 1)],
            &[(layers, 0), (hp, 8)],
            &[(more::ENEMY_ROUTINE + 4, 0), (more::WALL_CORE_REMAINING, 0)],
            &[(more::INDOOR_SCREEN_CLEARED, 0x80), (pixels, 1)],
            &[(screen, 1)],
        ];
        let scores = steps.map(|set| score(Goal::Screen(5), set));
        assert!(scores.is_sorted_by(|a, b| a < b), "{scores:?}");
    }

    #[test]
    fn whoever_dies_or_pauses_is_lost() {
        let lost_with = |at: usize, value, players| {
            let mut ram = [0; 0x800];
            ram[at] = value;
            lost(&ram, players)
        };
        assert!(!lost_with(more::PLAYER_STATE, 1, 2) && lost_with(more::PLAYER_STATE, 2, 1));
        assert!(lost_with(ram::PAUSE_STATE, 1, 1) && lost_with(ram::GAME_OVER_STATUS, 1, 1));
        // In a game of one, the second player is over from the start.
        assert!(!lost_with(ram::GAME_OVER_STATUS + 1, 1, 1) && lost_with(ram::GAME_OVER_STATUS + 1, 1, 2));
    }

    /// The game sees a shot or a jump only in a button that wasn't held before.
    #[test]
    fn made_up_buttons_shoot_and_let_go() {
        let mut quiet = 0;
        for seed in 0..200 {
            let made = buttons(&mut Random::new(seed), &[RIGHT | A, A, DOWN], true);
            assert!((0..ROUND - 3).all(|at| {
                let shots = made[at..at + 4].iter().filter(|held| **held & B != 0).count();
                (1..=2).contains(&shots)
            }));
            let seldom = buttons(&mut Random::new(seed), &[RIGHT | A, A, DOWN], false);
            quiet += u32::from(seldom.iter().all(|held| held & B == 0));
            // Whoever goes on to another move lets go of A first.
            assert!(
                made.windows(2).all(|pair| pair[0] & pair[1] & A == 0 || (pair[0] ^ pair[1]) & !B == 0),
                "{made:02X?}"
            );
        }
        assert!((50..150).contains(&quiet), "{quiet} of 200 rounds without a shot");
    }

    /// A program of two banks, at `$C000` and with an NMI handler at `$D000`.
    fn rom(program: &[u8], handler: &[u8]) -> Arc<Rom> {
        let mut file = b"NES\x1a\x02\0\x21\0\0\0\0\0\0\0\0\0".to_vec();
        file.resize(16 + 0x8000, 0xEA);
        for (at, bytes) in [(0x4000, program), (0x5000, handler), (0x7FFA, &[0x00, 0xD0, 0x00, 0xC0, 0x00, 0xC0])] {
            file[16 + at..][..bytes.len()].copy_from_slice(bytes);
        }
        Rom::other(&file).unwrap()
    }

    /// Handlers like the game's, one far shorter than a frame and one longer, whose lengths can be told from the instructions' cycles.
    #[test]
    fn the_work_of_a_logic_frame_is_counted_to_the_cycle() {
        let mean = |rounds: u8, frames: u64| {
            // LDA #$90; STA $2000; JMP *
            let program = [0xA9, 0x90, 0x8D, 0x00, 0x20, 0x4C, 0x05, 0xC0];
            // LDA $1B; BNE to the RTI; INC $1B; LDY #rounds; LDX #0; DEX; BNE; DEY; BNE to the LDX; LDA #0; STA $1B; RTI
            let mut handler = [0xA5, 0x1B, 0xD0, 0x10, 0xE6, 0x1B, 0xA0, 0, 0xA2, 0].to_vec();
            handler.extend([0xCA, 0xD0, 0xFD, 0x88, 0xD0, 0xF8, 0xA9, 0, 0x85, 0x1B, 0x40]);
            handler[7] = rounds;
            let mut console = Console::with_probe(rom(&program, &handler), PowerOn::default(), Load::default());
            (0..frames).for_each(|_| console.run_frame([0; 2], false).unwrap());
            let Load { count, cycles, .. } = *console.probe();
            assert_eq!(cycles % count, 0, "all are the same");
            (count, cycles / count)
        };
        let ((short, few), (long, many)) = (mean(1, 41), mean(30, 41));
        assert!((38..=40).contains(&short) && (18..=20).contains(&long), "{short} {long}");
        // LDX, 256 times DEX and BNE, DEY, BNE.
        let round = 2 + 256 * 5 - 1 + 2 + 3;
        // The long one has an NMI in it: 7 cycles, LDA, BNE, RTI.
        assert_eq!(many - few, 29 * round + 7 + 3 + 3 + 6);
        // The NMI itself, LDA, BNE, INC, LDY, a round whose last BNE isn't taken, LDA, STA, of which the last cycle writes.
        let whole = 7 + 3 + 2 + 5 + 2 + round - 1 + 2 + 3;
        assert!(few.abs_diff(whole) <= 1, "{few}, not {whole}");
    }

    #[test]
    fn a_spread_gun_is_worth_a_way_back() {
        let score = |set: &[(usize, u8)]| {
            let mut ram = [0; 0x800];
            (ram[more::CURRENT_WEAPON], ram[more::SPRITE_X_POS + 1]) = (0x10 | SPREAD, 0x40);
            set.iter().for_each(|(at, value)| ram[*at] = *value);
            (Goal::Spread.score(&ram, 2, 0), Goal::Spread.reached(&ram, 2))
        };
        let (slot, kind, x) = (more::ENEMY_ROUTINE + 5, more::ENEMY_TYPE + 5, more::ENEMY_X_POS + 5);
        let holds = (more::ENEMY_ATTRIBUTES + 5, SPREAD);
        let steps: [&[(usize, u8)]; 6] = [
            &[],
            &[(more::LEVEL_SCREEN + 1, 100)],
            &[(slot, 2), (kind, CAPSULE), holds],
            &[(slot, 1), (kind, ITEM), holds, (x, 0xF0)],
            &[(slot, 1), (kind, ITEM), holds, (x, 0x50)],
            &[(more::CURRENT_WEAPON + 1, SPREAD)],
        ];
        let scores = steps.map(score);
        assert!(scores.is_sorted_by(|a, b| a.0 < b.0), "{scores:?}");
        assert_eq!(scores.map(|score| score.1), [false, false, false, false, false, true]);
        let steady = |work, set: &[(usize, u8)]| {
            let mut ram = [0; 0x800];
            set.iter().for_each(|(at, value)| ram[*at] = *value);
            Goal::parse("steady5@29000").unwrap().score(&ram, 2, work)
        };
        let mut ram = [0; 0x800];
        (ram[more::LEVEL_SCREEN], ram[more::LEVEL_SCREEN + 1]) = (3, 0x10);
        let spoiled = |text| Goal::parse(text).unwrap().spoiled(&[], &ram);
        let near = |text| Goal::parse(text).unwrap().score(&ram, 2, 29_000);
        let mut crowd = ram;
        (crowd[more::ENEMY_ROUTINE + 5], crowd[more::ENEMY_TYPE + 5]) = (1, SOLDIER);
        for (text, more) in [("steady5@29000@0310", true), ("steady5@29000", false)] {
            assert_eq!(Goal::parse(text).unwrap().score(&crowd, 2, 29_000) > near(text), more, "a soldier, {text}");
        }
        assert!(near("steady5@29000@0310") > near("steady5@29000@0320"), "it is to scroll up to there");
        assert!(!spoiled("steady5@29000") && !spoiled("steady5@29000@0310") && spoiled("steady5@29000@030F"));
        assert!(
            ["steady5", "steady5@1@310", "steady5@1@-310", "steady5@1@+310", "steady5@1@0310@1"]
                .iter()
                .all(|text| Goal::parse(text).is_none())
        );
        assert!(steady(29_100, &[]) > steady(28_800, &[]) && steady(28_800, &[]) > steady(29_300, &[]));
        assert!(steady(28_500, &[]) > steady(29_000, &[(more::LEVEL_SCREEN + 1, 100)]), "it scrolls");
        assert!(steady(28_800, &[]) > steady(29_000, &[(more::JUMP_STATUS + 1, 1)]), "someone jumps");

        let other = [(slot, 1), (kind, ITEM), (holds.0, 2)];
        assert_eq!(score(&other), score(&[]), "another weapon");
    }

    /// A score, and bytes of RAM that aren't 0.
    type Poked<'a> = (i32, &'a [(u16, u8)]);

    /// Nobody can shoot at a wall that isn't there, and 1,500 rounds wouldn't change that.
    #[test]
    fn a_crowd_waits_for_its_last_group_and_then_hurries() {
        let goal = |text| Goal::parse(text).unwrap();
        // Soldiers that walk at these places, with so much of the way to 03A0 left.
        let scene = |way: i32, soldiers: &[u8], water: u8| {
            let mut ram = [0; 0x800];
            let at = 0x3A0 - way;
            (ram[more::LEVEL_SCREEN], ram[more::LEVEL_SCREEN + 1], ram[more::WATER_STATE]) = ((at >> 8) as u8, at as u8, water);
            for (slot, x) in soldiers.iter().enumerate() {
                (ram[more::ENEMY_ROUTINE + slot], ram[more::ENEMY_TYPE + slot], ram[more::ENEMY_X_POS + slot]) = (3, SOLDIER, *x);
            }
            ram
        };
        let (crowd, dry) = (goal("crowd3@03A0@50"), goal("crowd3@03A0@50@dry"));
        let score = |goal: Goal, ram: &Ram| goal.score(ram, 1, 0);
        let all = [90, 150, 200];
        assert!(crowd.reached(&scene(0, &all, 0), 1) && !crowd.reached(&scene(1, &all, 0), 1), "not there yet");
        assert!(!crowd.reached(&scene(0, &[49, 150, 200], 0), 1) && !crowd.reached(&scene(0, &all[1..], 0), 1), "one is as good as gone, or missing");
        let mut late = scene(0, &all, 0);
        late[more::ENEMY_ROUTINE + 1] = 2;
        assert!(!crowd.reached(&late, 1), "one doesn't walk yet");
        assert!(crowd.reached(&scene(0, &all, 1), 1) && !dry.reached(&scene(0, &all, 1), 1) && dry.reached(&scene(0, &all, 0), 1));
        assert!(score(dry, &scene(0, &all, 0)) > score(dry, &scene(0, &all, 1)));

        let few = [200, 220];
        assert!(score(crowd, &scene(60, &few, 0)) > score(crowd, &scene(10, &few, 0)), "it waits");
        assert!(score(crowd, &scene(60, &few, 0)) > score(crowd, &scene(300, &few, 0)), "but not far off");
        assert!(score(crowd, &scene(10, &[200, 220, 240], 0)) > score(crowd, &scene(60, &[200, 220, 240], 0)), "all are there, so on");
        assert!(score(crowd, &scene(60, &[70, 200, 220], 0)) < score(crowd, &scene(60, &[200, 210, 220], 0)), "the first won't last");
        assert!(crowd.spoiled(&[], &scene(-41, &all, 0)) && !crowd.spoiled(&[], &scene(-40, &all, 0)));
        for text in ["crowd", "crowd8@03A0@50", "crowd7@3A0@50", "crowd7@03A0", "crowd7@03A0@7", "crowd7@03A0@50@wet", "crowd7@03A0@50@dry@1"] {
            assert!(Goal::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_part_of_the_wall_needs_the_wall() {
        let rom = rom(&[], &[]);
        let search = Search { rom, players: 1, seed: 1, beam: 1, tries: 1, jobs: 1 };
        for text in ["left", "door"] {
            let why = search.reach(Goal::parse(text).unwrap(), &[], nodes(&[(0, &[])]), &mut 0).err().unwrap();
            assert!(matches!(why, Failure::Use(_)), "{why}");
        }
    }

    /// States that differ in these bytes of RAM.
    fn nodes(changes: &[Poked<'_>]) -> Vec<Node> {
        let rom = rom(&[], &[]);
        let node = |(at, (score, pokes)): (usize, &Poked<'_>)| {
            let mut console = Console::power_on(rom.clone(), PowerOn::default());
            pokes.iter().for_each(|(addr, value)| console.poke(*addr, *value));
            let (state, score) = (console.snapshot(), (*score, at as u64));
            Node { state, path: None, score, work: 0, load: Load::default(), reached: false }
        };
        changes.iter().enumerate().map(node).collect()
    }

    #[test]
    fn the_best_are_kept_once_and_not_all_in_one_place() {
        const X: u16 = more::SPRITE_X_POS as u16;
        let scores = |nodes: Vec<Node>| nodes.iter().map(|node| node.score.0).collect::<Vec<_>>();
        let crowd: &[Poked<'_>] = &[
            (3, &[(X, 0x10), (0, 3)]),
            (9, &[(X, 0x10), (0, 9)]),
            (8, &[(X, 0x11), (0, 9)]), // the same place for our purpose
            (9, &[(X, 0x10), (0, 9)]), // the same state
            (7, &[(X, 0x12)]),
            (1, &[(X, 0x80)]),
        ];
        // One of four may be from one place, unless there are too few others.
        assert_eq!(scores(best(nodes(crowd), 4)), [9, 8, 7, 1]);
        assert_eq!(scores(best(nodes(crowd), 2)), [9, 1]);
        assert_eq!(scores(best(nodes(crowd), 10)), [9, 8, 7, 3, 1]);
        assert!(best(Vec::new(), 10).is_empty());
    }

    #[test]
    fn the_buttons_come_out_in_order() {
        let mut node = nodes(&[(0, &[])]).remove(0);
        for round in 0..3 {
            node.path = Some(Arc::new(Path { before: node.path.take(), pads: vec![[round, 0], [round, 1]] }));
        }
        assert_eq!(node.pads(), [[0, 0], [0, 1], [1, 0], [1, 1], [2, 0], [2, 1]]);
    }
}
