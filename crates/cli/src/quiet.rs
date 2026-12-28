//! `contra quiet`: takes away the buttons on which nothing depends.

use crate::options::{Failure, Options, pads, pads_text, write};
use contra_core::{Console, Fast};

/// So many frames after a button is taken away the machine must be as it was. The game remembers a pad for one frame, and one of its frames can take two.
const FRAMES: usize = 6;

/// `contra quiet PADS OUT`: the same input with as few buttons as possible, one frame after the other, such that the whole machine is soon the same again.
///
/// So the input does what it did. It need not be the shortest that does.
pub fn quiet(options: &Options) -> Result<(), Failure> {
    let [input, out] = options.allow(&[])?;
    let mut pads = pads(input)?;
    let (rom, power_on) = (options.rom()?, options.power_on()?);
    let mut console = Console::with_probe(rom.clone(), power_on, Fast);
    let run = |console: &mut Console<Fast>, first: usize, pads: &[[u8; 2]]| {
        let mut frames = (first as u64..).zip(pads);
        frames.try_for_each(|(frame, pads)| console.run_frame(*pads, false).map_err(|jammed| Failure::Jam(frame, jammed)))
    };
    run(&mut console, 0, &pads)?;
    let want = console.snapshot().digest();

    let mut console = Console::with_probe(rom, power_on, Fast);
    let mut taken = 0;
    for frame in 0..pads.len() {
        let before = console.snapshot();
        let end = (frame + FRAMES).min(pads.len());
        // No input that jams gets here, so a jam is a difference.
        let mut after = |pads: &[[u8; 2]]| {
            console.restore(&before);
            run(&mut console, frame, &pads[frame..end]).is_ok().then(|| console.snapshot().digest())
        };
        let same = after(&pads);
        for player in 0..2 {
            // All at once, or button by button.
            for buttons in std::iter::once(0xFF).chain((0..8).map(|bit| 1 << bit)) {
                let was = pads[frame][player];
                if was & buttons == 0 {
                    continue;
                }
                pads[frame][player] = was & !buttons;
                let now = after(&pads);
                if now.is_some() && now == same {
                    taken += (was & buttons).count_ones();
                } else {
                    pads[frame][player] = was;
                }
            }
        }
        console.restore(&before);
        run(&mut console, frame, &pads[frame..=frame])?;
    }
    if console.snapshot().digest() != want {
        return Err(Failure::Differs("the quiet input ends in another state".to_owned()));
    }
    let left: u32 = pads.iter().flatten().map(|pad| pad.count_ones()).sum();
    println!("{taken} presses taken away, {left} left, in {} frames", pads.len());
    write(out, pads_text(&pads))
}
