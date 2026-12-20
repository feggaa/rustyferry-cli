mod events;

use std::env;
use std::fs::{self, File};
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use rf_nearby::{Config, Nearby, Peer, Visibility};
use events::{Event, Listener};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "Ferry — local file transfers

  ferry receive [DIRECTORY]       Listen for pairing and file offers (default: current directory)
  ferry discover                  List visible devices on this network
  ferry pair DEVICE               Compare and confirm the code on both devices
  ferry devices                   List saved pairings, including offline devices
  ferry send DEVICE PATH...       Send files or folders to a paired device
  ferry speed DEVICE              Measure upload, download and latency
  ferry forget DEVICE             Remove a saved pairing locally

DEVICE is an exact name or full device ID. Start receive on the other computer first.
Set FERRY_NAME to choose a device name and FERRY_STATE_DIR to choose a private profile.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ferry: {error}");
            ExitCode::FAILURE
        }
    }
}

enum Command {
    Receive(String),
    Discover,
    Pair(String),
    Devices,
    Send(String, Vec<String>),
    Speed(String),
    Forget(String),
}

fn parse() -> Result<Option<Command>> {
    let args = env::args_os().skip(1)
        .map(|s| s.into_string().map_err(|_| "arguments must be valid Unicode"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let command = match args.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            return Ok(None);
        }
        ["--version" | "-V"] => {
            println!("ferry {}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        }
        ["discover"] => Command::Discover,
        ["devices"] => Command::Devices,
        ["receive"] => Command::Receive(".".into()),
        ["receive", dir] => Command::Receive(dir.to_string()),
        ["pair", device] => Command::Pair(device.to_string()),
        ["forget", device] => Command::Forget(device.to_string()),
        ["speed", device] => Command::Speed(device.to_string()),
        ["send", device, paths @ ..] if !paths.is_empty() => {
            Command::Send(device.to_string(), paths.iter().map(|p| p.to_string()).collect())
        }
        _ => return Err(format!("invalid arguments\n\n{HELP}").into()),
    };
    Ok(Some(command))
}

fn profile() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("FERRY_STATE_DIR").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let base = if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" };
    let home = env::var_os(base).filter(|v| !v.is_empty()).ok_or("set FERRY_STATE_DIR to a private directory")?;
    Ok(PathBuf::from(home).join(".rustyferry"))
}

fn run() -> Result<()> {
    let Some(command) = parse()? else { return Ok(()) };
    if matches!(command, Command::Receive(_) | Command::Pair(_)) && !io::stdin().is_terminal() {
        return Err("pair and receive require an interactive terminal".into());
    }
    if let Command::Receive(dir) = &command {
        fs::create_dir_all(dir)?;
    }
    let state = profile()?;
    fs::create_dir_all(&state)?;
    let lock = File::create(state.join("session.lock"))?;
    lock.try_lock().map_err(|e| format!("cannot lock profile (another ferry running?): {e}"))?;
    let name = ["FERRY_NAME", "COMPUTERNAME", "HOSTNAME"].into_iter()
        .find_map(|key| env::var(key).ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| format!("Ferry-{}", env::consts::OS));
    let offline = matches!(command, Command::Devices | Command::Forget(_));
    let config = Config {
        name: name.clone(),
        os: env::consts::OS.into(),
        state_dir: state.to_str().ok_or("profile path must be valid Unicode")?.into(),
        inbox: String::new(),
        auto_accept_trusted: false,
        port: 0,
        discovery: !offline,
        everyone_minutes: 10,
        local_only: offline,
    };
    let (tx, rx) = mpsc::channel();
    let ferry = Nearby::start(config, Arc::new(Listener(tx)))?;
    loop {
        match rx.recv()? {
            Event::Ready => break,
            Event::Unavailable(reason) => return Err(format!("discovery unavailable: {reason}").into()),
            Event::Offer(offer) => ferry.reject(offer.id),
            Event::Code(peer, _) => ferry.confirm_pairing(peer, false),
            _ => {}
        }
    }
    if !matches!(command, Command::Receive(_) | Command::Pair(_)) {
        ferry.set_visibility(Visibility::Off);
    }
    match command {
        Command::Devices => list(&ferry.trusted()),
        Command::Forget(device) => {
            let id = resolve(&ferry.trusted(), &device)?;
            ferry.forget(id.clone())?;
            println!("Forgot {id}");
        }
        Command::Receive(dir) => {
            ferry.set_visibility(Visibility::Everyone);
            eprintln!("Listening as {name:?} ({}), saving to {dir:?}. Ctrl+C to stop.", ferry.id());
            eprintln!("Visible to everyone for 10 minutes, then paired devices only.");
            events::receive(&ferry, &rx, &dir)?;
        }
        Command::Discover => list(&scan(&ferry)),
        Command::Pair(device) => {
            let id = resolve(&scan(&ferry), &device)?;
            ferry.pair(id.clone())?;
            events::wait(&ferry, &rx, events::Pending::Pair(id))?;
        }
        Command::Send(device, paths) => {
            let id = resolve(&ferry.trusted(), &device)
                .map_err(|e| format!("{e}; use 'ferry devices' to list paired devices"))?;
            if !scan(&ferry).iter().any(|p| p.id == id) {
                return Err("paired device not visible; start 'ferry receive' on it".into());
            }
            let transfer = ferry.send(id, paths)?;
            events::wait(&ferry, &rx, events::Pending::Send(transfer))?;
        }
        Command::Speed(device) => {
            let id = resolve(&scan(&ferry), &device)?;
            ferry.measure_speed(id.clone())?;
            events::wait(&ferry, &rx, events::Pending::Speed(id))?;
        }
    }
    Ok(())
}

fn scan(ferry: &Nearby) -> Vec<Peer> {
    eprintln!("Looking for devices…");
    std::thread::sleep(Duration::from_secs(4));
    ferry.peers()
}

fn list(peers: &[Peer]) {
    if peers.is_empty() {
        eprintln!("No devices found.");
    }
    for peer in peers {
        let status = if peer.trusted { "paired" } else { "unpaired" };
        println!("{}\t{status}\t{:?}", peer.id.escape_default(), peer.name);
    }
}

fn resolve(peers: &[Peer], device: &str) -> Result<String> {
    if let Some(peer) = peers.iter().find(|p| p.id == device) {
        return Ok(peer.id.clone());
    }
    let mut matches = peers.iter().filter(|p| p.name == device);
    let peer = matches.next().ok_or_else(|| format!("device {device:?} not found"))?;
    if matches.next().is_some() {
        return Err("multiple devices have that name; use the full ID".into());
    }
    Ok(peer.id.clone())
}
