# Devtools

A simple, fast, offline desktop developer toolkit running locally on your computer.

## Features

- Split sidebar and content workspace to switch cleanly between tools
- **Base64 Encoder / Decoder**
  - Standard and URL-Safe Base64 variants with optional padding (`=`)
  - Ignore spaces and line breaks when decoding
  - Open or drag-and-drop local files to encode, and save decoded text or binary files
- **JSON Formatter**
  - Pretty-print JSON (2 spaces, 4 spaces, or tab) or minify to a single line
  - Optional recursive key sorting while preserving key order by default
  - Instant validation with line, column, and snippet error reporting
  - Open, drag-and-drop, and save `.json` files
- One-click Paste, Copy, Swap, and Sample actions
- Light and Dark mode switch with automatic preference persistence (`Ctrl+Shift+T`)
- Keyboard shortcuts for tools (`Ctrl+1`, `Ctrl+2`) and collapsible sidebar rail (`Ctrl+B`)

## Install on Ubuntu / Debian

Download the `.deb` package from [GitHub Releases](https://github.com/bimaaria/devtools/releases) and install it:

```bash
sudo apt install ./devtools_0.2.0-1_amd64.deb
```

Launch **Devtools** from your application menu or run `devtools` in a terminal.

To uninstall:

```bash
sudo apt remove devtools
```

## Install on Other Linux Distros

Download and extract `devtools-linux-x86_64.tar.gz` from [GitHub Releases](https://github.com/bimaaria/devtools/releases), then run:

```bash
./install.sh
```

Use `sudo ./install.sh --system` to install for all users under `/usr/local`. To uninstall, run `./uninstall.sh` (or `sudo ./uninstall.sh --system`).

## Install on Windows

Download `devtools-windows-x86_64.exe` from [GitHub Releases](https://github.com/bimaaria/devtools/releases) and run it directly, with no installer required.

## Build from Source

### Ubuntu / Debian dependencies

```bash
sudo apt update
sudo apt install -y build-essential pkg-config \
  libxkbcommon-dev libgl1-mesa-dev libwayland-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

### Build & Run

```bash
cargo run --release
```

To install natively from source on Linux:

```bash
cargo build --release
./packaging/linux/install.sh
```
