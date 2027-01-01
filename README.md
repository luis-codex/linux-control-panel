<p align="center">
  <img src="docs/images/hero.webp" alt="Linux Control Panel: a menu bar and a glass control center over a desktop" width="100%">
</p>

<p align="center">
  <a href="https://github.com/luis-codex/linux-control-panel/actions/workflows/ci.yml"><img src="https://github.com/luis-codex/linux-control-panel/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-6c5ce7" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Rust-2024-e06c4f" alt="Rust 2024 edition">
  <img src="https://img.shields.io/badge/Wayland-Hyprland-2bb3a3" alt="Wayland, Hyprland">
</p>

<p align="center">
  <b>English</b> · <a href="README.es.md">Español</a>
</p>

Linux Control Panel gives Hyprland the desktop pieces that macOS users miss: a menu bar, a control
center, a launcher, a notification center and a system monitor. They run as one Rust process, share
one design and need no root access.

Every control reads the real state of your machine and changes it. The glass is computed from the
pixels behind each panel, with blur, refraction at the edge, and a tint that rises until the text
reaches a 4.5:1 contrast ratio.

<p align="center">
  <img src="docs/images/demo.webp" alt="Hovering the bar opens the control center, the notifications, the system monitor and the workspaces; then the launcher finds an app and solves 200 + 10%" width="100%">
</p>

## What you get

<table>
  <tr>
    <td width="50%"><img src="docs/images/control-center.webp" alt="Control center"></td>
    <td width="50%"><img src="docs/images/notifications.webp" alt="Notification center"></td>
  </tr>
  <tr>
    <td><b>Control center.</b> Wi-Fi, Bluetooth, media, Do Not Disturb, dark mode, dictation and volume. Networks, paired devices and audio outputs are one click deeper.</td>
    <td><b>Notifications.</b> The bar is the <code>org.freedesktop.Notifications</code> service. Alerts are grouped by app, with their actions, above a calendar.</td>
  </tr>
  <tr>
    <td><img src="docs/images/monitor.webp" alt="System monitor"></td>
    <td><img src="docs/images/launcher.webp" alt="Launcher"></td>
  </tr>
  <tr>
    <td><b>System monitor.</b> CPU, memory, GPU and disk in the bar, and two minutes of history when you hover them.</td>
    <td><b>Launcher.</b> Installed apps, web search and a calculator that understands <code>200 + 10%</code>, <code>sqrt(144)</code> and <code>3,5*2,1</code>.</td>
  </tr>
  <tr>
    <td><img src="docs/images/workspaces.webp" alt="Workspace overview"></td>
    <td><img src="docs/images/capture.webp" alt="Capture and recording"></td>
  </tr>
  <tr>
    <td><b>Workspaces.</b> A thumbnail of every window, including those on workspaces you cannot see.</td>
    <td><b>Capture.</b> Screenshots of the screen, an area or a window, and recording with the quality, frame rate and sound you pick.</td>
  </tr>
</table>

Panels open when the pointer rests on their icon and close when it leaves. A click pins them.

### Two materials, light and dark

**Liquid Glass** (top) bends what is behind it. **Vibrancy** (bottom) is frosted and matte. The
layout is the same in both, and the light or dark mode follows your desktop.

<p align="center">
  <img src="docs/images/themes.webp" alt="The control center in Liquid Glass and Vibrancy, each in dark and light mode" width="100%">
</p>

## Install

