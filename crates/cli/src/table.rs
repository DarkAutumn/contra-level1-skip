//! `table`: holds a table of facts about RAM against recorded play, at every instruction, and against made-up states that fit the table.
//!
//! The table is the head of a map as `docs/span-format.md` of ratnes describes it (`set`, `relation`, `fact`, `pair`), and the claim is in the words of the same
//! file, but that a set or a relation may stand in braces where its number would, as in the pieces that the map is searched from. Recorded play can only refute
//! a fact. So can the made-up states, and what they refute is less: that a fact follows from the table alone, not that it is true.
//!
//! Of the claim, `mark` isn't followed: the goals count from `CLEARED`, like the table.

use crate::{
    corpus::Input,
    in_parallel_on,
    options::{Failure, Options, read, write, wrong},
    symbols::Symbols,
};
use contra_core::{Console, MachineState, PowerOn, Probe, Rom, bus::State, hunt::Place, programs::Random};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write as _},
    sync::Arc,
};

/// Behind the second `jsr clear_memory` of the reset code: from here on the table has to hold.
const CLEARED: u16 = 0xC029;
/// `forever_loop`, from its first instruction to its last.
const IDLE: std::ops::RangeInclusive<u16> = 0xC057..=0xC05D;
/// `NMI_CHECK`.
const BUSY: usize = 0x1B;
/// A made-up state gets so many frames to come back to the idle loop. Loading graphics takes 10 at most.
const PATIENCE: usize = 24;
/// One in so many frames of an input gives a state to shake, and fewer of a long one: it gives at most `STATES`.
const EVERY: u64 = 7;
const STATES: usize = 512;

/// A set of bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Set([u64; 4]);

impl Set {
    const ALL: Self = Self([u64::MAX; 4]);

    const fn has(&self, value: u8) -> bool {
        self.0[value as usize >> 6] >> (value & 63) & 1 != 0
    }

    const fn add(&mut self, value: u8) {
        self.0[value as usize >> 6] |= 1 << (value & 63);
    }

    fn and(&self, other: &Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] & other.0[i]))
    }

    fn members(&self) -> impl Iterator<Item = u8> + '_ {
        (0..=255).filter(|value| self.has(*value))
    }

    /// One of its members by chance.
    fn pick(&self, random: &mut Random) -> Option<u8> {
        let count: u32 = self.0.iter().map(|bits| bits.count_ones()).sum();
        self.members().nth(random.below(u64::from(count).max(1)) as usize)
    }

    /// 0, 1 and FF, and where a run of members begins or ends.
    fn edges(&self) -> Self {
        let mut edges = Self::default();
        let has = |value: Option<u8>| value.is_some_and(|value| self.has(value));
        for value in self.members() {
            if matches!(value, 0 | 1 | 0xFF) || !has(value.checked_sub(1)) || !has(value.checked_add(1)) {
                edges.add(value);
            }
        }
        edges
    }

    /// `00,03,10-1F`, `~05,06` or `*`.
    fn parse(text: &str) -> Option<Self> {
        if text == "*" {
            return Some(Self::ALL);
        }
        let (not, list) = text.strip_prefix('~').map_or((false, text), |rest| (true, rest));
        let byte = |text: &str| hex(text, 2).map(|value| value as u8);
        let mut set = Self::default();
        for part in list.split(',') {
            let (from, to) = part.split_once('-').unwrap_or((part, part));
            let (from, to) = (byte(from)?, byte(to)?);
            (from <= to).then_some(())?;
            (from..=to).for_each(|value| set.add(value));
        }
        Some(if not { Self(set.0.map(|bits| !bits)) } else { set })
    }
}

impl fmt::Display for Set {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::ALL {
            return f.write_str("*");
        }
        let mut runs: Vec<(u8, u8)> = Vec::new();
        for value in self.members() {
            match runs.last_mut() {
                Some((_, to)) if value > 0 && *to == value - 1 => *to = value,
                _ => runs.push((value, value)),
            }
        }
        for (i, (from, to)) in runs.iter().enumerate() {
            let comma = if i > 0 { "," } else { "" };
            if from == to { write!(f, "{comma}{from:02X}")? } else { write!(f, "{comma}{from:02X}-{to:02X}")? }
        }
        Ok(())
    }
}

/// Which values of a second byte go with each value of the first.
type Relation = Vec<Set>;

fn relation(parts: &mut dyn Iterator<Item = &str>) -> Option<Relation> {
    let mut relation = vec![Set::default(); 256];
    for part in parts {
        let (first, second) = part.split_once(':')?;
        let second = Set::parse(second)?;
        for value in Set::parse(first)?.members() {
            second.members().for_each(|with| relation[usize::from(value)].add(with));
        }
    }
    Some(relation)
}

struct Pair {
    first: u16,
    second: u16,
    relation: usize,
    /// If one of these holds, the pair needn't.
    unless: Vec<(u16, Set)>,
}

impl Pair {
    /// All bytes that it speaks of, the two of the relation first.
    fn cells(&self) -> impl Iterator<Item = u16> + '_ {
        [self.first, self.second].into_iter().chain(self.unless.iter().map(|(cell, _)| *cell))
    }
}

/// The facts of a map's head.
struct Table {
    facts: Vec<Set>,
    named: Vec<bool>,
    relations: Vec<Relation>,
    /// Those that stood in braces, while the file is read.
    braced: Vec<Relation>,
    pairs: Vec<Pair>,
    /// For each byte the pairs that it is in.
    of: Vec<Vec<usize>>,
    /// Bytes that made-up states leave as they were.
    still: Vec<bool>,
    /// If all of the first hold, all of the second do.
    whens: Vec<(Vec<(u16, Set)>, Vec<(u16, Set)>)>,
}

