//! ADB connection to a TV.
//!
//! By default it talks ADB directly over TCP (`adb_client`), so nothing has to be installed.
//! `--system-adb` uses the `adb` program instead, as a fallback.
//!
//! Commands passed to [`Shell::run`] go to the TV's shell as they are: only fixed strings from
//! this program may be used, never text from the network or the user.

use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use adb_client::tcp::ADBTcpDevice;
use adb_client::{ADBDeviceExt, RustADBError};
use anyhow::{Context, Result, anyhow, bail};

use crate::discovery;

pub const PORT: u16 = 5555;
/// One connection attempt. The library itself waits up to 10 s for the user to accept the
/// prompt on the TV; this bounds the whole handshake in case the TV stops answering.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
/// How long to keep retrying while the TV shows "Allow USB debugging?".
const AUTH_WAIT: Duration = Duration::from_secs(60);

pub trait Shell: Send {
    /// Runs a fixed command in the TV's shell and returns what it printed.
    fn run(&self, cmd: &str) -> Result<String>;
}

#[derive(Debug)]
pub enum ConnectError {
    /// Port 5555 does not answer: USB debugging is off.
    PortClosed,
    /// The TV did not accept this computer (prompt rejected or not answered in time).
    NotAuthorized,
    /// The port is open but nothing answers the ADB handshake.
    NoAnswer,
    /// `--system-adb` was asked for, but there is no `adb` to run.
    NoSystemAdb,
    Failed(anyhow::Error),
}

/// Connects to the TV at `ip`. `on_waiting` is called once if the TV has to ask the user.
pub fn connect(
    ip: IpAddr,
    system_adb: bool,
    on_waiting: &dyn Fn(),
) -> Result<Box<dyn Shell>, ConnectError> {
    let addr = SocketAddr::new(ip, PORT);
    if !discovery::port_open(ip, PORT) {
        return Err(ConnectError::PortClosed);
    }
    if system_adb {
        SystemAdb::connect(addr, on_waiting)
    } else {
        connect_native(addr, on_waiting)
    }
}

// ---------------------------------------------------------------------------------------------
// Native

struct Native(ADBTcpDevice);

/// Marks the end of a command's output, followed by its exit code. `adb_client` uses the legacy
/// `shell:` service, which reports neither stderr nor the exit code, so we ask the shell for it.
const RC_MARKER: &str = "__bravia_maxx_rc=";

impl Shell for Native {
    fn run(&self, cmd: &str) -> Result<String> {
        let wrapped = format!("{cmd}; __rc=$?; echo; echo {RC_MARKER}$__rc");
        let mut out = Vec::new();
        self.0.shell_command(&wrapped, Some(&mut out), None)?;
        let (output, code) = split_exit_code(&String::from_utf8_lossy(&out));
        match code {
            Some(0) => Ok(output),
            Some(code) => bail!(
                "`{cmd}` exited with {code}: {}",
                discovery::clean(output.trim())
            ),
            None => bail!("`{cmd}` was cut off (no exit code)"),
        }
    }
}

/// Splits the output of a wrapped command into what the command printed and its exit code.
fn split_exit_code(text: &str) -> (String, Option<i32>) {
    let Some(pos) = text.rfind(&format!("\n{RC_MARKER}")) else {
        return (text.to_string(), None);
    };
    let code = text[pos + 1 + RC_MARKER.len()..].trim().parse().ok();
    // The newline found with the marker is the one our `echo` printed, so what comes before it
    // is exactly the command's output.
    (text[..pos].to_string(), code)
}

/// How one handshake ended.
#[derive(Debug)]
enum Attempt<T> {
    Connected(T),
    /// The library gave up waiting after sending our public key: the TV is showing
    /// "Allow USB debugging?" and the user has not answered yet.
    PromptPending,
    /// Our own deadline passed with no answer at all: the TV is not speaking ADB.
    NoAnswer,
    /// The TV closed the connection (what it does when the user rejects the prompt).
    Closed,
    Error(anyhow::Error),
}

fn connect_native(addr: SocketAddr, on_waiting: &dyn Fn()) -> Result<Box<dyn Shell>, ConnectError> {
    let key = key_path().map_err(ConnectError::Failed)?;
    let device = wait_for_auth(
        |notify| handshake(addr, key.clone(), notify),
        on_waiting,
        AUTH_WAIT,
    )?;
    Ok(Box::new(Native(device)))
}