You need Hyprland and [Rust](https://rustup.rs). On Arch Linux:

```sh
sudo pacman -S --needed base-devel git wayland libxkbcommon fontconfig vulkan-icd-loader inter-font

git clone https://github.com/luis-codex/linux-control-panel
cd linux-control-panel
scripts/install.sh
setsid -f linux-control-panel
```

The script puts the binary in `~/.cargo/bin`. It does not use sudo or touch your compositor's
configuration. `scripts/install.sh --remove` undoes it.

**Just want a look?** `cargo run -- demo` opens a window with every piece and sample data. It
changes nothing on your system.

### Tools behind each control

Each control talks to the system through one tool. If a tool is missing, that control shows as
unavailable and everything else keeps working.

| Control | Tools |
| --- | --- |
| Sound | `wpctl`, `pactl` |
| Wi-Fi | `nmcli`, `nmtui-connect` for new networks with a password |
| Bluetooth | `bluetoothctl`, `rfkill`, `busctl`, `gdbus` |
| Media | `playerctl` |
| Dark mode | `gsettings` |
| Screenshots | `grim`, `slurp`, `wl-copy`, `notify-send` |
| Recording | `gpu-screen-recorder`, `setpriv`, `slurp` |
| Dictation and meetings | [`hex`](https://github.com/anomalyco/hex) |
| Workspaces | `hyprctl` |

### Start it with your session

In `hyprland.lua`:

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("linux-control-panel")
end)

hl.bind(mainMod .. " + space", hl.dsp.exec_cmd("linux-control-panel toggle spotlight"))

-- The panels bring their own motion.
hl.layer_rule({
    name = "no-anim-linux-control-panel",
    match = { namespace = "^linux-control-panel.*" },
    no_anim = true,
})
```

## Use it from scripts

```text
linux-control-panel                    start the bar
linux-control-panel toggle PANEL       control-center, spotlight, system-menu, workspaces,
                                       notifications or monitor
linux-control-panel volume up|down|mute
linux-control-panel state              one line with what the bar is showing
linux-control-panel status             read every service and print it, without changing anything
linux-control-panel quit
```

The [guide](docs/guia.md) covers volume keys, the calculator's rules, recording settings and every
behavior in detail. It is in Spanish.

## Architecture

<p align="center">
  <img src="docs/images/architecture.webp" alt="The GPUI interface on the left, the domain and its 19 ports in the middle and, on the right, the adapters for Hyprland, PipeWire, NetworkManager, BlueZ, D-Bus, screenshots and the kernel" width="100%">
</p>

| Layer | What lives there |
| --- | --- |
| [`src/domain`](src/domain) | Glass, layout, motion, search, calculator and 19 ports. It imports neither GPUI nor the adapters, and does no I/O |
| [`src/infra`](src/infra) | One adapter per service: command-line tools, D-Bus, Wayland, `/proc` and `/sys` |
| [`src/ui`](src/ui) | The bar, the panels and the launcher, drawn with [GPUI](https://www.gpui.rs), the framework behind Zed |

Decisions worth knowing before you read the code:

- **The app paints its own glass.** Hyprland can blur, but its blur is one global setting with no
  refraction. Here each panel captures the screen when it opens and builds its piece on the CPU, in
  parallel, so two themes can be two different materials and the contrast can be guaranteed.
- **Every port has an in-memory double.** The demo, the tests and the screenshots on this page run
  on them, without touching the network, the speakers or anyone's data.
- **Motion can be interrupted.** Panels move on springs without bounce. One that is closing turns
  around from where it was. If your desktop asks for reduced motion, pieces only fade.

The [full diagram](docs/images/architecture-full.webp) shows every component and call. Its source,
[`docs/architecture.drawio`](docs/architecture.drawio), opens in draw.io.

## Tests

```sh
cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test
```

- **621 tests** cover the rules, the adapters and the interface, which renders without a screen.
- **285 interaction checks** run the real bar inside a headless Sway with a virtual mouse and
  keyboard. They hover, click, drag, type, unplug the monitor and measure that motion keeps up with
  the display: `scripts/shoot-sway.sh FOLDER`.

## Limits

- It is built and tested on Arch Linux with Hyprland. Workspaces and the active window need
  Hyprland.
- One monitor. If you unplug it, the bar waits and comes back with the screen.
- The interface is in Spanish, and there is no translation system yet.
- What you see through the glass is a still picture while a panel is open.
- Bluetooth connects devices you already paired. It does not pair new ones.
- The system monitor reads NVIDIA and AMD graphics, not Intel.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains the layers, the
checks and how to add a control. A translation system and a second monitor are good places to
start.

## License

[MIT](LICENSE) © [Luis Tenorio](https://ltenorio.com)

Line icons are from [Lucide](https://lucide.dev), under the [ISC license](assets/icons/LICENSE-LUCIDE).
The wallpapers in [`assets/wallpapers`](assets/wallpapers) were generated for this project. This
project is not affiliated with Apple, and it ships none of its fonts, icons or code.
