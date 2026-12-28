//! `contra`: runs Contra (US) on `contra-core`, compares it with `ckrun`, hunts in it, and measures it.

mod beam;
mod bench;
mod consoles;
mod corpus;
mod forced;
mod nesting;
mod options;
mod quiet;
mod replay;
mod search;
mod states;
mod symbols;
mod table;
mod video;

use options::{Failure, Options};
use std::{
    process::ExitCode,
    sync::atomic::{AtomicUsize, Ordering},
};

const USAGE: &str = "\
contra replay PADS [OPTIONS]          run an input
contra instructions PADS --frames A-B [OPTIONS]
                                      list every instruction of these frames
contra consoles PADS [OPTIONS]        run an input on 144 consoles: six phases, three of the 1,712 first ticks of the sample timer,
                                      and all switches of the CPU. Say what differs
contra consoles PADS --ticks N [OPTIONS]
                                      run it on one console with N first ticks, spread evenly. 1712 is all there are
contra quiet PADS OUT                 the same input without the buttons on which nothing depends
contra bench PADS [OPTIONS]           measure the speed, drawing or not, with the idle skip or without
contra corpus SEEDS DIR [--update]    play the inputs of the corpus, write them into DIR, and measure what they reach
contra programs DIR COUNT             write our synthetic programs, for ckrun
contra search PADS [OPTIONS]          find an input that gets somewhere, and write it. Always the same for the same options
contra states TABLE DIR [--update]    make the saved states that TABLE names, and the inputs of the seeds.tsv beside it that lead there

contra forced TABLE DIR OUT [--frames 0-N] [--tries N] [--jobs N] [--reach B:AAAA,..]
                                      a WHAT-IF: put one more NMI before every instruction where NMIs are on, in the frames 0 to N (599) after each state
                                      that contra states TABLE DIR has made, and see what comes of it. Tables go into the folder OUT: places.tsv, examples.tsv
                                      and not-forced.tsv. N long runs for each place (2). With --reach only at these places. Needs
                                      nes-contra-us/contra.dbg

