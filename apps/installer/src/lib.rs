//! The installer's core: answers become a checked plan, a plan becomes steps, and a step is
//! a list of commands and files. Nothing here touches a disk; `run` does, and only with a
//! plan that passed every check.

mod answers;
pub mod ask;
pub mod boot;
pub mod catalog;
mod disk;
pub mod gui;
mod packages;
mod plan;
pub mod run;
mod steps;

pub use answers::{Answers, Bootloader, Filesystem, Gpu};
pub use disk::partition;
pub use plan::{Disk, DiskKind, Firmware, Plan, Problem, System};
pub use steps::{Action, Command, Step, steps};