/// A number of so many hexadecimal digits, and nothing else: `from_str_radix` alone would take a sign.
fn hex(text: &str, digits: usize) -> Option<u16> {
    (text.len() == digits && text.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| u16::from_str_radix(text, 16).ok())?
}

fn cell(text: &str) -> Option<u16> {
    hex(text, 4).filter(|cell| *cell < 0x800)
}

/// What stands between braces.
fn braced(text: &str) -> Option<&str> {
    text.strip_prefix('{')?.strip_suffix('}')
}

/// A set by its number, or itself in braces.
fn set_of(text: &str, sets: &[Set]) -> Option<Set> {
    braced(text).map_or_else(|| sets.get(text.parse::<usize>().ok()?).copied(), Set::parse)
}

/// `0010` or `0010-001F`.
fn cells(text: &str) -> Option<std::ops::RangeInclusive<u16>> {
    let (from, to) = text.split_once('-').unwrap_or((text, text));
    Some(cell(from)?..=cell(to)?).filter(|cells| !cells.is_empty())
}

impl Table {
    fn empty() -> Self {
        Self {
            facts: vec![Set::ALL; 0x800],
            named: vec![false; 0x800],
            relations: Vec::new(),
            braced: Vec::new(),
            pairs: Vec::new(),
            of: vec![Vec::new(); 0x800],
            still: vec![false; 0x800],
            whens: Vec::new(),
        }
    }

    fn read(path: &str) -> Result<Self, Failure> {
        let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
        let mut sets = vec![Set::ALL];
        let mut table = Self::empty();
        for (number, line) in text.lines().enumerate() {
            let words: Vec<_> = line.split('#').next().unwrap_or("").split_whitespace().collect();
            if words.first() == Some(&"contract") {
                break;
            }
            table.line(&words, &mut sets).ok_or_else(|| wrong(format!("{path}:{}: not a line of a table: {line}", number + 1)))?;
        }
        let known = table.relations.len();
        for pair in table.pairs.iter_mut().filter(|pair| pair.relation >= known) {
            pair.relation = known + (usize::MAX - pair.relation);
        }
        table.relations.append(&mut table.braced);
        Ok(table)
    }

    fn line(&mut self, words: &[&str], sets: &mut Vec<Set>) -> Option<()> {
        match *words {
            [] | ["span-map", "1"] => (),
            ["set", number, set] => {
                (number.parse() == Ok(sets.len())).then_some(())?;
                sets.push(Set::parse(set)?);
            }
            ["relation", number, ref parts @ ..] if !parts.is_empty() => {
                (number.parse() == Ok(self.relations.len())).then_some(())?;
                self.relations.push(relation(&mut parts.iter().copied())?);
            }
            ["fact", fact] => {
                let (at, set) = fact.split_once('=')?;
                let set = set_of(set, sets)?;
                for cell in cells(at)? {
                    (!std::mem::replace(&mut self.named[usize::from(cell)], true)).then_some(())?;
                    self.facts[usize::from(cell)] = set;
                }
            }
            ["pair", first, second, number, ref rest @ ..] => {
                let unless = match rest {
                    [] => Vec::new(),
                    ["unless", conditions @ ..] if matches!(conditions.len(), 1 | 2) => conditions
                        .iter()
                        .map(|word| word.split_once('=').and_then(|(at, set)| Some((cell(at)?, set_of(set, sets)?))))
                        .collect::<Option<Vec<_>>>()?,
                    _ => return None,
                };
                let number = match braced(number) {
                    // It gets a number behind those of the file, which count on: see `read`.
                    Some(parts) => {
                        self.braced.push(relation(&mut parts.split(';'))?);
                        usize::MAX - (self.braced.len() - 1)
                    }
                    None => number.parse().ok().filter(|number| *number < self.relations.len())?,
                };
                let pair = Pair { first: cell(first)?, second: cell(second)?, relation: number, unless };
                for cell in pair.cells().collect::<BTreeSet<_>>() {
                    self.of[usize::from(cell)].push(self.pairs.len());
                }
                self.pairs.push(pair);
            }
            // Words of a map's head that say nothing of what RAM holds.
            ["floor" | "split", _, ..] => (),
            // Neither this nor the next is a word of a map: they are for `--rest` only.
            ["when", ref rest @ ..] => {
                let bar = rest.iter().position(|word| *word == "|")?;
                let list = |words: &[&str]| words.iter().map(|word| word.split_once('=').and_then(|(at, set)| Some((cell(at)?, Set::parse(set)?)))).collect::<Option<Vec<_>>>();
                self.whens.push((list(&rest[..bar])?, list(&rest[bar + 1..])?));
            }
            ["still", still] => cells(still)?.for_each(|cell| self.still[usize::from(cell)] = true),
            _ => return None,
        }
        Some(())
    }

    /// Whether one of its conditions frees the pair, with RAM as `get` has it.
    fn freed(pair: &Pair, get: impl Fn(u16) -> u8) -> bool {
        pair.unless.iter().any(|(cell, set)| set.has(get(*cell)))
    }

    fn pair_holds(&self, pair: &Pair, get: impl Fn(u16) -> u8) -> bool {
        self.relations[pair.relation][usize::from(get(pair.first))].has(get(pair.second)) || Self::freed(pair, get)
    }

    /// Whether a fact of any kind names this byte.
    fn speaks_of(&self, at: usize) -> bool {
        self.named[at] || !self.of[at].is_empty() || self.whens.iter().any(|(given, then)| given.iter().chain(then).any(|(cell, _)| usize::from(*cell) == at))
    }