contra table CLAIM TABLE SEEDS [--rest TABLE] [--seen FILE] [--places FILE] [--jobs N] [--shake N [--seed N] [--no-shrink]]
                                      hold a table of facts (the head of a map, ratnes's docs/span-format.md) against the inputs of a seeds.tsv or one .pads,
                                      at every instruction from the place on where RAM is cleared to the first stop of the claim. --rest names facts that hold
                                      only while the game waits for its next NMI. --seen writes the values that each byte had, --places the indexes of each
                                      indexed instruction, and --shake goes on, until the game waits again, from N states with made-up RAM that fits the facts: a WHAT-IF
                                      that finds facts which don't follow from the others, each with the fewest changes of RAM that show it. Needs nes-contra-us/contra.dbg

How long the logic frames are, and logic frames on top of each other (docs/nesting.md)
contra nesting corpus SEEDS DIR TABLE every logic frame of the inputs that contra corpus SEEDS DIR has written, one a line
contra nesting spread PADS --frames A-B [--list]
                                      when each of 4,096 choices of buttons (36 of one player) ends the logic frames that begin there
contra nesting forced PADS --frames A-B [--ticks N] [--seed N]
                                      what NMIs do that are PUT into the window, 1 to 40 in a row, N runs for each. Not what buttons can do
contra nesting steer PADS --frames A-B
                                      how near the buttons can bring the end of each logic frame to the window
contra nesting sound PADS --frames A-B
                                      the cycles that the sound takes in each frame, if nobody touches the buttons from A on
contra nesting beam PADS[,PADS..] DIR --frames A-B [--beam N] [--seed N] [--jobs N] [--seconds N] [--aim X1,X2]
                         [--made-up CYCLES] [--knobs N]
                                      look for buttons that put logic frames on top of each other and lead out of level 1, with N times 80 tries in each
                                      frame (100). A chain can begin in A to B. The players are led to X1 and X2, hexadecimal, if given. Always the same
                                      for the same options, but for --seconds, after which it stops. One player has the first pad alone and never presses opposite directions; an input that does
                                      otherwise is refused.
                                      WHAT-IFS, nothing is written: --made-up lets each logic frame take so many cycles more, --knobs gives one player's
                                      choices N further ends each, 23 cycles apart

The buttons of a recorded game, from its pictures (docs/video-replay.md). LUMA is made by tools/video/luma.py, FORWARD by forward.py, VIDEO is the recording as raw yuv420p. NODES are
lines of buttons, STATES whole consoles. Frames are the recording's
contra video follow LUMA NODES OUT --frames A-B [--beam N] [--each N] [--tries N] [--jobs N] [--seed N] [--margin N] [--mesen-branches]
                                      go on from NODES, whose next picture is A, with the N courses that fit best (200), each with N timings (40) and N tries a frame (6000).
                                      --margin: how much worse than the best a state may be (6000). --mesen-branches: for an input that is to run on Mesen.
                                      NODES say which CPU made them, and the options have to say the same
contra video all LUMA VIDEO FORWARD NODES|STATES OUT --frames A-B [--beam N] [--jobs N] [--firm PERCENT] [--limit N] [--still FRAME] [--every N] [--after PADS]
                                      every course of the game that the recording allows, whatever the buttons, the random number and the timing. Says so if more than N (20000)
                                      were left and some dropped. --firm: how sure the judge has to be (60). --limit: ends if the best picture is off by more (900). --still: this frame shows
                                      the one before once more. --every: writes STATES each N frames (100). --after: says when this input isn't among them
contra video inside STATES NODES [--jobs N] [--mesen-branches]
                                      whether these runs end in courses that are among STATES
contra video steps STATES PADS OUT [--tries N] [--seed N]
                                      steps from STATES for tools/video/steps.py to repeat on ratnes
contra video bytes VIDEO FORWARD PADS --poke FRAME:ADDR=VALUE --frames A-B [--before FRAME] [--jobs N]
                                      which other bytes, set to which values, fit the recording as well as this one does
contra video agree LUMA PADS START --frames A-B [--limit N] [--poke FRAME:ADDR=VALUE] [--mesen-branches] [--list]
                                      which of these frames the input agrees with. START is the console's frame that A shows. --limit: how far off a square may be (900)
contra video draw PADS OUT --frames A-B [--mesen-branches]
                                      our pictures of these frames of the input, a byte a pixel

Which console
  --rom FILE           nes-contra-us/baserom.nes if not given
  --other-rom          the ROM is not Contra, but a program for its board
  --dot-offset 0-2     the PPU's place in the CPU's cycle, as ckrun has it (0)
  --get-first 0-1      whether DMA can read in the CPU's first cycle, as ckrun has it (0)
  --ppu-lead DOTS      the same as --dot-offset, but from 2 to 342; ckrun's are 6, 7 and 8
  --first-tick CYCLE   the first tick of the sample timer
  --early-chip         an RP2A03 from before about 1990
  --slow-load          a rare RP2A03 that takes an APU cycle more to start a sample
  --keep-late-byte     a sample's byte that comes after $4015 switched the channel off is played. Nobody knows
  --from FILE          go on from a saved state, with the line of PADS that follows

What to compare or write (replay)
  --trace FILE         write the RAM of each frame, 2,048 bytes, as ckrun does
  --compare FILE       stop at the first frame whose RAM differs from this trace. It starts at power-on, also with --from
  --digests FILE       write digests of the whole machine for each frame
  --check FILE         stop at the first frame whose digests differ from those
  --save FRAME FILE    save the state after this frame
  --frames A-B         run all frames up to B, but write, compare and check only these

What to look for (replay; consoles has --reach)
  --watch LO-HI        list all writes that change a byte of this RAM: frame, place, address, old>new
  --reach B:AAAA,..    say when each of these places first runs
  --map FILE           write every place that ran, with the first frame
  --stack              say how deep the stack got
  --rare               nothing more than what every run with an option of this or the next group says: how often rare
                       things happened

How to search (search)
  --to GOAL,..         where to get, one after the other: wall (the end of level 1), left, right, sniper, door (that part of it is destroyed),
                       level2, screen1 to screen5 (of level 2). wall,door,level2 if not given. Or at1 to at11 (a screen of level 1), spread (all
                       players have the spread gun), busyN (after N rounds of 24 frames, as much work in each frame as can be), readyN
                       (one player on dry ground whose buttons can reach the NMI in each of the next frames), steadyN@C (the same
                       with about C cycles of work, no scrolling and few shots) or steadyN@C@SSPP (scrolling only up to pixel PP of screen SS),
                       or crowdN@SSPP@X (N soldiers walking, all at X or further right, when the scroll comes to SSPP), with @dry if the player has to stand on dry ground
  --style one|two[,code]
                       the players, and whether they enter the code for 30 lives (one). Nobody dies all the same
  --after PADS         go on from the end of this input
  --seed N             other buttons (1)
  --beam N             the states that are kept of each round (120)
  --tries N            the ways to go on from each (10)
  --jobs N             threads (6). The result doesn't depend on it

What to change (replay, consoles). CYCLE is one of the frame's, at whose end the change comes; without it, before the frame
  --poke FRAME[.CYCLE]:ADDR=VALUE
  --flip FRAME[.CYCLE]:ADDR.BIT
  --vblank-only        the CPU gets bits 0 to 6 of $2002 as 0
  --mesen-branches     an NMI that comes too late for a taken branch is served right after it all the same

How to run (replay)
  --draw               store the picture's pixels
  --no-skip            run each pass of the idle loop
  --plain              run everything cycle by cycle and dot by dot. Slow

Frames count from 0, like the lines of PADS. Addresses, values and buttons are hexadecimal, all else is decimal.
Exit status: 0 fine, 1 a difference, 2 wrong use or a file that can't be used, 3 the CPU jammed.";

/// Runs `each` for all items on six threads, and gives the results in their order.
fn in_parallel<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    in_parallel_on(6, items, each)
}

/// The same on so many threads.
fn in_parallel_on<T: Sync, R: Send>(threads: usize, items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else { return done };
            done.push((at, each(item)));
        }
    };
    let mut done = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|thread| thread.join().expect("a thread panicked")).collect::<Vec<_>>()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    let run = || match command.as_deref() {
        Some("replay") => replay::replay(&Options::parse(args)?),
        Some("instructions") => replay::instructions(&Options::parse(args)?),
        Some("consoles") => consoles::consoles(&Options::parse(args)?),
        Some("bench") => bench::bench(&Options::parse(args)?),
        Some("corpus") => corpus::corpus(&Options::parse(args)?),
        Some("programs") => corpus::programs(&Options::parse(args)?),
        Some("quiet") => quiet::quiet(&Options::parse(args)?),
        Some("search") => search::search(&Options::parse(args)?),
        Some("states") => states::states(&Options::parse(args)?),
        Some("forced") => forced::forced(&Options::parse(args)?),
        Some("table") => table::table(&Options::parse(args)?),
        Some("nesting") => nesting::nesting(&Options::parse(args)?),
        Some("video") => video::video(&Options::parse(args)?),
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(Failure::Use("a command is missing. See contra help".to_owned())),
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::from(failure.status())
        }
    }
}