/// Retries `attempt` while the TV waits for the user, up to `limit`. `on_waiting` runs at most
/// once: when an attempt is slow (it calls the `notify` it is given) or the prompt is pending.
fn wait_for_auth<T>(
    mut attempt: impl FnMut(&dyn Fn()) -> Attempt<T>,
    on_waiting: &dyn Fn(),
    limit: Duration,
) -> Result<T, ConnectError> {
    let waiting = Cell::new(false);
    let notify = || {
        if !waiting.replace(true) {
            on_waiting();
        }
    };
    let start = Instant::now();
    let mut retried = false;
    loop {
        match attempt(&notify) {
            Attempt::Connected(device) => return Ok(device),
            Attempt::PromptPending if start.elapsed() < limit => notify(),
            Attempt::PromptPending => return Err(ConnectError::NotAuthorized),
            Attempt::Closed if waiting.get() => return Err(ConnectError::NotAuthorized),
            // Seen on a KD-65AG8 once in a while, with no prompt involved: a second try works.
            Attempt::Closed if !retried => retried = true,
            Attempt::Closed => {
                return Err(ConnectError::Failed(anyhow!(
                    "the TV closed the ADB connection"
                )));
            }
            Attempt::NoAnswer => return Err(ConnectError::NoAnswer),
            Attempt::Error(e) => {
                return Err(ConnectError::Failed(e.context("ADB handshake failed")));
            }
        }
    }
}

/// A TV that already trusts us answers in well under a second; after this, tell the user to
/// look at the TV in case it is asking.
const SLOW_HANDSHAKE: Duration = Duration::from_secs(2);
/// The library waits 10 s for the user after sending our public key. A timeout much earlier
/// than that is a stalled connection, not a pending prompt.
const PROMPT_TIMEOUT_MIN: Duration = Duration::from_secs(9);

fn handshake(addr: SocketAddr, key: PathBuf, notify: &dyn Fn()) -> Attempt<ADBTcpDevice> {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    // On timeout the thread is left behind; it ends when the TV closes the socket or we exit.
    thread::spawn(move || {
        let _ = tx.send(ADBTcpDevice::new_with_custom_private_key(addr, key));
    });
    let result = match rx.recv_timeout(SLOW_HANDSHAKE) {
        Err(mpsc::RecvTimeoutError::Timeout) => {
            notify();
            rx.recv_timeout(HANDSHAKE_TIMEOUT.saturating_sub(SLOW_HANDSHAKE))
        }
        other => other,
    };
    match result {
        Ok(Ok(device)) => Attempt::Connected(device),
        Ok(Err(e)) => classify(e, start.elapsed()),
        Err(_) => Attempt::NoAnswer,
    }
}

fn classify(e: RustADBError, elapsed: Duration) -> Attempt<ADBTcpDevice> {
    use std::io::ErrorKind::{
        BrokenPipe, ConnectionAborted, ConnectionReset, TimedOut, UnexpectedEof, WouldBlock,
    };
    match &e {
        // The library also times out a message that stops half-way (10 s) and writes (2 s), so
        // only a timeout after the full prompt wait counts as "the user has not answered yet".
        RustADBError::IOError(io) if matches!(io.kind(), TimedOut | WouldBlock) => {
            if elapsed >= PROMPT_TIMEOUT_MIN {
                Attempt::PromptPending
            } else {
                Attempt::NoAnswer
            }
        }
        RustADBError::IOError(io)
            if matches!(
                io.kind(),
                ConnectionReset | ConnectionAborted | UnexpectedEof | BrokenPipe
            ) =>
        {
            Attempt::Closed
        }
        _ => Attempt::Error(e.into()),
    }
}

// ---------------------------------------------------------------------------------------------
// Key

/// The RSA key that identifies this computer to the TV: always our own, created once in
/// [`config_dir`], so the TV asks only the first time.
///
/// It is deliberately not `adb`'s key (`~/.android/adbkey`): plain ADB over TCP does not
/// authenticate the TV, so a device on the LAN posing as a TV could relay our signature to
/// another device. With a key of our own that can only reach TVs the user authorized for
/// bravia-maxx, never the user's other devices.
fn key_path() -> Result<PathBuf> {
    let own = config_dir()?.join("adbkey");
    if !own.is_file() {
        create_key(&own).with_context(|| format!("could not create {}", own.display()))?;
    }
    Ok(own)
}

/// `~/.config/bravia-maxx` (or `$XDG_CONFIG_HOME`), `%APPDATA%\bravia-maxx` on Windows.
pub fn config_dir() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::home_dir().map(|h| h.join(".config")))
    };
    Ok(base.context("no home directory")?.join("bravia-maxx"))
}

