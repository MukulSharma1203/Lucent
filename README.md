<p align="center">
  <img src="assets/lucent.svg" width="140" alt="Lucent">
</p>

<h1 align="center">Lucent</h1>

<p align="center">
  <strong>Search beautifully. Work effortlessly.</strong>
</p>

<p align="center">
  A lightweight, fluid and Spotlight-inspired launcher for Linux, built with Rust.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Language-Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/Platform-Linux-blue" alt="Linux">
  <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT">
  <img src="https://img.shields.io/badge/Release-v0.1.0-purple" alt="Version">
</p>

---

## About

Lucent is a modern application launcher designed to bring a fluid, intuitive and visually refined search experience to Linux.

Inspired by macOS Spotlight, Lucent combines application launching, file search, clipboard management, system controls and productivity tools into one seamless interface.

Built with Rust and GPU-accelerated rendering, Lucent is designed to stay out of your way while consuming minimal system resources.

## Features

### Search and Navigation

- Fast fuzzy application search
- Intelligent search ranking
- File and folder search
- Browser bookmarks and history
- Usage-based search ranking
- Natural language commands
- Keyboard-first navigation

### Design and Animations

- Fluid liquid-style animations
- Seamlessly merging category buttons
- Smooth search panel expansion
- Native background blur on supported GNOME environments
- Automatic light and dark appearance
- Wallpaper-aware colour adaptation
- GPU-accelerated rendering

### Productivity

- Built-in calculator
- Unit conversions
- Clipboard history and pinned entries
- Image, video and document previews
- Website shortcuts
- Custom workflows
- Declarative plugins
- Terminal command execution

### System Controls

- Volume and mute controls
- Screen brightness
- Wi-Fi and Bluetooth
- Power profiles
- System settings
- Screen locking
- Suspend, restart, logout and shutdown

### Personalisation

- Dedicated settings application
- Customisable appearance
- Configurable search providers
- Workflow editor
- Plugin management
- Clipboard privacy controls

## Performance

Lucent uses a lightweight background daemon and launches its graphical interface only when required.

| Metric | Observed Usage |
|---|---:|
| Idle RAM | ~900 KB |
| Active RAM | ~70 MB |
| Active CPU | ~2% |
| RPM package | ~6.2 MB |
| DEB package | ~6.1 MB |

Measurements were recorded on the Fedora development system. Actual resource usage may vary depending on hardware, display resolution and workload.

## Installation

Lucent is available as native RPM and DEB packages. A source-based installer is also provided for supported Linux distributions.

Download the latest packages from the repository's **Releases** section.

### Fedora

```bash
sudo dnf install ./lucent-0.1.0-2.fc45.x86_64.rpm
```

Complete the desktop integration:

```bash
lucent-setup
```

### Ubuntu

```bash
sudo apt install ./lucent_0.1.0_amd64.deb
```

Complete the desktop integration:

```bash
lucent-setup
```

The DEB package is built against Ubuntu 24.04. Compatibility with other Ubuntu and Debian versions may vary.

### NOTE : ON GNOME , AFTER INSTALLATION , ENABLE THE LUCENT CLIPBOARD AND LUCENT INTEGRATION EXTENSIONS FROM EXTENSION MANAGER

### Arch Linux

Clone this repository and enter the Lucent directory.

Run:

```bash
chmod +x install.sh
./install.sh
```

A separate Arch binary package is not required.

### Install from Source

The source installer supports Fedora, Ubuntu, Debian and Arch Linux.

After cloning this repository, run:

```bash
chmod +x install.sh
./install.sh
```

The installer handles:

- Required build dependencies
- Rust compilation
- Application binaries
- Desktop entries
- Application icons
- Systemd user service
- GNOME extensions

A recent Rust toolchain and a systemd-based Linux environment are required.

## Getting Started

> **Important for GNOME users:** After installation, open the GNOME Extensions app or Extension Manager and enable both **Lucent Integration** and **Lucent Clipboard**. If the extensions do not appear, log out and log back in.

### Keyboard Shortcut

Assign your preferred keyboard shortcut, such as **Alt + Space**, to the following command:

```bash
lucent toggle
```

For source installations, use the full executable path if necessary:

```bash
~/.local/bin/lucent toggle
```

On GNOME, navigate to:

**Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts**

