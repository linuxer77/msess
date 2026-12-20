//! Opening an agent in a terminal, on all three desktop platforms.
//!
//! Desktop-launched apps (Finder, app launchers) often get a minimal PATH that
//! misses `~/.local/bin`, npm globals, and so on. [`adopt_login_shell_path`]
//! fixes the process PATH once at startup, and commands run through the user's
//! shell so the agent CLIs resolve the same way they do in a terminal.

use std::process::{Command, Stdio};

use crate::agents::find_on_path;
use crate::error::{Error, Result};

/// POSIX single-quote a word for a shell command line.
#[must_use]
pub fn sh_quote(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:@%+,".contains(c)) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[must_use]
pub fn shell_line(argv: &[String]) -> String {
    argv.iter().map(|a| sh_quote(a)).collect::<Vec<_>>().join(" ")
}

/// Replace this process's PATH with the one a login shell sees (macOS and
/// Linux). No-op on Windows or when the shell can't be run.
pub fn adopt_login_shell_path() {
    if cfg!(windows) {
        return;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let marker = "__MSESS_PATH__";
    let Ok(out) = Command::new(&shell)
        .args(["-l", "-i", "-c", &format!("printf '{marker}%s{marker}' \"$PATH\"")])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if let Some(path) = text.split(marker).nth(1).filter(|p| !p.is_empty()) {
        // Called once at startup, before any threads read PATH.
        set_path(path);
    }
}

#[allow(unsafe_code)]
fn set_path(path: &str) {
    // `set_var` is unsafe in edition 2024 because other threads may read the
    // environment concurrently; callers run this first thing in `main`.
    unsafe { std::env::set_var("PATH", path) };
}

/// Run `argv` in a new terminal window, starting in `cwd`, with `env` set
/// (e.g. `CLAUDE_CONFIG_DIR` for a second Claude account). `preferred` names a
/// terminal to try first (a binary on Linux/Windows; `Terminal` or `iTerm` on
/// macOS). Returns the terminal used.
///
/// # Errors
/// When no supported terminal could be started.
pub fn open_in_terminal(
    argv: &[String],
    cwd: Option<&str>,
    env: &[(String, String)],
    preferred: Option<&str>,
) -> Result<String> {
    if argv.is_empty() {
        return Err(Error::Launch("nothing to run".into()));
    }
    let cwd = cwd.filter(|c| std::path::Path::new(c).is_dir());
    // Unix: `env K=V cmd …` works in every shell (sh, zsh, fish) and survives
    // the hop through Terminal.app/iTerm. Windows sets it inside cmd instead.
    #[cfg(not(target_os = "windows"))]
    let argv: Vec<String> = if env.is_empty() {
        argv.to_vec()
    } else {
        std::iter::once("env".to_string())
            .chain(env.iter().map(|(k, v)| format!("{k}={v}")))
            .chain(argv.iter().cloned())
            .collect()
    };
    #[cfg(not(target_os = "windows"))]
    let argv = argv.as_slice();
    #[cfg(target_os = "macos")]
    {
        macos(argv, cwd, preferred)
    }
    #[cfg(target_os = "windows")]
    {
        windows(argv, cwd, env, preferred)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        linux(argv, cwd, preferred)
    }
}

#[cfg(target_os = "macos")]
fn macos(argv: &[String], cwd: Option<&str>, preferred: Option<&str>) -> Result<String> {
    let mut line = shell_line(argv);
    if let Some(dir) = cwd {
        line = format!("cd {} && {line}", sh_quote(dir));
    }
    let escaped = line.replace('\\', "\\\\").replace('"', "\\\"");
    let iterm = preferred.is_some_and(|p| p.to_ascii_lowercase().contains("iterm"));
    let script = if iterm {
        format!(
            "tell application \"iTerm\"\n activate\n set w to (create window with default profile)\n tell current session of w to write text \"{escaped}\"\nend tell"
        )
    } else {
        format!("tell application \"Terminal\"\n activate\n do script \"{escaped}\"\nend tell")
    };
    Command::new("osascript")
        .args(["-e", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Launch(e.to_string()))?;
    Ok(if iterm { "iTerm" } else { "Terminal" }.into())
}

#[cfg(target_os = "windows")]
fn windows(argv: &[String], cwd: Option<&str>, env: &[(String, String)], preferred: Option<&str>) -> Result<String> {
    let dir = cwd.map(str::to_string).or_else(|| std::env::home_dir().map(|h| h.to_string_lossy().into_owned()));
    // `cmd /k set "K=V" && agent …`: Windows Terminal may hand the tab to an
    // existing window that wouldn't inherit our environment, so set it inline.
    let mut line: Vec<String> = Vec::new();
    for (k, v) in env {
        line.extend(["set".to_string(), format!("{k}={v}"), "&&".to_string()]);
    }
    line.extend(argv.iter().cloned());
    let argv = line.as_slice();
    let wt = preferred.filter(|p| !p.is_empty()).unwrap_or("wt");
    if find_on_path(wt).is_some() {
        let mut cmd = Command::new(wt);
        if let Some(d) = &dir {
            cmd.args(["-d", d]);
        }
        cmd.args(["cmd", "/k"]).args(argv);
        if cmd.spawn().is_ok() {
            return Ok("Windows Terminal".into());
        }
    }
    let mut cmd = Command::new("cmd");
    cmd.args(["/c", "start", ""]);
    if let Some(d) = &dir {
        cmd.args(["/D", d]);
    }
    cmd.args(["cmd", "/k"]).args(argv);
    cmd.spawn().map_err(|e| Error::Launch(e.to_string()))?;
    Ok("Command Prompt".into())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn linux(argv: &[String], cwd: Option<&str>, preferred: Option<&str>) -> Result<String> {
    // Run through the user's interactive shell so PATH matches their terminal.
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let inner: Vec<String> = vec![shell, "-l".into(), "-i".into(), "-c".into(), format!("exec {}", shell_line(argv))];

    let mut candidates: Vec<String> = Vec::new();
    if let Some(p) = preferred.filter(|p| !p.is_empty()) {
        candidates.push(p.to_string());
    }
    if let Ok(t) = std::env::var("TERMINAL") {
        candidates.push(t);
    }
    for t in [
        "ghostty", "kitty", "alacritty", "wezterm", "foot", "konsole", "gnome-terminal", "ptyxis", "xfce4-terminal",
        "tilix", "xterm",
    ] {
        candidates.push(t.to_string());
    }

    let mut last_err = String::from("no terminal emulator found; set one in Settings");
    for term in candidates {
        let name = std::path::Path::new(&term).file_name().map_or(term.clone(), |n| n.to_string_lossy().into_owned());
        if find_on_path(&term).is_none() && !std::path::Path::new(&term).is_file() {
            continue;
        }
        let dir = cwd.unwrap_or(".");
        let mut cmd = Command::new(&term);
        match name.as_str() {
            "kitty" => cmd.args(["--directory", dir]).args(&inner),
            "foot" => cmd.arg(format!("--working-directory={dir}")).args(&inner),
            "ghostty" => cmd.arg(format!("--working-directory={dir}")).arg("-e").args(&inner),
            "alacritty" => cmd.args(["--working-directory", dir, "-e"]).args(&inner),
            "wezterm" => cmd.args(["start", "--cwd", dir, "--"]).args(&inner),
            "konsole" => cmd.args(["--workdir", dir, "-e"]).args(&inner),
            "gnome-terminal" | "ptyxis" => cmd.arg(format!("--working-directory={dir}")).arg("--").args(&inner),
            "xfce4-terminal" | "tilix" => cmd.arg(format!("--working-directory={dir}")).arg("-x").args(&inner),
            _ => cmd.arg("-e").args(&inner),
        };
        if let Some(d) = cwd {
            cmd.current_dir(d);
        }
        match cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(_) => return Ok(name),
            Err(e) => last_err = format!("{name}: {e}"),
        }
    }
    Err(Error::Launch(last_err))
}