fn create_key(path: &Path) -> Result<()> {
    use rsa::pkcs8::{EncodePrivateKey, LineEnding};

    let dir = path.parent().context("key path has no parent")?;
    fs::create_dir_all(dir)?;
    let key = rsa::PrivateKey::new(&mut rand::rngs::SysRng, 2048)?;
    let pem = key.to_pkcs8_pem(LineEnding::LF)?;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => file.write_all(pem.as_bytes())?,
        // Another run created it at the same time: use that one.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// System adb

struct SystemAdb {
    serial: String,
}

impl SystemAdb {
    fn connect(addr: SocketAddr, on_waiting: &dyn Fn()) -> Result<Box<dyn Shell>, ConnectError> {
        let serial = addr.to_string();
        let connect_output = match adb(&["connect", &serial]) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ConnectError::NoSystemAdb);
            }
            Err(e) => return Err(ConnectError::Failed(e.into())),
            Ok(out) => format!("{}{}", out.stdout, out.stderr),
        };
        let start = Instant::now();
        let mut waiting = false;
        // Passing states are timed from when they start, not from the beginning.
        let mut transitional_since: Option<Instant> = None;
        loop {
            let state =
                adb(&["-s", &serial, "get-state"]).map_err(|e| ConnectError::Failed(e.into()))?;
            let text = format!("{}{}", state.stdout, state.stderr);
            let current = system_state(&text);
            if current == SystemState::Transitional {
                transitional_since.get_or_insert_with(Instant::now);
            } else {
                transitional_since = None;
            }
            match current {
                SystemState::Ready => return Ok(Box::new(SystemAdb { serial })),
                SystemState::Unauthorized if start.elapsed() < AUTH_WAIT => {
                    if !waiting {
                        on_waiting();
                        waiting = true;
                    }
                }
                SystemState::Unauthorized => return Err(ConnectError::NotAuthorized),
                SystemState::Transitional
                    if transitional_since.is_some_and(|t| t.elapsed() < TRANSITION_WAIT) => {}
                SystemState::Transitional | SystemState::Other => {
                    return Err(if waiting {
                        ConnectError::NotAuthorized
                    } else {
                        ConnectError::Failed(anyhow!(
                            "adb connect: {} / get-state: {}",
                            discovery::clean(connect_output.trim()),
                            discovery::clean(text.trim())
                        ))
                    });
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    }
}

/// How long `adb` may report a passing state (offline, connecting...) before we give up.
const TRANSITION_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
enum SystemState {
    Ready,
    Unauthorized,
    /// `offline`, `connecting`, `authorizing`: adb is still setting up the connection.
    Transitional,
    Other,
}

fn system_state(get_state_output: &str) -> SystemState {
    let text = get_state_output.trim();
    if text == "device" {
        SystemState::Ready
    } else if text.contains("unauthorized") {
        SystemState::Unauthorized
    } else if ["offline", "connecting", "authorizing"]
        .iter()
        .any(|s| text.contains(s))
    {
        SystemState::Transitional
    } else {
        SystemState::Other
    }
}

impl Shell for SystemAdb {
    fn run(&self, cmd: &str) -> Result<String> {
        let out = adb(&["-s", &self.serial, "shell", cmd])?;
        if !out.success {
            bail!(
                "adb shell `{cmd}` failed: {}",
                discovery::clean(out.stderr.trim())
            );
        }
        Ok(out.stdout)
    }
}

struct Output {
    success: bool,
    stdout: String,
    stderr: String,
}

fn adb(args: &[&str]) -> std::io::Result<Output> {
    let out = Command::new("adb")
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    Ok(Output {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_exit_code_from_output() {
        let m = RC_MARKER;
        assert_eq!(
            split_exit_code(&format!("0.5\n0.5\n\n{m}0\n")),
            ("0.5\n0.5\n".into(), Some(0))
        );
        // Output without a final newline.
        assert_eq!(
            split_exit_code(&format!("abc\n{m}0\n")),
            ("abc".into(), Some(0))
        );
        assert_eq!(
            split_exit_code(&format!("\n{m}0\n")),
            (String::new(), Some(0))
        );
        assert_eq!(
            split_exit_code(&format!("Error: unknown option\n\n{m}255\n")),
            ("Error: unknown option\n".into(), Some(255))
        );
        // Cut off before the marker: no exit code.
        assert_eq!(split_exit_code("package:a.b\npack").1, None);
        // A marker printed by the command itself is not the last one.
        let (out, code) = split_exit_code(&format!("x\n{m}7\ny\n\n{m}0\n"));
        assert_eq!(
            (out.as_str(), code),
            (format!("x\n{m}7\ny\n").as_str(), Some(0))
        );
    }

    /// Runs `wait_for_auth` over a scripted list of attempts; returns the outcome, how many
    /// attempts were used and whether the user was told to look at the TV.
    enum Step {
        Is(Attempt<&'static str>),
        Slow,
    }

    fn script(steps: Vec<Attempt<&'static str>>, limit: Duration) -> (String, usize, bool) {
        script_steps(steps.into_iter().map(Step::Is).collect(), limit)
    }

    fn script_steps(steps: Vec<Step>, limit: Duration) -> (String, usize, bool) {
        let mut steps = steps.into_iter();
        let used = Cell::new(0);
        let told = Cell::new(false);
        let result = wait_for_auth(
            |notify| {
                used.set(used.get() + 1);
                match steps.next().unwrap() {
                    // `Slow` stands for an attempt that took long and then was closed.
                    Step::Slow => {
                        notify();
                        Attempt::Closed
                    }
                    Step::Is(a) => a,
                }
            },
            &|| told.set(true),
            limit,
        );
        let outcome = match result {
            Ok(v) => v.to_string(),
            Err(e) => format!("{e:?}").split('(').next().unwrap().to_string(),
        };
        (outcome, used.get(), told.get())
    }

    #[test]
    fn auth_state_machine() {
        use Attempt::{Closed, Connected, NoAnswer, PromptPending};
        let long = Duration::from_secs(60);
        // Already trusted: one attempt, nothing shown.
        assert_eq!(script(vec![Connected("tv")], long), ("tv".into(), 1, false));
        // Prompt shown, user accepts later.
        assert_eq!(
            script(vec![PromptPending, PromptPending, Connected("tv")], long),
            ("tv".into(), 3, true)
        );
        // Prompt shown, user rejects.
        assert_eq!(
            script(vec![PromptPending, Closed], long),
            ("NotAuthorized".into(), 2, true)
        );
        // Closed before any prompt: not an authorization problem, and tried once more.
        assert_eq!(
            script(vec![Closed, Connected("tv")], long),
            ("tv".into(), 2, false)
        );
        assert_eq!(
            script(vec![Closed, Closed], long),
            ("Failed".into(), 2, false)
        );
        // Silence is not a prompt.
        assert_eq!(script(vec![NoAnswer], long), ("NoAnswer".into(), 1, false));
        assert_eq!(
            script(vec![PromptPending, NoAnswer], long),
            ("NoAnswer".into(), 2, true)
        );
        // The user rejects the prompt during the first, slow attempt.
        assert_eq!(
            script_steps(vec![Step::Slow], long),
            ("NotAuthorized".into(), 1, true)
        );
        // Nobody answers the prompt in time.
        assert_eq!(
            script(vec![PromptPending], Duration::ZERO),
            ("NotAuthorized".into(), 1, false)
        );
    }

    #[test]
    fn early_timeouts_are_not_prompts() {
        let timeout = || RustADBError::IOError(std::io::ErrorKind::WouldBlock.into());
        assert!(matches!(
            classify(timeout(), Duration::from_secs(10)),
            Attempt::PromptPending
        ));
        assert!(matches!(
            classify(timeout(), Duration::from_secs(2)),
            Attempt::NoAnswer
        ));
        let reset = RustADBError::IOError(std::io::ErrorKind::ConnectionReset.into());
        assert!(matches!(classify(reset, Duration::ZERO), Attempt::Closed));
    }

    #[test]
    fn system_adb_states() {
        assert_eq!(system_state("device\n"), SystemState::Ready);
        assert_eq!(
            system_state("error: device unauthorized.\n"),
            SystemState::Unauthorized
        );
        assert_eq!(system_state("offline"), SystemState::Transitional);
        assert_eq!(
            system_state("error: device still authorizing"),
            SystemState::Transitional
        );
        assert_eq!(
            system_state("error: device '1.2.3.4:5555' not found"),
            SystemState::Other
        );
    }

    #[test]
    fn created_key_is_private_and_readable_by_adb_client() {
        use rsa::pkcs8::DecodePrivateKey;

        let dir = std::env::temp_dir().join(format!("bravia-maxx-test-{}", std::process::id()));
        let path = dir.join("adbkey");
        let _ = fs::remove_dir_all(&dir);
        create_key(&path).unwrap();

        let pem = fs::read_to_string(&path).unwrap();
        assert!(pem.starts_with("-----BEGIN PRIVATE KEY-----"));
        // adb_client loads keys exactly like this.
        rsa::PrivateKey::from_pkcs8_pem(&pem).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        // A second call must not overwrite it.
        create_key(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), pem);
        fs::remove_dir_all(&dir).unwrap();
    }
}
