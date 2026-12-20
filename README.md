# RustyFerry CLI

RustyFerry CLI is a standalone command-line port of the [Ferry feature in RustyFiles](https://github.com/gelenmedya/rustyfiles#ferry), created by Özer Güzel (gelenmedya).

It uses the original `rf-nearby` Rust library directly, bringing Ferry’s file-sharing capabilities to the terminal on Linux, macOS, and Windows without requiring the RustyFiles desktop app.

You can send files and folders from RustyFiles on your desktop to a computer running only `ferry`, or use the CLI on both computers. Both devices must be on the same local network. No cloud account or background service is required.

## Quick install

**macOS (Intel or Apple Silicon) and Linux (x86_64, glibc)**

```sh
curl -fsSL https://raw.githubusercontent.com/feggaa/rustyferry-cli/main/install.sh | bash
```

Requires Bash, curl, tar, `sha256sum` or `shasum`, and either `jq` or Python 3. The installer places `ferry` in `~/.ferry/bin` and adds it to your shell profile if needed. Open a new terminal or run the PATH command printed by the installer.

**Windows (x64 or ARM64) — PowerShell**

```powershell
irm https://raw.githubusercontent.com/feggaa/rustyferry-cli/main/install.ps1 | iex
```

The installer places `ferry.exe` in `%LOCALAPPDATA%\RustyFerryCLI\bin` and updates your current and user PATH.

Both commands run a downloaded script. You can review [install.sh](install.sh) or [install.ps1](install.ps1) first. They select the latest stable [GitHub release](https://github.com/feggaa/rustyferry-cli/releases/latest), check the archive against GitHub's SHA-256 digest before extraction, and install for your user without administrator privileges. Close any running `ferry` processes and repeat the command to update. Your pairings are kept separately.

```sh
ferry --version
ferry --help
```

## Install from source

Use a current stable Rust toolchain, Git, and native build tools (a C compiler and linker on Linux, Xcode Command Line Tools on macOS, or Visual Studio C++ Build Tools with the Windows SDK on Windows). From this directory run:

```sh
cargo install --locked --path .
ferry --help
```

Cargo downloads the pinned [RustyFiles source](https://github.com/gelenmedya/rustyfiles/tree/776c229369250f14bdeda0dce1d4bd108f93346f/crates/rf-nearby) and builds the `rf-nearby` library and its dependencies, not the file manager. No sibling checkout is needed. Ensure Cargo's bin directory is on your PATH.

For a binary without installation, run `cargo build --release --locked`. Use `target/release/ferry` on Linux and macOS or `target\release\ferry.exe` on Windows. Build separately for each target OS and architecture. Rust and the source tree aren't needed to run the resulting binary.

## First transfer

### Start the receiver first

On the receiving computer, run this command before the sender starts the transfer:

```sh
ferry receive ~/Downloads
```

> [!IMPORTANT]
> **Keep this terminal open and wait for the transfer request.** Pairing alone does not start the receiver. When `Accept this transfer? [y/N]` appears, check the sender and file names, then type `y` and press Enter. You must approve every transfer, even from paired devices.

Ferry creates the destination if needed and prints the device name and ID. Without a directory, files go into the current directory. The receiver stays visible to everyone on the LAN for ten minutes, then only to paired devices. Press Ctrl+C to stop listening. Run the command again to resume receiving or reopen the discovery window.

### Send from the RustyFiles desktop app

1. On the sending computer, open **Settings → Ferry** in RustyFiles and enable Ferry.
2. Right-click the files or folders you want to send and choose **Send with Ferry**.
3. Select the device name shown by `ferry receive` on the receiving computer.
4. Accept the transfer in the receiving terminal to save the files in `~/Downloads`.

### Send from the CLI

On the sending computer:

```sh
ferry discover
ferry pair "Office PC"
```

Replace `Office PC` with the exact name or full ID printed by the receiver. Confirm only if the six-digit codes match on both computers. For a RustyFiles receiver, open Settings → Ferry to make it visible for pairing.

```sh
ferry devices
ferry send "Office PC" report.pdf "Project files"
ferry speed "Office PC"
```

Approve the offer on the receiver. The CLI asks before every transfer, even from paired devices. The sender waits for the receiver's result before exiting. A successful command exits with 0; errors exit with 1. The receiver keeps listening until Ctrl+C. Pairing and receiving require interactive input.

`discover` shows currently visible devices after a four-second scan. `devices` lists saved pairings even when offline. `send` uses a saved name or ID; use the full ID for duplicate names. `speed` measures upload and download in bytes per second and round-trip time in milliseconds. `ferry forget "Office PC"` removes only the local pairing.

## Profile and networking

- Set `FERRY_NAME` to choose the advertised name. Otherwise the CLI uses `COMPUTERNAME`, `HOSTNAME`, or a platform-based fallback.
- The identity, private key, and pairings are separate from the desktop app. They live in `$HOME/.rustyferry` on Linux and macOS or `%LOCALAPPDATA%\.rustyferry` on Windows. Set `FERRY_STATE_DIR` to override this. Keep the profile private and outside directories you share.
- Only one command can use a profile at a time. Stop `receive` before using another command on that computer. Different profiles have different identities.
- If discovery is empty, make sure the receiver is running and visible, allow local network access on both computers, and check for Wi-Fi client isolation. Discovery uses multicast DNS (UDP 5353); encrypted QUIC transfers use a dynamically assigned UDP port. Allow the executable on trusted private networks only.

## Credits and license

[RustyFiles](https://github.com/gelenmedya/rustyfiles) provides the MIT-licensed Ferry engine. This CLI is maintained separately and is not an official RustyFiles release.

RustyFerry CLI is released under the [MIT License](LICENSE). See [Third-party notices](THIRD_PARTY_NOTICES) for the RustyFiles copyright and license and the notices for other dependencies. Include both files when distributing binaries.
