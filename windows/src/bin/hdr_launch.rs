//! Launch a game only after Windows HDR is confirmed to be enabled.
//!
//! Usage: hdr_launch.exe <absolute-path-to-game.exe>
//! The helper restores SDR on exit only when it enabled HDR itself.

use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant},
};

#[path = "../hdr.rs"]
mod hdr;

const HDR_TIMEOUT: Duration = Duration::from_secs(10);
const HDR_POLL_INTERVAL: Duration = Duration::from_millis(100);

fn wait_for_hdr() -> Result<(), String> {
    let deadline = Instant::now() + HDR_TIMEOUT;
    loop {
        match hdr::query_hdr(None) {
            Some((_, true)) => return Ok(()),
            Some((false, false)) => return Err("The selected display does not support HDR".to_string()),
            Some((_, false)) | None => {}
        }
        if Instant::now() >= deadline {
            return Err("Timed out waiting for Windows HDR to become enabled".to_string());
        }
        thread::sleep(HDR_POLL_INTERVAL);
    }
}

fn restore_hdr(enabled_by_us: bool) -> Result<(), String> {
    if enabled_by_us {
        hdr::set_hdr(None, false)?;
    }
    Ok(())
}

fn run(game: &Path) -> Result<(), String> {
    let game = game
        .canonicalize()
        .map_err(|error| format!("Cannot access {}: {error}", game.display()))?;
    if !game.is_file() {
        return Err(format!("{} is not a file", game.display()));
    }

    let already_on = hdr::query_hdr(None).is_some_and(|(_, on)| on);
    let mut enabled_by_us = false;
    if !already_on {
        hdr::set_hdr(None, true)?;
        enabled_by_us = true;
        if let Err(error) = wait_for_hdr() {
            let _ = restore_hdr(enabled_by_us);
            return Err(error);
        }
    }

    let result = Command::new(&game).status();
    let restore_result = restore_hdr(enabled_by_us);
    match result {
        Ok(status) => {
            restore_result?;
            if !status.success() {
                eprintln!("hdr_launch: game exited with {status}");
            }
            Ok(())
        }
        Err(error) => {
            let _ = restore_result;
            Err(format!("Cannot start {}: {error}", game.display()))
        }
    }
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(game) = args.next() else {
        eprintln!("Usage: hdr_launch.exe <absolute-path-to-game.exe>");
        return ExitCode::from(2);
    };
    if args.next().is_some() {
        eprintln!("Usage: hdr_launch.exe <absolute-path-to-game.exe>");
        return ExitCode::from(2);
    }

    match run(&PathBuf::from(game)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hdr_launch: {error}");
            ExitCode::from(1)
        }
    }
}