    /// The first `when` that doesn't hold.
    fn when_broken(&self, ram: &[u8]) -> Option<usize> {
        let hold = |all: &[(u16, Set)]| all.iter().all(|(at, set)| set.has(ram[usize::from(*at)]));
        self.whens.iter().position(|(given, then)| hold(given) && !hold(then))
    }

    /// The values that a byte may take beside those that are `settled` already.
    fn allowed(&self, at: usize, ram: &[u8], settled: &[bool]) -> Set {
        let mut set = self.facts[at];
        // A pair with a byte that is still to be chosen is left to that one's turn.
        for pair in self.of[at].iter().map(|i| &self.pairs[*i]).filter(|pair| pair.cells().all(|cell| usize::from(cell) == at || settled[usize::from(cell)])) {
            let mut fits = Set::default();
            let with = |value: u8| move |cell: u16| if usize::from(cell) == at { value } else { ram[usize::from(cell)] };
            (0..=255).filter(|value| self.pair_holds(pair, with(*value))).for_each(|value| fits.add(value));
            set = set.and(&fits);
        }
        set
    }
}

/// What a condition of a stop is about.
#[derive(Clone, Copy)]
enum At {
    A,
    X,
    Y,
    /// The stack pointer. Only the condition of a claim's stop may ask for it.
    S,
    Cell(u16),
    /// The byte at this base plus X.
    Far(u16),
}

impl At {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "A" => Self::A,
            "X" => Self::X,
            "Y" => Self::Y,
            _ => match text.strip_suffix("+X") {
                Some(base) => Self::Far(cell(base)?),
                None => Self::Cell(cell(text)?),
            },
        })
    }

    fn value(self, state: &State) -> u8 {
        match self {
            Self::A => state.cpu.acc,
            Self::X => state.cpu.x,
            Self::Y => state.cpu.y,
            Self::S => state.cpu.sp,
            Self::Cell(cell) => state.wram[usize::from(cell)],
            Self::Far(base) => state.wram[usize::from(base + u16::from(state.cpu.x)) & 0x7FF],
        }
    }
}

type Conditions = Vec<(At, Set)>;

struct Stop {
    line: String,
    pc: u16,
    when: Conditions,
    /// What has to hold there: if all of the first, then all of the second.
    shows: Vec<(Conditions, Conditions)>,
}

struct Claim {
    deep: Option<(u16, u8)>,
    stops: Vec<Stop>,
    goals: Vec<Conditions>,
}

fn conditions(words: &[&str]) -> Option<Conditions> {
    words.iter().map(|word| word.split_once('=').and_then(|(at, set)| Some((At::parse(at)?, Set::parse(set)?)))).collect()
}

fn hold(all: &Conditions, state: &State) -> bool {
    all.iter().all(|(at, set)| set.has(at.value(state)))
}

/// Those of a stop, where `S=SET` is allowed too.
fn stop_conditions(words: &[&str]) -> Option<Conditions> {
    words
        .iter()
        .map(|word| match word.strip_prefix("S=") {
            Some(set) => Some((At::S, Set::parse(set)?)),
            None => conditions(&[*word])?.pop(),
        })
        .collect()
}

impl Claim {
    fn read(path: &str) -> Result<Self, Failure> {
        let text = String::from_utf8(read(path)?).map_err(|_| wrong(format!("{path}: not text")))?;
        let mut claim = Self { deep: None, stops: Vec::new(), goals: Vec::new() };
        for (number, line) in text.lines().enumerate() {
            let words: Vec<_> = line.split('#').next().unwrap_or("").split_whitespace().collect();
            claim.line(&words).ok_or_else(|| wrong(format!("{path}:{}: not a line of a claim: {line}", number + 1)))?;
        }
        Ok(claim)
    }

    fn line(&mut self, words: &[&str]) -> Option<()> {
        let pc = |text: &str| hex(text, 4);
        match *words {
            [] | ["span-claim", "1"] | ["conflicts", _] | ["mark", _] => (),
            ["deep", at, low] => {
                let low = hex(low, 2)? as u8;
                self.deep = Some((pc(at)?, low)).filter(|_| low > 0);
            }
            ["goal", ref rest @ ..] => self.goals.push(conditions(rest)?),
            ["stop", at, ref rest @ ..] => {
                self.stops.push(Stop { line: words.join(" "), pc: pc(at)?, when: stop_conditions(rest)?, shows: Vec::new() });
            }
            ["show", ref rest @ ..] => {
                let bar = rest.iter().position(|word| *word == "|")?;
                self.stops.last_mut()?.shows.push((conditions(&rest[..bar])?, conditions(&rest[bar + 1..])?));
            }
            _ => return None,
        }
        Some(())
    }

    /// The name of the stop where the CPU is, if it is at one.
    fn stop(&self, state: &State) -> Option<(String, bool)> {
        if self.deep.is_some_and(|(pc, low)| state.cpu.pc == pc && state.cpu.sp < low) {
            return Some(("deep".to_owned(), true));
        }
        let stop = self.stops.iter().find(|stop| stop.pc == state.cpu.pc && hold(&stop.when, state))?;
        let shown = stop.shows.iter().all(|(given, then)| !hold(given, state) || hold(then, state));
        Some((stop.line.clone(), shown))
    }
}

