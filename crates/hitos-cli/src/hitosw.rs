// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.

//! `hitosw`: starts `hitos` without a console window (Start menu, desktop and `.hitos` files).
//! With no arguments it opens the start screen. `HITOS_NO_WINDOW` tells `hitos` (and the plan
//! servers it starts) that nobody can close a window, so they quit on their own once no browser
//! tab uses them.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::Command;

fn main() {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(if cfg!(windows) { "hitos.exe" } else { "hitos" })));
    let Some(exe) = exe else { std::process::exit(1) };
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        args.push("start".into());
    }
    let mut cmd = Command::new(exe);
    cmd.args(&args).env("HITOS_NO_WINDOW", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: a hidden console that the processes it starts (browser, plan servers) inherit.
        cmd.creation_flags(0x0800_0000);
    }
    if cmd.spawn().is_err() {
        std::process::exit(1);
    }
}
