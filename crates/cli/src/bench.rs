//! `bench`.

use crate::options::{Failure, Options, pads};
use contra_core::{Console, Fast, PowerOn, Probe, Rom};
use std::{sync::Arc, time::Instant};

/// As [`Fast`], but without the idle skip.
#[derive(Clone, Copy)]
struct Unskipped;

impl Probe for Unskipped {
    const ACTIVE: bool = false;

    fn skips(&self, _: u8) -> bool {
        false
    }
}

/// Frames in a second, and the RAM at the end, so that the ways can be seen to have done the same.
fn speed(
    rom: &Arc<Rom>,
    power_on: PowerOn,
    probe: impl Probe,
    pads: &[[u8; 2]],
    draw: bool,
) -> Result<(f64, [u8; 0x800]), Failure> {
    let mut console = Console::with_probe(rom.clone(), power_on, probe);
    let start = Instant::now();
    for (frame, pads) in (0..).zip(pads) {
        console.run_frame(*pads, draw).map_err(|jammed| Failure::Jam(frame, jammed))?;
    }
    Ok((pads.len() as f64 / start.elapsed().as_secs_f64(), *console.ram()))
}

/// The load of the machine over the last minute, without which a speed says little.
fn load() -> String {
    let load = std::fs::read_to_string("/proc/loadavg").ok();
    let first = load.as_deref().and_then(|load| load.split(' ').next()).unwrap_or("unknown");
    let threads = std::thread::available_parallelism().map_or_else(|_| "?".to_owned(), |n| n.to_string());
    format!("load {first} on {threads} threads")
}

/// `contra bench`. The best of three runs of each way counts, since other programs only ever make one slower.
pub fn bench(options: &Options) -> Result<(), Failure> {
    let [input] = options.allow(&[])?;
    let (rom, power_on, pads) = (options.rom()?, options.power_on()?, pads(input)?);
    println!("{input}, {} frames, best of 3, {}", pads.len(), load());
    let mut ends = Vec::new();
    for (draw, skip) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut best = 0f64;
        for _ in 0..3 {
            let (speed, end) = if skip {
                speed(&rom, power_on, Fast, &pads, draw)?
            } else {
                speed(&rom, power_on, Unskipped, &pads, draw)?
            };
            best = best.max(speed);
            ends.push(end);
        }
        let (draw, skip) = (if draw { "drawn" } else { "not drawn" }, if skip { "idle skip" } else { "no idle skip" });
        println!("{best:8.0} frames/s  {draw}, {skip}");
    }
    println!("{} at the end", load());
    if ends.iter().any(|end| *end != ends[0]) {
        return Err(Failure::Differs("the runs don't end with the same RAM".to_owned()));
    }
    Ok(())
}