/// What can be broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Fact {
    Cell(u16),
    Pair(u16, u16),
    /// The same, of the facts that hold at rest.
    RestCell(u16),
    RestPair(u16, u16),
    /// The first byte that a `when` speaks of, of the facts that hold at rest.
    When(u16),
    /// The CPU runs what is no instruction of the program.
    Wild,
    /// A goal of the claim holds. The first value is its number.
    Goal,
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cell(at) => write!(f, "fact {at:04X}"),
            Self::Pair(a, b) => write!(f, "pair {a:04X} {b:04X}"),
            Self::RestCell(at) => write!(f, "rest fact {at:04X}"),
            Self::RestPair(a, b) => write!(f, "rest pair {a:04X} {b:04X}"),
            Self::When(at) => write!(f, "rest when {at:04X}"),
            Self::Wild => f.write_str("wild PC"),
            Self::Goal => f.write_str("goal"),
        }
    }
}

/// The first time that a fact failed, and how often it did.
#[derive(Debug, Clone, Copy)]
struct Broken {
    /// How many others broke before it.
    order: usize,
    count: u64,
    frame: u64,
    place: Place,
    /// The value, or both values of a pair.
    values: (u8, u8),
}

/// What is written down beside what breaks. It takes memory for each input.
#[derive(Debug, Clone, Copy, Default)]
struct Notes {
    /// The values of each byte and each pair.
    values: bool,
    /// The indexes of each instruction.
    places: bool,
}

struct Watch {
    claim: Arc<Claim>,
    table: Arc<Table>,
    rest: Arc<Table>,
    program: Arc<Program>,
    /// The frame from which the table has to hold: RAM is cleared.
    on: Option<u64>,
    /// Whether a place that is no instruction ends the watch, as it does for made-up states.
    wary: bool,
    stopped: Option<(String, bool, u64)>,
    broken: BTreeMap<Fact, Broken>,
    seen: Vec<Set>,
    /// For each relation of the table, what the pairs that use it were.
    related: Vec<Relation>,
    indexes: Vec<Set>,
    at: Place,
    sp: u8,
    /// Who wrote each byte last, and as which write of all: 0 is never.
    writer: Vec<(Place, u64)>,
    writes: u64,
    notes: Notes,
    /// The cycle in which the first instruction of the handler at work ran, and whether it is one for a frame that runs over.
    began: Option<(u64, bool)>,
    /// The most cycles from there to each of `ENDS`, and the frame.
    longest: [(u64, u64); ENDS.len()],
    /// How often the next NMI came before the last of them.
    caught: u64,
}

/// The start of the interrupt handler.
const HANDLER: u16 = 0xC060;

/// Ends of the work that no further NMI may come into: the place, whether it belongs to the handler of a frame that runs over, and what is done there.
const ENDS: [(u16, bool, &str); 3] = [(0xC090, false, "the list is drawn"), (0xC09A, false, "the sound is done"), (0xC0D1, true, "the sound is done, in a frame that runs over")];

/// The program and where its instructions begin.
struct Program {
    rom: Arc<Rom>,
    symbols: Symbols,
}

impl Watch {
    fn new(claim: &Arc<Claim>, table: &Arc<Table>, rest: &Arc<Table>, program: &Arc<Program>, notes: Notes) -> Self {
        Self {
            claim: claim.clone(),
            table: table.clone(),
            rest: rest.clone(),
            program: program.clone(),
            on: None,
            wary: false,
            stopped: None,
            broken: BTreeMap::new(),
            seen: if notes.values { vec![Set::default(); 0x800] } else { Vec::new() },
            related: if notes.values { vec![vec![Set::default(); 256]; table.relations.len()] } else { Vec::new() },
            indexes: if notes.places { vec![Set::default(); 0x2_0000] } else { Vec::new() },
            at: Place::default(),
            sp: 0,
            writer: vec![Default::default(); 0x800],
            writes: 0,
            notes,
            began: None,
            longest: Default::default(),
            caught: 0,
        }
    }

    fn breaks(&mut self, fact: Fact, frame: u64, place: Place, values: (u8, u8)) {
        let order = self.broken.len();
        self.broken.entry(fact).or_insert(Broken { order, count: 0, frame, place, values }).count += 1;
    }

    /// Looks at every byte.
    fn whole(&mut self, ram: &[u8], frame: u64) {
        let table = self.table.clone();
        for at in 0..0x800 {
            if !table.facts[at].has(ram[at]) {
                self.breaks(Fact::Cell(at as u16), frame, self.at, (ram[at], 0));
            }
            if self.notes.values {
                self.seen[at].add(ram[at]);
            }
        }
        for pair in &table.pairs {
            self.pair(&table, pair, |cell| ram[usize::from(cell)], frame);
        }
    }

    fn pair(&mut self, table: &Table, pair: &Pair, get: impl Fn(u16) -> u8, frame: u64) {
        let (first, second) = (get(pair.first), get(pair.second));
        if self.notes.values && !Table::freed(pair, &get) {
            self.related[pair.relation][usize::from(first)].add(second);
        }
        if !table.pair_holds(pair, get) {
            self.breaks(Fact::Pair(pair.first, pair.second), frame, self.at, (first, second));
        }
    }

    /// Who wrote last to one of these bytes.
    fn last(&self, cells: impl Iterator<Item = u16>) -> Place {
        cells.map(|cell| self.writer[usize::from(cell)]).max_by_key(|(_, write)| *write).map_or_else(Place::default, |(place, _)| place)
    }

