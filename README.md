# Mole

🐹 Deep clean and optimize your Arch Linux system.

Inspired by [tw93/Mole](https://github.com/tw93/Mole) for macOS, this is a powerful system optimization and cleanup tool designed specifically for Arch Linux.

## Features

- **Deep System Cleanup**: Remove package cache, browser data, logs, and temporary files
- **Smart App Uninstaller**: Completely remove packages with their dependencies and config files
- **System Optimization**: Rebuild databases, clean journals, optimize SSD, remove orphaned packages
- **Disk Space Analyzer**: Interactive TUI to visualize and explore disk usage
- **Live System Status**: Real-time monitoring of CPU, memory, disk, and network
- **Project Artifact Purge**: Clean build artifacts from development projects
- **Safe Operations**: Dry-run mode and whitelist support to protect important files

## Installation

### From Source

```bash
git clone https://github.com/yourusername/mole.git
cd mole
cargo build --release
sudo cp target/release/mole /usr/local/bin/
```

### Using Cargo

```bash
cargo install mole
```

## Usage

```bash
# Interactive menu
mole

# Or use specific commands
mole clean              # Deep system cleanup
mole uninstall          # Remove apps completely
mole optimize           # System optimization
mole analyze            # Disk usage analyzer
mole status             # System health monitor
mole purge              # Clean project artifacts

# Dry-run mode (preview changes)
mole clean --dry-run
mole optimize --dry-run

# Debug mode
mole clean --debug

# Help
mole --help
```

## Safety

- All operations are designed with safety in mind
- Use `--dry-run` to preview changes before applying
- Whitelist support to protect specific paths
- Operation logs stored in `~/.config/mole/operations.log`

## License

MIT License - see [LICENSE](LICENSE) for details

## Acknowledgments

Inspired by [tw93/Mole](https://github.com/tw93/Mole) - the excellent macOS system optimizer.
