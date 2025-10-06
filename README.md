# TWMX - Tiling Window Manager for X11

This is a minimal, fast, and configurable tiling window manager for X11.

## About

TWMX is a tiling window manager for X11 written in Rust, leveraging Rust's memory safety and modern language features.

### Current Status

**Implemented:**
- ✅ Basic window manager initialization
- ✅ X11 display connection and error handling
- ✅ Configuration file parsing (twmxrc)
- ✅ Keybinding system
- ✅ Workspace management (basic)
- ✅ Event handling framework
- ✅ Command execution

**In Progress:**
- 🚧 Full tiling algorithm
- 🚧 Window management (focus, move, resize)
- 🚧 Floating windows
- 🚧 Fullscreen support
- 🚧 Scratchpads
- 🚧 Multi-monitor support (Xinerama)
- 🚧 Window swallowing
- 🚧 EWMH compliance

## Building

### Dependencies

- Rust 2024 edition or later
- libX11 development files
- libXinerama development files

#### Debian/Ubuntu
```bash
sudo apt install libx11-dev libxinerama-dev
```

#### Arch Linux
```bash
sudo pacman -S libx11 libxinerama
```

#### Fedora
```bash
sudo dnf install libX11-devel libXinerama-devel
```

### Build Instructions

```bash
cd rust_version
cargo build --release
```

The compiled binary will be at `target/release/twmx`.

## Installation

```bash
cargo install --path .
```

Or manually copy the binary:
```bash
sudo cp target/release/twmx /usr/local/bin/
```

## Usage

Add to your `~/.xinitrc`:
```bash
exec twmx
```

### Command Line Options

- `-v, --version` - Display version information
- `-h, --help` - Show help message
- `-b, --backup` - Use backup keybinds (not yet implemented)

## Configuration

Place your `twmxrc` configuration file in one of these locations:

1. `$XDG_CONFIG_HOME/twmxrc`
2. `$XDG_CONFIG_HOME/twmx/twmxrc`
3. `~/.config/twmxrc`
4. `/usr/local/share/twmxrc`

## Project Structure

```
rust_version/
├── Cargo.toml          # Rust package configuration
├── src/
│   ├── main.rs         # Main window manager logic
│   ├── types.rs        # Type definitions and constants
│   ├── parser.rs       # Configuration parser
│   └── wm_functions.rs # Window manager functions
└── README.md           # This file
```

## Features

- **Memory Safety**: Rust's ownership system prevents many classes of bugs
- **Error Handling**: Explicit error handling with Result types
- **Modern Tooling**: Uses Cargo for building and dependency management
- **Type Safety**: Strong type system helps catch errors at compile time

## Contributing

Contributions are welcome!

## License

MIT License - see LICENSE file for details.

## Authors

- Author: Artur Waz

