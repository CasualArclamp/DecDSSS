<!-- made by CasualArclamp -->
<p align="center"><img src="assets/decdsss-256.png" width="128" alt="DecDSSS icon: a despread peak rising out of the noise floor above the wide spread signal, with a chip sequence below"></p>

# DecDSSS

[![release](https://img.shields.io/github/v/release/CasualArclamp/DecDSSS?logo=github&label=release)](https://github.com/CasualArclamp/DecDSSS/releases/latest) [![downloads](https://img.shields.io/github/downloads/CasualArclamp/DecDSSS/total?logo=github&label=downloads)](https://github.com/CasualArclamp/DecDSSS/releases)

If this software is useful to you, please think about a [donation through PayPal](https://www.paypal.me/Arclamp).

DecDSSS is a narrowband spread-spectrum modem for amateur radio. It operates in an SSB voice channel of **500 Hz, 2.4 kHz or 3 kHz**. A **4 kHz** profile is for the audio of an AM broadcast (RNEI). It has two types of spreading:

- direct-sequence spreading (DS-PSK);
- code-shift-keyed spreading (CSK).

DecDSSS sends files, pictures, Codec2 speech and text (CQ packets and chat). The receiver decodes a signal that is 15 dB below the noise in its own bandwidth.

The sender compresses files and text without loss before transmission. It tries LZMA2 and PPMd and keeps the smaller result. A file that does not become smaller, for example a JPEG, goes out unchanged. Thus text and HTML files need less air time.

## The receiver window

The window shows each step of the receiver, in the style of the DVB-CID card in DecSAT:

- the acquisition search surface (code phase × frequency) and the preamble;
- the despread constellation and symbol × previous symbol (DS-PSK), or the Walsh correlator bank (CSK);
- early/prompt/late timing, the delay profile with the rake fingers on HF multipath, and the chip scope;
- symbol SNR and carrier strips, the soft bits of the last codeword, and the frames of a file that are in;
- the audio spectrum and waterfall with the three profiles marked, and the spread signal below the noise floor;
- pictures, as they arrive: a progressive JPEG shows the full picture early and becomes sharper as more of the file comes in;
- speech, as a waveform with a shade on the frames that have not come, and a Play button.

You can record speech into the Transmit window from any input device.

![The GUI decoding three stations at once](docs/gui-demo.png)

*Three stations on one 2.4 kHz channel, each on a different spreading code: VK2ABC DS8 sends a picture, W1AW CSK64 sends a file, and JA1XYZ DS4 sends speech. The demo signal goes through moderate HF fading with a 14 Hz carrier offset. The picture shows the end of the demo, with the picture and the speech received.*

## How it works

| | 500 Hz | 2.4 kHz | 3 kHz | 4 kHz RNEI |
|---|---|---|---|---|
| Chip rate | 400 /s | 1920 /s | 2400 /s | 3200 /s |
| Occupies (audio) | 1250–1750 Hz | 300–2700 Hz | 300–3300 Hz | 300–4300 Hz |
| Information rate | 5.5 – 525 bit/s | 26 – 2520 bit/s | 33 – 3150 bit/s | 44 – 4200 bit/s |

A received radiogram page (`RNEI…html`) gets live reception statistics that the page shows, as with EasyDRF. `tx --with` sends a page and its pictures as a carousel, and the [RNEI maker](https://github.com/CasualArclamp/RNEI-Maker) (or `decdsss pack`) puts them with the transmit settings in one `.rnei` file: [docs/RXSTATS.md](docs/RXSTATS.md).

The receiver does not listen on 4 kHz by default. Select the *4 kHz RNEI* band in the GUI, or use `rx --profile rnei`.

- Each station has its own Gold code from its callsign. Thus several stations on one frequency decode at the same time.
- The modes are DS-PSK (DS1 … DS64), CSK (CSK8 … CSK256), bi-orthogonal CSK (BCSK32 … 256) and DS-PSK with a code-multiplexed pilot (DSC8 … 64). `decdsss modes` shows the full list.
- LDPC (rate ½, ⅔ or ¾, 1152-bit codewords) and a time interleaver are under all modes.
- The 500 Hz profile has three slots, 500 Hz apart. Thus up to three 500 Hz stations share one 2.4 kHz channel.
- Frames are erasure-coded. A long transmission repeats the preamble, so a late listener can join.
- After a deep fade, the receiver finds the station again and continues mid-transmission.

On AWGN, every mode from DS4 to CSK256 delivers all its frames at about 4 dB Eb/N0. [`docs/DESIGN.md`](docs/DESIGN.md) has the air interface, the receiver and all the measurements.

## Use

```bash
# Show the mode ladder with the rates and the SNR for each mode
cargo run --release -p decdsss-cli -- modes --profile 2k4

# Send a file to audio, through the HF channel simulator, and receive it
cargo run --release -p decdsss-cli -- tx data.bin --call VK2ABC --mode ds8-1/2 --parity 25 -o tx.wav
cargo run --release -p decdsss-cli -- channel tx.wav noisy.wav --snr -4 --fading moderate --offset 12 --clock-ppm 25
cargo run --release -p decdsss-cli -- rx noisy.wav --out-dir received

# Sound cards (a virtual audio cable gives a silent test loop)
cargo run --release -p decdsss-cli -- devices
cargo run --release -p decdsss-cli -- rx --device "CABLE-A Output" --out-dir received
cargo run --release -p decdsss-cli -- tx data.bin --call VK2ABC --play "CABLE-A Input"

# An I/Q recording of an AM or sideband signal (two channels, a name that ends in _iq,
# or --iq): rx decodes each sideband, then both, and keeps all the frames. Give two
# recordings of one transmission from different receivers and their frames go together.
cargo run --release -p decdsss-cli -- rx kiwi1_iq.wav kiwi2_iq.wav --out-dir received

# A KiwiSDR directly from the network (no browser, no virtual cable): host or web address,
# dial frequency in kHz; --save keeps the audio as a WAV. The SOURCE of the window also has it.
cargo run --release -p decdsss-cli -- rx --kiwi kiwi.example.org:8073 --freq 7074 --out-dir received

# A picture: scaled and compressed to fit 120 s of signal for each pass, as a progressive JPEG
cargo run --release -p decdsss-cli -- tx photo.png --call VK2ABC --mode ds8-1/2 --picture --air 120 -o pic.wav
# rx saves the full picture, or a partial PNG of the part that came

# Speech: a WAV, as Codec2 450 (2k4) or 700C (3k), in the voice mode of the profile
cargo run --release -p decdsss-cli -- tx speech.wav --call VK2ABC --profile 2k4 --voice -o voice.wav
# rx writes CALL-SESSION.wav (8 kHz speech), or a -partial.wav if frames are missing
# CQ: a header-only packet with the callsign, two copies; rx prints "CQ from ..."
cargo run --release -p decdsss-cli -- tx --cq --call VK2ABC -o cq.wav
# Waterfall ID: before the signal, the callsign and mode show on the spectrum
cargo run --release -p decdsss-cli -- tx --cq --call VK2ABC --wfid -o cq.wav
# Text: a message (up to 1000 bytes); rx prints it and adds it to messages.log
cargo run --release -p decdsss-cli -- tx --text "Hello, 73" --call VK2ABC --profile 500 --slot +500 -o chat.wav

# Measure a mode: frame loss against Eb/N0 through the full receiver
cargo run --release -p decdsss-cli -- sweep --mode csk64-1/2 --ebn0 2 6 1 --fading moderate --trials 16

# The window; the demo does not need a radio
cargo run --release -p decdsss-gui -- --demo
cargo run --release -p decdsss-gui -- --device "CABLE-A Output"
# Write the demo signal as a WAV (three stations on one channel), for --wav or the cli rx
cargo run --release -p decdsss-gui -- --write-demo demo.wav

# Build single-file Windows executables (static C runtime, no installation) into exe\
powershell -ExecutionPolicy Bypass -File scripts\build-portable.ps1
```

**Linux.** Build from source. [docs/LINUX.md](docs/LINUX.md) has the packages, the build and install commands, and the sound setup. DecDSSS uses PipeWire when its daemon runs, and ALSA when it does not. `--no-default-features` builds ALSA alone.

**Windows.** Each [release](https://github.com/CasualArclamp/DecDSSS/releases) has two portable 64-bit executables:

- `decdsss-gui-v<version>.exe` (the window);
- `decdsss-v<version>.exe` (the command line).

They run from any folder and need no installation.

## Radio and licence conditions

DecDSSS keys the transmitter only as you set it in the *CAT / PTT* dialog of the window. The options are:

- CAT for the IC-7300 and FT-710;
- any Hamlib rig through `rigctld`;
- a serial DTR/RTS line;
- VOX (the default): DecDSSS plays audio and the radio keys itself.

DecDSSS never sets the frequency or the mode of the rig. Some countries restrict spread spectrum below VHF. For example, US Part 97 allows it only on 222 MHz and up. Check your own licence conditions.

Licence: GPL-3.0-or-later.