    /// The facts at rest, which name whoever wrote last to one of the bytes that they speak of.
    fn at_rest(&mut self, ram: &[u8], frame: u64) {
        let rest = self.rest.clone();
        for at in (0..0x800).filter(|at| !rest.facts[*at].has(ram[*at])) {
            self.breaks(Fact::RestCell(at as u16), frame, self.writer[at].0, (ram[at], 0));
        }
        for pair in &rest.pairs {
            let get = |cell: u16| ram[usize::from(cell)];
            if !rest.pair_holds(pair, get) {
                self.breaks(Fact::RestPair(pair.first, pair.second), frame, self.last(pair.cells()), (get(pair.first), get(pair.second)));
            }
        }
        if let Some(when) = rest.when_broken(ram) {
            let (given, then) = &rest.whens[when];
            let at = then[0].0;
            self.breaks(Fact::When(at), frame, self.last(given.iter().chain(then).map(|(cell, _)| *cell)), (ram[usize::from(at)], 0));
        }
    }

    fn idle(&self) -> bool {
        IDLE.contains(&self.at.pc)
    }
}

impl Probe for Watch {
    fn blind(&self) -> bool {
        true
    }

    /// The skip changes the byte without a write that is seen here.
    fn skips(&self, stir: u8) -> bool {
        let at = usize::from(stir);
        !self.notes.values && !self.table.speaks_of(at) && !self.rest.speaks_of(at)
    }

    fn instruction(&mut self, state: &State) {
        let before = self.at;
        let pc = state.cpu.pc;
        self.at = Place { bank: if pc < 0x8000 { 0 } else if pc < 0xC000 { state.bank } else { 7 }, pc };
        self.sp = state.cpu.sp;
        let frame = state.ppu.frame_number();
        if self.stopped.is_some() {
            return;
        }
        if self.on.is_none() {
            if pc != CLEARED {
                return;
            }
            self.on = Some(frame);
            self.whole(&state.wram[0..0x800], frame);
        }
        if pc == HANDLER {
            self.caught += u64::from(self.began.is_some());
            self.began = Some((state.cpu.cycle, state.wram[BUSY] != 0));
        } else if let Some((from, lag)) = self.began
            && let Some(end) = ENDS.iter().position(|end| (end.0, end.1) == (pc, lag))
        {
            self.longest[end] = self.longest[end].max((state.cpu.cycle - from, frame));
            if pc != ENDS[0].0 {
                self.began = None;
            }
        }
        let offset = self.at.offset();
        if self.wary && !offset.is_some_and(|offset| self.program.symbols.code[offset]) {
            self.breaks(Fact::Wild, frame, before, (pc as u8, (pc >> 8) as u8));
            self.stopped = Some(("wild".to_owned(), true, frame));
            return;
        }
        if let Some((stop, shown)) = self.claim.stop(state) {
            self.stopped = Some((stop, shown, frame));
            return;
        }
        if self.notes.places
            && let Some(offset) = offset
        {
            let index = match index(self.program.rom.prg()[offset]) {
                Some(true) => state.cpu.x,
                Some(false) => state.cpu.y,
                // So that it's known to have run.
                None => 0,
            };
            self.indexes[offset].add(index);
        }
        if pc == *IDLE.start() && state.wram[BUSY] == 0 {
            self.at_rest(&state.wram[0..0x800], frame);
        }
    }

    fn ram_write(&mut self, state: &State, addr: u16, value: u8) {
        if self.on.is_none() || self.stopped.is_some() {
            return;
        }
        let (at, frame) = (usize::from(addr), state.ppu.frame_number());
        self.writes += 1;
        self.writer[at] = (self.at, self.writes);
        if self.notes.values {
            self.seen[at].add(value);
        }
        if !self.table.facts[at].has(value) {
            self.breaks(Fact::Cell(addr), frame, self.at, (value, 0));
        }
        for goal in &goals(&self.claim, state, addr, value) {
            self.breaks(Fact::Goal, frame, self.at, (*goal, value));
        }
        if self.table.of[at].is_empty() {
            return;
        }
        let table = self.table.clone();
        for pair in table.of[at].iter().map(|i| &table.pairs[*i]) {
            let get = |cell: u16| if cell == addr { value } else { state.wram[usize::from(cell)] };
            self.pair(&table, pair, get, frame);
        }
    }
}

/// The numbers of the goals that hold once `value` stands at `addr`.
fn goals(claim: &Claim, state: &State, addr: u16, value: u8) -> Vec<u8> {
    let holds = |(at, set): &(At, Set)| match at {
        At::Cell(cell) if *cell == addr => set.has(value),
        _ => set.has(at.value(state)),
    };
    (0..).zip(&claim.goals).filter(|(_, goal)| goal.iter().all(holds)).map(|(number, _)| number).collect()
}

/// Whether an official opcode takes an index: X is `true`, Y `false`.
const fn index(opcode: u8) -> Option<bool> {
    match opcode {
        0x96 | 0xB6 | 0xBE => Some(false),
        _ => match opcode & 0x1F {
            0x01 | 0x15 | 0x16 | 0x1D | 0x1E => Some(true),
            0x14 if matches!(opcode, 0x94 | 0xB4) => Some(true),
            0x1C if opcode == 0xBC => Some(true),
            0x11 | 0x19 => Some(false),
            _ => None,
        },
    }
}

/// What one input showed.
struct Played {
    name: String,
    frames: u64,
    /// The frame from which the table had to hold.
    on: Option<u64>,
    stopped: Option<(String, bool, u64)>,
    broken: BTreeMap<Fact, Broken>,
    seen: Vec<Set>,
    related: Vec<Relation>,
    indexes: Vec<Set>,
    longest: [(u64, u64); ENDS.len()],
    caught: u64,
    /// States at rest, to shake.
    states: Vec<MachineState>,
}

