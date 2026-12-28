//! `states`: the library of saved states. The states are never kept, only how to make them: a table names the input of the corpus and the frame of each.

use crate::{
    corpus::{Input, Ram, ram},
    in_parallel,
    options::{Failure, Options, pads_text, read, write, wrong},
    search::{Part, more},
};
use contra_core::{MachineState, Rom};
use std::{fmt::Write as _, fs, path::Path, sync::Arc};

const COLUMNS: &str = "# name\tinput\tframe\twhat it shows\tdigest\twhat the RAM says";
/// Those that say how to make a state. The rest is what came out.
const GIVEN: usize = 4;

/// A line of the table.
pub struct Entry {
    pub name: String,
    /// The input of the corpus that leads there.
    pub input: String,
    frame: u64,
    given: String,
}

impl Entry {
    fn parse(line: &str) -> Option<Self> {
        let columns: Vec<_> = line.split('\t').take(GIVEN).collect();
        let [name, input, frame, _] = columns[..] else { return None };
        // It becomes the name of a file.
        let plain = !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
        let frame = frame.parse().ok()?;
        plain.then(|| Self { name: name.to_owned(), input: input.to_owned(), frame, given: columns.join("\t") })
    }
}

/// What can be read off a state, so that a line of the table can't claim what isn't so.
fn facts(ram: &Ram) -> String {
    let players = 1 + usize::from(ram[ram::PLAYER_MODE]);
    let mut text = format!(
        "{players}P $18={:02X} $1B={:02X} $1C={:02X} $25={:02X} $2C={:02X} $2D={:02X} $30={:02X} $3B={:02X}, screen {:02X}:{:02X}",
        ram[ram::GAME_ROUTINE],
        ram[ram::NMI_CHECK],
        ram[ram::DEMO_MODE],
        ram[ram::PAUSE_STATE],
        ram[ram::LEVEL_ROUTINE],
        ram[more::END_LEVEL_ROUTINE],
        ram[ram::CURRENT_LEVEL],
        ram[more::BOSS_DEFEATED_FLAG],
        ram[more::LEVEL_SCREEN],
        ram[more::LEVEL_SCREEN + 1],
    );
    let mut say = |what: std::fmt::Arguments<'_>| text.write_fmt(what).expect("a string takes it");
    for player in 0..players {
        let at = |base: usize| ram[base + player];
        say(format_args!(", player {} state {} lives {}", player + 1, at(more::PLAYER_STATE), at(ram::NUM_LIVES)));
        if at(ram::GAME_OVER_STATUS) != 0 {
            say(format_args!(" over"));
        }
    }
    // As long as the door's slot is in use, so also while everything explodes.
    if ram[ram::CURRENT_LEVEL] == 0 && Part::Door.slot(ram).is_some() {
        say(format_args!(", HP/routine"));
        for (name, part) in ["left", "right", "sniper", "door"].iter().zip(Part::ALL) {
            match part.slot(ram) {
                Some(slot) => {
                    say(format_args!(" {name} {}/{}", ram[more::ENEMY_HP + slot], ram[more::ENEMY_ROUTINE + slot]));
                }
                None => say(format_args!(" {name} gone")),
            }
        }
    }
    text
}

/// Plays one input up to the last frame that is wanted, and gives the state after each frame.
fn collect(input: &Input, wanted: &[&Entry], rom: &Arc<Rom>, folder: &str) -> Result<Vec<MachineState>, Failure> {
    let mut found = vec![None; wanted.len()];
    let mut pads = Vec::new();
    // The whole input, so that a state can go on with it.
    input.run(rom, u64::MAX, |console, buttons| {
        pads.push(buttons);
        let frame = console.frame() - 1;
        for (state, _) in found.iter_mut().zip(wanted).filter(|(_, entry)| entry.frame == frame) {
            *state = Some(console.snapshot());
        }
        Ok(())
    })?;
    write(&format!("{folder}/{}.pads", input.name), pads_text(&pads))?;
    let state = |(state, entry): (Option<MachineState>, &&Entry)| {
        state.ok_or_else(|| wrong(format!("{}: {} has no frame {}", entry.name, input.name, entry.frame)))
    };
    found.into_iter().zip(wanted).map(state).collect()
}

/// The states of a table.
pub fn entries(table: &str) -> Result<Vec<Entry>, Failure> {
    let text = String::from_utf8(read(table)?).map_err(|_| wrong(format!("{table}: not text")))?;
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    let entry = |line: &str| Entry::parse(line).ok_or_else(|| wrong(format!("{table}: not a state: {line}")));
    let entries = lines.map(entry).collect::<Result<Vec<_>, _>>()?;
    if entries.is_empty() { Err(wrong(format!("{table}: no states"))) } else { Ok(entries) }
}

/// `contra states`.
pub fn states(options: &Options) -> Result<(), Failure> {
    let [table, folder] = options.only(&["update"])?;
    let rom = options.rom()?;
    let text = String::from_utf8(read(table)?).map_err(|_| wrong(format!("{table}: not text")))?;
    let lines: Vec<_> = text.lines().filter(|line| !line.starts_with('#')).collect();
    let entries = entries(table)?;
    if let Some((_, twice)) =
        entries.iter().enumerate().find(|(at, entry)| entries[..*at].iter().any(|before| before.name == entry.name))
    {
        return Err(wrong(format!("{table}: {} is there twice", twice.name)));
    }
    let (inputs, _) = Input::all(&Path::new(table).with_file_name("seeds.tsv").to_string_lossy())?;
    if let Some(entry) = entries.iter().find(|entry| inputs.iter().all(|input| input.name != entry.input)) {
        return Err(wrong(format!("{table}: {} needs {}, which seeds.tsv doesn't have", entry.name, entry.input)));
    }
    fs::create_dir_all(folder).map_err(|why| wrong(format!("{folder}: {why}")))?;

    let of = |input: &Input| entries.iter().filter(|entry| entry.input == input.name).collect::<Vec<_>>();
    let used: Vec<_> = inputs.iter().map(|input| (input, of(input))).filter(|(_, wanted)| !wanted.is_empty()).collect();
    let done = in_parallel(&used, |(input, wanted)| {
        let states = collect(input, wanted, &rom, folder)?;
        let mut out = Vec::new();
        for (entry, state) in wanted.iter().zip(states) {
            write(&format!("{folder}/{}.state", entry.name), state.to_file(&rom))?;
            let line = format!("{}\t{:016x}\t{}", entry.given, state.digest(), facts(state.ram()));
            out.push((entry.name.clone(), line));
        }
        Ok(out)
    });
    let done: Vec<_> = done.into_iter().collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();

    let (mut out, mut differ) = (format!("{COLUMNS}\n"), 0);
    for (entry, line) in entries.iter().zip(lines) {
        let (_, now) = done.iter().find(|(name, _)| *name == entry.name).expect("each has its input");
        writeln!(out, "{now}").expect("a string takes it");
        if now != line {
            differ += 1;
            println!("{} is no longer what it was:\n  was {line}\n  is  {now}", entry.name);
        }
    }
    println!("{} states from {} inputs in {folder}", entries.len(), used.len());
    if options.has("update") {
        write(table, out)?;
    } else if differ > 0 {
        return Err(Failure::Differs(format!("{differ} states changed. --update writes them down")));
    }
    Ok(())
}
