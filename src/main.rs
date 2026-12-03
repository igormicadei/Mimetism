#![cfg_attr(windows, windows_subsystem = "windows")]

use mimetism::{model, planner, profiles, scheduler, timeline};

mod commands;
#[cfg(all(windows, feature = "mcp"))]
mod mcp;
#[cfg(windows)]
mod profile_store;
#[cfg(windows)]
mod sdk;
mod storage;
mod training;

#[cfg(test)]
mod tests;

#[cfg(windows)]
mod platform;

#[cfg(windows)]
fn main() {
    if run_command() {
        return;
    }
    if let Err(error) = platform::run() {
        platform::show_error(&format!("{error:#}"));
    }
}

#[cfg(not(windows))]
fn main() {
    if !run_command() {
        eprintln!("The Mimetism graphical app requires Windows.");
    }
}

fn run_command() -> bool {
    let Some(result) = commands::run() else {
        return false;
    };
    if let Err(error) = result {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
    true
}