fn play(input: &Input, watch: Watch, rom: &Arc<Rom>, wants_states: bool) -> Result<Played, Failure> {
    let mut played = None;
    let (mut states, mut frames, mut every) = (Vec::new(), 0, EVERY);
    let ended = input.run_with(rom, u64::MAX, watch, |console, _| {
        let watch = console.probe();
        frames = console.frame();
        if wants_states && watch.on.is_some() && watch.stopped.is_none() && frames % every == 0 && watch.idle() && watch.sp == 0xFF && console.ram()[BUSY] == 0 {
            states.push(console.snapshot());
            if states.len() == STATES {
                every *= 2;
                states.retain(|state: &MachineState| state.frame() % every == 0);
            }
        }
        let take = |set: &Vec<Set>| set.clone();
        // The console goes with its last frame, so the last one asked for has it all.
        if watch.stopped.is_some() || frames == input.frames() {
            played = Some((watch.on, watch.stopped.clone(), watch.broken.clone(), take(&watch.seen), watch.related.clone(), take(&watch.indexes), watch.longest, watch.caught));
            return Err(wrong("done"));
        }
        Ok(())
    });
    match (ended, played) {
        (_, Some((on, stopped, broken, seen, related, indexes, longest, caught))) => {
            Ok(Played { name: input.name.clone(), frames, on, stopped, broken, seen, related, indexes, longest, caught, states })
        }
        (Err(why), None) => Err(why),
        (Ok(()), None) => Err(wrong(format!("{}: no frames", input.name))),
    }
}

/// How such a run ended.
enum End {
    /// The game waits again, and nothing broke.
    Rests,
    /// At a stop of the claim.
    Stopped,
    /// Not in all the frames that it had.
    Late,
    Broke(Fact, Broken),
}

/// One run from a made-up state.
struct Trial<'a> {
    state: &'a MachineState,
    pads: u64,
}

impl Trial<'_> {
    /// Runs until the game rests again, and gives the first fact that broke.
    fn run(&self, console: &mut Console<Watch>, changes: &[(u16, u8)]) -> Option<(Fact, Broken)> {
        match self.end(console, changes) {
            End::Broke(fact, broken) => Some((fact, broken)),
            _ => None,
        }
    }

    fn end(&self, console: &mut Console<Watch>, changes: &[(u16, u8)]) -> End {
        console.restore(self.state);
        changes.iter().for_each(|(at, value)| console.poke(*at, *value));
        let watch = console.probe_mut();
        (watch.on, watch.stopped) = (Some(0), None);
        watch.broken.clear();
        // Else a fact at rest would be laid to someone of the trial before.
        watch.writer.fill(Default::default());
        watch.writes = 0;
        let mut random = Random::new(self.pads);
        let held = [random.byte(), random.byte()];
        for frame in 0..PATIENCE {
            let jammed = console.run_frame(held, false).is_err();
            let watch = console.probe();
            if let Some((fact, broken)) = watch.broken.iter().min_by_key(|(_, broken)| broken.order) {
                return End::Broke(*fact, *broken);
            }
            if jammed || watch.stopped.is_some() {
                return End::Stopped;
            }
            if frame > 0 && watch.idle() && watch.sp == 0xFF && console.ram()[BUSY] == 0 {
                return End::Rests;
            }
        }
        End::Late
    }

    /// Takes away changes as long as the same fact breaks at the same place.
    fn shrink(&self, console: &mut Console<Watch>, mut changes: Vec<(u16, u8)>, want: (Fact, Place), tables: [&Table; 2]) -> Vec<(u16, u8)> {
        let mut parts = 2;
        while changes.len() > 1 {
            let size = changes.len().div_ceil(parts);
            let shorter = (0..changes.len()).step_by(size).find_map(|from| {
                let mut rest = changes.clone();
                rest.drain(from..(from + size).min(changes.len()));
                let same = fits(self.state.ram(), &rest, tables)
                    && self.run(console, &rest).is_some_and(|(fact, broken)| (fact, broken.place) == want);
                same.then_some(rest)
            });
            match shorter {
                Some(rest) => (changes, parts) = (rest, (parts - 1).max(2)),
                None if size == 1 => break,
                None => parts = (parts * 2).min(changes.len()),
            }
        }
        changes
    }
}

/// Whether RAM with these changes fits both tables.
fn fits(ram: &[u8; 0x800], changes: &[(u16, u8)], tables: [&Table; 2]) -> bool {
    let mut new = *ram;
    changes.iter().for_each(|(at, value)| new[usize::from(*at)] = *value);
    tables.iter().all(|table| {
        (0..0x800).all(|at| table.facts[at].has(new[at]))
            && table.pairs.iter().all(|pair| table.pair_holds(pair, |cell| new[usize::from(cell)]))
            && table.when_broken(&new).is_none()
    })
}

/// RAM that fits both tables, by chance. Gives what is other than in `ram`, or nothing if the chosen bytes left none for another.
fn made_up(ram: &[u8; 0x800], tables: [&Table; 2], random: &mut Random) -> Option<Vec<(u16, u8)>> {
    let mut new = *ram;
    let mut settled = vec![false; 0x800];
    let share = [16, 64, 256][random.below(3) as usize];
    let mut changes = Vec::new();
    for at in 0..0x800 {
        let allowed = tables[0].allowed(at, &new, &settled).and(&tables[1].allowed(at, &new, &settled));
        settled[at] = true;
        if allowed.has(ram[at]) && (tables[1].still[at] || random.below(256) >= share) {
            continue;
        }
        new[at] = if random.below(2) == 0 {
            allowed.pick(random)?
        } else {
            // Code asks for these values, and an even choice seldom has them.
            allowed.edges().pick(random)?
        };
        if new[at] != ram[at] {
            changes.push((at as u16, new[at]));
        }
    }
    tables.iter().all(|table| table.when_broken(&new).is_none()).then_some(changes)
}

