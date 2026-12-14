//! ADB connection to a TV.
//!
//! By default it talks ADB directly over TCP (`adb_client`), so nothing has to be installed.
//! `--system-adb` uses the `adb` program instead, as a fallback.
//!
//! Commands passed to [`Shell::run`] go to the TV's shell as they are: only fixed strings from
//! this program may be used, never text from the network or the user.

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

impl Shell for Native {
    fn run(&self, cmd: &str) -> Result<String> {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = self.0.shell_command(cmd, Some(&mut out), Some(&mut err))?;
        if let Some(code) = code.filter(|c| *c != 0) {
            bail!(
                "`{cmd}` exited with {code}: {}",
                discovery::clean(&String::from_utf8_lossy(&err))
            );
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

enum Attempt {
    /// No answer in time: the TV is most likely waiting for the user.
    Timeout,
    Error(RustADBError),
}

fn connect_native(addr: SocketAddr, on_waiting: &dyn Fn()) -> Result<Box<dyn Shell>, ConnectError> {
    let key = key_path().map_err(ConnectError::Failed)?;
    let start = Instant::now();
    let mut waiting = false;
    loop {
        match handshake(addr, key.clone()) {
            Ok(device) => return Ok(Box::new(Native(device))),
            Err(Attempt::Timeout) if start.elapsed() < AUTH_WAIT => {
                if !waiting {
                    on_waiting();
                    waiting = true;
                }
            }
            Err(Attempt::Timeout) => return Err(ConnectError::NotAuthorized),
            // After the prompt was shown, a closed connection means the user said no.
            Err(Attempt::Error(_)) if waiting => return Err(ConnectError::NotAuthorized),
            Err(Attempt::Error(e)) => {
                return Err(ConnectError::Failed(
                    anyhow!(e).context("ADB handshake failed"),
                ));
            }
        }
    }
}

fn handshake(addr: SocketAddr, key: PathBuf) -> Result<ADBTcpDevice, Attempt> {
    let (tx, rx) = mpsc::channel();
    // On timeout the thread is left behind; it ends when the TV closes the socket or we exit.
    thread::spawn(move || {
        let _ = tx.send(ADBTcpDevice::new_with_custom_private_key(addr, key));
    });
    match rx.recv_timeout(HANDSHAKE_TIMEOUT) {
        Ok(Ok(device)) => Ok(device),
        Ok(Err(e)) if is_timeout(&e) => Err(Attempt::Timeout),
        Ok(Err(e)) => Err(Attempt::Error(e)),
        Err(_) => Err(Attempt::Timeout),
    }
}

fn is_timeout(e: &RustADBError) -> bool {
    matches!(e, RustADBError::IOError(io)
        if matches!(io.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock))
}

// ---------------------------------------------------------------------------------------------
// Key

/// The RSA key that identifies this computer to the TV.
///
/// If `adb` was ever used here, its key is reused, so a TV that already trusts this computer
/// does not ask again. Otherwise a key of our own is created once and kept, so the TV asks
/// only the first time.
fn key_path() -> Result<PathBuf> {
    if let Some(existing) = adb_key_candidates().into_iter().find(|p| p.is_file()) {
        return Ok(existing);
    }
    let own = config_dir()?.join("adbkey");
    if !own.is_file() {
        create_key(&own).with_context(|| format!("could not create {}", own.display()))?;
    }
    Ok(own)
}

fn adb_key_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(dir) = std::env::var_os("ANDROID_USER_HOME").filter(|d| !d.is_empty()) {
        paths.push(PathBuf::from(dir).join("adbkey"));
    }
    if let Some(home) = std::env::home_dir() {
        paths.push(home.join(".android").join("adbkey"));
    }
    paths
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
        match adb(&["connect", &serial]) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ConnectError::NoSystemAdb);
            }
            Err(e) => return Err(ConnectError::Failed(e.into())),
            Ok(_) => {}
        }
        let start = Instant::now();
        let mut waiting = false;
        loop {
            let state =
                adb(&["-s", &serial, "get-state"]).map_err(|e| ConnectError::Failed(e.into()))?;
            let text = format!("{}{}", state.stdout, state.stderr);
            if state.stdout.trim() == "device" {
                return Ok(Box::new(SystemAdb { serial }));
            }
            if !text.contains("unauthorized") || start.elapsed() > AUTH_WAIT {
                return Err(if waiting {
                    ConnectError::NotAuthorized
                } else {
                    ConnectError::Failed(anyhow!("adb: {}", discovery::clean(text.trim())))
                });
            }
            if !waiting {
                on_waiting();
                waiting = true;
            }
            thread::sleep(Duration::from_secs(2));
        }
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
