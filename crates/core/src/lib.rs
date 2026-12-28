//! A NES that runs only *Contra* (US): fast, exact to the cycle, and one plain value to save.
//!
//! [`Console`] is the interface. Everything else in the crate is the emulator behind it, and changes with it.
#![warn(missing_docs)]

// The emulator behind `Console`. Public only so that tools can digest internal state.
#[doc(hidden)]
pub mod apu;
#[doc(hidden)]
pub mod bus;
#[doc(hidden)]
pub mod array;
#[doc(hidden)]
pub mod board;
#[doc(hidden)]
pub mod common;
#[doc(hidden)]
pub mod cpu;
#[doc(hidden)]
pub mod dma;
#[doc(hidden)]
pub mod input;
#[doc(hidden)]
pub mod ppu;
#[doc(hidden)]
pub mod probe;
#[doc(hidden)]
pub mod programs;

pub mod digest;
pub mod forced;
pub mod hunt;
pub mod machine;
pub mod nesting;
pub mod state_file;
pub use cpu::{TraceHook, TraceRow};
pub use bus::PowerOn;
pub use forced::Forced;
pub use hunt::Hunt;
pub use probe::{Fast, Probe, Rare};
pub use machine::{Console, Jammed, MachineState, Rom, RomError};
pub use nesting::Nesting;
pub use state_file::StateFileError;
#[cfg(test)]
mod equivalence;
#[cfg(test)]
mod frames;
#[cfg(test)]
mod test_roms;