/// What made-up states showed: for each fact and place how often, and the fewest changes that do it.
type Shaken = BTreeMap<(Fact, Place), (u64, (u8, u8), String, Vec<(u16, u8)>)>;

fn shake(options: &Options, states: &[(String, u64, MachineState)], watch: &(impl Fn() -> Watch + Sync), program: &Program, trials: u64) -> Shaken {
    /// So many are made with one row of random numbers, whichever thread has them.
    const BLOCK: u64 = 512;
    let blocks: Vec<u64> = (0..trials.div_ceil(BLOCK)).collect();
    let seed = options.seed.unwrap_or(1);
    let done = in_parallel_on(options.jobs.unwrap_or(6), &blocks, |block| {
        let mut console = Console::with_probe(program.rom.clone(), PowerOn::default(), watch());
        console.probe_mut().wary = true;
        let tables = (console.probe().table.clone(), console.probe().rest.clone());
        let (mut found, mut ends) = (Shaken::new(), [0u64; 4]);
        let mut random = Random::new(seed << 40 | block << 1 | 1);
        for _ in 0..BLOCK.min(trials - block * BLOCK) {
            let (name, frame, state) = &states[random.below(states.len() as u64) as usize];
            let Some(changes) = made_up(state.ram(), [&tables.0, &tables.1], &mut random) else { continue };
            let trial = Trial { state, pads: u64::from(random.byte()) << 8 | u64::from(random.byte()) };
            let (fact, broken) = match trial.end(&mut console, &changes) {
                End::Broke(fact, broken) => (fact, broken),
                End::Rests => { ends[0] += 1; continue }
                End::Stopped => { ends[1] += 1; continue }
                End::Late => { ends[2] += 1; continue }
            };
            ends[3] += 1;
            let key = (fact, broken.place);
            if let Some((count, ..)) = found.get_mut(&key) {
                *count += 1;
                // Another example now and then: a shorter one says more.
                if !count.is_power_of_two() {
                    continue;
                }
            }
            let fewest = if options.has("no-shrink") { changes } else { trial.shrink(&mut console, changes, key, [&tables.0, &tables.1]) };
            let entry = found.entry(key).or_insert((1, broken.values, format!("{name} {frame}"), fewest.clone()));
            if fewest.len() < entry.3.len() {
                (entry.1, entry.2, entry.3) = (broken.values, format!("{name} {frame}"), fewest);
            }
        }
        (found, ends)
    });
    let mut all = Shaken::new();
    let sum = |i: usize| done.iter().map(|(_, ends)| ends[i]).sum::<u64>();
    println!("{} came to rest again, {} came to a stop, {} did neither in {PATIENCE} frames, {} broke something. The others didn't fit", sum(0), sum(1), sum(2), sum(3));
    for (key, (count, values, from, changes)) in done.into_iter().flat_map(|(found, _)| found) {
        let entry = all.entry(key).or_insert((0, values, from.clone(), changes.clone()));
        entry.0 += count;
        if changes.len() < entry.3.len() {
            (entry.1, entry.2, entry.3) = (values, from, changes);
        }
    }
    all
}

/// The indexed instructions that ran, a line each, and all others that ran with `-`.
fn places(indexes: &[Set], program: &Program) -> String {
    let mut out = "# place\troutine\tindexes\n".to_owned();
    for (offset, seen) in indexes.iter().enumerate().filter(|(_, seen)| **seen != Set::default()) {
        let bank = (offset >> 14) as u8;
        let at = Place { bank, pc: (offset & 0x3FFF) as u16 | if bank == 7 { 0xC000 } else { 0x8000 } };
        let shown = if index(program.rom.prg()[offset]).is_some() { seen.to_string() } else { "-".to_owned() };
        writeln!(out, "{at}\t{}\t{shown}", program.symbols.routine(at)).expect("a string takes it");
    }
    out
}

