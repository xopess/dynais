use super::*;

pub(super) fn cmd_c<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut c = Command::new(program);
    c.env("LC_ALL", "C");
    c
}

pub(super) static BACKGROUND_CHILDREN: Mutex<Vec<Child>> = Mutex::new(Vec::new());

pub(super) trait BackgroundCommand {
    fn spawn_background(&mut self) -> io::Result<()>;
}

impl BackgroundCommand for Command {
    fn spawn_background(&mut self) -> io::Result<()> {
        let child = self.spawn()?;
        let mut children = BACKGROUND_CHILDREN.state_guard();
        children.push(child);
        if children.len() == 1 {
            arm_qt_timer(TIMER_REAP, 1000, false);
        }
        Ok(())
    }
}

pub(super) fn reap_finished_children(children: &mut Vec<Child>) {
    children.retain_mut(|child| match child.try_wait() {
        Ok(None) => true,
        Ok(Some(_)) => false,
        Err(e) => e.raw_os_error() != Some(libc::ECHILD),
    });
}

pub(super) fn spawn_isolated_argv(argv: &[String]) {
    if argv.is_empty() {
        return;
    }
    let spawn_one = |prog: &str, args: &[String]| -> bool {
        let mut c = Command::new(prog);
        c.args(args)
            .env_remove("QT_WAYLAND_SHELL_INTEGRATION")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            use std::os::unix::process::CommandExt;
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        c.spawn_background().is_ok()
    };

    if let Some(sd_run) = which_bin("systemd-run") {
        let mut args = vec![
            "--user".to_string(),
            "--scope".to_string(),
            "--collect".to_string(),
            "--".to_string(),
        ];
        args.extend(argv.iter().cloned());
        if spawn_one(&sd_run.to_string_lossy(), &args) {
            return;
        }
    }
    let _ = spawn_one(&argv[0], &argv[1..]);
}

fn split_simple_words(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = cmd.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '\\' if !in_single => {
                if let Some(nxt) = chars.next() {
                    cur.push(nxt);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(super) fn is_interactive_cli_cmd(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Extract first non-env-assignment command token
    let mut first = "";
    for tok in trimmed.split_whitespace() {
        if tok.contains('=') && !tok.starts_with('/') && !tok.starts_with('.') {
            continue;
        }
        first = tok.rsplit('/').next().unwrap_or(tok);
        break;
    }
    matches!(
        first,
        "sudo"
            | "doas"
            | "su"
            | "htop"
            | "btop"
            | "top"
            | "atop"
            | "nvtop"
            | "iotop"
            | "fastfetch"
            | "neofetch"
            | "screenfetch"
            | "pacman"
            | "yay"
            | "paru"
            | "apt"
            | "apt-get"
            | "dnf"
            | "zypper"
            | "xbps-install"
            | "apk"
            | "flatpak"
            | "snap"
            | "nvim"
            | "vim"
            | "vi"
            | "nano"
            | "micro"
            | "emacs"
            | "helix"
            | "hx"
            | "ssh"
            | "sftp"
            | "scp"
            | "rsync"
            | "ping"
            | "traceroute"
            | "mtr"
            | "dig"
            | "nslookup"
            | "curl"
            | "wget"
            | "ls"
            | "ll"
            | "la"
            | "eza"
            | "exa"
            | "tree"
            | "cat"
            | "bat"
            | "less"
            | "grep"
            | "rg"
            | "fd"
            | "find"
            | "df"
            | "du"
            | "ncdu"
            | "free"
            | "ip"
            | "ss"
            | "netstat"
            | "ps"
            | "journalctl"
            | "dmesg"
            | "lsblk"
            | "lscpu"
            | "lspci"
            | "lsusb"
            | "uname"
            | "uptime"
            | "sensors"
            | "nvidia-smi"
            | "watch"
            | "git"
            | "cargo"
            | "rustc"
            | "python"
            | "python3"
            | "node"
            | "npm"
            | "pnpm"
            | "yarn"
            | "docker"
            | "podman"
            | "kubectl"
            | "tmux"
            | "screen"
            | "man"
            | "info"
            | "ranger"
            | "yazi"
            | "lf"
            | "mc"
            | "echo"
            | "printf"
            | "env"
            | "whoami"
            | "id"
            | "date"
            | "cal"
            | "which"
            | "whereis"
            | "file"
            | "stat"
            | "head"
            | "tail"
            | "wc"
    )
}

pub(super) fn launch_in_terminal(cmd: &str) {
    let shell_cmd = format!(
        "{}; printf '\\n[DynaIS] Komut tamamlandi. Kapatmak icin Enter... '; read _",
        cmd.trim()
    );
    let terms: &[(&str, &[&str])] = &[
        ("konsole", &["-e", "sh", "-lc"]),
        ("kitty", &["sh", "-lc"]),
        ("alacritty", &["-e", "sh", "-lc"]),
        ("foot", &["sh", "-lc"]),
        ("wezterm", &["start", "--", "sh", "-lc"]),
        ("ptyxis", &["--", "sh", "-lc"]),
        ("kgx", &["-e", "sh", "-lc"]),
        ("gnome-terminal", &["--", "sh", "-lc"]),
        ("xfce4-terminal", &["-x", "sh", "-lc"]),
        ("xterm", &["-e", "sh", "-lc"]),
    ];
    for &(bin, flags) in terms {
        if which_bin(bin).is_some() {
            let mut argv = vec![bin.to_string()];
            argv.extend(flags.iter().map(|s| s.to_string()));
            argv.push(shell_cmd);
            spawn_isolated_argv(&argv);
            return;
        }
    }
    // Fallback if no terminal emulator is found
    spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), cmd.trim().to_string()]);
}

