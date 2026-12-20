use std::io::{self, Write};
use std::sync::mpsc::{Receiver, Sender};

use rf_nearby::{Nearby, NearbyListener, NetStatus, Offer, Peer, SpeedResult, TransferResult, Visibility};

use crate::Result;

pub enum Event {
    Ready,
    Unavailable(String),
    Offer(Offer),
    Code(String, String),
    Paired(String, bool),
    Finished(u64, TransferResult),
    Speed(String, SpeedResult),
    TrustedOnly,
}

pub struct Listener(pub Sender<Event>);

impl NearbyListener for Listener {
    fn status(&self, status: NetStatus) {
        let _ = self.0.send(match status {
            NetStatus::Ready => Event::Ready,
            NetStatus::DiscoveryUnavailable { reason } => Event::Unavailable(reason),
        });
    }

    fn offer(&self, offer: Offer) {
        let _ = self.0.send(Event::Offer(offer));
    }

    fn pairing_code(&self, peer: String, code: String) {
        let _ = self.0.send(Event::Code(peer, code));
    }

    fn paired(&self, peer: String, ok: bool) {
        let _ = self.0.send(Event::Paired(peer, ok));
    }

    fn finished(&self, transfer: u64, result: TransferResult) {
        let _ = self.0.send(Event::Finished(transfer, result));
    }

    fn speed_measured(&self, peer: String, result: SpeedResult) {
        let _ = self.0.send(Event::Speed(peer, result));
    }

    fn visibility_changed(&self, visibility: Visibility) {
        if visibility == Visibility::Trusted {
            let _ = self.0.send(Event::TrustedOnly);
        }
    }

    fn peers_changed(&self, _: Vec<Peer>) {}
    fn receiving(&self, _: Offer) {}
    fn progress(&self, _: u64, _: u64, _: u64) {}
}

fn confirm(prompt: &str) -> io::Result<bool> {
    eprint!("{prompt} [y/N] ");
    io::stderr().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "terminal closed"));
    }
    Ok(matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

fn compare(ferry: &Nearby, peer: String, code: String) -> Result<()> {
    eprintln!("Pairing with {peer}: {code}");
    let ok = confirm("Does the other device show the same code?")?;
    ferry.confirm_pairing(peer, ok);
    Ok(())
}

fn report(result: TransferResult) -> Result<()> {
    if !result.ok {
        let message = result.error.as_deref().unwrap_or("transfer failed or cancelled");
        return Err(message.escape_debug().to_string().into());
    }
    println!("Transfer complete");
    for path in result.paths {
        println!("{path:?}");
    }
    Ok(())
}

pub fn receive(ferry: &Nearby, rx: &Receiver<Event>, dir: &str) -> Result<()> {
    loop {
        match rx.recv()? {
            Event::Code(peer, code) => compare(ferry, peer, code)?,
            Event::Paired(peer, true) => println!("Paired with {peer}"),
            Event::Paired(peer, false) => eprintln!("Pairing failed with {peer}"),
            Event::Offer(offer) => {
                let trust = if offer.trusted { "paired" } else { "unpaired" };
                eprintln!("{:?} ({}, {trust}) offers {} files ({} bytes): {:?}",
                    offer.from_name, offer.from_id, offer.file_count, offer.total_bytes, offer.names);
                if confirm("Accept this transfer?")? {
                    ferry.accept(offer.id, dir.to_owned());
                } else {
                    ferry.reject(offer.id);
                }
            }
            Event::Finished(_, result) => {
                if let Err(error) = report(result) {
                    eprintln!("ferry: {error}");
                }
            }
            Event::TrustedOnly => eprintln!("Now visible only to paired devices."),
            _ => {}
        }
    }
}

pub enum Pending {
    Pair(String),
    Send(u64),
    Speed(String),
}

pub fn wait(ferry: &Nearby, rx: &Receiver<Event>, pending: Pending) -> Result<()> {
    loop {
        match (&pending, rx.recv()?) {
            (Pending::Pair(id), Event::Code(peer, code)) if id == &peer => compare(ferry, peer, code)?,
            (Pending::Pair(id), Event::Paired(peer, ok)) if id == &peer => {
                if !ok {
                    return Err("pairing failed or was declined".into());
                }
                println!("Paired with {peer}");
                return Ok(());
            }
            (Pending::Send(id), Event::Finished(transfer, result)) if *id == transfer => return report(result),
            (Pending::Speed(id), Event::Speed(peer, result)) if id == &peer => {
                if !result.ok {
                    let message = result.error.as_deref().unwrap_or("speed measurement failed");
                    return Err(message.escape_debug().to_string().into());
                }
                println!("Upload: {} B/s  Download: {} B/s  RTT: {} ms",
                    result.up_bps, result.down_bps, result.rtt_ms);
                return Ok(());
            }
            (_, Event::Offer(offer)) => ferry.reject(offer.id),
            (_, Event::Code(peer, _)) => ferry.confirm_pairing(peer, false),
            _ => {}
        }
    }
}