/// `contra table`.
pub fn table(options: &Options) -> Result<(), Failure> {
    let [claim, table, seeds] = options.only(&["rest", "seen", "places", "jobs", "shake", "seed", "no-shrink"])?;
    let (claim, table) = (Arc::new(Claim::read(claim)?), Arc::new(Table::read(table)?));
    let rest = Arc::new(options.rest.as_deref().map(Table::read).transpose()?.unwrap_or_else(Table::empty));
    let program = Arc::new(Program { rom: options.rom()?, symbols: Symbols::read("nes-contra-us/contra.dbg")? });
    let inputs = if seeds.ends_with(".pads") { vec![Input::file(seeds)?] } else { Input::all(seeds)?.0 };
    let notes = Notes { values: options.seen.is_some(), places: options.places.is_some() };
    let watch = |notes| Watch::new(&claim, &table, &rest, &program, notes);

    let played = in_parallel_on(options.jobs.unwrap_or(6), &inputs, |input| play(input, watch(notes), &program.rom, options.shake.is_some()));
    let played = played.into_iter().collect::<Result<Vec<_>, _>>()?;
    let mut broken = 0;
    let mut stops = BTreeMap::new();
    for one in &played {
        let how = match &one.stopped {
            Some((stop, shown, frame)) => format!("{stop}, in frame {frame}{}", if *shown { "" } else { ", BUT WHAT IT HAS TO SHOW FAILS" }),
            None => format!("none in {} frames", one.frames),
        };
        *stops.entry(one.stopped.as_ref().map_or("none", |(stop, ..)| stop)).or_insert(0) += 1;
        let from = one.on.map_or_else(|| "THE TABLE NEVER BEGAN TO HOLD".to_owned(), |frame| format!("the table holds from frame {frame}"));
        println!("{}: {from}, first stop: {how}", one.name);
        for (fact, Broken { count, frame, place, values, .. }) in &one.broken {
            println!("  broken: {fact}, {count} times, first in frame {frame} at {place} ({}) with {:02X} {:02X}", program.symbols.routine(*place), values.0, values.1);
        }
        broken += one.broken.len() + usize::from(one.stopped.as_ref().is_some_and(|(_, shown, _)| !shown)) + usize::from(one.on.is_none());
    }
    let frames: u64 = played.iter().map(|one| one.stopped.as_ref().map_or(one.frames, |(_, _, frame)| *frame)).sum();
    println!("{} inputs, {frames} frames before the first stop, {broken} broken facts", played.len());
    stops.iter().for_each(|(stop, count)| println!("  {count} x {stop}"));
    for (end, (at, _, what)) in ENDS.iter().enumerate() {
        if let Some((cycles, frame, name)) = played.iter().map(|one| (one.longest[end].0, one.longest[end].1, &one.name)).max() {
            println!("At most {cycles} cycles from an NMI to {at:04X}, where {what}: {name}, frame {frame}");
        }
    }
    println!("{} NMIs came before that", played.iter().map(|one| one.caught).sum::<u64>());

    if let Some(path) = &options.seen {
        write(path, seen(&played, &table))?;
    }
    if let Some(path) = &options.places {
        let mut indexes = vec![Set::default(); 0x2_0000];
        for one in &played {
            indexes.iter_mut().zip(&one.indexes).for_each(|(all, one)| one.members().for_each(|value| all.add(value)));
        }
        write(path, places(&indexes, &program))?;
    }
    if let Some(trials) = options.shake {
        let states: Vec<_> = played.into_iter().flat_map(|one| one.states.into_iter().map(move |state| (one.name.clone(), state.frame(), state))).collect();
        if states.is_empty() {
            return Err(wrong("no input came to rest before its end or its first stop, so there is no state to shake"));
        }
        println!("{trials} made-up states from {}", states.len());
        for ((fact, place), (count, values, from, changes)) in shake(options, &states, &|| watch(Notes::default()), &program, trials) {
            let list: Vec<_> = changes.iter().take(12).map(|(at, value)| format!("{at:04X}={value:02X}")).collect();
            println!(
                "{fact} at {place} ({}): {count} times, {:02X} {:02X}, from {from} with {}{}",
                program.symbols.routine(place), values.0, values.1, list.join(" "), if changes.len() > 12 { " .." } else { "" }
            );
        }
    }
    if broken > 0 { Err(Failure::Differs("recorded play breaks the table, or never came to where it holds".to_owned())) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_read_as_it_is_written() {
        for (text, shown) in [("00,03,10-1F", "00,03,10-1F"), ("~01-FF", "00"), ("~00,FF", "01-FE"), ("*", "*"), ("00-FF", "*"), ("05,04,06", "04-06")] {
            let set = Set::parse(text).unwrap();
            assert_eq!(set.to_string(), shown, "{text}");
            assert_eq!(Set::parse(shown), Some(set), "{text}");
        }
        for wrong in ["", "10-0F", "1", "+5", "001", "00,", "00-", "0G", "{00}"] {
            assert_eq!(Set::parse(wrong), None, "{wrong}");
        }
    }

    /// Whatever is chosen byte by byte fits a pair with a condition, wherever its cells lie, and the condition is what frees it.
    #[test]
    fn made_up_ram_fits_a_pair_with_a_condition() {
        for [first, second, condition] in [[0x10, 0x20, 0x30], [0x30, 0x10, 0x20], [0x20, 0x30, 0x10]] {
            let mut table = Table::empty();
            table.pairs.push(Pair { first, second, relation: 0, unless: vec![(condition, Set::parse("07").unwrap())] });
            table.relations.push(relation(&mut ["00-7F:00-7F", "80-FF:80-FF"].into_iter()).unwrap());
            [first, second, condition].iter().for_each(|cell| table.of[usize::from(*cell)].push(0));
            let (mut random, rest, ram) = (Random::new(3), Table::empty(), [0; 0x800]);
            let mut freed = 0;
            for _ in 0..3000 {
                let Some(changes) = made_up(&ram, [&table, &rest], &mut random) else { continue };
                assert!(fits(&ram, &changes, [&table, &rest]));
                let value = |at: u16| changes.iter().find(|(cell, _)| *cell == at).map_or(0, |(_, value)| *value);
                freed += u32::from((value(first) ^ value(second)) & 0x80 != 0);
            }
            assert!(freed > 0, "no state was free by its condition: {first:X} {second:X} {condition:X}");
        }
    }
}

/// The values that each byte took, and for each relation what its pairs were.
fn seen(played: &[Played], table: &Table) -> String {
    let mut out = String::new();
    for at in 0..0x800 {
        let mut all = Set::default();
        played.iter().flat_map(|one| one.seen[at].members().collect::<Vec<_>>()).for_each(|value| all.add(value));
        writeln!(out, "seen {at:04X} {all}").expect("a string takes it");
    }
    for relation in 0..table.relations.len() {
        for first in 0..=255 {
            let with: BTreeSet<u8> = played.iter().flat_map(|one| one.related[relation][first].members().collect::<Vec<_>>()).collect();
            if !with.is_empty() {
                let mut set = Set::default();
                with.into_iter().for_each(|value| set.add(value));
                writeln!(out, "related {relation} {first:02X}:{set} of {}", table.relations[relation][first]).expect("a string takes it");
            }
        }
    }
    out
}