pub(super) fn launch_command_detached(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }
    let has_meta = [
        "|", "&&", "||", ";", ">", "<", "$", "`", "~", "*", "?", "(", ")", "&",
    ]
    .iter()
    .any(|tok| trimmed.contains(tok));
    let first_has_eq = trimmed
        .split_whitespace()
        .next()
        .map(|t| t.contains('=') && !t.starts_with('/') && !t.starts_with('.'))
        .unwrap_or(false);
    if has_meta || first_has_eq {
        spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), trimmed.to_string()]);
    } else {
        let argv = split_simple_words(trimmed);
        if !argv.is_empty() {
            if !argv[0].starts_with('/')
                && !argv[0].starts_with('.')
                && which_bin(&argv[0]).is_none()
            {
                // Might be a shell builtin/function/user-PATH command
                spawn_isolated_argv(&["sh".to_string(), "-lc".to_string(), trimmed.to_string()]);
            } else {
                spawn_isolated_argv(&argv);
            }
        }
    }
}

// Drain output while the command runs: a Sway tree can exceed the socket buffer.
pub(crate) fn timed_output(
    program: &Path,
    args: &[&str],
    timeout: Duration,
) -> io::Result<Vec<u8>> {
    limited_output(program, args, timeout, usize::MAX)
}

pub(super) fn limited_output(
    program: &Path,
    args: &[&str],
    timeout: Duration,
    limit: usize,
) -> io::Result<Vec<u8>> {
    let (mut reader, writer) = UnixStream::pair()?;
    let mut child = cmd_c(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(writer)))
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    let remaining = || {
        deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(io::ErrorKind::TimedOut)
    };
    let result = (|| {
        let mut output = Vec::new();
        let mut buf = [0; 16384];
        loop {
            reader.set_read_timeout(Some(remaining()?))?;
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) if n > limit - output.len() => return Err(io::ErrorKind::InvalidData.into()),
                Ok(n) => output.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    return Err(io::ErrorKind::TimedOut.into())
                }
                Err(e) => return Err(e),
            }
        }
        // A helper may close stdout before it exits.
        loop {
            if let Some(status) = child.try_wait()? {
                return if status.success() {
                    Ok(output)
                } else {
                    Err(io::Error::other("query failed"))
                };
            }
            thread::sleep(remaining()?.min(Duration::from_millis(2)));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
