# TWMX - Tiling Window Manager for X11

A minimal, fast, and configurable tiling window manager for X11 written in Rust.

## Description

TWMX (Tiling Window Manager for X11) is a modern window manager designed for efficiency and productivity. Built with Rust's memory safety guarantees and performance characteristics, TWMX provides a clean, distraction-free environment for power users who demand precise control over their desktop workflow.

### Key Philosophy

- **Simplicity**: Clean, minimal codebase focused on core functionality
- **Performance**: Leverages Rust's zero-cost abstractions and memory safety
- **Reliability**: Strong type system and explicit error handling prevent crashes
- **Configurability**: Flexible configuration system for personalized workflows

### What Makes TWMX Different

Unlike traditional stacking window managers, TWMX automatically arranges windows in a tiled layout, maximizing screen real estate and eliminating the need for manual window positioning. This approach is particularly beneficial for:

- **Developers**: Multiple terminal windows and code editors side-by-side
- **Power Users**: Efficient multitasking with keyboard-driven navigation
- **Minimalists**: Clean, distraction-free desktop environment
- **Productivity Enthusiasts**: Optimized workflows with minimal mouse usage

### Technical Highlights

- **Memory Safe**: Rust's ownership system prevents buffer overflows and memory leaks
- **X11 Native**: Direct X11 integration for maximum compatibility and performance
- **Multi-Monitor Ready**: Built-in support for Xinerama multi-monitor setups
- **EWMH Compliant**: Follows Extended Window Manager Hints standards
- **Lightweight**: Minimal resource footprint compared to desktop environments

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
cargo build --release
```

The compiled binary will be at `target/release/twmx`.

### Docker Build

You can also build TWMX using Docker:

```bash
# Build the Docker image
docker build -t twmx .

# Run the container and extract the binary
docker run --rm -v $(pwd)/out:/app/out twmx cp /app/out/twmx /app/out/
```

The executable will be available in the `out/` directory on your host system.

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
tiling_window_manager/
├── Cargo.toml          # Rust package configuration
├── Cargo.lock          # Dependency lock file
├── Dockerfile          # Docker build configuration
├── .dockerignore       # Docker ignore patterns
├── build.sh            # Build script
├── LICENSE             # MIT License
├── src/
│   ├── main.rs         # Main window manager logic
│   ├── types.rs        # Type definitions and constants
│   └── parser.rs       # Configuration parser
├── target/             # Build artifacts (generated)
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