Create a new shortcut named Lucent and assign your preferred key combination.

### Settings

Open Lucent Settings from your application menu or run:

```bash
lucent-settings
```

### Background Service

Start Lucent automatically:

```bash
systemctl --user enable --now lucent
```

Restart the service:

```bash
systemctl --user restart lucent
```

Check its status:

```bash
systemctl --user status lucent
```

## Example Searches

| Search Query | Result |
|---|---|
| `Firefox` | Launch Firefox |
| `25 * 48` | Calculate an expression |
| `volume 50` | Set volume to 50% |
| `brightness 80` | Set brightness to 80% |
| `mute` | Mute system audio |
| `wifi off` | Disable Wi-Fi after confirmation |
| `bookmarks` | Search browser bookmarks |
| `history` | Search browser history |
| `workflows` | Display custom workflows |
| `> ls` | Execute a terminal command after confirmation |

## Desktop Compatibility

Lucent is developed exclusively for Linux.

| Desktop Environment | Integration |
|---|---|
| GNOME | Primary development environment |
| KDE Plasma | Platform integration included |
| Cinnamon | Platform integration included |
| Xfce | Platform integration included |
| MATE | Platform integration included |
| Hyprland | Platform integration included |
| Sway | Platform integration included |

GNOME provides the most complete integration.

Native background blur, clipboard history, window positioning and system controls depend on desktop environment capabilities.

Non-GNOME environments have not been extensively tested.

## Optional Dependencies

Certain features require additional system utilities.

| Dependency | Purpose |
|---|---|
| WirePlumber | Audio controls |
| brightnessctl | Brightness controls |
| NetworkManager | Wi-Fi controls |
| BlueZ | Bluetooth controls |
| SQLite | Browser history |
| FFmpeg | Video previews |
| Poppler | PDF previews |
| ImageMagick | Wallpaper colour extraction |

## Privacy and Security

Lucent is designed around local processing and user control.

- No account required
- No built-in telemetry
- Local search and configuration
- Confirmation for destructive system actions
- Confirmation for terminal commands
- Validation of imported workflows
- Declarative plugin architecture
- Configurable clipboard history

Browser and clipboard history may contain sensitive information. These features should be configured according to your privacy preferences.

## Uninstallation

### Fedora

```bash
lucent-remove-user
sudo dnf remove lucent
```

### Ubuntu / Debian

```bash
lucent-remove-user
sudo apt remove lucent
```

### Source Installation / Arch Linux

From the cloned repository:

```bash
./uninstall.sh
```

Uninstallation preserves personal preferences, workflows and history.

Remove any manually configured keyboard shortcuts through your desktop settings.

## Building from Source

To compile Lucent manually after installing the required dependencies:

```bash
cargo build --locked --release --workspace
```

Run workspace tests:

```bash
cargo test --workspace
```

Check code quality:

```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Audit dependencies:

```bash
cargo audit
```

## Project Architecture

```text
Lucent/
├── assets/
├── crates/
│   ├── lucent/
│   ├── lucent-core/
│   ├── lucent-platform/
│   └── lucent-ui/
├── examples/
├── extensions/
│   ├── gnome/
│   └── clipboard/
├── packaging/
│   ├── linux/
│   ├── rpm/
│   └── deb/
├── scripts/
├── install.sh
├── uninstall.sh
├── Cargo.toml
├── Cargo.lock
├── LICENSE
└── README.md
```

| Crate | Responsibility |
|---|---|
| lucent | Application lifecycle and background daemon |
| lucent-core | Search, calculations, workflows and configuration |
| lucent-platform | Linux system integration |
| lucent-ui | Interface, animations, rendering and settings |

## Built With

- Rust
- egui
- eframe
- OpenGL
- Wayland
- GLib
- systemd

## Contributing

Contributions, suggestions, feature requests and bug reports are welcome.

When reporting an issue, please include:

- Linux distribution and version
- Desktop environment
- Wayland or X11 session
- Lucent version
- Steps to reproduce the issue
- Relevant logs or screenshots

## License

Lucent is released under the MIT License.

See [LICENSE](LICENSE) for more information.

---

<p align="center">
  <strong>Lucent</strong><br>
  Made for Linux. Inspired by simplicity.<br><br>
  Developed by Mukul Sharma.
</p>
