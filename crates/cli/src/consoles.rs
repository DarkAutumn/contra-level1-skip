//! `consoles`: one input on many of the consoles that the core can be.
//!
//! Most of [`PowerOn`]'s values are not known for the console that a finding has to work on, so a finding needs to hold for all.

use crate::{
    in_parallel,
    options::{Failure, Options, TICKS, pads, wrong},
    replay::{describe, rare, say},
};
use contra_core::{Console, Hunt, PowerOn, Rom};
use std::{collections::HashSet, fmt::Write as _, sync::Arc};

type Ram = [u8; 0x800];

/// Every combination of `ckrun`'s six phases, three first ticks of the sample timer, and the CPU's three switches. There are 1,712 first ticks. These
/// are those of three emulators, and no console is known to have any of them.
fn combinations() -> Vec<PowerOn> {
    let mut all = Vec::new();
    for dot_offset in 0..3 {
        for first_get in [false, true] {
            // Where `ratnes`, BizHawk and Mesen have it.
            for earlier in [0, 4, 596] {
                for switches in 0..8 {
                    let phase = PowerOn::phase(dot_offset, first_get);
                    all.push(PowerOn {
                        first_dmc_tick: phase.first_dmc_tick - earlier,
                        late_chip: switches & 1 == 0,
                        slow_load: switches & 2 != 0,
                        keeps_late_byte: switches & 4 != 0,
                        ..phase
                    });
                }
            }
        }
    }
    all
}

/// `usual`, and after it `count` consoles that differ from it only in the sample timer's first tick, spread evenly over all there are.
fn with_other_ticks(usual: PowerOn, count: u64) -> Vec<PowerOn> {
    let least = if usual.first_get { 1 } else { 2 };
    let tick = |n: u64| PowerOn { first_dmc_tick: least + 2 * (n * TICKS / count), ..usual };
    std::iter::once(usual).chain((0..count).map(tick)).collect()
}

/// Runs the input and calls `after` with the RAM of each frame. Gives what was seen, and why it stopped early if it did.
fn run(
    rom: &Arc<Rom>,
    power_on: PowerOn,
    pads: &[[u8; 2]],
    options: &Options,
    mut after: impl FnMut(usize, &Ram),
) -> (Hunt, Option<Failure>) {
    let mut hunt = Hunt::default();
    hunt.vblank_only = options.has("vblank-only");
    hunt.mesen_branches = options.has("mesen-branches");
    hunt.plan(options.changes.clone());
    let mut console = Console::with_probe(rom.clone(), power_on, hunt);
    let mut stopped = None;
    for (frame, pads) in pads.iter().enumerate() {
        if let Err(jammed) = console.run_frame(*pads, false) {
            stopped = Some(Failure::Jam(frame as u64, jammed));
            break;
        }
        after(frame, console.frame_ram().expect("a frame ran"));
    }
    (std::mem::take(console.probe_mut()), stopped)
}

/// `contra consoles`.
pub fn consoles(options: &Options) -> Result<(), Failure> {
    const OWN: [&str; 6] = ["reach", "poke", "flip", "vblank-only", "mesen-branches", "ticks"];
    let (input, all) = match options.ticks {
        Some(count) => (options.allow::<1>(&OWN)?[0], with_other_ticks(options.power_on()?, count)),
        None => (options.only::<1>(&OWN)?[0], combinations()),
    };
    let (rom, pads) = (options.rom()?, pads(input)?);
    if pads.is_empty() {
        return Err(wrong(format!("{input}: no frames")));
    }
    options.changes_within(0..pads.len() as u64)?;
    let mut usual: Vec<Ram> = Vec::with_capacity(pads.len());
    run(&rom, all[0], &pads, options, |_, ram| usual.push(*ram));

    let results = in_parallel(&all, |power_on| {
        let (mut leaves, mut last) = (None, None);
        let (hunt, stopped) = run(&rom, *power_on, &pads, options, |frame, ram| {
            if leaves.is_none() && usual.get(frame) != Some(ram) {
                leaves = Some(frame);
            }
            if frame + 1 == pads.len() {
                last = Some(*ram);
            }
        });
        let mut line = describe(*power_on);
        match leaves {
            None => line.push_str(": the first console's RAM"),
            Some(frame) => write!(line, ": other RAM from frame {frame} on").expect("a string takes it"),
        }
        for place in &options.reach {
            match hunt.seen.first_run(*place) {
                Some(frame) => write!(line, ", frame {frame} runs {place}"),
                None => write!(line, ", {place} never runs"),
            }
            .expect("a string takes it");
        }
        let result = match stopped {
            Some(jam) => {
                write!(line, ", {jam}").expect("a string takes it");
                Err(jam)
            }
            None => Ok(()),
        };
        write!(line, ", rare: {}", rare(&hunt.seen)).expect("a string takes it");
        let reached: Vec<bool> = options.reach.iter().map(|place| hunt.seen.first_run(*place).is_some()).collect();
        (line, last, reached, result)
    });
    let out = &mut std::io::stdout().lock();
    results.iter().for_each(|(line, ..)| say(out, format_args!("{line}")));
    let ends: HashSet<&Ram> = results.iter().filter_map(|(_, last, ..)| last.as_ref()).collect();
    let tried = match options.ticks {
        Some(count) => format!("the console asked for, and {count} of the {TICKS} first ticks on it"),
        None => format!("6 phases with 3 of the {TICKS} first ticks of the sample timer and all switches of the CPU"),
    };
    say(out, format_args!("{} consoles: {tried}", all.len()));
    say(out, format_args!("{} frames, {} different RAMs at the end", pads.len(), ends.len()));
    for (at, place) in options.reach.iter().enumerate() {
        let count = results.iter().filter(|(_, _, reached, _)| reached[at]).count();
        say(out, format_args!("{place} runs on {count} of {}", all.len()));
    }
    results.into_iter().try_for_each(|(.., result)| result)
}
