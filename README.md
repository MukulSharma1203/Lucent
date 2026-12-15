# Lucent

<p align="center">
  <img src="assets/lucent.svg" width="128" alt="Lucent">
</p>

**A fast, lightweight and beautifully animated Spotlight-inspired launcher for Linux, built with Rust.**

Lucent brings application launching, file search, system controls, clipboard history and productivity tools together in a single elegant search interface.

## Features

### Search
- Fast fuzzy application search
- Intelligent search ranking
- File and folder search
- Browser bookmarks and history
- Natural language commands
- Search history and usage-based recommendations

### Interface
- Fluid liquid-style animations
- Morphing search bar and category buttons
- GPU-accelerated rendering
- Native GNOME background blur on supported systems
- Light and dark themes
- Wallpaper-aware colour adaptation
- Keyboard-first navigation

### Productivity
- Calculator and conversions
- File previews
- Clipboard history
- Website shortcuts
- Custom workflows
- Configurable plugins
- Terminal command execution

### System controls
- Volume and brightness
- Wi-Fi and Bluetooth
- Power profiles
- System settings
- Lock, suspend, restart and shutdown

## Performance

Observed during development on Fedora:

| State | Memory usage |
|---|---:|
| Background daemon | ~900 KB |
| Active interface | ~70 MB |

Actual performance depends on hardware, desktop environment and workload.

Lucent runs its graphical interface only when needed, keeping background resource consumption low.

## Installation

Distribution packages are planned for:

- Fedora — RPM
- Debian and Ubuntu — DEB
- Arch Linux — PKGBUILD
- Portable Linux archive

## Building from source

Install a recent Rust toolchain, Cargo, GLib, GDK Pixbuf, Wayland and the required OpenGL development libraries.

```bash
cargo build --release --workspace
```

Install the binaries:

```bash
install -Dm755 target/release/lucent ~/.local/bin/lucent
install -Dm755 target/release/lucent-settings ~/.local/bin/lucent-settings
install -Dm755 target/release/lucent-clipboard-helper ~/.local/bin/lucent-clipboard-helper
```

Install and enable the background service:

```bash
install -Dm644 packaging/linux/lucent.service ~/.config/systemd/user/lucent.service

systemctl --user daemon-reload
systemctl --user enable --now lucent
```

## Usage

Assign a custom keyboard shortcut, such as Alt + Space, to:

```bash
lucent toggle
```

Open Lucent Settings:

```bash
lucent-settings
```

### Example searches

| Query | Action |
|---|---|
| Firefox | Launch Firefox |
| 25 * 48 | Calculate an expression |
| volume 50 | Set volume |
| brightness 80 | Set brightness |
| bookmarks | Search browser bookmarks |
| history | Search browser history |
| workflows | Show custom workflows |
| > ls | Run a terminal command after confirmation |

## Desktop compatibility

Lucent is designed for Linux.

GNOME is the primary development and testing environment. Integration with KDE Plasma, Cinnamon, Xfce, MATE, Hyprland and Sway is included where supported, but compatibility may vary.

Native blur and clipboard history depend on desktop environment capabilities. GNOME extensions are provided in the extensions directory.

## Privacy and security

Lucent is designed around local processing.

- No cloud account required
- Local search and configuration
- Confirmation for terminal commands and destructive system actions
- Configurable clipboard history
- Declarative plugins

Browser history and clipboard history may contain sensitive information. Enable these features according to your privacy preferences.

## Architecture

Lucent is organised as a Rust workspace:

| Crate | Responsibility |
|---|---|
| lucent | Application lifecycle and daemon |
| lucent-core | Search, configuration, workflows and calculations |
| lucent-platform | Linux system integration |
| lucent-ui | Rendering, animations and settings |

Built using Rust, egui, eframe, OpenGL, Wayland and systemd.

## Project status

Lucent is under active development.

Contributions, bug reports and suggestions are welcome.

---

Made for Linux. Inspired by simplicity.