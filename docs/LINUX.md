<!-- made by CasualArclamp -->
# DecDSSS on Linux: installation

There are no prebuilt Linux binaries at this time. Build DecDSSS from source.
The build needs a Rust toolchain, some development packages and two commands.
This page has the full installation. The [README](../README.md) tells you what
the program does.

**What CI checks.** CI builds and tests the workspace on Ubuntu (the latest
runner image). It does this with PipeWire and also as the ALSA-only build below.
CI also runs `decdsss modes`.

**What nobody checked.** On a real Linux machine, nobody opened a sound-card
stream, ran the window or keyed a rig. Thus you can find problems. Tell us what
you find.

## 1. What you need

- **Rust 1.95 or newer**, from [rustup.rs](https://rustup.rs). This is the
  `rust-version` of the workspace. The packages of a distribution are usually
  older.
- **A C compiler.** Codec2 is a vendored C core. `cc` builds it during the build.
- **Development packages**, for the sound card and the window.

For Debian and Ubuntu, this is the list that CI installs, plus `build-essential`
for the compiler:

```bash
sudo apt-get install -y build-essential pkg-config \
  libasound2-dev libpipewire-0.3-dev libclang-dev \
  libgl1-mesa-dev libxkbcommon-dev libx11-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

| Package | Why |
|---|---|
| `libasound2-dev` | ALSA, through cpal. |
| `libpipewire-0.3-dev` | PipeWire, through cpal. |
| `libclang-dev` | The build generates the PipeWire bindings (bindgen). |
| the `libgl…`, `libx…`, `libxcb…` lines | The window (eframe/egui). |

On Fedora, the audio packages are `alsa-lib-devel`, `pipewire-devel` and
`clang-devel`. These are the usual names of the packages. We did not build
DecDSSS on Fedora. For the window, install the equivalents of the other lines.

## 2. Build and install

```bash
git clone https://github.com/CasualArclamp/DecDSSS.git
cd DecDSSS
cargo build --release -p decdsss-gui -p decdsss-cli

install -Dm755 target/release/decdsss-gui ~/.local/bin/decdsss-gui
install -Dm755 target/release/decdsss     ~/.local/bin/decdsss
```

`decdsss-gui` is the window (receive and transmit). `decdsss` is the command
line. `~/.local/bin` is on the `PATH` of most distributions. If the shell does
not find `decdsss`, add `~/.local/bin` to your `PATH`. Without the `install`
lines, the programs stay in `target/release/`.

To update:

1. Run `git pull`.
2. Run the `cargo build` line again.
3. Run the `install` lines again.

### ALSA only

PipeWire is on by default. If your system has no PipeWire, or you do not want
the library, build without it:

```bash
cargo build --release --no-default-features -p decdsss-gui -p decdsss-cli
```

That build does not need `libpipewire-0.3-dev` or `libclang-dev`. Its programs
do not link `libpipewire-0.3.so`. A default build does link it. Thus, on a
machine without the PipeWire library, a default build does not start. It shows a
message about `libpipewire-0.3.so.0`. Install the runtime library of PipeWire or
use this build.

## 3. First run

```bash
decdsss modes            # the mode table; needs no sound card
decdsss devices          # the sound card in use and its inputs and outputs
decdsss-gui --demo       # the window on a built-in demo signal; needs no radio
```

The first line of `decdsss devices` shows the audio host in use. An example is
`Audio host: PipeWire (also ALSA; pick one with DECDSSS_AUDIO_HOST)`. The star
shows the default device of the system.

## 4. Sound: PipeWire and ALSA

- DecDSSS uses **PipeWire** when it finds the PipeWire socket (`pipewire-0`) in
  `$PIPEWIRE_RUNTIME_DIR` or `$XDG_RUNTIME_DIR`. If it does not find the socket,
  it uses **ALSA**.
- To make DecDSSS use one host, run `DECDSSS_AUDIO_HOST=alsa decdsss-gui`, or
  use `=pipewire`. A name that is not available gives an error. The error lists
  the available names. Use ALSA to get access to a raw `hw:` device while
  PipeWire runs.
- Select a device by its name, or by any unique part of its name, as `decdsss
  devices` prints it: `decdsss-gui --device "USB Audio"`. The window keeps your
  selection between runs.
- The two hosts give different names to devices (ALSA `hw:CARD=…`, PipeWire the
  description of the node). Thus, after you change the host, select the device
  again.

On Windows, the tests of the project go through a silent VB-Audio virtual cable.
Nobody tried the Linux equivalent.

## 5. A rig on a serial port

DecDSSS never keys a transmitter by itself. CAT and PTT operate only when you
tell the window to use them. The commands below show the serial ports and do a
check that a rig answers. The check only asks the rig what it is:

```bash
decdsss rig
decdsss rig --model ft710 --port /dev/ttyUSB0
```

DecDSSS scans `/sys/class/tty` to list the ports. The build does not use
libudev, thus it needs no extra library. To open `/dev/ttyUSB0` or
`/dev/ttyACM0`, your user must usually be in the group that owns the port. On
Debian, Ubuntu and Fedora this group is `dialout`. Other distributions use other
groups: see `ls -l /dev/ttyUSB0`.

```bash
sudo usermod -aG dialout "$USER"     # then log out and in
```

That is the usual Linux configuration. We did not test it here. A Hamlib
`rigctld` over TCP is the other method. It needs nothing from the system.

## 6. Where things go

| What | Where |
|---|---|
| Received files, pictures, speech and `messages.log` | `~/Documents/DecDSSS` (change it in the window, or `--out-dir DIR`) |
| The settings of the window | `$XDG_CONFIG_HOME/DecDSSS/prefs.txt`, or `~/.config/DecDSSS/prefs.txt` |

To uninstall, delete the two programs from `~/.local/bin`. To remove the
settings also, delete `~/.config/DecDSSS`.

## 7. If something goes wrong

| What you see | Try |
|---|---|
| The build stops in `pipewire-sys` or `libspa-sys` with a message about `libclang` | Install `libclang-dev`, or build ALSA-only (above). |
| The build stops because it does not find `libpipewire-0.3` or `alsa` | Install `libpipewire-0.3-dev` and `pkg-config`, or `libasound2-dev`. |
| `error while loading shared libraries: libpipewire-0.3.so.0` | This machine does not have the PipeWire library. Install it, or use the ALSA-only build. |
| `decdsss devices` says ALSA while you run PipeWire | DecDSSS did not find the socket. Do a check with `ls "$XDG_RUNTIME_DIR"/pipewire-0`. Under `sudo` or in a container, `XDG_RUNTIME_DIR` is frequently not set. |
| The device that you selected last time is not there | You changed the host (see section 4). Select the device again. |
| `decdsss rig` shows no port, or the system refuses to open the port | Run `ls -l /dev/ttyUSB*`, then do the `dialout` step in section 5. |
