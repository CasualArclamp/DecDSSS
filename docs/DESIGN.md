<!-- made by CasualArclamp -->
# DecDSSS — design

DecDSSS is a narrowband spread-spectrum modem for amateur radio. It uses direct-sequence
and code-shift-keyed spreading in an SSB voice channel (500 Hz, 2.4 kHz or 3 kHz). It
carries digital voice, pictures and files. The receiver shows each step of its work, in
the style of the DVB-CID card of DecSAT:

- the acquisition surface;
- the chip-phase correlation;
- the rake fingers;
- the code tracking;
- the constellations.

This file holds the agreed scope, the air interface, the crate layout and the
milestones. Update it when a decision changes.

## Decisions (Rory, 2026-10-19)

| Question | Answer |
|---|---|
| Payloads | Digital voice (Codec2), SSTV-style pictures, files. The first decision had no text. Later on the same day, Rory asked for a text mode for chat and a header-only CQ packet, and the project added them. |
| Spreading | Both families as modes: DS-PSK with a spreading-factor ladder, and M-ary code-shift keying (CSK). |
| Channels | HF SSB skywave. Sound card / virtual cable come first. |
| Bandwidths | 2.4 kHz (300–2700 Hz) and 3 kHz (300–3300 Hz), and a 500 Hz weak-signal profile. On 2026-12-09, Rory added a 4 kHz profile (300–4300 Hz) for AM broadcasts (RNEI): *Profiles*. |
| Station ID | The callsign is in the header only (no CW ID). An optional *waterfall ID* writes the callsign and the mode on the spectrum before the signal. It is for a person who looks at a waterfall; no receiver decodes it. Rory asked for it on 2026-10-20: *Radio I/O*. |
| Code use | CDMA. Preambles and headers use a common *call code*. Data then uses a code derived from the callsign of the station. The receiver despreads all the stations that it finds at the same time. |
| Radio I/O | Sound card with VOX/manual PTT; CAT keying for IC-7300 / FT-710 (from voicemodem); any Hamlib rig through `rigctld`; DTR/RTS keying; WAV and IQ files in and out. |
| Receiver panels | The set of DVB-CID, and also: acquisition heatmap, rake/multipath profile, waterfall + PSD against the noise floor, chip scope. |
| Link | Both: one-way broadcast with FEC, and an ARQ connected mode for files. |
| FEC | LDPC with a time interleaver. |
| First | The modem and its panels come first, proven on file transfer through WAV and VB-Audio cables. Pictures come next, then voice. |
| GitHub | `CasualArclamp/DecDSSS`, private at this time. |
| Stack | Rust workspace as in DecSAT: egui GUI + CLI, portable exes, CI on Actions, GPL-3.0-or-later. |

**Rory decides on the licence conditions.** Some administrations restrict spread
spectrum below VHF. US Part 97 allows SS emissions only on 222 MHz and up
(§97.305(c)). DecDSSS never keys a transmitter by itself.

## Air interface

### Profiles

Chips have a root-raised-cosine shape with roll-off α = 0.25. Thus a profile
occupies exactly `chip rate × 1.25`. Each chip rate divides 48 kHz. Thus a
transmitter at 48 kHz uses an integer number of samples for each chip.

| Profile | Chip rate | Centre | Occupies | Samples/chip @ 48 kHz | Chip length |
|---|---|---|---|---|---|
| `500` | 400 chip/s | 1500 Hz | 1250–1750 Hz | 120 | 2.5 ms |
| `2k4` | 1920 chip/s | 1500 Hz | 300–2700 Hz | 25 | 0.52 ms |
| `3k` | 2400 chip/s | 1800 Hz | 300–3300 Hz | 20 | 0.42 ms |
| `4k` | 3200 chip/s | 2300 Hz | 300–4300 Hz | 15 | 0.31 ms |

**The 4 kHz RNEI profile (Rory, 2026-12-09).** `4k` is for the audio of an AM
broadcast transmitter, where 4 kHz of audio is available. It was made for RNEI. It
does not fit an SSB filter. Rory decided these items:

- The band is 300–4300 Hz, with the same low edge as `2k4` and `3k`.
- The profile is opt-in at the receiver. `Band::DEFAULT` has the five SSB bands, and
  `Band::ALL` adds `4k`. The CLI takes `rx --profile rnei` (or `4k`, or `all,rnei`).
  The GUI has a band button *4 kHz RNEI* that is off at the start.
- The default voice is Codec2 1200 on DS2 ½.

Other properties:

- The rates are 1.33 times the rates of `3k` (derived: 3200 / 2400). DS2 ¾ gives
  2100 info bit/s and DS1 ¾ gives 4200.
- The preamble is that of `2k4` and `3k`: 511 chips a period, 160 ms (derived).
- The header has 2 bits for the profile. `4k` uses the last free value (3). Thus an
  older receiver does not know the value and drops the header.
- A KiwiSDR gets a passband of 100–4600 Hz when the receiver listens on `4k`
  (`decdsss_kiwi::WIDE_HIGH_CUT_HZ`), and 100–3600 Hz if not.
- The sideband branches of an I/Q recording keep audio up to 4500 Hz (was 4000 Hz).

*Measured* (2026-12-09):

- `sweep --mode ds2-3/4 --profile 4k --ebn0 3 6 1`, AWGN, 12 transmissions a point:
  59 % frame loss at 3 dB Eb/N0 and no loss at 4, 5 and 6 dB. The same command on
  `3k` gave 56 % and no loss. Thus the threshold is that of `3k`.
- A file of 3000 bytes on DS2 ¾ came back the same through a WAV at 48 kHz.
- The same signal as an AM I/Q recording at 12 kHz (80 % modulation, carrier 37 Hz
  off tune, noise 20 dB below the carrier): all four branches decoded 40 of 40 frames.

Not measured: `4k` on fading, and a real broadcast.

**500 Hz slots (FDMA).** The 500 Hz profile can be in one of three slots, 500 Hz
apart:

- −500 Hz (audio centre 1000 Hz, band 750–1250);
- the middle (1500 Hz, 1250–1750);
- +500 Hz (2000 Hz, 1750–2250).

The occupied width is 500 Hz. Thus adjacent slots touch and have no guard band. All
three slots fit in a 2.4 kHz filter. Thus up to three 500 Hz stations can share one SSB
channel, as narrow HF modems do.

No field signals the slot. A transmitter sends from its slot
(`tx --profile 500 --slot +500`, the Slot selector in the Transmit panel). A receiver
runs one 500 Hz receiver for each slot. The front end of each of these receivers mixes down from the centre of its
slot (`rx::Receiver::at`, `MultiReceiver::with_bands`; `core::Band` is a profile and a
slot). Each event names the band that heard it.

*Measured* (`rx::tests::fdma_neighbour_curve`, ignored). The conditions were:

- a weak DS4 1/2 station in the middle slot at 8 dB in-band SNR;
- a DS4 1/2 neighbour in the slot above or below, louder by the amount given;
- 16 frames a point, no fading.

The results were:

- Neighbour up to 40 dB louder: the receiver delivered every frame at each carrier
  offset tried (0 and ±25 Hz, the weak station also DS16 1/2).
- At 50 dB: delivered when the neighbour was on frequency or moved away from the weak
  station. Lost when the neighbour was 25 Hz toward the weak station.
- At 60 dB: lost. The exception was a neighbour below and 25 Hz further down (delivered,
  lost at 70 dB).

Thus the isolation between slots is about 40 to 60 dB in this simulation. This is the
shaping filter at the transmitter and the matched filter at the receiver together, not
separated. The simulation does not model the filter skirts of a real radio or the
splatter of a neighbour.

The preamble searches of the other slots also find, weakly, a station that is far above
the noise (through a cable, 58 dB symbol SNR). These searches correlate at one sample a
chip. Thus a signal 500 Hz away folds onto 100 Hz (500 mod the 400 chip/s), after the
matched filter attenuates it. Seen: the middle slot decoded the +500 Hz station at
"carrier +100.00 Hz". The symbol SNR was 1 dB against 57 dB in its own slot.

When two slots decode the same header, it is one transmission. The slot where the
signal is stronger by 6 dB or more reports it. If no slot is stronger by that amount,
the first slot that heard it reports it. The receiver drops the events and the channel
of the other copy (`MultiReceiver`;
`rx::tests::a_strong_station_is_reported_by_its_own_slot_only`). The receiver receives
three stations at the same time, one in each slot
(`rx::tests::three_500_hz_stations_share_the_passband`).

*Why there is one receiver for each slot, and not one wide receiver.* One front end
could cover all three slots. Their 1500 Hz fits the 1600 Hz complex rate of a 500 Hz
receiver. But it would not be cheaper or simpler.

*Measured* (release build, 47.9 s of audio through `decdsss rx`):

- one 500 Hz receiver: 0.65 s;
- the three slots: 1.48 s (this includes the decode of one transmission);
- all five bands: 2.82 s.

Thus the load is about 1.4 % of a core for the first and 3 % for the three.

A wide search would cover ±600 Hz, where three narrow searches cover 3 × ±100 Hz. Thus
it would do more work, not less. The search correlates at one sample a chip, where
100 Hz and 500 Hz are the same frequency (the alias above). Thus a wide search would
have to operate at four samples a chip or in two stages. Each signal found also needs
its own mixer and matched filter, and the receiver of a slot is already that.

A wide receiver would give free tuning: a station anywhere in the passband, not only
within ±100 Hz of a slot centre. Today, a station at +250 Hz is in the search of no
slot. That would be a channelizer: one wide search, then a mixer and a filter for each
candidate. Build it if the 500 Hz channels must not be on a fixed grid.

On `2k4` and `3k`, a chip is short compared with HF delay spreads (0.5–3 ms). Thus
multipath resolves into separate paths that a rake receiver can combine. On `500`,
it usually does not (flat fading).

### Chips and codes

The transmitted chip stream is complex. Each chip is the modulation symbol
times a QPSK scrambling chip `(±1 ± j)/√2`. Two Gold sequences give the scrambling
chip, one for I and one for Q. A Gold family of degree 15 gives 32 769 sequences.
Index 0 is the **call code**, which all stations share. A hash of the callsign selects
the **own code** of a station.

The scrambler starts again at each frame boundary. Thus a receiver that has the frame
timing also has the code phase.

Over the scrambler, the two families use different modulation:

- **DS-PSK** — a QPSK data symbol that stays for SF chips, with SF in {1, 2, 4, 8, 16,
  32, 64}. Detection is coherent, with time-multiplexed pilots: one known symbol in
  every 8 (`PILOT_INTERVAL`). The rake estimates the gain of each path from the pilots
  and combines the paths by maximal ratio. SF 2 and 1 (added 2026-10-20, see
  *DS2 and DS1* under Verification) have small or no processing gain. They
  are modes for a clean, strong channel.
- **CSK** — M-ary orthogonal code keying, as on the IS-95 uplink. A symbol
  sends one of the L Walsh–Hadamard codes of length L. Thus it carries log₂L
  bits. L is in {8, 16, 32, 64, 128, 256}. Detection is noncoherent:
  - one fast Walsh transform of the descrambled chips gives all L correlations;
  - the symbol is the largest correlation;
  - the bit LLRs come by max-log from the correlation powers;
  - the rake adds the powers across paths, and descrambles each path at its own delay.

  CSK needs no pilots. The phase must be stable for only one symbol. This is good for
  HF fading at the robust end.
- **Bi-orthogonal CSK** (`bcsk`, added 2026-10-20, see *Bi-orthogonal CSK* under
  Verification) — CSK with the sign of the code as one more bit: log₂L + 1 bits a
  symbol at the symbol rate of CSK. The receiver finds the code noncoherently, as
  above. The sign is the change from the symbol before (differential BPSK). Thus there
  are still no pilots, and the phase must be stable from one symbol to the next. It
  goes in the version-2 header (Over structure).
- **DS-PSK with a code-multiplexed pilot** (`dsc`, added 2026-10-20, see *A
  code-multiplexed pilot* under Verification) — each chip carries two parts, both under
  the scrambler:
  - the pilot: Walsh code 0 (all ones) at β = 1/8 of the power;
  - the QPSK data symbol, spread by Walsh code 1 (alternating signs), at the remaining
    power.

  chip = scr · (√(1−β)·d·W₁ + √β). The two codes are orthogonal over a symbol. Thus
  on one path the pilot adds nothing to the correlator of the data. The overhead is
  that of DS-PSK, 10·log₁₀(8/7) = 0.58 dB (derived). But the pilot takes power, not one
  symbol in eight. Thus each symbol carries data: 8/7 of the rate of DS-PSK at the same
  SF.

  SF is 8 to 64 (`CDM_SPREADS`), for two reasons:
  - The data needs a Walsh code of SF chips that is not the code of the pilot.
  - The deep end is where the pilots of DS-PSK are sparse in time. DS64 on `500` has
    0.78 a second. Thus a channel that changes faster than ±0.39 Hz aliases (derived);
    the spread of the moderate Watterson channel is 0.5 Hz.

  Code 1 has the most sign changes of all the codes. A carrier error puts a slow ramp
  on the pilot across a symbol. Thus this code leaks the smallest part of the pilot
  into the data.

  A chip does not have constant amplitude now (|a·d ± b|² = 1 ± 2ab·Re d, 0.53 to 1.47,
  derived). Measured on the transmitted audio of a block
  (`tx::tests::papr_of_the_payload`):
  - the peak rises about 0.5 dB (8.4–8.5 dB over the RMS against 7.8–8.0 for DS-PSK);
  - the 99.9th percentile does not rise (6.6–6.75 dB for both).

  It goes in the version-2 header as family 3, the last free code (Over structure).

Walsh codes are exactly orthogonal and binary, and detection costs only additions. The
project rejected two other choices:
- The project first tried cyclic shifts of one base sequence (JTIDS-style CCSK). An
  m-sequence extended to 2^k chips measured a peak periodic sidelobe of 8/32
  (−12 dB) at L = 32.
- Zadoff–Chu has perfect cyclic autocorrelation, but its delay–Doppler ridge
  changes a frequency error into a wrong symbol.

The scrambler on top keeps the spectrum white for each code that a station sends.

### Rates

`decdsss modes` prints the full table. On `2k4`, with rate-½ LDPC:

| Mode | Symbols/s | Coded bit/s | Info bit/s @ r=½ |
|---|---|---|---|
| DS1 | 1920 | 3360 | 1680 |
| DS2 | 960 | 1680 | 840 |
| DS4 | 480 | 840 | 420 |
| DS8 | 240 | 420 | 210 |
| DS16 | 120 | 210 | 105 |
| DS32 | 60 | 105 | 52.5 |
| DS64 | 30 | 52.5 | 26.3 |
| CSK8 | 240 | 720 | 360 |
| CSK16 | 120 | 480 | 240 |
| CSK32 | 60 | 300 | 150 |
| CSK64 | 30 | 180 | 90 |
| CSK128 | 15 | 105 | 52.5 |
| CSK256 | 7.5 | 60 | 30 |
| BCSK32 | 60 | 360 | 180 |
| BCSK64 | 30 | 210 | 105 |
| BCSK128 | 15 | 120 | 60 |
| BCSK256 | 7.5 | 67.5 | 33.75 |
| DSC8 | 240 | 480 | 240 |
| DSC16 | 120 | 240 | 120 |
| DSC32 | 60 | 120 | 60 |
| DSC64 | 30 | 60 | 30 |

`3k` is 1.25× these rates and `500` is 0.208×. FEC rates are ½, ⅔ and ¾. The
in-band SNR that a mode needs is `Eb/N0 + 10·log₁₀(Rb / B)`, where B is the occupied
width of the profile. The CLI prints that offset for each mode. M1 measures the Eb/N0
thresholds on the channel simulator; the project does not assume them.

Voice uses the fast end. That is the cost of spreading in 2.4 kHz:

- **Voice on `2k4`:** DS4 ⅔ gives 560 bit/s, sufficient for Codec2 450.
- **Voice on `3k`:** DS4 ¾ gives 787 bit/s, sufficient for Codec2 700C.
- **Voice on `4k`:** DS2 ½ gives 1400 bit/s, sufficient for Codec2 1200. The rate
  ratio is 1.06. 1600 uses DS2 ⅔ (1.06) and 700C uses DS4 ⅔ (1.25). (Measured by the
  plan: `the_voice_modes_keep_up_with_their_codecs_only_just`.)
- **Faster codecs (2026-10-20):** On `2k4`, Codec2 1200 uses DS1 ½ (1680 bit/s) and
  1600 uses DS1 ⅔ (2240). On `3k`, 1200 uses DS2 ¾ (1575) and 1600 uses DS1 ½ (2100).
  (Derived: the rates of `3k` are 1.25 times the rates of `2k4`.) They need a clean,
  strong channel (DS2 and DS1, see *DS2 and DS1* under Verification).
- **`500`:** no voice.

Processing gain against narrowband interference is then about 6 dB. Pictures
and files can use the deep end or the fast end. DS2 and DS1 give two times and four
times the rates of DS4: 1260 and 2520 info bit/s at rate ¾ on `2k4`. (Derived: the
symbol rate is the chip rate divided by SF, and the pilots stay one in eight.) The cost
is the processing gain (3 dB and none) and the fading margin (Verification).

### Over structure

A transmission is one or more *segments*. A segment has these parts:

1. **Preamble** — twelve periods of the m-sequence A of the profile (511 chips on
   `2k4`/`3k`, 127 on `500`). Then come two periods of a second m-sequence B of the
   same length. The chips are real BPSK and unscrambled. Thus the preamble of every
   station is the same, and each receiver finds it by FFT circular correlation. The
   receiver finds a body by A. The two B periods mark exactly where the header starts.

   The project considered a sign-flip pattern and rejected it. That pattern breaks the
   one-period windows that the search uses. The preamble is 4.3 s on `2k4`, 3.4 s on
   `3k`, 5.1 s on `500`.
2. **Header** — 128 bits in a rate-¼ n = 512 LDPC codeword, interleaved, as CSK
   symbols on the call code. The fields are: version, profile, mode, depth, payload
   type, callsign, session, first frame number, blocks in this segment, frames in the
   whole transmission, CRC-16. The header uses one of three alphabets
   (`HEADER_ALPHABETS`: 64, 128 or 256 codes of as many chips, 6 to 8 bits a symbol,
   the same codeword):
   - The weak payload modes (DS32, DS64 and every CSK mode) keep CSK256. This header
     decodes wherever a payload mode decodes: 8.5 s on `2k4`, 6.8 s on `3k`, 41 s on
     `500`.
   - The fast modes send a shorter header, so that the decode starts sooner. DS4 (and
     DS2 and DS1) use CSK64 (86 symbols, 2.9 s on `2k4`). DS8 and DS16, at every rate,
     use CSK128 (74 symbols, 4.9 s). There, the header still decodes below the threshold
     of the payload.

   The field codes and the header versions are as follows:
   - The mode field has a 3-bit spread code. It keeps the codes of the original ladder,
     DS 4 to 64 as 0 to 4. It gives SF 2 and 1 the two codes that were free, 5 and 6.
     A build from before DS2 and DS1 skips a header that names them, and every build
     reads the older codes.
   - The payload type is 3 bits, codes 0 to 7. The types from code 8 up (Codec2 1600
     speech is the first) go in a version-1 header. Its type field is one bit wider and
     its session is one bit narrower (5 bits, 0 to 31).
   - The CSK alphabets also keep the original codes, 32 to 256 as 0 to 3, and 16 and 8
     took 4 and 5. An older build skips a header that names them.
   - Each type that fits in 3 bits still goes in the version-0 header, as before. A
     build from before version 1 skips a version-1 header. It could do nothing else with
     a type that it does not know.
   - Bi-orthogonal CSK (below) does not fit the one family bit. Thus it goes in a
     version-2 header:
     - The family field is 2 bits: 0 DS-PSK, 1 CSK, 2 bi-orthogonal CSK, 3 `dsc`.
     - The last of these took the last code on 2026-10-20, with SF 8 to 64 as its codes 0 to 3. Its
       header alphabet is that of DS-PSK at the same SF. A v0.0.8 or older build reads
       family 3 as no header.
     - The alphabets of bi-orthogonal CSK, 32 to 256, are codes 0 to 3 of their own
       3-bit ladder.
     - The type field is 4 bits, as in version 1.
     - The session is 4 bits (0 to 15), to make room for both.
   - Each DS-PSK and CSK header is still version 0 or 1, bit for bit as before. A v0.0.4
     or older build skips a version-2 header, as it skips each version that it does not
     know. The header of bi-orthogonal CSK is the long CSK256 header, as for every CSK
     mode.
   - The project also measured 16 and 32 and never chose them (see Verification). Thus
     the receiver does not try them.

   The receiver tries the alphabets from the shortest to the longest, each as soon as
   its chips are in. Thus it starts as early as the transmitter permits. A longer header
   seen in a shorter alphabet despreads to clean decisions. The cause: a Walsh code of
   2L chips is a code of L chips two times. The second time is negated when its top bit
   is set. Thus only the LDPC and the CRC reject it; the display identifies it by phase
   instead.

   The start-up (preamble and header) of a DS4 transmission is 6.6 s, not 12.3 s.

   (The project first built a rate-½ n = 256 header. It needed about 3.4 dB more
   signal, which made it the limit of the whole system.)
3. **Payload blocks** — `nblocks` blocks on the own code of the station. Each block is
   `depth` LDPC codewords, interleaved together. DS-PSK blocks carry a known
   pilot at every eighth symbol and a pilot at the end. Thus each block decodes alone.
   The first symbol of a bi-orthogonal CSK block is the sign reference: it carries
   no sign bit and is positive. Each frame is data bytes and a CRC-32.
4. **Resync** — the transmitter cuts a long transmission into segments. Each segment has
   a new preamble and a header with its first frame number. Thus a late listener can
   start, and a receiver that lost the signal can find its position. The sender selects
   the interval (≈ 60 s keeps the overhead near 15 %).
5. **Postamble** — it comes after the last block of the last segment. In a live stream,
   it also comes when the talker stops. It is one second of the own scrambler of the
   station, which continues from the last block, times the B sequence of the preamble.
   One second is four coherent quarter-seconds: 1920 chips on `2k4`, 2400 on `3k`, 400
   on `500`. The chips are real, at full power, with no data.

   A receiver that already follows the station has its timing, carrier and rake
   fingers. It does these steps:
   - It correlates the chips that come next with this known sequence at the lags of the
     delay profile (−6 to +20 chips).
   - It adds the powers of the four segments.
   - It declares the end of the transmission when the peak of the profile is 7 times
     its median.

   The receiver tests a live stream after every block. It tests a finished segment for
   the second after it, and reports only a yes. A miss changes nothing: a live stream
   still closes on its end frame or after six empty blocks.

   The B sequence on top of the scrambler prevents an answer from data. Data is the
   scrambler times a symbol that stays for SF chips. The scrambler alone would add this
   coherently into a peak at the main path. But B changes at every chip, and data adds
   like noise against it. Because each station has its own scrambler, the postamble of
   one station does not end the channel of a different station. The postamble costs one
   second of air time for each transmission (the picture budget includes it).

   The threshold is derived from the tail of a sum of four exponentials:
   P(X > 7 × 3.67) = 1.5·10⁻⁶ a lag. The window has about 26 independent lags. Thus the
   result is about 4·10⁻⁵ a test.

   *Measured* (`rx::tests::eot_curve`, ignored; 2.4 kHz, genie timing, 24 trials a
   point, in-band SNR):
   - Without fading: heard in 23 of 24 trials at −18 dB and in all trials from −15 dB
     (DS4 3/4 and DS8 1/2 alike; the weakest payload mode, DS64 1/2, needs −15.6 dB).
   - On moderate fading: 9 of 24 at −18, 19 of 24 at −15, 23 of 24 at −12 and all from
     −6 dB.
   - False detection: 0 in 576 tests on data (the position of the next block
     mid-stream) and 0 in 576 on noise after a transmission without a postamble. The
     highest ratio seen was 5.5.

Several stations can transmit at the same time. Their preambles overlap only by
chance. Their payloads are on different codes. The receiver opens one decoder channel
for each header that it detects. Near–far is the limit: a station much stronger than the
processing gain masks a weak station.
### Receiver chain

There is one receiver for each profile. All the receivers use the same audio. The front
end does these steps:

- It mixes the audio down by the centre of the profile.
- It resamples to four samples a chip. The resampler is a polyphase sinc, 70 dB down at
  the mixing image.
- It applies the root-raised-cosine matched filter. The filter is normalised, so a chip
  comes out at its own amplitude.

The receiver first decreases the rate of a fast sound card for all the bands at the same
time (`rx::shared_decimator`):

- A whole-factor decimator does this. It is a Kaiser sinc that passes the highest band
  edge plus the 100 Hz offset margin. It is 70 dB down from the new Nyquist frequency.
- The decimator leaves a rate of at least three times that edge. Thus, with every band
  on, 44.1 and 48 kHz go ÷4 to 11 025 and 12 000 Hz.
- The length of the resampler increases with its input rate. Thus the decimator is the
  change that made the cost of 44.1 kHz equal to the cost of 12 kHz.

Then the bands run in parallel on the thread pool of rayon.

Measured with `cargo run --release -p decdsss-phy --example realtime` (five bands, 20 ms
pushes, the 11:00:19Z ironstonerange websdr recording at 44.1 kHz, 16-thread desktop):

- 18× real time before, 51× after.
- Each change alone gave about 2× (decimator) and 1.5× (pool).
- At threshold, the decimated chain decodes the same frames as the plain 48 kHz chain to
  within 1 % (3 kHz profile, 3 dB Eb/N0, 960 frames, 40 ppm clock).
- Clock offsets of ±100 and ±300 ppm change nothing at 4 dB.

1. **Search** — The search never stops, whatever else is open.
   - It is an FFT circular correlation of sequence A of the preamble across frequency.
   - The frequency steps are half bins across ±100 Hz. The half-bin steps come from a
     second FFT of the window times e^{-jπn/N}.
   - The search scales each window by its own median.
   - It sums the last three to eight windows.
   - The threshold is a gamma-tail threshold from a false-alarm rate of 10⁻⁴ a window.
   - After the first crossing, the search lets two more windows come in, so that the
     result becomes stable.

   The scale of each window is important. A signal with fading changes the level between
   windows. Without the scale, the tail of the sum became heavier: six false alarms a
   minute on payload alone.
2. **Candidates** — The receiver follows up to four preamble candidates at the same
   time. A false alarm stops by itself and cannot block a real preamble.
   - The receiver correlates each period of the preamble coherently with A and B at
     early, prompt and late timing.
   - A loop follows the period boundary.
   - The receiver ignores periods that contain no signal, because the search window
     starts early.
   - The end of the preamble is the period that best fits the full pattern: twelve A,
     then two B. The fit weighs each period by its correlation power over the noise.
     This is a generalized likelihood in which the fading gain of each period is
     unknown. Thus a period lost in a fade adds nothing to the fit, and does not give a
     random answer.
   - The B pair must be visible: 2 nats of its own evidence, B over A.
   - The fit must be better than the fit of the period before and of the two periods
     after.
   - If no B pair is ever visible, the receiver takes the period with the best fit when
     the pattern fits by 20 nats or more.
   - A line through the period boundaries gives the clock and the header start.

   *The 500 Hz header on fading* under Verification gives the reason, and the per-period
   ratio test that this method replaced.
3. **Header** — The header is CSK symbols on the call code (the alphabets are above).
   The receiver uses:
   - the rake fingers from the delay profile of the preamble;
   - a log-Bessel noncoherent metric;
   - the de-interleaver;
   - the LDPC decoder.

   If no alphabet decodes at the position that the preamble gave, the receiver tries
   each alphabet again one preamble period earlier. Then it tries one period later
   (`header::HEADER_SHIFTS`). The reason: a faded B pair puts the end of the preamble
   one period out, and this occurs more frequently than any other error.

   After the header decodes, the receiver knows its chips exactly. It uses them for two
   functions:
   - It refines the timing, the clock and the carrier. The refinement uses a quarter
     second at a time over a fine lag grid, and follows the timing from segment to
     segment.
   - It puts the fingers at positions from the profile of the tail of the header. These
     positions are on the same reference as the end position.
4. **Payload** — There is one channel for each decoded header, on the own code of that
   station. Several channels operate at the same time. Each block starts with a
   pre-pass:
   - The pre-pass makes the delay profile from the first pilots (DS-PSK) or from the
     Walsh peaks of the first symbols (CSK).
   - It puts fingers on the peaks of the profile by deconvolution (CLEAN, with the
     raised-cosine pulse response).
   - It moves the reference onto the strongest path.

   The pre-pass is a wait of four seconds of pilots. The receiver waits only when the
   fingers are old:
   - A block that follows a fully decoded block starts immediately. It uses the fingers
     and the reference that the known-chip refinement of that block left (below).
   - The first block also starts immediately, with the fingers and the reference of the
     header.

   Without this rule, the instruments do not move for the first four seconds of each
   block and then catch up. For a DS4 block of 4.4 s, that is most of the block. In
   `rx::tests::the_channel_keeps_up_with_the_signal_between_blocks`, the counter did not
   move for 2.7 s. Now that time is less than a second.

   Frame loss through the full receiver, 32 to 48 transmissions a point, with the wait
   compared with an immediate start:
   - DS4 2/3 depth 2 on moderate fading (14, 18, 22 dB) and on AWGN (2, 4, 6 dB), and
     DS8 1/2 on moderate fading (6, 9, 12 dB): identical, to the frame.
   - CSK64 1/2 on moderate fading: at 6 dB 65.1 % to 60.9 % lost, at 9 dB 9.4 % to
     8.3 %.
   - DS16 3/4 on good fading with 20 ppm: at 9 dB 23.4 % to 21.1 %.
   - The other points are equal.

   Thus the pre-pass did no work that the refinement had not done.

   Then the receiver works symbol by symbol as the samples arrive:
   - rake despreading;
   - an early/late timing loop on the sum over all fingers;
   - a carrier loop from pilot gains or from successive CSK peaks. The loop updates only
     when the phase steps agree, and its step and excursion have limits;
   - each six seconds, a conservative searcher. It moves the reference only to a path
     that is a third of a chip away and 1.8 dB stronger.

   At the end of the block:
   - DS-PSK combines with smoothed, interpolated pilot gains. The filter is a triangle
     of the same length in time at every SF: [1 2 1]/4 at SF 4 and above, twice that
     length at SF 2 and 1 (see *DS2 and DS1*). Power subtraction decreases a gain where
     a finger is not clearly above its estimation noise.
   - CSK sums a log-Bessel metric over the fingers.
   - Then the de-interleaver and the LDPC decoder run.
   - The receiver combines DS-PSK two times: first by a G-RAKE (below), then by the rake
     for each codeword that the LLRs of the G-RAKE do not decode.

**G-RAKE** (`rx/grake.rs`; Bottomley, Ottosson and Wang, IEEE JSAC 2000, the
parametric form). The G-RAKE despreads the symbols again on a half-chip grid. The grid
extends three chips on each side of each finger (at most 40 delays). The G-RAKE combines
the results with w = Q⁻¹p₀:

- p₀ is the composite response of the paths on the grid;
- Q is the share of the adjacent chips in that response, plus the noise of the matched
  filter.

This is equal to the chip-level LMMSE equaliser with despreading after it. The paths
come from the smoothed pilot gains: a deconvolution removes the pulse overlap between
fingers. Thus the weights follow a fade pilot by pilot, as the weights of the rake do.
The noise is the pilot-gain scatter of the main finger minus the inter-chip share of the
model. Then the QPSK LLRs are exactly 2√2·L·Re(wᴴy).

*Derived* (tests in `grake.rs`): with two paths one full chip apart, the chip SIR of the
rake stops at (|a₀|²+|a₁|²)²/(2|a₀|²|a₁|²). That is 3 dB for equal paths, at any SNR. At
30 dB, the G-RAKE gets 10.7 dB there (equal paths leave a null in the band). It gets
27.9 dB with the second path at half amplitude, also at 30 dB.

Verification gives the effect of the G-RAKE on the simulator. It has no measurable
effect at SF 4 and above, and a large effect at SF 2 and 1 (*DS2 and DS1*).

**Decision-directed equaliser** (`rx/ddeq.rs`, "coast and rewind"). The receiver uses
it for each DS-PSK block in which the G-RAKE and the rake leave a codeword not decoded.
The rake and the G-RAKE know the channel from the pilots only. This equaliser learns
from all chips:

- Its taps are a half chip apart. They extend from 5 chips before the main path to 7
  chips after it (25 taps).
- It equalises the chips of a symbol, removes the scrambler, adds the chips and decides
  the QPSK point. A pilot is a known decision.
- The decision, spread again, is the target of a least-squares fit with a memory of
  60 ms. The fit keeps the correlations and solves the taps each 8 chips (Cholesky),
  with 1 % of the sample power added to the diagonal. A carrier loop of the second
  order follows the phase that stays.
- Thus the equaliser coasts on its own decisions between the pilots.

A fade can make the decisions wrong, and then the taps follow them. Thus the equaliser
goes through the block three times: forward, backward from the end state of the forward
pass, and forward again. Each symbol comes from the pass with the least error in the 25
symbols around it. The backward pass reaches the symbols after a fade with taps from
good signal.

Decisions cannot show the rotation of the constellation. Taps that find the signal
without pilots can lock a quarter turn or a half turn away: all decisions agree and all
pilots are wrong. The mean of the last pilots shows this, and the taps turn back.

The chips are on one straight line from the first symbol of the block, at the clock and
carrier of the block start. The equaliser does not use the moves of the loops in the
block. A pilot search (±60 ms) moves the line only when the signal is more than 4 chips
away from the tracker. The LLRs are 2√2·Re y / σ², with σ² the error power around the
symbol, not less than 0.02. `DECDSSS_NO_DDEQ` turns the equaliser off for a comparison.
See *The decision-directed equaliser* under Verification.

**I/Q recordings** (`decdsss_dsp::sideband`, `decdsss rx`). An AM transmitter sends the
same audio on the two sidebands, and each sideband fades independently on HF. `rx`
reads a two-channel WAV as I/Q (`--iq`, or a name that ends in `_iq`) and decodes it
four times: upper sideband, lower sideband, both sidebands against the carrier
(synchronous AM) and the envelope. All frames go to one assembler, as do the frames of
more recordings on the same command line. A recording without a carrier (within
±150 Hz, 20 dB above the median of that search) gives the two sideband branches only.
This is for files: the carrier filter runs forward and backward. The window does not
have it.

When all the codewords of a block decode, the receiver modulates the block again and
runs the refinement above on it. Thus the receiver learns the clock and the carrier
again in each block.

**Slips** (`rx/rewind.rs`, from the rewind of BinModem). A sound card or a network
stream can drop or repeat a buffer. This moves the signal by the length of that buffer.
Then the track is wrong by some chips. The early/late loop cannot correct such an error.
The block pre-pass (−6 to +20 chips, on a few pilots) frequently cannot see it.

A watch on each channel measures the signal that the fingers collect. It does this each
quarter second (at least 12 symbols). The signal is the energy minus the noise. The
watch measures the noise in the same way at a position with no path:

- DS: eight chips after the last finger;
- CSK: the mean power of the other codes times H_L, the mean of the largest of L noise
  powers.

A window 5 dB below the settled level is a loss. Then a search runs on the stored
samples. Over the symbols since the loss, it calculates the despread power at each lag
within ±60 ms. A shift of the full finger pattern is a slip if all of these conditions
are true:

- The shifted pattern collects two times the power that the pattern collects at its
  present position.
- The shifted pattern collects at least 0.4 of the settled signal.
- The energy moved in one clean step. That is: the old lag is empty after the step and
  the new lag is empty before it, with the noise subtracted. A fade from one path onto
  a different path does not pass this test.

Then the receiver does these steps:

- The tracking state goes back to the snapshot from before the step. The watch takes a
  snapshot each window.
- The receiver despreads the symbols again from there, with the track moved from the
  step on.
- The known-chip refinement of the block starts at the step.

The receiver does nothing special in a fade. BinModem holds the loops in a fade. Here,
that hold caused DS4 to lose full transmissions on moderate fading, because it held the
loops at the start before they were stable.

**Slips in the preamble and the header** (2026-10-20). Listeners of Rory on other
computers lost sync in the preamble and the header. They listened to the web page of a
KiwiSDR, played into VB-Cable. The browser connects the clock of the Kiwi and the clock
of the sound card with a buffer. The buffer becomes empty or overflows, and the audio
after that point arrives a few milliseconds early or late. Their videos showed:

- the A correlation of the preamble went away after eight or nine periods, while the
  signal was still strong;
- a second candidate found the same preamble again;
- the Walsh peaks of the header were clean and then became noise;
- the delay profile of the payload had peaks 6, 13 and 20 chips from the fingers at 3k.
  These are near multiples of a 128-sample Web Audio block at 48 kHz, 6.4 chips
  (*derived*).

The preamble and the header had no method to follow a slip. Some slips in sequence also
defeated the rewind of the payload. Now:

- *The simulator slips* (`decdsss_chan::slip`, `sweep --slip-every SECS`): at
  exponential gaps, the simulator drops 1 to 3 blocks of 128 samples or plays them as
  silence, with equal probability.
- *Preamble* (`rx/preamble.rs`): a strong preamble can go away (a period below −5 dB of
  the strongest period). Then the receiver searches that period for A or B over ±60 ms,
  one sample at a time. If that search fails, it searches the next period. A lag moves
  the track if all of these conditions are true:
  - the lag holds half the power of the strongest period;
  - the old lag is empty (below a quarter of that power);
  - the new lag is empty in the period before. If it is not empty there, it is a path
    that was always there, not a slip.

  The period that contains the slip is not used for the clock line, the delay profile
  or the carrier steps. The line fit uses the boundaries, each minus the slips before
  it. The header starts after all the slips.
- *Header* (`rx/header.rs`): the symbol loop stores its state before each symbol. It
  runs the watch of the payload on the header (windows of a quarter second, four symbols
  at least). On a loss, the receiver searches the symbols since the loss over ±60 ms on
  the finger pattern. A clean step rewinds the loop to the symbol where the slip
  occurred, with the track moved. Then the loop takes the symbols again. The known-chip
  refinement after the header decodes starts at the last slip, because it fits one line.
- *CSK's watch and search* use the power of the decided code minus H_L times the mean of
  the other codes, symbol by symbol. At a wrong lag, the largest code of a small
  alphabet still holds about H_L/L of the energy of the chips (a third at CSK8,
  *derived*). A smoothed noise level accepted this energy as signal. Thus the receiver
  never saw a CSK8 slip before.
- *A search at the payload's start*: the slip search runs after the first window of the
  first block, and after the first window of a block that follows a failed block. It
  runs if the watch saw a loss or not. There are two reasons. The watch has nothing to
  compare the first window with. A slip at the end of the header puts the full payload
  at the wrong lag. This search never starts the reacquisition (*Reacquisition*, below).
- *Two slips close together*: when the receiver applies a slip, it takes a snapshot at
  the symbol where it applies the slip. Without this snapshot, a second slip rewound to
  a snapshot from before the first slip and cancelled the first slip. Then the receiver
  found and cancelled the two slips in turn for the remainder of the block. This change
  alone took CSK64 ½ with a slip every 3 s from 31 % frames lost to 0. The in-block path
  searcher also starts its chunk again at a slip, because a chunk across a slip also
  shows the signal at the old lag.
- *Noise is not a slip*: the receiver accepts a shift only if the power that it collects
  is 8 robust standard deviations above the median of the searched lags. A robust
  standard deviation is 1.4826 MAD over those lags. Near threshold, the watch shows a
  loss by chance. Then the receiver accepted the best of a thousand noise lags as the
  signal. Before this rule, DS64 ½ at 3 dB Eb/N0 decoded 8 headers of 24, against 22
  before the header search.

Switches for measurements: `DECDSSS_NO_PREAMBLE_SLIP`, `DECDSSS_NO_HEADER_SLIP`,
`DECDSSS_NO_START_SLIP` (and `DECDSSS_NO_REWIND` as before).

One rule was tried and removed. The rule: the two B periods must each have a tenth of
the power of the strongest period before the preamble can end. Its purpose: a preamble
that slips away into noise must not look like A then B. On moderate fading, a B period
is frequently that weak. The rule caused DS8 ½ to lose seven headers in 32 at 12 dB.
The searches make the rule unnecessary.

**`dsc` blocks** (`rx/payload.rs`, the DS-PSK path with `DsWork::cdm`). The receiver
despreads each symbol one time for each finger, as for DS-PSK. It correlates each symbol
two times: with Walsh code 0 (the pilot; the plain sum) and with code 1 (the data).

The receiver sums the pilot coherently over *chunks* of eight symbols. A chunk holds the
energy of a DS-PSK pilot symbol at the same SF (8·L·β = the energy of L chips, derived).
The chunks come at the same rate as those pilots. The chunks drive the same
functions as the pilots of DS-PSK:

- the carrier loop (the product of successive chunks);
- the delay profile of the pre-pass and of the in-block searcher;
- the display.

Chunks of 64 chips were tried first. At SF 64, such a chunk is one symbol with an eighth
of the energy of a DS64 pilot. The carrier loop failed at low SNR (measured under *A
code-multiplexed pilot*). The early/late loop and the watch use the sum of the power of
the two codes.

The decoder does not use the chunks:

- The pilot correlation of each symbol is a raw channel estimate.
- The decoder combines the data with a smoothed estimate: the raw estimates, smoothed by
  a triangle.
- Leave-one-out cross-validation selects the width of the triangle for each block
  (`cdm_half_width`). It predicts the raw estimate of each symbol from the estimates of
  the other symbols. It takes the half-width (1 to 256 symbols) with the smallest
  squared error, summed over the fingers.
- The raw estimate is the channel plus noise, and this noise is independent of the noise
  of the adjacent estimates. Thus the error is the noise (the same at every width) plus
  the error of the prediction itself.
- Thus the smallest error gives the width that estimates the channel best, at any fading
  rate and SNR (derived). A channel that does not change, at a low SNR, takes a long
  triangle. A fast channel at a high SNR takes a short triangle
  (`cross_validation_picks_…`).

This method gives no gain for the pilots of DS-PSK. A channel faster than the Nyquist
rate of those pilots has aliased before the method tries any width.

Then these steps follow: power subtraction for each finger as for DS-PSK, maximal-ratio
combining of the data code, and the LDPC decoder. There is no G-RAKE. It gave DS-PSK no
measurable gain at SF 4 and above, and `dsc` is SF 8 to 64.

**Reacquisition** (`rx/reacq.rs`, all four families). The slip search above looks for a
move of the finger pattern, in one clean step, over the last four seconds and ±60 ms.
These conditions defeat it:

- a fade that is longer than that;
- a cause that moves the carrier while the signal is away (the drift of a rig, or a
  carrier loop that moves on noise);
- a cause that moves the timing in a way that the step test cannot see.

Thus, while the watch reports a loss and the slip search finds nothing, a second search
looks for the station. It uses the known part of the signal, one watch window at a time:

- DS-PSK: the pilot symbols, each coherently;
- `dsc`: the pilot code, coherently over a quarter of a second;
- CSK and bi-orthogonal CSK, where the data is unknown: the largest Walsh correlation of
  each symbol.

The search takes each of these at each lag of the finger pattern, moved by up to ±60 ms
in half chips. It also takes each at carrier offsets within ±4 Hz, with bins of
1/(2·coherent length) apart. The offsets apply where a unit is sufficiently long for a
bin to be narrower than ±4 Hz: `dsc` has 2 Hz bins, and most other modes have one bin.
The search scales the cells of each window by their own median, as the preamble search
does. It sums the windows of approximately the last two seconds (at most eight windows).

The thresholds:

- With known chips, a cell in noise is a sum of exponential powers. Thus the threshold
  is the gamma tail at a false-alarm rate of 10⁻⁴ a test over all the cells
  (Wilson–Hilferty).
- But two fingers within approximately a chip of each other see almost the same noise. A
  sum of correlated exponentials has a heavier tail than the gamma of that number of
  terms. Thus the search measures the shape from the cells of each window.
- For a gamma of shape k, Var(ln X) = ψ₁(k), the trigamma function, at any scale. The
  logarithm prevents a bias from the few cells with signal (derived).
- Without the measured shape, `dsc` found stations that were not there in the middle of
  a fade: four times in one 20 s fade, at scores 1.00 to 1.23 times the threshold.
- The Walsh maxima are not exponential. Their threshold is a robust z-score (median and
  MAD over the cells) with a margin of 1 over the normal quantile.

A cell gives the position of the station if all of these conditions are true:

- The cell is above the threshold.
- The cell is not at the position of the loops.
- The cell holds at least two times the power at the position of the loops. This is the
  ratio of the slip search, with the noise subtracted from the two powers. Without this
  ratio, a path that replaces a different path in a fade looks like a move of the
  pattern onto that path.

Then the tracking state goes back to before the loss. The receiver despreads the symbols
again, with the track and now also the carrier moved from the window where the station
came back. This is the same rewind as for a slip. If the search finds the station at the
position of the loops, the station was only weaker. Then the watch starts again from the
present level. While the search can continue, the watch stays in the lost state for up
to a minute, not four seconds.

A slip that one of the two searches finds in a fade starts where the signal comes back.
It does not start at the split between the two lags. In a fade, the two lags hold noise
and the split can be anywhere. The reason for this rule: the known-chip refinement of
the block starts at the slip. When the refinement started in the silence, it fitted the
clock to the noise. Then the next blocks started with an error of some chips.

`DECDSSS_NO_REACQ` switches the search off, and also the longer watch. The cost of the
search is small (measured). 334 s of moderate-fading audio went through `decdsss rx` on
the 2.4 kHz band:

- with the search: 11.4 s for DSC16, 4.7 s for DS8 and 10.0 s for CSK64;
- without the search: 10.1, 6.3 and 13.0 s. DS8 without it also lost 4 of 60 frames, and
  these caused rewinds of their own.

The window shows *searching* on the card of the station while the search runs. It counts
the times that the search moved the track.

**The block-end refinement and the carrier.** The known-chip refinement measures the
carrier error over quarter-second segments, from the carrier at the start of the block.
Thus an error near a multiple of 4 Hz is one full turn a segment and looks like no
error. The fit then finds the chips poorly. It set the carrier back to the value at the
start of the block. This cancelled what the carrier loop had learnt in the block.

This occurred after a fade in which the carrier moved 3 Hz. DS8 stayed 4 Hz off in block
after block, and the timing fitted on it moved by chips each block. Now, when the loop
ends the block more than 0.5 Hz from its start value, the receiver also tries the
refinement from the end value. It keeps the fit that finds the chips better (the larger
sum of segment correlation powers). With this change, the same transmissions held the
carrier to 0.03 Hz with no slips.

Why not one early/late loop on one finger? With two paths approximately a chip apart,
the late arm collects the correlation tail of the next path. Then the loop becomes
stable between the paths or moves off them. This is a finding, not a guess: it was the
cause of a sequence of blocks lost at high SNR on a two-path channel.

### FEC

DecDSSS has its own quasi-cyclic LDPC codes. They are IRA codes (the parity part is a
block zig-zag accumulator). Thus the encoder is a running XOR. The payload codes are
n = 1152 (Z = 48, 24 block columns) at rates ½, ⅔ and ¾ (k = 576 / 768 / 864). The
header code is rate ¼, n = 512, k = 128 (Z = 32).

The info part of the payload codes is a design of this project:

- Six columns have weight 5 and the other columns have weight 3. This is the best of six
  weight patterns tried.
- The four columns of the header all have weight 8, the best of 3–12.
- The rows are filled evenly.
- The circulant shifts come from a seeded PCG32, so that the lifted graph has no 4-cycle
  (tested by brute force).

The design seed is the best of 40 on simulated frame errors. The program generates the
designs again from the seeds at start-up. A fingerprint test fixes them. Thus a change
that makes old transmissions undecodable fails CI.

The decoder is layered normalised min-sum on float LLRs. It stops when the syndrome is
zero. The normalisation α was tuned for each code on frame errors at threshold and
1.2 dB above it. The result is α = 0.9 for the payload codes and 0.85 for the header. The first guess,
0.8, left some frames stuck on a single wrong degree-1 parity bit. Plain min-sum lost
2 dB on the header.

Measured on BPSK/AWGN, 400 frames a point, true-LLR input, with noise that the seed
selection never saw (`cargo test -p decdsss-fec --release -- --ignored
--nocapture sweep`):

| Code | Eb/N0 for FER 10⁻² | Normal-approximation limit | Gap |
|---|---|---|---|
| payload ½ (n = 1152) | ≈ 1.85 dB | 0.85 dB | ≈ 1.0 dB |
| payload ⅔ | ≈ 2.5 dB | 1.65 dB | ≈ 0.85 dB |
| payload ¾ | ≈ 2.9 dB | 2.19 dB | ≈ 0.7 dB |
| header ¼ (n = 512) | ≈ 2.3 dB | 0.52 dB | ≈ 1.8 dB |

The limit is the normal approximation to the finite-length capacity of the BI-AWGN
channel (Polyanskiy–Poor–Verdú: R ≈ C − √(V/n)·Q⁻¹(ε) + log₂n / 2n). Numerical
integration gives it for this code size, rate and FER. It is an approximation, not a
bound that a real code cannot exceed. The header has the largest margin for improvement.

The time interleaver is a golden-ratio stride permutation over a block of codewords. A
run of B consecutive faded bits comes from B code positions about N/B apart, and from
all the codewords in equal shares (tested). The frame CRCs are CRC-16 (headers) and
CRC-32 (payload frames).

## Payloads and link layer

- **CQ packet** (done): a CQ is only a header.
  - The header already carries the callsign (rate-¼ LDPC, CRC-16, CSK on the call code).
    Thus a CQ is a preamble and a header with `nblocks` 0 and `PayloadType::Cq`.
  - A CQ has no frames and no container. Nothing after the header must decode too
    (`link::cq`). The receiver already treated a header that announces no blocks as
    complete.
  - A CQ always uses the long CSK256 header, whatever mode is set. The mode field is
    fixed at DS64 1/2, and this value selects the long header.
  - The transmitter sends 2 copies by default (`--copies`, up to 8). The receiver can
    decode each copy alone. Thus when a fade or a burst removes one copy, the other copy
    stays. `frame0` is the copy number and `total_frames` is the number of copies.
  - Two copies on 2.4 kHz are 25.5 s of signal. This is the count of the CLI: two
    preambles and headers and the 1 s postamble. `cq::tests` checks the estimate against
    the real chips.
  - The receiver reports the CQ on the header event: `CQ from CALL` in the CLI and in
    the Messages panel of the window. It reports the CQ one time, for any number of
    copies that arrive.
  - The CQ button of the window sets up a CQ. The button is in the chat box under the
    transmit controls, with Send. `tx --cq` is the CLI command.
  - The Messages panel (`app.rs::message_text`):
    - A CQ row has a green tint and a CQ tag.
    - A message that names the callsign of the operator has an orange tint. The call
      is in an orange chip.
    - Each callsign (that of the sender, or one in the text) is a link. The link starts
      a reply in the chat box.
  - *Measured* (`tests/cq.rs::cq_curve`, ignored). The conditions are 2.4 kHz, 24 trials
    a point, carrier offset and clock error, and in-band SNR. The result is the number
    of trials in which the receiver heard the call:
    - AWGN, one copy: 24 of 24 down to −14 dB.
    - AWGN, two copies: 24 of 24 down to −16 dB.
    - Moderate fading, one copy: 21 of 24 at −12 dB.
    - Moderate fading, two copies: 24 of 24 at −12 dB, 19 at −14 dB and 5 at −16 dB.
  - The text column of the test counts only the decode of the header of a text CQ
    (DS8 1/2). This count is too good for the text CQ, because its data frame must
    decode too. But the text CQ lost the header on AWGN at −16 dB (1 of 24). It also
    lost the header on fading at −12 dB (13 of 24, against 24 for the packet).
  - Not done:
    - A soft combination of the headers of the copies. Today the receiver decodes each
      header alone. Thus two copies help by chance, not by addition.
    - A CQ that carries more than the callsign (grid, a reply request).
- **Text** (done): a CQ call or a few lines of chat, up to 1000 bytes of UTF-8. Text is
  a payload of its own (`PayloadType::Text`, `link::text`).
  - Text uses the file functions: the container with no file name, erasure-coded frames,
    `--parity` and `--repeat`. Thus it has the same protection as a file.
  - The receiver shows the text as a message and does not save a file. The message is
    in the Messages panel of the window, in the CLI as `TEXT from …`, and as a line in
    `messages.log` in the output folder.
  - Text always goes out at depth 1. A message is one or two frames. A deeper block
    would add empty frames to the message and multiply the air time by the depth.
  - Before, a CQ went out as text ("CQ CQ CQ de CALL CALL CALL pse K"). `tx --text`
    still sends this text. But the CQ button and `tx --cq` now send the CQ packet above.
  - The start-up (preamble and header, 6.6 s or more) is most of the air time of a short
    message. Thus a robust mode adds only a small cost. A text CQ at DS8 1/2 on 2.4 kHz
    is 17 s of audio, with the postamble.
  - Text operates in each bandwidth and in each 500 Hz slot. An end-to-end test through
    the simulator covers 2.4 kHz and the +500 Hz slot (`tests/text.rs`). A test through
    the cables in the window covers it also.
- **Files** (done): one-way, erasure-coded.
  - The file goes into a small container (name, length, CRC-32). The sender cuts the
    container into `K` data shards and adds coded shards. The code is Cauchy
    Reed–Solomon over GF(2^16), ported from COFDMtv, which has it from aicodix.
  - Any `K` different frames rebuild the file, whatever the pattern of the losses.
  - The data of each frame is `[ident u16][K u16][shard]`. Thus a receiver learns `K`
    from any frame that it hears, and frame numbers are not necessary.
  - A pass sends the `K` data frames and then some coded frames (`--parity`, 25 % by
    default).
  - Each subsequent pass (`--repeat`) sends *new* coded frames. Thus each frame of the
    next pass helps, whatever the first pass lost. The old plain repeat helped only when
    a repeated frame was one of the lost frames.
  - The cost to decode follows the number of data frames that are missing, not `K`.
  - A 2400-byte file through slow fading lost 3–5 frames of 38 a pass. This file now
    arrives in one pass with 10 coded frames (4 of 5 seeds). The fifth seed lost 13 of
    48, which is more than the code covers.
- **Compression** (done):
  - Before the sender cuts a file into shards, it tries LZMA2 (`lzma-rust2`) and PPMd
    variant I (`ppmd-rust`) in parallel threads. PPMd uses orders 3, 4, 6, 8 and 16 and
    a model of 64 times the file size, up to 64 MiB. The sender keeps the smallest
    result (`link::compress`).
  - The sender expands each result again and compares it with the original before it
    uses the result.
  - The result then goes in a second container form, `"DC"`. This form adds the method
    (3 bytes) and the original length. The CRC-32 is over the original data.
  - A file that does not become smaller (a JPEG, a ZIP) stays in the plain `"DS"` form.
    Pictures always stay in the plain form. Thus the receiver can still draw the front
    of a picture while the picture arrives.
  - A message goes compressed only when this decreases the number of data frames. The
    receiver can read a plain message frame by frame. It can read a compressed message
    only when the message is complete.
  - The sender does not try files larger than 2 MiB.
  - Receivers before v0.0.11 know only `"DS"`.
  - *Measured* (`compress::tests::measure_sizes`, bytes out for LZMA2 / best PPMd):
    - DESIGN.md, first 600 bytes: 451 / 375.
    - DESIGN.md, first 6000 bytes: 2977 / 2596.
    - DESIGN.md, all 144636 bytes: 49897 / 41671.
    - `tx.rs` (82304): 19398 / 16342.
    - The 1 MB PNG screenshot: 829099 / 757670.
  - Through the modem: a 6000-byte Markdown file went out as 2965 bytes. This is 30
    data frames, not 59, at DS4 3/4 (104-byte frames, CLI summary). The file came back
    byte for byte.
- **Pictures** (M3, done): a progressive JPEG, in pure Rust.
  - `jpeg-encoder` writes the JPEG. `zune-jpeg`, through `image`, reads it. There is no
    C code, unlike the mozjpeg/libwebp method of COFDMtv.
  - The sender scales the picture (Lanczos) to a size from a ladder. The ladder has √2
    steps in pixel count, from 256 pixels to 1 M.
  - The sender uses the largest size whose JPEG fits the byte budget at a quality of at
    least `--min-quality` (default 30). It finds this size by bisection.
  - The budget is the number of bytes that `--air` seconds of one pass carry
    (`max_stream_bytes`). The budget is exact: it is the same arithmetic as the plan of
    the sender. A test compares it with the real chip count.
  - The picture goes out as an ordinary erasure-coded file. The payload type of the
    header is set to Picture.
  - The data frames go first and in order. Thus the front of the file is readable while
    the remainder is in transit. The receiver draws the picture after each block.
    - `Assembler::front` gives the bytes that the receiver holds from the start without
      a gap.
    - `decode_partial` decodes these bytes with the end-of-image marker put on the cut.
      If the cut scan does not decode, it decodes up to the last complete scan.
  - A JPEG with 6 scans for each component shows the full picture, blurred, from about
    a fifth of the file. Then the picture becomes sharper. The scans are the DC of each
    component, then 5 equal bands of AC coefficients. This is the script of the encoder,
    and you cannot adjust it.
  - Measured on one 192×144 photograph at quality 40 (4198 bytes). The PSNR against the
    original is:
    - 18.4 dB with 20 % of the file;
    - 19.7 at 30 %;
    - 21.3 at 40 %;
    - 22.8 at 50 %;
    - 25.1 at 60 %;
    - 26.9 at 75 %;
    - 28.6 for the full file.
  - Four scans for each component would be 6 % smaller and 1.4 dB worse at half the
    file.
  - Not done:
    - A custom scan script. Successive approximation of the DC and the low AC first
      would make the first scans sharper.
    - A transmission of only the scans that fit, with the remainder on a later pass.
  - Examples (a 797×1200 photograph, 120 s a pass, 25 % coded frames):
    - DS4 ¾ on 2.4 kHz gives 147×222 at quality 48 in 5319 bytes.
    - DS8 ½ gives 62×93 at 47 in 1576 bytes.
- **Voice** (M4, link layer and CLI done): Codec2 450 on `2k4` and 700C on `3k`. The
  mode is the one that `Mode::voice` names (DS4 ⅔ and DS4 ¾). Voice goes as store-and-forward
  "overs": the sender compresses a recording and sends it, and the receiver rebuilds
  the speech. Codec2 1200 and 1600 are also available, on the fast modes (*Faster
  codecs* below).
  - *Codec.*
    - The pure-Rust `codec2` crate (0.3.1) has no 700C or 450. Upstream removed 450 in
      July 2023.
    - Thus `decdsss-codec2` vendors the C core of the last commit that had 450
      (9f5e2de). `cc` compiles it (no CMake, MSVC and gcc).
    - A portable macro replaces the variable-length arrays, because MSVC has none.
    - The codebooks are pre-generated. The README in the crate has the details, and
      `vendor_codec2.py` does the work again.
    - The core is LGPL-2.1, linked into a GPL-3.0-or-later program. A relink is
      possible because the core builds from source.
    - Modes 3200–1200 are also there.
  - *Framing.*
    - The payload type gives the codec (`Voice` = 700C, `Voice450`, `Voice1200`,
      `Voice1600`).
    - The frames of the codec are packed back to back as bits. A modem frame holds a
      whole number of codec frames. At DS4 ⅔, 92 bytes hold 40 frames of 450, 18 bits
      each. At DS4 ¾, 104 bytes hold 29 frames of 700C.
    - Thus a modem frame that does not decode is a silent gap of known length (1.6 s at
      450, 1.2 s at 700C). The next modem frame starts on a codec frame.
    - The frame number of the header puts a frame in time. Thus a listener who joins at
      a later segment hears the remainder.
    - Voice has no erasure coding and no ARQ. It has LDPC and the interleaver only.
  - *Rate.*
    - A modem frame carries 720 bits of speech in 1.37 s of signal at DS4 ⅔ on 2.4 kHz.
      This is 1.17 times the 450 bit/s of the codec.
    - The ratio is 1.05 at 700C on 3 kHz (29 × 28 bits per 1.10 s block of DS4 ¾).
    - Thus the payload is as fast as the speech, but with a very small margin.
    - A 6.6 s preamble and header come first (12.3 s before the short headers). Thus a
      live stream would need a buffer of about a minute at the listener to continue
      through one resync.
    - Thus voice is store-and-forward. A 10 s recording is 23 s of signal (6.6 s of
      preamble and header, then the payload).
  - *Receive.*
    - `Assembler` collects voice by (call, session), as it does for files.
    - The receiver can render the speech received so far at any time (`voice_speech`).
      It puts silence where frames are missing.
    - The receiver gives out the full speech when all frames are in (`take_voice`).
    - The CLI writes `CALL-SESSION.wav` (8 kHz). It writes a `-partial.wav` for a
      transmission that did not finish.
  - *Keying.* `--vox` (CLI) and the VOX box (window) put 0.4 s of 1 kHz and a 0.3 s
    pause before the signal. Thus a radio on VOX transmits before the preamble starts.
    Without VOX, you key the radio, as for any transmission.
  - *Live.* `Voice: live` in the Transmit panel streams while you hold the PTT
    (`link::live`, `phy::tx::LiveTx`, GUI `live.rs`).
    - The stream is one very long segment (4095 blocks, frame total 0), sent without a
      gap.
    - Each modem frame is behind a number byte (speech 0..253, END, FILLER).
    - A block takes all the speech frames that are ready and a filler for the remainder.
      Thus the signal never stops.
    - The receiver puts silence where numbers are missing and ignores fillers.
    - The receiver plays the frames that arrive through a jitter buffer. The buffer
      holds a second of speech before the playout starts, and again after the buffer
      becomes empty.
    - The receiver closes the channel after the end frame, after the postamble (Over
      structure, 5), or after six blocks with nothing decoded.
    - The microphone signal is levelled (peak follower, at most +30 dB), changed to
      8 kHz and encoded while you speak.
    - The transmitter starts the preamble and header immediately. Thus it sends the
      speech from the start-up time (6.6 s at DS4) afterwards. It sends this backlog at
      1.17 times the rate of the codec until no backlog remains. Then it sends fillers.
    - Simulated end to end (`tests/live.rs`: 12 dB AWGN, offset, clock error, 25 s of
      speech):
      - each speech frame arrives;
      - the receiver sees the end (the postamble within 3 s of the end of the signal);
      - the playout never becomes empty;
      - the first speech is heard 16 s after the key-down with the long header (about
        10 s with CSK64).
    - Through VB-Audio cables, the window streamed from a cable "microphone" for 12 s.
      The CLI received the header and five blocks, and saved 12.8 s of speech at the
      end frame.
    - The check of the speech player was a tone: the player played it into one cable,
      and a recorder recorded it from the other cable.
  - *Faster codecs (2026-10-20).* Codec2 1200 (48 bits per 40 ms) and 1600 (64 bits per
    40 ms) are for the fast modes. In these modes a modem frame carries speech faster
    than you speak it. Thus a live stream removes its backlog, and the speech after
    the start-up has a shorter delay. The pairs are in `link::voice::voice_mode`. The
    table also gives the rate of the payload divided by the rate of the codec. The plan
    measures this ratio (whole codec frames to a modem frame, depth 1):

    | Codec | `2k4` | rate ratio | `3k` | rate ratio |
    |---|---|---|---|---|
    | 1200 | DS1 ½ (11 codec frames a modem frame) | 1.27 | DS2 ¾ (17) | 1.23 |
    | 1600 | DS1 ⅔ (11) | 1.27 | DS1 ½ (8) | 1.15 |

    - Other pairs that are almost sufficient are too slow for the speech. DS2 ¾ on `2k4`
      carries 1200 at 0.99. DS1 ½ on `2k4` carries 1600 at 0.93. These ratios are for
      whole codec frames: 1260 and 1680 bit/s are not sufficient when the modem frame
      is cut into 6 and 8 bytes. Thus the link layer does not suggest these pairs.
    - `tx --voice --codec 1200` uses the mode of the pair unless `--mode` gives a
      different mode. The Codec2 selection of the window does the same. Its "Use it"
      button shows the mode that is applicable to the codec.
    - 1300, 1400, 2400 and 3200 are in the vendored core, but they are not available to
      the user.
    - A lost modem frame is a silent gap of 0.44 s (11 frames of 40 ms), 0.68 s or
      0.32 s.
    - The type of Codec2 1600 is the first above code 7. Thus it uses the version-1
      header (Over structure, 2). Its session is 0 to 31.
    - The speech quality of these codecs against 450 and 700C was not measured here.
      This quality is a property of the codec, not of the modem.
  - *Keying:* see Radio I/O. *Not yet:* a short preamble.
- **ARQ** (M5): a connected mode for files on the own codes of the two stations. It has
  selective repeat and ACK bitmaps sent at a robust mode.

### Reception statistics for a radiogram page (2026-12-09)

A received file whose name starts with `RNEI`, `RCAR` or `SWRG` gets a JavaScript file
with reception statistics beside it. The first object in the file is that of EasyDRF
(`data00`). Thus the HTML pages of the RNEI-RRR broadcasts show the numbers of DecDSSS
with no change. A second object (`decdsss00`) has the link details, a frame map and
the history of each block. The format is in [RXSTATS.md](RXSTATS.md).

A station can send a page and its pictures as a carousel (`tx --with FILE`, passes in
turn: `send::plan_passes`). An example page is in `docs/radiogram`. It shows the
pictures as they arrive and a report of all files.

A `.rnei` file holds a page, its pictures and the transmit settings (`decdsss pack`,
`carousel::Bundle`). `tx` and the Transmit panel of the GUI load it. Rory asked for it
on 2026-12-09. He also asked for a maker with a window that is a program of its own,
not a part of the main GUI (one form with a timeline bar). On 2026-12-14 the maker
moved to its own repository, RNEI-Maker, for DecDSSS and DecHAMDRM. The `.rnei` format
is now common to both (version 2, with a `modem` line).

Rory decided these items: both objects in one file, the EasyDRF name rule, the history
and the frame map, the link details, an example page, and a way to open the page from
the GUI.

*Measured* (2026-12-09): the page of RRR broadcast 31 (16264 bytes), sent on `4k` DS2 ¾
through noise at 1.0 dB in-band SNR. The page in a browser showed
`Rx:100% Good:64 Bad:0 SNR:1dB Max:1.3dB`. The statistics file gave 1.0 dB mean SNR.

## Receiver panels (GUI)

The panels are built (egui, glow renderer). They have the instrument-panel style of
DecSAT: dark faces, hairline frames, and one muted hue for each quantity.

*Layout.* The top bar has the tabs **RX**, **TX** and **RX + TX**. In RX + TX, the
transmit controls are in a left column adjacent to the receiver, as in FreeDV. The
window remembers the last selection. The side columns use the full height under the bar:
transmit on the left, the instruments of the stations on the right. The band view, the
received pictures and speech, the files and the log are in the column between them.
Thus nothing hides a part of the instruments.

A recording or the preparation of a picture continues when the TX tab is not visible.

*Push to talk.* Voice in the Transmit panel is in the PTT style:

- Hold the large button (or the space bar) and speak.
- Release the button. The window sends the speech (at least half a second, at most
  60 s) as one over.
- You can set "send when I let go" to off. Then the window keeps the speech, and you
  send it with *Play to the sound card*.
- Received speech plays automatically when a transmission is complete (*auto-play
  speech*).
- All the audio that you listen to plays on the speakers selected in the bar. This
  audio is the RF monitor, the received speech and the speech previews. It never plays
  on the output that feeds the radio.
- This is store-and-forward, not live. A 6.6 s preamble and header come before the
  speech (see Payloads, Voice). A live, streamed mode needs a shorter start-up first.
- A test through VB-Audio cables checked this (`--ptt-for 6 --mic "CABLE-B Output" --tx-play
  "CABLE-A Input"`). The window recorded six seconds from one cable and sent them into
  the other. The CLI received 6.4 s of speech.

*Waterfall.* The window makes a spectrum row 60 times a second (a 4096-point window
every 800 samples). It writes the row into the next row of a 900-row ring texture with
a one-row upload. Thus it rebuilds nothing for each frame, and 15 s of history scrolls
at the rate of the rows. The window is held to 60 frames a second. `DECDSSS_FPS=1`
prints the measured rate. Without this limit, a 165 Hz display would run the scopes at
165.

*RF monitor.* A button in the bar plays the audio that the receiver hears on an output
device (volume, device). The tap is before the decode, and it never changes the signal.
Received speech and the speech previews are for the same speakers, never for the output
that feeds the radio.

*Stop.* A red **STOP TX** in the bar (and one in the TX panel) stops a transmission in
progress immediately.

The release build is a Windows GUI program (no console window). It attaches to the
terminal that started it, if there is one. Thus `--version` and `--write-demo` still
print.

- **Band view** — the audio spectrum 0–4.5 kHz, with:
  - the three profile bands shaded;
  - the noise floor (15th percentile of 300–3300 Hz);
  - a label at each locked carrier;
  - a waterfall below it (levels from the floor to the strongest recent signal).
- **Per profile** — the acquisition search surface as a heatmap (frequency × code
  phase, scaled to the noise, with a ring around the peak). There is also one row for
  each candidate preamble, with its A/B period bars.
- **Header** (a card for each candidate from the end of its preamble until the header
  decodes): the symbols of the alphabet that the receiver tries. The loop that decodes
  each symbol also despreads the symbols for the card as they arrive
  (`rx::header::HeaderWatch`).
  - Side by side, as on a station card:
    - symbol × previous symbol (main finger, decided code), with the mean turn of the
      carrier in a symbol removed;
    - the Walsh correlator bank.
  - CSK carries nothing in the phase. Thus the header that the station sends is one
    cluster at 1, and noise is a ring. A longer header seen in a shorter alphabet is
    two clusters at ±1, with about half the points in each (derived, see Header above).
  - The card uses adjacent symbols and not a continuous phase reference. On the
    moderate channel, a reference slipped 180° in a fade and showed the real header as
    the wrong header.
  - In place of a progress bar, the card has one bar for each symbol across the full
    header:
    - The height of a bar is the decision margin (decided code over the second-best
      code). Noise alone is about 1 dB (derived), and the card draws this level as a
      line.
    - A bar is green when it is in phase with the symbol before, red when it is
      inverted, and amber when it is not clear.
    - The positions of the symbols that have not arrived are empty.
    - The card shows the seconds received and the seconds necessary, and the alphabets
      that did not decode.
    - The card shows "a longer header?" when a fifth of the points are at −1 with a
      median margin of 4 dB or more.
    - These are display selections. `the_watch_tells_the_alphabet_sent_by_its_phase`
      measured 0–3 % for the alphabet sent and 34–41 % for a shorter alphabet. The
      conditions were AWGN at 0 dB and moderate fading at +2 dB in-band.
  - The delay profile of the preamble with the fingers that the header uses, and
    early/prompt/late timing.
- **Per station** (one card for each decoding channel; dimmed between segments):
  - The mode and its link margin, in the layout of the DVB card of DecSAT:
    - The margin is the Eb/N0 now minus the Eb/N0 that the mode needs. It is red below
      0 dB and amber within 1 dB.
    - Below the margin is an Eb/N0 bar on a fixed 0–20 dB scale, with a tick at the
      necessary Eb/N0. The Eb/N0 and the in-band SNR are also there as numbers.
    - The necessary Eb/N0 is the AWGN no-loss value under Verification, where that mode
      was measured on that profile. For other modes it is 4.0 dB, shown as ≈. Most
      measured modes gave this value.
    - Eb/N0 is the symbol SNR over the last 1.5 s minus 10·log10 of the information
      bits in a symbol. The pilots count as air time. The padding does not count.
    - For the DS-PSK and `dsc` modes the symbol SNR is that of the channel. All the
      paths count as signal. See "The SNR reading" under Verification.
    - The SNR of CSK is that of the main path alone. Thus with multipath the CSK margin
      reads low.
  - Symbol SNR, carrier and E−L as numbers.
  - Two plots side by side. A row of tabs for each plot selects its content. All cards
    share the selection, and the window remembers it.
    - For DS-PSK: the despread constellation (Es/N0 from the error) or symbol ×
      previous symbol.
    - For CSK: the Walsh correlator bank or the bars of the last symbol. The bank is a
      waterfall of the correlators, and its bright trace is the decided codes.
    - For the two families:
      - early/prompt/late timing;
      - the delay profile with the rake fingers (multipath, in chips);
      - the chip scope (the chips of the last symbol as received, and despread);
      - the soft bits of the last codeword;
      - the symbol SNR and carrier strips.
    - A strip point is half a second: the sum of the signal powers divided by the sum
      of the noise powers.
    - The default for the left plot is the constellation or the Walsh bank. The default
      for the right plot is the delay profile.
    - DS-PSK and `dsc` (added 2026-10-20) have three more plots:
      - *Channel* is the channel of the main finger as the pilots measure it (a pilot
        symbol, or a `dsc` pilot chunk). The plot draws it as a path through the I/Q
        plane, scaled to its RMS. In a fade, the path goes through the middle. With a
        carrier error, the path turns at a constant rate.
      - *Doppler* is the power spectrum of the newest 16 to 256 of those points (Hann
        window) over their own Nyquist range. Thus a channel faster than the pilots of
        DS-PSK shows folded in.
      - *Doppler* also marks the band of the estimate that decoded the last block.
        This band is half the noise bandwidth of the estimate: Σw²/(Σw)² of the
        smoothing, times the rate of the points that it smooths.
      - The value that *Doppler* shows is the spread 2σ. It comes from the
        autocorrelation of the trace at one and two points:
        |R(2dt)|/|R(dt)| = exp(−6π²σ²dt²) for a Gaussian Doppler spectrum. White noise
        and a carrier offset do not bias it (derived). In `scope::tests` it is within
        20 % of 0.5 and 1 Hz through noise as strong as the channel.
      - *Codes* (for `dsc`) shows three powers of the main finger:
        the power on the Walsh code of the pilot, the power on the code of the data,
        and the mean power on the other codes. Each is in dB over the other codes. On
        one clean path the other codes hold noise only. A second path leaks about 1/SF
        of its power into them.
    - `--plots LEFT,RIGHT` (the saved names of the tabs, `channel,doppler`) sets the
      plots for one run, for screenshots.
  - A frame map of the transmission.
- **Files** — the received list (click to open), progress bars, the log.
- **Speech** — cards in the same strip:
  - the waveform of the speech received so far (frames that are not in are shaded red
    and silent);
  - the number of frames in against the total number of frames;
  - a *Play* button that plays the speech on the output device selected in the Transmit
    window.

  The window saves a complete transmission as `CALL-SESSION.wav`.
- **Pictures** — a strip under the band view with one card for each picture (newest
  first, up to 8). A card shows the part of the picture that is in, upscaled. It also
  shows the bytes in against the total bytes, and the scans decoded. The picture becomes
  sharper as blocks arrive.
- **Transmit** — *send as* file, picture or voice.
  - The controls are: callsign, profile, mode (with its rate and the SNR that it
    needs), depth, preamble interval, coded frames, passes, level and output device.
  - You can play to the sound card (at the rate of that device) or save a WAV.
  - The spreading family is a row of buttons (DS-PSK, CSK, BCSK, DSC) above the mode.
  - Adjacent to the controls is a preview of the signal that goes on air. In the narrow
    RX + TX column the preview is below the controls. The preview shows:
    - the audio band with the position of the signal (and for 500 Hz the outlines of
      the other two slots);
    - the transmission to scale, with its air time: VOX tone, the preamble and header
      of each segment, data frames then coded frames, postamble;
    - the information rate of the mode, the SNR that it needs, the bytes of a frame and
      the length of a block.
  - The air time comes from `decdsss_link::timeline`. This is the arithmetic of the
    sender without the encode of a frame. Tests show that it is equal to the planned
    segments and to `air_seconds`.
  - The selection of an image sets *As a picture* to on. The controls are then the air
    time of a pass and the lowest quality accepted. The window shows the picture exactly
    as it will arrive (decoded from the JPEG that it will send). It also shows the size,
    quality, bytes and seconds of signal of the picture.
  - Compression runs off the UI thread.
  - Voice:
    - Record from any input device (up to 60 s) or select a WAV.
    - Listen to it as it is, or *as Codec2 will send it* (compressed and expanded
      again).
    - Select 450 or 700C (the default is by profile).
    - The window shows the frames, the seconds of signal, and the rate of the payload
      against the rate of the codec.
    - *Use it* changes to the voice mode of the profile.
  - The record function was checked through VB-Audio cable A
    (`--record-for 8 --mic "CABLE-A Output"`). The CLI played a transmission into the cable at the same time.
    The result was a 7.4 s clip.

Sources:

- a sound card or a virtual cable (the window mixes stereo to mono);
- a WAV file at any speed;
- the built-in demo (two stations, one DS8 and one CSK64, on one 2.4 kHz channel through
  moderate fading).

`--screenshot OUT.png --after SECS` takes the picture from inside the window, for
unattended checks.

## Radio I/O

The program uses the sound card for input and output (cpal, and MME on Windows). The PTT
is VOX or manual, or the program keys the transmitter (see below). The file types are WAV
(mono audio, or stereo as I/Q) and raw `cf32`. Live tests go through VB-Audio cable A,
which is silent.

**Windows audio:** MME (WinMM `waveIn`/`waveOut`) is the default. cpal has no MME
backend, so `decdsss-audio/src/mme.rs` is our own code:

- It uses 20 ms blocks (8 on capture, 6 on playback).
- An event-driven worker thread feeds the same lock-free `Capturer`/`Renderer` halves as
  the cpal path.
- The samples are 16-bit PCM on the wire.

WASAPI (cpal) is one selection away. The AUDIO card of the GUI lists MME first, then
WASAPI. `DECDSSS_AUDIO_HOST=wasapi` selects WASAPI for the CLI.

The program tries a requested rate as requested, and Windows converts to the rate of the
device. Thus any time base opens. Measured 2026-10-20 through cable A
(`cargo test -p decdsss-audio --test mme_live -- --ignored`):

- A 1 kHz tone, played at each of 8, 11.025, 16, 22.05, 32, 44.1, 48, 88.2, 96, 176.4 and
  192 kHz, came back at 1 kHz.
- Mismatched pairs also came back at 1 kHz (48 kHz out / 44.1 kHz in, 44.1 / 96, 96 / 8,
  16 / 48).

If no rate is requested, the device runs at 48 kHz, and in stereo if the device accepts
stereo. MME cuts device names at 31 characters ("CABLE-A Input (VB-Audio Virtual"). Thus
match a device by a unique part of its name. The program matches a name saved under one
API to the name under the other API by prefix. Playback is 120 ms behind the renderer.
`OutputStream::drain` waits for this time before the program releases the key.

**KiwiSDR** (`crates/decdsss-kiwi`; GUI SOURCE *KiwiSDR*, CLI `rx --kiwi HOST --freq
KHZ [--lsb] [--save F.wav]`). The source is the audio stream of the Kiwi over WebSocket,
with no browser and no virtual cable:

- The samples arrive as the Kiwi made them, on the clock of the Kiwi.
- The samples arrive at the rate that the Kiwi states (`MSG sample_rate`). The two Kiwis
  tried gave 11 998.896 and 11 998.996 Hz (*measured*). The receiver runs at that rate.
- When a frame is absent from the sequence numbers, the client puts silence of the same
  length in its place. Thus nothing after the frame moves.

The client was written from the source of the KiwiSDR server (jks-prv/Beagle_SDR_GPS:
`rx_server.cpp`, `rx_sound.cpp`, `rx_sound_cmd.cpp`, `rx_cmd.cpp`). kiwiclient has no
licence, so nothing is copied from it. The client has these parts:

- A minimal WebSocket client of our own (`ws.rs`: the upgrade, masked text frames out,
  frames in, no TLS, because a Kiwi serves `ws://`).
- An IMA ADPCM decoder, for a Kiwi that compresses although DecDSSS asks it not to
  compress.
- USB or LSB with a 100 to 3600 Hz passband (each band with the margin of the search).
- The AGC of the Kiwi.

The client identifies itself honestly. It uses the `/<timestamp>/SND` path of a program,
as kiwirecorder does, and `ident_user` "DecDSSS CALL". A Kiwi can limit the number of
programs that connect (the `ext_api_nchans` of its owner). The Kiwi then answers
`too_busy`, and the window logs this answer.

Checked 2026-10-20:

- In the tests, a stand-in Kiwi (the client filled the sequence gap).
- Live, 15 s from vk6seg.proxy.kiwisdr.com with nothing absent. Its audio was flat from
  150 to 3500 Hz and 57 to 70 dB down above 3.8 kHz (*measured*).
- Live, sdr.ironstonerange.com streamed 20 s. Then, on a second connection, it refused us
  as a program (`too_busy`).

**Linux audio:** cpal gets access to the sound card through PipeWire or ALSA. The
`pipewire` feature of `decdsss-audio` (default on in the two apps) adds the PipeWire host.
cpal then prefers PipeWire when a PipeWire daemon runs. With no daemon, or with a
`--no-default-features` build, the host is ALSA. `DECDSSS_AUDIO_HOST=alsa` (or `pipewire`)
forces one host, and `decdsss devices` shows which host is in use.

PipeWire adds a build-time dependency (`libpipewire-0.3-dev`, plus `libclang-dev` for the
bindings) and a run-time link to `libpipewire-0.3.so`. Thus a system without PipeWire
needs the ALSA-only build. A device name saved from one host does not match the name from
the other host (ALSA `hw:CARD=…` against PipeWire node names). Linux audio is not yet run
on a real Linux machine. CI builds and tests it, but nothing has opened a stream.

**Keying** (`decdsss-rig`, the *CAT / PTT…* button in the bar of the GUI). The layout of
the dialog is that of the "CAT and PTT Config" of WSJT-X. The program keys the
transmitter and reads the frequency and the mode of the rig. The program sets neither of
them. The operator sets them (USB, or data) on the radio, as with any sound-card
interface. *PTT uses* selects what keys the transmitter:

- **VOX** (the default): the program keys nothing. The radio is on VOX or the operator
  keys it by hand.
- **CAT**: the program first finds the rig on its port, then sends a command to the rig.
  - The program drives the IC-7300 directly by CI-V (address 94h, the address of a new
    rig).
  - The program drives the FT-710 directly by the ASCII of Yaesu (`TX1;` / `TX0;`, and
    `TX;` reads the state back).
  - The code for these two rigs is the `rig` crate of voicemodem (same author).
  - Any other rig goes through the `rigctld` of Hamlib over TCP (`T 1` / `T 0`; the model
    "Hamlib rigctld", address `host:port`, 4532 if none). Hamlib itself is C and is not
    linked in. Thus `rigctld` gives the full Hamlib list without a link to Hamlib.
  - The program tries the set CAT rate first, and then the other rates of the rig.
- **DTR** or **RTS**: the line of a serial port goes high to transmit and low to
  receive. The port is the CAT port or a separate port (*PTT serial device*). The program
  holds the two lines low when it opens a port, so the open step never keys the rig.
  *Force RTS / DTR* hold a line of the CAT port high, for an interface that takes its
  power from the line.

**Rig strip** (`rig_strip.rs`, across the top of the window, only with CAT on). The strip
shows:

- the lamp and the name of the rig;
- its dial as `14.097.000 MHz`;
- its mode (`USB-D` is upper sideband with the data mode of the radio on);
- RX or TX.

The thread of the rig asks for the dial and the mode each 500 ms while the rig is idle.
It does not ask while the rig is keyed, so the line is then free for the key. If one
answer does not come, the last value stays on the strip. If three answers in sequence do
not come, the strip goes blank, and the strip and its tooltip show the cause.

The read commands are:

- IC-7300: `03` (frequency, five bytes of BCD, least significant pair first) and `04`
  (mode), and `1A 06` for DATA mode. An Icom that refuses `1A 06` shows the plain mode.
- FT-710: `FA;` and `MD0;`. The mode digit is: 1 LSB, 2 USB, 3 CW, 4 FM, 5 AM, 6 RTTY,
  7 CW-R, 8 LSB data, 9 RTTY-R, A FM data, B FM-N, C USB data, D AM-N. The strip shows
  any other digit as `mode E`.
- `rigctld`: `f` and `m` (its `PKTUSB` is `USB-D`).

`decdsss rig --model … --port …` prints the same data after the ID of the rig.
`decdsss-gui --fake-rig` puts a stand-in FT-710 into operation, to show the strip with no
radio (`--demo --fake-rig --screenshot`). The program does not read the filter.

The dial and the mode are also the controls of the rig, as on the panel of the rig. They
operate only when the operator uses them. The program never retunes by itself, and never
while the rig is keyed. The controls are:

- *Scroll over a digit* of the nine (`014.097.000`, leading zeros dimmed). This tunes the
  rig by the place of that digit, one step for each wheel click (`line_scroll_speed`
  points). The program adds the small steps of a finer wheel. The step carries into the
  digit above and stops at 0 and 999.999.999 Hz.
- *Type digits over a digit*. The digits replace that digit and all digits below it, one
  place at a time (shown amber). The last place sets the dial, Enter sets it early, and
  Backspace removes a digit. Esc, or a move away from the dial, cancels the entry. To type
  7.074, start the entry at the tens of megahertz, and start with the 0.
- *Right-click a digit*. That digit and each digit below it go to zero
  (`dial::clear_from`).
- *Click the mode*. The other modes of the rig (`Model::modes`) slide out to its right (a
  wipe and a move of 28 points in 0.3 s, cubic ease-out). A click on one mode puts the rig
  in that mode, and the row slides back along the same path. A click in any other place
  also slides the row back.

The window side is `dial.rs` (digit arithmetic, typed entry) and `rig_strip.rs`.
`Ptt::tune` puts the retune in a queue on the thread of the rig. The thread combines a
sequence of retunes into one, so a fast turn of the dial does not make a queue of CAT
round trips. `Ptt::tune` also shows the new dial immediately. The program ignores an
answer that the rig gave before the latest retune, so the answer does not pull the display
back. The answer that the rig gives after the retune stays, with the refusal adjacent to
it.

The set commands are:

- IC-7300: `05` (five bytes of BCD), and `06` with the filter that the rig has selected.
  The program reads this filter first. Then `1A 06` sets DATA mode.
- FT-710: `FA` and nine digits, and `MD0` and the mode digit. The program reads each of
  them back, because the rig does not answer them.
- `rigctld`: `F hz` and `M mode 0` (passband 0 is the usual passband of the rig).

*Checked* only against the stand-in rigs, with `egui` in headless operation (the wheel,
typed entry and the click, `cargo test -p decdsss-gui rig_strip`). The CI-V filter byte
and the DATA-mode set command are from the manual, **not yet tried on a real IC-7300 or
FT-710**.

A transmission to the radio is a file, a picture, text, a voice over or live voice. It
keys the transmitter before its first sample and releases the key after its last sample:

- The program waits for the answer of the rig (CAT), and then for a lead time (100 ms by
  default).
- After the last sample, a tail time (100 ms) goes by before the program releases the
  key.
- The dialog sets the two times.

A rig that does not key stops the transmission before any audio, and the Transmit panel
shows the cause. STOP TX releases the key immediately. The transmitter never stays keyed:

- A guard holds the key and releases it at the end of the transmission, whatever the
  cause of the end.
- The thread of the rig releases the key when the program drops the thread.
- The window releases the key on exit.

Audio to the speakers (the RF monitor, received speech) never keys the transmitter. *Test
PTT* keys with no audio until the operator presses it again, and releases the key by
itself after 15 s. If the program did not find the rig (the rig was off at start-up), the
next transmission looks for it again. The program keeps the settings (`rig_*` in the
preferences file). Unattended runs (`--screenshot`) do not read or write them.

`decdsss rig` lists the serial ports. With `--model` and `--port`, it also makes sure that
a rig answers (it asks "ID;" or the equivalent and never keys).

*Checked:*

- The CAT, line and `rigctld` code against stand-in rigs (`cargo test -p decdsss-rig`).
  This includes `rigctld` over a real local TCP socket, and the dial and mode reads of all
  three.
- The keying around audio through VB-Audio cable A with a stand-in rig (`cargo test -p
  decdsss-gui -- --ignored keyed_around`).
- Without keying, the real FT-710 on this PC. It answered `ID;` with 0800 on its two COM
  ports (the Standard port at 4800 baud, the Enhanced port at 38400).

*Not checked:*

- The keying of a real transmitter (this is a task for Rory).
- The read of the dial and the mode from any real rig. The `1A 06` of the IC-7300 and the
  mode digits of the FT-710 are from memory of the manuals and from a search. They are not
  from the manuals themselves.
- The IC-7300 against a real IC-7300.
- CI-V and `rigctld` against real rigs.
- DTR/RTS on a real interface.

`tx --play` keys the transmitter in the same way, with the same settings. It reads the
`rig_*` lines of the preferences file of the GUI. `--ptt vox|cat|dtr|rts`, `--rig`,
`--rig-port`, `--rig-baud` and `--ptt-port` change them for one run. **Thus, after you set
the dialog to key, a plain `tx --play` keys the radio. For a test into a virtual cable,
pass `--ptt vox`.** Ctrl-C during playback releases the key before the program ends. The
program refuses a settings error before it opens anything.

Checked through cable A with a stand-in `rigctld` on a local socket: it saw `T 1`, then
`T 0` 17.5 s later. The CLI printed "keyed", "playing" and "let go" in that sequence. The
time between the key and the first sample was not measured here. `engine::tests` tests the
sequence of the GUI path.

These items of the WSJT-X dialog are not done:

- OmniRig;
- a separate PTT input (CTS);
- the left-channel VOX tone (the VOX box of the Transmit panel sends a tone ahead of the
  signal);
- the other models of Hamlib, except through `rigctld`.

**Waterfall ID** (`decdsss_phy::banner`; `tx --wfid`, the *Waterfall ID* box of the
Transmit panel, `--tx-wfid` for the screenshot runs of the GUI). The banner comes ahead of
the signal, and after the VOX tone if there is one. It is a few seconds of audio whose
spectrogram is the text `VK2ABC DS8 1/2` (a CQ packet says `VK2ABC CQ`). The waterfall ID
of fldigi does the same. The banner is not a part of the signal. No receiver decodes it,
and the receiver finds the preamble that follows as before.

The layout is:

- The font is a 5×7 dot matrix.
- Each bitmap column is a tone. Each row is 0.2 s (`ROW_S`), in which the tones of its lit
  pixels sound together.
- Frequency goes from left to right.
- The bottom row goes first, because a waterfall puts the newest line at the top. The
  waterfall of this program does. As far as is known, those of fldigi and WSJT-X also do,
  but this is not checked here.
- The banner stays in the band that the signal will fill. The tones are 10 Hz inside the
  band edges, so a banner in one 500 Hz slot does not touch the next slot.
- The space between columns is 32 Hz at most. When the text would need less than 16 Hz,
  it goes on two lines, one part on each line (the callsign above the mode).

Derived:

- On 2.4 kHz, `VK2ABC DS8 1/2` is 83 columns at 29 Hz (7 rows, 1.4 s, 1.93 s with the
  ramps and the 0.5 s pause that follows).
- In a 500 Hz slot it is two lines, 41 columns at 12 Hz (15 rows, 3.53 s). A 4096-point
  spectrum at 48 kHz (11.7 Hz a bin) resolves this with almost no margin. The text is
  readable but not sharp in the waterfall of this program. A display with finer bins shows
  it better.

*Level:* each tone has the same amplitude, so all lit pixels are equally bright. The row
with the most tones would then have the RMS of the signal. But a comb of tones has a
higher crest factor than the signal:

- Measured for the banner, as its peak above the RMS of its row with the most tones: 9.8,
  10.3 and 11.2 dB. These are for 2.4 kHz and 500 Hz (`VK2ABC DS8 1/2`) and 3 kHz
  (`VK2ABC/QRP CSK256 3/4`), with Newman phases. With each tone at phase zero it is
  18.8 dB.
- For the signal: 7.7-7.9 dB, peak 2.4-2.5 times RMS, 40 000 chips at each profile.

A transmitter is set for the peaks of the signal. Thus the program scales the banner
until its peak is not higher than the peak of the signal (`PEAK_PER_RMS` = 2.5 × the
level). Measured: the row with the most tones is then 1.8, 2.3 and 3.2 dB below the RMS of
the signal. Measured out of band: 37.3 dB (2.4 kHz) and 35.7 dB (500 Hz slot) below the
power of the banner itself.

Tested (`phy::banner`, `link/tests/banner.rs`, `gui tx::tests`):

- A Hann-windowed DFT of each row reads the spectrogram back as exactly the bitmap, newest
  line first.
- The receiver hears a CQ and a text behind a banner as it does without a banner, and only
  in the band of the transmission. A CQ 8 dB below the noise is heard in at least 3 of 4
  runs. The same test sets the same limit without a banner.
- The receiver does not take the banner alone for a signal at 30 or 0 dB SNR.

Examined in the waterfall of the GUI (a 2.4 kHz CQ and a 500 Hz +500 slot CQ): the two
banners are readable.

*Not done:*

- a banner at the end;
- a custom text;
- a selection of size or speed (a slow waterfall, such as that of WSJT-X, needs a row
  longer than 0.2 s to resolve the lines);
- a check on air of the live-voice path (`live.rs` connects it in the same way; no test
  operates the sound-card start).

## Crate layout

| Crate | Role |
|---|---|
| `decdsss-core` | Profiles, modes, rates — the fixed numbers. |
| `decdsss-dsp` | RRC, pulse shaper, resampler, decimator, matched filter, interpolation, Hilbert, a seeded RNG. |
| `decdsss-fec` | QC-LDPC (design, encoder, layered min-sum), the interleaver, CRCs. |
| `decdsss-phy` | Codes, framing, the transmitter, the receiver (search, preamble, header, payload, refinement), the end-to-end simulator. |
| `decdsss-chan` | Channel simulator: AWGN, carrier offset and drift, clock error, Watterson fading with the CCIR presets; audio that slips (blocks dropped or silent). |
| `decdsss-kiwi` | A KiwiSDR as an audio source: its SND stream over a minimal WebSocket client. |
| `decdsss-link` | File container, the plan of the sender (erasure-coded frames, segments, passes, air time and byte budget), voice framing, receive-side assembly (the readable front of a file that still arrives, the speech received so far). |
| `decdsss-codec2` | Codec2 (vendored C core, LGPL-2.1) with a safe wrapper: modes 3200 … 450, bit-exact frame packing. |
| `decdsss-image` | Pictures: load, scale and compress to a byte budget as a progressive JPEG; decode one that is cut short. |
| `decdsss-audio` | Sound-card capture and playback (MME of our own on Windows; cpal: WASAPI, PipeWire, ALSA) and WAV files; copied from COFDMtv's `cofdmtv-io`. |
| `decdsss-rig` | Transmitter keying: CAT (IC-7300, FT-710, Hamlib `rigctld`) and DTR/RTS, on a thread that owns the rig. |
| `apps/decdsss-cli` | `decdsss`: modes, devices, tx, rx, channel, sweep. |
| `apps/decdsss-gui` | `decdsss-gui`: the window above. |

## Milestones

- **M0** — scaffold, this document, CI, private GitHub repo. `decdsss modes`. *Done.*
- **M1** — modem core: codes, TX, channel simulator, acquisition, tracking, rake,
  DS-PSK and CSK demod, LDPC and interleaver, header; `decdsss tx/rx/channel/sweep`
  through WAV; thresholds measured on AWGN and Watterson channels. *Done* (see
  Verification).
- **M2** — GUI with all receiver panels, live sound card RX/TX, one-way files.
  Checked through VB-Audio cable A: the CLI sent a file into CABLE-A Input, and the GUI
  and the CLI received it from CABLE-A Output, byte-identical. Erasure-coded frames came
  after (any `K` distinct frames rebuild a file; see Payloads). *Done.* Left for later: a
  CI smoke test of the window.
- **M3** — pictures: progressive JPEG sized by air time, drawn as it arrives, in
  the CLI and the GUI. In the CLI: `tx --picture --air`, and `rx` saves a partial PNG for
  a picture that did not finish. *Done* (see Verification).
- **M4** — voice, VOX/manual PTT, CAT keying. Link layer and CLI (`tx --voice`,
  `rx` writes the speech), GUI (record, send, receive cards, play) and VOX tone
  *done*; CAT/PTT keying *done* (Radio I/O; not yet tried on a real transmitter).
  The fast-mode slip-rewind fix (see *Dropped and repeated audio*) is built and
  measured on branch `claude/elastic-pike-1afe0d`, not yet merged.
- **M5** — ARQ connected mode.
- **M6** — polish and releases. The GitHub releases have portable Windows exes built
  from `main` (v0.0.1 to v0.0.4 on 2026-10-19 and -20, v0.0.5 to v0.0.9 on 2026-10-20).
  Each release has notes that say what was measured and what was not. Linux is
  build-from-source (`docs/LINUX.md`), checked by CI only.

## Verification

The channel simulator is the reference. `decdsss sweep` runs full transmissions
(preamble, header, payload blocks) through the simulator and the real receiver. Thus a
threshold here includes acquisition, the preamble, the header and the payload together.
The carrier offset (±6 Hz) and the clock error (±30 ppm) are spread across the trials.
Eb/N0 is for each information bit of a codeword (its CRC counted), with the energy of the
pilots and the padding counted as air time.

Heavy sweeps run on CI or by hand, not as default tests. Live radio tests are a task for
Rory.

### AWGN, full receiver (2026-10-19)

The table shows the lowest Eb/N0, in 0.5 dB steps, at which all of at least 56 frames
(14 transmissions) arrived. The in-band SNR is in the occupied width of the profile.
LDPC alone (BPSK, same codewords) needs 1.85 dB for 1 % at rate ½. Thus the full modem is
about 2 dB above its code.

| Profile | Mode | Eb/N0 for no loss | In-band SNR |
|---|---|---|---|
| 2.4 kHz | DS4 ½ | 4.0 dB | −3.6 dB |
| | DS8 ½ | 4.5 dB | −6.1 dB |
| | DS16 ½ | 4.0 dB | −9.6 dB |
| | DS32 ½ | 4.5 dB | −12.1 dB |
| | DS64 ½ | 4.0 dB | −15.6 dB |
| | DS4 ¾ | 5.0 dB | −0.8 dB |
| | DS2 ½ | 3.0 dB | −1.6 dB |
| | DS2 ⅔ | 3.5 dB | +0.2 dB |
| | DS2 ¾ | 4.0 dB | +1.2 dB |
| | DS1 ½ | 3.0 dB | +1.4 dB |
| | DS1 ⅔ | 3.5 dB | +3.2 dB |
| | DS1 ¾ | 4.0 dB | +4.2 dB |
| | DS16 ¾ | 4.5 dB | −7.3 dB |
| | CSK32 ½ | 4.0 dB | −8.0 dB |
| | CSK64 ½ | 4.0 dB | −10.3 dB |
| | CSK128 ½ | 4.0 dB | −12.6 dB |
| | CSK256 ½ | 4.0 dB | −15.0 dB |
| | CSK32 ¾ | 4.0 dB | −6.3 dB |
| | CSK64 ¾ | 3.5 dB | −9.0 dB |
| | CSK16 ½ | 4.5 dB | −5.5 dB |
| | CSK16 ⅔ | 4.5 dB | −4.3 dB |
| | CSK16 ¾ | 4.5 dB | −3.7 dB |
| | CSK8 ½ | 5.0 dB | −3.2 dB |
| | CSK8 ⅔ | 5.5 dB | −1.5 dB |
| | CSK8 ¾ | 5.0 dB | −1.5 dB |
| | BCSK32 ½ | 3.5 dB | −7.7 dB |
| | BCSK64 ½ | 3.5 dB | −10.1 dB |
| | BCSK128 ½ | 3.5 dB | −12.5 dB |
| | BCSK256 ½ | 3.5 dB | −15.0 dB |
| | DSC8 ½ | 3.0 dB | −7.0 dB |
| | DSC16 ½ | 3.0 dB | −10.0 dB |
| | DSC32 ½ | 3.5 dB | −12.5 dB |
| | DSC64 ½ | 4.0 dB | −15.0 dB |
| 3 kHz | DS8 ½ | 4.0 dB | −6.6 dB |
| | CSK64 ½ | 4.0 dB | −10.3 dB |
| | CSK256 ½ | 4.0 dB | −15.0 dB |
| 500 Hz | DS8 ½ | 4.0 dB | −6.6 dB |
| | DSC8 ½ | 3.5 dB | −6.5 dB |
| | CSK64 ½ | 6.0 dB (one frame of 14 lost at 4–5 dB) | −8.3 dB |

The long header is a rate-¼ CSK256 codeword. On AWGN it decodes 12 of 12 times from
−15 dB to +5 dB in-band, and 9 of 12 times at −17 dB. The preamble search finds the
preamble at −17 dB with a 50 ppm clock error and 55 Hz offset. It makes no false
detection in a minute of noise or of strong payload.

**Header alphabets** (`cargo test --release -p decdsss-phy header_alphabet_curve --
--ignored --nocapture`; 2.4 kHz, ten trials a point, with offsets and clock errors).
The header decoded from these in-band SNR values:

- AWGN: 16 about −7 dB, 32 −7 dB (5 of 10 at −10), 64 −10 dB, 128 −13 dB, 256 −16 dB.
- Moderate fading: 16 about +8 dB, 32 −1 dB, 64 about +5 dB (8 to 9 of 10 between −4
  and +2), 128 −7 dB, 256 −4 dB (8 of 10 at −13).

Not all the alphabets are as good for the payload as a long header. These are the frame
losses over 256 transmissions a point on the moderate channel:

- DS4 2/3 at 24 dB Eb/N0 lost 1.3 % of its frames with CSK256, 0.9 % with 64, 1.2 % with
  128 and 2.8 % with 32.
- DS8 1/2 at 10 dB lost 2.3 %, 3.2 % and 3.2 % with 256, 128 and 64.
- A short header gives the timing loop less from which to start.

Thus DS4 uses 64, and DS8 and DS16 use 128, and the receiver tries only 64, 128 and 256.
For these figures, the receiver tried each alphabet in turn, 16 first. The test now tries
each alphabet alone (16 and 32 also), and has not been run since that change.

### Watterson fading (2.4 kHz, ½ rate, depth 4, two blocks, 24 transmissions a point)

The table gives the frame loss against Eb/N0. The paths are equal-power Rayleigh
with Gaussian Doppler spectra:

- *good*: 0.5 ms and 0.1 Hz spread;
- *moderate*: 1 ms and 0.5 Hz;
- *poor*: 2 ms and 1 Hz.

| Channel | Mode | 9 dB | 13 dB | 17 dB | 21 dB |
|---|---|---|---|---|---|
| good | DS8 | 21 % | 7.8 % | 1.0 % | 0 % |
| | CSK64 | 37 % | 6.3 % | 2.1 % | 0 % |
| moderate | DS8 | 2.1 % | 0 | 0 | 0 |
| | CSK64 | 18.8 % | 0 | 0 | 0 |
| poor | DS8 | 0 | 0 | 0 | 0 |
| | CSK64 | 6.3 % | 0 | 0 | 0 |

The slow *good* channel is the hard channel. Its fades last seconds. Thus one fade
can remove a codeword from a block (11 s for DS8, 25 s for CSK64 at depth 4). The
remedies are:

- deeper interleaving;
- coded frames (`decdsss tx --parity`);
- more passes (`--repeat`);
- later, ARQ.

One test had 10 coded frames on a 38-frame file (depth 4, DS8 1/2, 8 dB, drift
0.05 Hz). Four of five fading seeds delivered the file in one pass. The fifth seed
lost 13 of 48 frames, and the file was 3 frames short.

### Pictures

A 797×1200 photograph went out with `tx --picture --air 120`. The conditions were:

- DS8 ½, 2.4 kHz, depth 4, 25 % coded frames, two segments, 62×93 pixels, 1576 bytes;
- moderate fading with +8 Hz and 20 ppm.

The file arrived byte for byte on all of five fading seeds, at both 9 dB and 12 dB
in-band SNR. In `crates/decdsss-link/tests/picture.rs`, a 96×72 picture goes through
the same chain in the test suite. The test draws the picture after each block of the
transmission. The front and the scans grow monotonically.

**A limit found (see Voice, "The DS4 floor"):** the same photograph at DS4 3/4
(147×222, 5319 bytes, two segments) went through moderate fading. At 25 dB, four of
five seeds delivered it (seeds 1, 2, 4, 5). On the fifth seed, the receiver lost the
full second segment (28 of 68 frames) at each SNR from 6 to 25 dB. Thus the cause is
not noise.

The first explanation was the delay spread (self-interference at SF 4), and it was not
correct. Voice gives the result of the search and the small change that followed. There
was no second run of that transmission after the change.

### Voice

An 11.2 s clip of real speech (Codec2's `ve9qrp_10s` sample) went out with
`tx --voice` at DS4 ⅔ on 2.4 kHz, depth 2. The transmission had 7 frames and 23 s of
signal. Through AWGN at 6 dB in-band SNR, the receiver got all the frames, as speech
of the same length. Both voice modes (450 on 2.4 kHz, 700C on 3 kHz) go through the
simulator with noise, offset and clock error in `crates/decdsss-link/tests/voice.rs`.

On the Watterson channels (12 and 20 dB in-band SNR, six seeds each):

- *good*: 12 of 12 transmissions were complete;
- *moderate*: 10 of 12 were complete (seed 5 lost one block, two frames, at both SNRs).

**The DS4 floor.** The loss at high SNR is not noise. The measurement was 64
transmissions at 24 and at 30 dB Eb/N0 on the moderate channel
(`decdsss sweep ... --trials 64`):

- DS4 2/3 lost 0.39 % of its frames (one block, at each of the two SNRs);
- DS4 3/4 lost 0.59 %;
- DS8 1/2 lost nothing.

The first explanation was interference between two paths 2 chips apart at spreading
factor 4. A closer examination showed that it was not correct. A search with a genie
start gave the true timing, carrier and paths to the receiver. Thus the preamble and
the header had no effect on the result. The command is `cargo test --release -p
decdsss-phy debug_genie_floor -- --ignored --nocapture`. `DEBUG_TRIAL`,
`DEBUG_NONOISE`, `DEBUG_FADE`, `DEBUG_ERRS` and `DEBUG_FREEZE=refresh|adopt|ghosts|all`
let you examine one trial.

That search loses 2 frames in 960 at 30 dB, and the same block fails with no noise
at all. The block that failed had lost its second finger. There were two paths, and
each of them faded for about a second, one block after the other. The post-block
refresh refines the timing, clock and carrier from the decoded chips and selects the
fingers again. With the refresh frozen, the loss goes away. Thus the refresh and the
fingers are the possible cause, and the SNR is not.

*Change made:* a path that drops out of the measured profile stays a finger for
three blocks (`set_fingers`, a ghost at 0.3 of the main path). The reason is that a
path in a fade comes back. *Measured* over the same 64 transmissions (moderate fading, offset
5 Hz, 10 ppm):

- DS4 2/3: at 30 dB 0.39 % to 0, at 14 dB Eb/N0 0.59 % to 0.20 %, at 10 dB 8.59 % to
  8.20 %;
- DS8 1/2: at 10 dB 1.95 % to 0.78 %, at 6 dB 31.3 % to 30.1 %;
- CSK64 and the high-SNR points: no change, at 0.

The genie search still loses its two frames. Thus the cause is not fully known. The
next item to examine is the refined track after a fade.

### G-RAKE against the rake (2026-10-19)

The comparison used one build, with the G-RAKE off through `DECDSSS_RAKE_ONLY`. The
command was `decdsss sweep --trials 128 --offset 5 --clock-ppm 10`, at depth 4,
2.4 kHz, Eb/N0 6 to 30 dB in 4 dB steps. The modes and channels were:

- DS4 3/4, 2/3, 1/2 and DS8 1/2 on moderate and on good fading;
- DS4 3/4 and DS8 1/2 on AWGN.

The frame loss was the same to the frame at all points but three. At those three
points, the G-RAKE lost one or two frames fewer (DS4 3/4):

- good 18 dB: 7.81 % to 7.32 %;
- moderate 6 dB: 89.06 % to 88.96 %;
- AWGN 4 dB: 34.38 % to 33.79 %.

The receiver took 1.6 % longer.

The reason for the small effect is as follows. The Watterson paths are 0.96 and 1.92
chips apart, near whole chips, and CLEAN puts the fingers on them. Thus the decisions
of the rake are almost clean where the receiver loses the frames. At 30 dB on
moderate fading, 0 to 5 of 2310 hard bits are different between the two. The loss at
high SNR is full transmissions: 3.12 % of DS4 3/4 on moderate fading is four of 128
transmissions, with the headers decoded. In those transmissions the receiver loses
the signal; the combination is not bad.

The G-RAKE stays on. It can only add frames. A faster mode (SF 2 or 1) would also
need it, because there the 3 dB ceiling of the rake is the full symbol SINR.

An offline study used nine off-air recordings (40 m, VK4SUS heard on the
ironstonerange WebSDR). The study compared the signal with the known preamble (a
least-squares channel fit in 30 ms windows, held-out chips). It gave an in-band SNR
of 1 to 5.5 dB. The AGC and the SSB filter of the WebSDR make the band look 25 dB
above a floor that is outside the filter. On those recordings, a chip-level LMMSE
gained 0.7 dB of chip SINR over a rake on average (0 to 1.2 dB a recording). The
receiver decoded the same frames with and without the G-RAKE.

### Dropped and repeated audio (2026-10-19)

The test is `rx::payload::tests::sync_slip_curve` (ignored). Its conditions are:

- six blocks of depth 2;
- a length of audio cut out (−) or silence put in (+) in the middle of block 2;
- four seeds, offset 3 Hz, 20 ppm;
- AWGN at Eb/N0 10 dB, moderate fading at 20 dB.

The table gives the frames received of 48:

| Mode, channel | before | with the rewind |
|---|---|---|
| DS4 2/3 AWGN, ±1 to ±50 ms | 16 (every block after the cut lost) | 48 at every size |
| DS8 1/2 AWGN, ±1 to ±50 ms | 16 to 30 (16 from 5 ms) | 48 at every size |
| CSK64 1/2 AWGN, ±1 to ±50 ms | 40 at ±1 and +5 ms, 16 at −5 ms and from ±20 ms | 48 at every size |
| DS4 2/3 moderate, ±5 to ±50 ms | 14 | 32 to 40 |
| DS8 1/2 moderate, ±5 to ±50 ms | 16 to 22 | 44 to 46 |
| CSK64 1/2 moderate, ±5 to ±50 ms | 16 to 40 | 48 |
| no cut (AWGN; moderate) | 48; DS4 46, DS8 42, CSK64 48 | 48; DS4 46, DS8 46, CSK64 48 |

On moderate fading, DS4 still frequently loses the block that contains the slip. The
search can see the new position of the signal only after the signal comes back from
a fade. But DS4 does not lose the subsequent blocks now. DS8 on moderate fading
reports some slips with no cut at all. These reports cost nothing there (46 frames
against 42 frames without the rewind).

`reference/` has 27 on-air recordings, from two WebSDRs and a KiwiSDR on 40 and 20 m.
They decode exactly the same frames with and without the rewind.

With no cut at all, the rewind is never worse and is sometimes better. The comparison
used one build, with the rewind off through `DECDSSS_NO_REWIND`. The command was
`decdsss sweep --trials 128 --offset 5 --clock-ppm 10`, at depth 4, Eb/N0 6 to
30 dB. The table gives the frame loss, off → on, at the points where it changed:

| Mode | Channel | Eb/N0 | off | on |
|---|---|---|---|---|
| CSK64 1/2 | good | 14 / 18 / 22 / 26 / 30 dB | 10.55 / 4.30 / 5.86 / 4.59 / 3.71 % | 4.79 / 0.78 / 1.56 / 0.78 / 0 % |
| CSK64 1/2 | moderate | 10 / 14-22 dB | 5.27 / 0.39 % | 3.52 / 0 % |
| DS4 3/4 | good | 14 to 30 dB | 14.06 to 5.18 % | 13.28 to 4.39 % (0.8 less at each) |
| DS4 2/3 | good | 14 to 30 dB | 10.35 to 4.00 % | 9.57 to 3.22 % |
| DS4 2/3 | moderate | 10 / 14 dB | 8.11 / 4.39 % | 7.52 / 3.22 % |
| DS8 1/2 | moderate, good | 10 dB | 2.54, 5.37 % | 1.17, 4.59 % |

All the other points were the same to the frame: DS4 3/4 moderate, the other DS8
points, and AWGN DS4 3/4 and CSK64 1/2 at their thresholds. Thus a part of the floor
at high SNR on fading had this cause: the track lost the signal permanently after a
deep fade. The search now finds the signal again. The cause of the remaining floor
(DS4 about 3 % on moderate fading at any SNR) is not known yet.

That work did not include these slips:

- a slip in the preamble or the header (the receiver follows it since 2026-10-20,
  *Slips from a live web SDR*);
- a slip larger than 60 ms;
- a slip in approximately the last quarter second of a block. The receiver loses that
  block, because it cannot rewind a block after it decodes the block.

### Slips from a live web SDR (2026-10-20)

This section measures the changes under *Slips in the preamble and the header*. The
command was `decdsss sweep --slip-every SECS`. Each slip is 1 to 3 blocks of 128
samples at 48 kHz, dropped or silent with even odds, with exponential gaps. The
other conditions were:

- 2.4 kHz unless marked;
- depth 4 and two blocks (CSK8 on 3k: depth 1, six blocks);
- offset 5 Hz;
- 24 transmissions a point.

The tables give the headers decoded and the frames lost. All the values are
*measured*.

Before, at 14 dB Eb/N0 on AWGN (one build, from before any of the changes):

| Mode | no slips | a slip every 8 s | every 3 s |
|---|---|---|---|
| CSK8 ¾ (3k, 16 tx) | 16/16, 0 % | 14/16, 14.6 % | 8/16, 80.2 % |
| DS8 ½ (16 tx) | 16/16, 0 % | 14/16, 12.5 % | 8/16, 53.1 % |

After (merged with main ae62abf, its reacquisition included):

| Mode | every 8 s: 5 / 14 dB (CSK8: 7 / 14) | every 3 s: 5 / 14 dB |
|---|---|---|
| DS4 ⅔ (6 / 14 dB) | 0 / 0 % | 6.3 / 0 % (23/24 headers at 6) |
| DS8 ½ | 0 / 0 % | 0 / 0 % |
| DS64 ½ | 4.2 / 0 % | 16.7 / 0 % (22/24 at 5) |
| CSK64 ½ | 4.2 / 2.1 % | 8.3 / 0 % |
| CSK8 ¾ (3k) | 0.7 / 0 % | 9.7 / 4.9 % (23/24) |
| BCSK64 ½ | 2.1 / 0 % | 4.2 / 0 % |
| DS1 ½ | 8.9 / 4.2 % | 46.9 / 43.2 % |
| DS8 ½ (500, 16 tx) | 11.7 / 0 % | 39.1 / 0 % |

The next table is for moderate fading at 12 dB. It compares the same build with the
three new searches off and on. The switches are `DECDSSS_NO_PREAMBLE_SLIP`,
`_HEADER_SLIP` and `_START_SLIP`. The CSK watch and the snapshot fix have no switch.
Thus the "off" column is better than the build from before the changes.

| Mode | every 8 s, off → on | every 3 s, off → on |
|---|---|---|
| DS8 ½ | 18/24, 27.1 % → 24/24, 2.1 % | 10/24, 62.5 % → 20/24, 20.8 % |
| CSK64 ½ | 18/24, 60.4 % → 22/24, 35.4 % | 8/24, 85.9 % → 18/24, 45.8 % |

These problems remain:

- DS1. The slip watch of the payload is blind at SF 2 and 1 (*DS2 and DS1*). Its
  energy statistic ignores the alignment of the scrambler there. A fix exists on an
  unmerged branch.
- 500 Hz near the threshold. There a 128-sample slip is about a chip (1.07 chips at
  400 chip/s, *derived*). That is near the limit of the loop itself.
- Slips during a fade. The search cannot see them until the signal comes back.

A 128-sample slip every 3 s is more severe than the slips in the videos (a few a
minute). The KiwiSDR source (*Radio I/O*) has none of these slips, where a Kiwi lets
it connect.

With no slips, nothing changed. The comparison was the full receiver against main
ae62abf on the same sweeps (`--offset 5 --clock-ppm 10`):

- AWGN near the threshold for DS4 ⅔, DS8 ½, DS64 ½, CSK64 ½, CSK8 ¾ (3k), BCSK64 ½,
  DS1 ½ and DS8 ½ on 500;
- moderate fading for DS4 ⅔, DS8 ½, CSK64 ½ and CSK8 ¾;
- good fading for DS16 ¾;
- flutter for CSK64 ½.

The frames were the same to within three in 256, more or fewer. DS16 ¾ good: 31 → 32
headers, 198 → 202 frames. DS64 ½ at 2 dB: 4 → 3 headers, and no header of the two
runs decoded a frame. The 27 on-air recordings in `reference/` decode the same headers
and frames.

### DS2 and DS1 (2026-10-20)

SF 2 and 1 extend the DS-PSK ladder. On `2k4`, DS2 is 840 / 1120 / 1260 bit/s and
DS1 1680 / 2240 / 2520 bit/s at rates ½ / ⅔ / ¾. These values are derived: twice and
four times the rates of DS4 (`decdsss modes`). The other parts of the air interface did not
change:

- the same header (CSK64, which `header_alphabet_for` already gave each SF up to 4);
- the same codes;
- the same G-RAKE.

DS1 ¾ is 2520 bit/s in 2400 Hz. Thus its in-band SNR is +0.2 dB from its Eb/N0
(derived, `snr_offset_db`).

**AWGN** (table above; `decdsss sweep --mode ds1-3/4 --ebn0 1 8 0.5 --trials 24`,
192 frames a point, the carrier and the clock spread as for the other rows). The two
modes decode with no change to the receiver. They need no more Eb/N0 than DS4 needs
(DS4 ½ measured again with the same command: 4.0 dB, as before). On `3k` and `500`,
DS2 ½ and DS1 ½ delivered all 96 frames of 12 transmissions at 7 dB Eb/N0. This is a
check, not a threshold.

**Moderate fading broke them, and the cause was the channel estimate.** The first
run was on moderate fading, at 30 dB Eb/N0, through the full receiver, with 32
transmissions of 8 frames each:

- DS4 ¾ lost 0 %, DS2 ¾ lost 28 % and DS1 ¾ lost 89 %, with all the headers decoded;
- DS1 ½, 48 transmissions: 43 % with or without the rewind and the G-RAKE;
- a genie start (true timing, carrier and paths, `debug_genie_floor`) lost 654 of
  960 DS1 ¾ frames.

Thus the fault was in the combination of the paths, not in acquisition.

The receiver smoothed the pilot gains over three pilots ([1 2 1]/4) at each SF. A
pilot gain is a sum over L chips. The thermal noise and the chips of the other paths
each average down as 1/L, so a raw gain is 1/L as good (derived). Pilots are one
symbol in eight. Thus at SF 1 they come four times as frequently as at SF 4, and
three of them span 8 ms, not 33 ms.

The estimate was 6 dB worse than the estimate of SF 4 (10·log₁₀ 4, derived). It also contained the unknown data chips of the other
path, so it stayed at an error that more signal does not decrease.

Now the triangle spans the same time at each SF (SF 2: 7 pilots on each side, SF 1:
15; SF 4 and above did not change). The receiver measures the carrier from pilots
that are the same interval apart (SF 1: four pilots, not one). A check compared DS4
frame for frame against the old build (moderate fading, 6 to 30 dB, 32 transmissions
a point: identical). After the change, DS1 ¾ lost 15 % at 30 dB and DS2 ¾ lost 12 %.

*A longer span helps the slow fades and hurts the fast ones.* The table gives the
frames lost against the triangle span, as a multiple of the span of SF 4. The
measurement was 64 transmissions, DS1 ¾ at 30 dB on moderate fading, and DS1 ½ and
DS2 ½ at 26 dB on flutter fading:

| Span | DS1 ¾ moderate | DS1 ½ flutter | DS2 ½ flutter |
|---|---|---|---|
| ×1 | 13.7 % | 35 % | 2.3 % |
| ×2 (kept) | 6.3 % | 45 % | 3.1 % |
| ×3 | 6.1 % | 77 % | 18 % |
| ×4 | 5.7 % | 96 % | 54 % |

×2 is the compromise (`SMOOTH_STRETCH_FAST`). An estimator that selects the span from
the pilots themselves (leave-one-out) would get the best result for the slow and the
fast fades. It does not exist, because its gain over ×2 on moderate fading is less
than a point.

**Moderate fading, frame loss (%)**, 2.4 kHz, depth 4, two blocks (8 frames), 128
transmissions a point (1024 frames). The trials spread around a carrier offset of
5 Hz and a clock error of 10 ppm (the settings of the G-RAKE study above). The
command is `decdsss sweep --mode ds1-3/4 --ebn0 6 30 4 --trials 128 --fading moderate
--offset 5 --clock-ppm 10`:

| Mode | 6 dB | 10 | 14 | 18 | 22 | 26 | 30 |
|---|---|---|---|---|---|---|---|
| DS4 ½ | 48.4 | 2.7 | 1.1 | 0 | 0 | 0.8 | 1.6 |
| DS2 ½ | 35.2 | 3.6 | 1.7 | 1.6 | 1.6 | 3.0 | 3.7 |
| DS1 ½ | 46.5 | 13.5 | 5.4 | 4.6 | 4.4 | 3.9 | 3.7 |
| DS4 ⅔ | 75.1 | 7.5 | 3.2 | 3.1 | 3.0 | 3.0 | 3.9 |
| DS2 ⅔ | 58.6 | 11.5 | 3.8 | 1.8 | 1.8 | 1.7 | 1.7 |
| DS1 ⅔ | 68.6 | 25.3 | 8.5 | 4.2 | 3.9 | 3.9 | 3.5 |
| DS4 ¾ | 89.0 | 16.2 | 3.1 | 3.1 | 3.1 | 3.1 | 2.3 |
| DS2 ¾ | 75.5 | 23.0 | 9.2 | 7.2 | 6.9 | 7.0 | 6.6 |
| DS1 ¾ | 81.2 | 40.7 | 14.6 | 6.9 | 5.7 | 5.5 | 5.1 |

The floor of DS4 is 0 to 3.9 % from 18 dB up (the 3 % found earlier). At ½ and ⅔,
the floors of the new modes are about as high: DS2 1.6 to 3.7 %, DS1 3.5 to 4.6 %
from 18 dB up. At ¾ they are higher: DS2 6.6 to 7.2 % and DS1 5.1 to 5.7 % from
22 dB up, against 2.3 to 3.1 % for DS4.

A deeper interleaver does not decrease the loss. At depth 8, one block is 2.7 s at
DS1 (derived). The same sweep with `--depth 8` (2048 frames a point) gave:

- DS2 ½: 2.1 to 3.7 % from 14 dB up;
- DS1 ½: 3.7 to 4.7 %;
- DS2 ¾: 4.7 to 6.3 %;
- DS1 ¾: 8.1 to 8.3 % from 18 dB up.

Thus the cause is not the outage of a short block. It is the limit of the equaliser.
The symbol SINR at SF 1 is the chip SINR, and the channel estimate is the estimate
from the pilots. (Derived: there is no despreading gain to average the error of the
estimate.)

**The G-RAKE matters here.** The table gives the same sweeps with
`DECDSSS_RAKE_ONLY=1` (the rake alone, maximal-ratio combining) and with the G-RAKE.
The values are the frame loss at 10 / 18 / 30 dB:

| Mode | rake, 10 dB | 18 | 30 | G-RAKE, 10 dB | 18 | 30 |
|---|---|---|---|---|---|---|
| DS4 ¾ | 16.2 % | 3.1 | 2.3 | 16.2 % | 3.1 | 2.3 |
| DS2 ½ | 4.3 % | 1.6 | 3.7 | 3.6 % | 1.6 | 3.7 |
| DS1 ½ | 24.0 % | 6.7 | 5.5 | 13.5 % | 4.6 | 3.7 |
| DS2 ¾ | 37.3 % | 7.9 | 6.9 | 23.0 % | 7.2 | 6.6 |
| DS1 ¾ | 83.4 % | 58.8 | 53.4 | 40.7 % | 6.9 | 5.1 |

The G-RAKE makes no difference to DS4, as measured before. At SF 1, the chip SIR of
the rake stops at 3 dB for two equal paths a chip apart (derived, `grake.rs`). That
value is the symbol SINR there, and DS1 ¾ loses half its frames at any SNR. The
G-RAKE removes the ceiling. This is the fast mode that was the reason to keep the
G-RAKE.

**Other channels** (½ rate, 26 dB Eb/N0, 64 transmissions, depth 4; frames lost):

| Channel | DS4 ½ | DS2 ½ | DS1 ½ |
|---|---|---|---|
| good | 0.6 % | 6.1 % | 3.5 % |
| moderate | 0 | 3.9 % | 3.3 % |
| poor | 3.1 % (2 headers missed) | 0 | 0 |
| flutter | 3.9 % (1 header missed) | 3.1 % | 44.5 % |

DS1 does not work on flutter fading. It lost 35 % even with the span of SF 4, so the
longer span is not the full cause. The cause was not examined. DS2 works on flutter
fading. There is no measurement of DS2 or DS1 on `500` with fading. `3k` is below
(*Faster voice*).

**Not covered: a slip in the audio.** `sync_slip_curve`
(`SLIP_MODES=ds2-1/2,ds1-1/2`) cuts or repeats 1 to 50 ms in the middle of block 2
on AWGN at 10 dB Eb/N0. The results are:

- DS4 and DS8 get all the frames (Dropped and repeated audio, above).
- DS2 ½ gets 16 to 32 of 48 frames at most sizes (46 at +5 ms). These are the blocks
  before the cut and none after it. The exception is about half the transmissions,
  where the rewind followed the cut.
- DS1 ½ gets 16 of 48 at each size. It loses each block after the cut.
- On moderate fading at 20 dB the results are the same, but not for a 1 ms cut or
  repeat: DS2 ½ gets 48 and 41 of 48, and DS1 ½ gets 40 and 27.

The watch of the rewind examines the energy that a symbol collects. At SF 1 that
energy is |r|² for any alignment of the scrambler (derived: the scrambler chips have
unit modulus). Thus a lost signal looks the same as a signal that is there. At SF 2
the aligned sum is 3 dB over the misaligned sum (derived). The test found the slip
in about half the transmissions (measured above).

A coherent statistic across pilots (the gain products) would see the slip. It does
not exist yet. Until it does, a glitch in the audio costs a DS2 or DS1 transmission
the remainder of its segment. Thus make `--resync` shorter for these modes.

### Faster voice: Codec2 1200 and 1600 (2026-10-20)

**Speech through the whole chain** (`tests/voice.rs`, the CLI). The conditions are:

- 6 s (test) or 12 s (CLI) of speech;
- 12 to 14 dB in-band SNR on AWGN;
- a carrier offset of 4 Hz and a clock error of 10 ppm;
- depth 2.

All four pairs arrive with no frame lost, and the speech has the length that the
transmitter sent. The 12 s of speech from the CLI took 28, 28, 18 and 38 modem
frames. The sequence is `2k4` 1200, `2k4` 1600, `3k` 1200 and `3k` 1600. The rate ratios of the
plan at depth 2 were 1.28, 1.28, 1.24 and 1.16. These are a small quantity different
from the depth-1 ratios in the table above.

**The modes' thresholds**, with the same method as the AWGN table (24 transmissions
a point, 0.5 dB steps). No frame is lost from:

- `2k4` DS1 ½: 3.0 dB Eb/N0, and DS1 ⅔: 3.5 dB (those two are in the table above);
- `3k` DS2 ¾: 4.5 dB (in-band +1.7 dB), and DS1 ½: 3.0 dB (+1.4 dB).

The next table is for moderate fading (128 transmissions a point, depth 4, 8 frames
each, offset 5 Hz, clock 10 ppm). It gives the frame loss in % at 6 / 10 / 14 / 18 /
22 / 26 / 30 dB Eb/N0:

| `3k` mode | 6 | 10 | 14 | 18 | 22 | 26 | 30 |
|---|---|---|---|---|---|---|---|
| DS4 ¾ (700C's mode) | 81.0 | 17.0 | 1.9 | 1.9 | 1.9 | 1.9 | 1.9 |
| DS2 ¾ (1200) | 61.8 | 16.9 | 4.6 | 4.0 | 2.7 | 2.4 | 2.4 |
| DS1 ½ (1600) | 39.5 | 12.1 | 2.7 | 2.7 | 2.7 | 2.7 | 2.7 |

(`2k4` DS1 ½ and ⅔ are in the DS2 and DS1 table: floors 3.5 to 4.6 %.) For speech, a
lost frame is a gap, not a retransmission. From 18 dB Eb/N0 up, 2.4 to 4.6 % of the
modem frames are silent on a moderate HF path for these four pairs. The value for
700C on DS4 ¾ is 1.9 %.

**Live voice** (`tests/live.rs`, in simulated time, 12 dB AWGN, offset 5 Hz). All
the speech arrives. The receiver sees the end frame and the postamble (within 3 s of
the end of the signal). The playout always has speech to play.

- `2k4` 1200 on DS1 ½, 25 s of talk: the first speech comes 8.4 s into the signal
  (the lead is 6.6 s). There are 57 speech frames and 2 fillers (the stream removes
  the backlog of the start-up).
- `3k` 1600 on DS1 ½, 50 s of talk: the first speech comes at 6.9 s (lead 5.3 s).
  There are 157 speech frames and 14 fillers. At 1.155 times the rate of the codec,
  the stream removes the 5.3 s backlog in 5.3 / 0.155 = 34 s (derived). Thus a 25 s
  talk would send none.

*A fault found on the way:* the receiver tests for the postamble that ends a live
stream about a second into each block (Over structure, 5). A DS1 or DS2 block at
depth 2 is shorter than that (0.69 s at DS1 ½ on `2k4`). Thus the block ended before
the samples for the test were in, and the receiver never reported the postamble. The
stream still closed on its end frame, but not on the postamble.

Now the test stays open across such a block (`eot_pending`), and the receiver
completes it when the samples are in. A block longer than the postamble and its lags
never uses that path. The live streams that existed, DS4 ⅔ and DS4 ¾ from depth 1
up, have blocks of 1.1 s or more.

### CSK16 and CSK8 (2026-10-20)

CSK16 and CSK8 extend the CSK ladder at the fast end. On `2k4`, they send 120 and 240
symbols a second of 4 and 3 bits. Thus the rates are 240 and 360 info bit/s at rate ½,
and 540 at ¾ for CSK8. These rates are derived: 1920 / L symbols a second × log₂ L bits
× the code rate (`decdsss modes`). No other part of the air interface changed:

- the receiver already did every alphabet;
- the header is CSK256, as for every CSK mode;
- the alphabet code of the header took two of the free codes.

**AWGN** (table above; 24 transmissions a point, 0.5 dB steps). CSK16 needs 4.5 dB
Eb/N0 at all three rates. CSK8 needs 5.0 to 5.5 dB. DS4 ½ needs 4.0 dB. This is the
textbook trend: noncoherent orthogonal signalling needs more Eb/N0 when the alphabet is
smaller. It approaches the Shannon limit as the alphabet becomes larger.

**Moderate fading, frame loss (%)**. The conditions are 2.4 kHz, depth 4, two blocks
(8 frames) and 128 transmissions a point. The carrier offset is 5 Hz and the clock is
10 ppm, and the trials are spread around these values. The command is
`decdsss sweep --mode csk8-3/4 --ebn0 6 30 4 --trials 128 --fading moderate --offset 5 --clock-ppm 10`:

| Mode | 6 dB | 10 | 14 | 18 | 22 | 26 | 30 |
|---|---|---|---|---|---|---|---|
| CSK32 ½ (150 bit/s) | 69.5 | 2.0 | 0.8 | 0.2 | 0 | 0 | 0 |
| CSK16 ½ (240) | 82.1 | 1.1 | 0 | 0 | 0 | 0 | 0 |
| CSK8 ½ (360) | 94.9 | 15.2 | 0.8 | 0.8 | 0.8 | 0.8 | 0 |
| DS4 ½ (420), from the DS2 and DS1 table | 48.4 | 2.7 | 1.1 | 0 | 0 | 0.8 | 1.6 |
| CSK32 ¾ (225) | 91.5 | 3.3 | 1.2 | 0.4 | 0 | 0 | 0 |
| CSK16 ¾ (360) | 96.4 | 13.9 | 0.8 | 0.4 | 0.4 | 0.4 | 0.4 |
| CSK8 ¾ (540) | 99.9 | 61.7 | 7.9 | 1.7 | 0.7 | 1.0 | 0.9 |
| DS4 ¾ (630), same table | 89.0 | 16.2 | 3.1 | 3.1 | 3.1 | 3.1 | 2.3 |

From 14 dB, CSK16 ½ has almost no floor, and the floor of CSK8 ½ is below one per cent.
CSK8 ¾ needs about 8 dB more Eb/N0 than DS4 ¾ to get to its floor. But then its loss
stays below 1 %, where DS4 ¾ stays at about 3 %. Thus, at the rates between CSK32 and
DS4, the fast CSK modes are options without a floor on a moderate HF path. The cost is
0.5 to 1.5 dB more Eb/N0 on AWGN and several dB more on fading.

The fast CSK modes are not better on every channel. The table below shows the frame
loss at 14 / 26 dB Eb/N0. It comes from the same sweep with `--depth 2 --trials 64`, at
½ rate, with 256 frames a point:

| Channel | DS4 ½ | CSK32 ½ | CSK16 ½ | CSK8 ½ |
|---|---|---|---|---|
| moderate | 1.2 / 0.8 | 0 / 0 | 0 / 0 | 0 / 0 |
| flutter | 0 / 0 | 1.6 / 0 | 3.1 / 0 | 1.6 / 1.6 |
| poor | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| good | 6.6 / 2.3 | 2.3 / 0 | 3.5 / 1.6 | 10.2 / 0.8 |

Flutter fading has the fast Doppler that noncoherent detection is made for. On flutter
fading, DS4 ½ is not worse than the CSK modes (measured above: the differences are a
few frames of 256). The advantage of CSK is the lower floor on moderate and good
fading, not on flutter.

**The header stays CSK256.** A shorter header decreases the start-up time: the CSK64
header is 2.9 s against 8.5 s, as for DS4. The shorter headers were measured for the
fast CSK modes. The conditions were moderate fading, depth 2 and 128 transmissions.
The frame loss (%) at Eb/N0 14 / 22 / 30 dB was:

- CSK16 ½: with the CSK256 header 0 / 0 / 0, CSK128 2.2 / 0.4 / 0.4, CSK64 2.3 / 1.2 /
  1.2;
- CSK8 ½: 1.4 / 0 / 0, 5.1 / 3.1 / 3.1, 3.1 / 1.6 / 1.2, in the same sequence.

The shorter headers give the timing loop less signal to start from (as measured for
DS8, above). They also remove the low floor, which is the purpose of these modes.

**CSK4 was built and is not offered.** An alphabet of 4 (2 bits in 4 chips, 480 info
bit/s at rate ½) decodes on AWGN from 6.0 dB Eb/N0. That is 2 dB above DS4 ½ for 14 %
more rate. On moderate fading (depth 4, ½ rate), it lost 16 % of its frames at 14 dB,
8.6 % at 18 dB and about 7 % from 22 dB up. CSK8 ½ and DS4 ½ lost 0 to 1.6 %. A path
with a delay of two chips overlaps half of a 4-chip symbol. Thus the Walsh code of the
adjacent symbol leaks into the decision (derived; not tested further).

The loss of CSK4 also changed with the interleaver in a way that has no explanation.
At 26 dB with 64 transmissions, the loss was 1.6 / 0.8 / 8.2 / 1.3 % at depth 1 / 2 /
4 / 8. DS4 ½ is better at almost the same rate in any case. The alphabet code 6 of the
header stays free for CSK4.

Not measured: `3k` and `500` for these modes (AWGN or fading), and their behaviour when
interference is present.

### Bi-orthogonal CSK (2026-10-20)

CSK has no high-SNR floor, and its detector already follows successive peak phases.
Thus the bit that CSK does not use is the sign of the Walsh code. This is BPSK on the
code, and the receiver detects it against the symbol before. The modes are `bcsk32` to
`bcsk256` (`Family::BiCsk`; `decdsss modes` lists them). A branch had the prototype,
and the merge was for v0.0.5.

**The mode.** A symbol takes log₂L bits for the code number (most significant first)
and then one bit for the sign. A 0 keeps the sign of the symbol before, and a 1 inverts
it. The first symbol of a block takes no sign bit, and the transmitter sends it
positive. It is the reference for the second symbol. Thus a block holds one bit fewer
than whole symbols, and each block still decodes alone. The symbol rate is the same as
CSK, with one more bit a symbol and no pilots.

Rates on `2k4` at rate ½ (derived, `mode::tests`):

- BCSK32 180, BCSK64 105, BCSK128 60 and BCSK256 33.75 info bit/s;
- CSK has 150, 90, 52.5 and 30.

That is (log₂L + 1)/log₂L times the rate: 1.20, 1.17, 1.14 and 1.125. A BCSK mode has
the same bits a symbol as the next larger alphabet, at twice its rate (BCSK64 and
CSK128: 7 bits, 105 against 52.5 bit/s). BCSK goes in the version-2 header, because the
2-bit family field of that header has room for it (Over structure).

**The receiver.** The code bits are those of CSK, unchanged (the log-Bessel metric and
max-log). Three items are new, all in `rx/payload.rs` and `rx/despread.rs`:

- *The LLR of the sign bit* (`despread::sign_llr`) comes from the full Walsh outputs of
  the two symbols, not from their decided codes. *Derived* (comment on the function):
  - Two successive symbols have the same channel gain h. Then the likelihood of a sign
    change d against noise is exp(−κA)·I0(κ|y₁ + d·y₂|) for each finger, for codes a
    and b.
  - The posterior of d is the sum over all L² pairs.
  - The function sums the pairs of the six largest codes of each symbol directly.
  - In the other pairs, neither correlation is the signal. These pairs do not depend
    on d. Their sum is the product of the two single-symbol sums of exp(Λ) minus the
    six-by-six block.
  - Graf's addition theorem averages the Bessel function over the relative phase to a
    product of two.

  Thus a symbol with a doubtful code has a sign LLR near zero, not a wrong LLR with
  high confidence.
- *The carrier loop* cannot use the plain CSK product y[n]·conj(y[n−1]). The sign turns
  the phase of this product by π about half the time. The loop uses the product summed
  over the rake fingers, and it removes the sign with a square. The channel phases of
  the fingers cancel in this product. Σ z²/|z| has twice the phase step and no sign.
  The loop divides the angle by two when it applies the angle.

  A decision-directed removal of the sign (z times the sign of Re z) was the first
  idea, and it was not built. It turns every noise product into the right half-plane,
  where the sum of the products looks 64 % coherent. (Derived: the mean of |cos| over a
  half turn is 2/π ≈ 0.64.) That is above `FREQ_COHERENCE` (0.4), so the loop would
  take random steps at low SNR. A square has a random phase for noise, and the gate
  that is already there rejects it.

  *Derived:* the squared phase wraps at ±π, so the loop can follow a step of ±π/2, half
  of the ±π of CSK. The capture range is ±1/(4T) for a symbol time T = L/1920 s. That
  is ±15, ±7.5, ±3.75 and ±1.9 Hz for L = 32 to 256 (CSK: twice that).
- *A wrong code* (the question of the "previous index"). The sign is differential
  between adjacent symbols. Thus a wrong code in symbol n damages the signs of n and
  n+1 only, and no run of errors follows. See the measurement below. In the loop, a
  wrong code makes z noise, and the square rejects it.

**AWGN, full receiver** (*measured*). The command is
`decdsss sweep --mode … --ebn0 1.5 5.5 0.5 --trials 14 --offset 0 --clock-ppm 0`.
The conditions are 2.4 kHz, rate ½, depth 4, two blocks and 14 transmissions (112
frames) a point. The offset of ±6 Hz and the clock of ±30 ppm are spread over the
trials. Frames delivered of 112:

| Eb/N0 | 2.5 dB | 3.0 | 3.5 | 4.0 |
|---|---|---|---|---|
| CSK32 / BCSK32 | 0 / 3 | 0 / 86 | 58 / 112 | 112 / 112 |
| CSK64 / BCSK64 | 0 / 10 | 4 / 106 | 105 / 112 | 112 / 112 |
| CSK128 / BCSK128 | 0 / 32 | 26 / 111 | 112 / 112 | 112 / 112 |
| CSK256 / BCSK256 | 0 / 25 | 17 / 104 | 94 / 112 | 112 / 112 |

Every BCSK size delivers all frames from 3.5 dB. CSK delivers all frames from 4.0 dB.
(CSK128 also delivers all frames from 3.5 here, where the table above has 4.0 for it
from the earlier run. One 0.5 dB step and 14 transmissions cannot separate the two
results.)

The Eb/N0 at which half the frames are lost comes from straight lines between the
points (*measured*, to about 0.1 dB). For L = 32, 64, 128, 256:

- CSK: 3.48, 3.26, 3.17, 3.25 dB;
- BCSK: 2.82, 2.74, 2.65, 2.70 dB.

Thus BCSK needs 0.66, 0.52, 0.52 and 0.55 dB less Eb/N0 than CSK of the same L.

*Derived:* a bit that costs no energy decreases Eb/N0 by 10·log₁₀((log₂L + 1)/log₂L) =
0.79, 0.67, 0.58 and 0.51 dB at the same symbol energy. The measured gain is that value
minus 0.13, 0.15, 0.06 and −0.04 dB. Thus the cost of the sign bit, against a free
bit, is below 0.15 dB at threshold. It is not a penalty in addition to CSK.

The in-band SNR that a mode needs is about the same for the two families:

- BCSK: −7.7, −10.1, −12.5, −15.0 dB at 3.5 dB;
- CSK: −8.0, −10.3, −12.6, −15.0 at 4.0.

Thus the gain of BCSK is the 12.5 to 20 % more bit rate.

Against the mode with equal bits: BCSK64 (7 bits a symbol, 105 bit/s) needs 2.74 dB,
and CSK128 (7 bits, 52.5 bit/s) needs 3.17. That is 0.43 dB less Eb/N0 for twice the
rate. CSK128 is 3 dB more sensitive in the band (−13.1 against −10.1 dB at 3.5 dB) for
half the rate. That is the usual exchange of chips for bits, not an advantage of one
of the two.

**Why the sign LLR must be soft** (*measured*). The conditions are a genie start,
payload only and 24 blocks a point. `DECDSSS_BICSK_SIGN` is a test-only switch. Frame
loss:

- BCSK64 at 3.0 / 3.5 dB:
  - the full rule: 5.2 / 0 %;
  - the decided pair plus the closed-form rest: 8.3 / 0 %;
  - the decided pair alone (`naive`, no allowance for a wrong code): 100 / 96.9 %.
- BCSK256, in the same sequence: 2.1 / 0, 2.1 / 0 and 100 / 91.7 %.

A sign that comes from the decided codes alone is wrong with high confidence when one
of the two codes is wrong. Then the LDPC decoder fails. The sum of the six largest
codes, not of one code, gives a small gain (BCSK64, 3.0 dB).

The table below shows the effect of a wrong code on the sign (genie, AWGN, BCSK64, six
blocks of depth 4). It gives the hard errors of the sign bit, with the mean |LLR| in
brackets:

| Eb/N0 | codes right | both codes right | previous wrong | this wrong | both wrong |
|---|---|---|---|---|---|
| 2 dB | 65.5 % | 2.8 % (2.7) | 41.2 % (1.1) | 38.7 % (1.1) | 51.3 % (0.7) |
| 3 dB | 77.5 % | 2.3 % (3.8) | 37.5 % (1.4) | 36.4 % (1.4) | 53.9 % (0.8) |
| 4 dB | 88.2 % | 1.0 % (5.3) | 34.5 % (1.9) | 34.2 % (1.9) | 38.1 % (0.9) |

At threshold, one symbol in five has a wrong code. A sign adjacent to a wrong code is
wrong about 35 to 40 % of the time. It is not 50 %, because the true code is frequently
the second largest, and the soft sum uses it. The LLR of such a sign is a third of the
size of a good LLR. Thus the decoder can correct these errors.

**Fading, full receiver** (*measured*, CSK / BCSK; frame loss %). The command is
`decdsss sweep --fading moderate --offset 5 --clock-ppm 10 --ebn0 6 22 4 --trials 32`,
with 256 frames a point:

| L | 6 dB | 10 | 14 | 18 | 22 |
|---|---|---|---|---|---|
| 32 | 64.8 / 40.2 | 0 / 1.2 | 0 / 0 | 0 / 0 | 0 / 0 |
| 64 | 58.6 / 21.5 | 0 / 1.2 | 0 / 0 | 0 / 0 | 0 / 0 |
| 128 | 61.7 / 43.0 | 6.2 / 1.6 | 7.8 / 0 | 3.1 / 0 | 3.1 / 0 |
| 256 | 84.8 / 50.0 | 7.8 / 15.6 | 0 / 0 | 0 / 0 | 0 / 0 |

The knee, with twice the transmissions (`--ebn0 8 12 2 --trials 64`, 512 frames a
point, CSK / BCSK):

| L | 8 dB | 10 | 12 |
|---|---|---|---|
| 32 | 8.6 / 6.5 | 0.8 / 3.7 | 0.8 / 0 |
| 64 | 5.7 / 1.6 | 2.3 / 0.6 | 0 / 0 |
| 128 | 10.9 / 6.3 | 4.7 / 2.3 | 5.5 / 0 |
| 256 | 28.9 / 23.4 | 8.6 / 10.2 | 3.1 / 3.1 |

Most of the loss is in full blocks of four frames (0.8 % of 512). Thus a difference of
some points is some blocks and is not a result. At 10 dB, BCSK32 (3.7 %) and BCSK256
(10.2 %) show worse than CSK, and BCSK64 and BCSK128 show better. As a whole, BCSK is
as good as CSK at the knee and better below it. BCSK showed no floor on moderate
fading.

Plain CSK128 showed a floor (3 to 8 % from 10 to 22 dB, in the two runs). The cause
was not examined, and this is not an advantage that BCSK can claim.

Good fading, 32 transmissions, at 6, 10, 14, 18, 22 dB (slow fades remove full blocks,
so these results have a large scatter):

- CSK64 81.3, 18.4, 6.2, 0, 0 against BCSK64 79.7, 32.8, 0, 0, 0;
- CSK128 94.5, 26.6, 6.2, 3.1, 3.1 against BCSK128 78.5, 28.9, 4.7, 0, 0.

Flutter fading, 32 transmissions, at 6, 8, 10, 12 dB. The spread is 10 Hz, so the
phases of adjacent symbols are largely unrelated and the sign bits carry little:

- CSK32 93.8, 3.1, 3.1, 0 against BCSK32 55.5, 4.3, 0, 0;
- CSK64 93.0, 13.3, 3.1, 0 against BCSK64 66.8, 7.4, 6.2, 6.2.

From 14 to 26 dB, all four modes lose nothing. Thus BCSK is better at 6 dB and equal at
8 dB. At 10 and 12 dB, BCSK64 is some blocks worse (6.2 % against 3.1 and 0). That
difference is at the level of the noise, and it is not an advantage. The size of the
sign LLR in flutter was not examined. The assumption is that it is near zero there: an
erased bit that costs the other bits nothing.

**The carrier** (*measured*). The conditions are a genie start with the carrier `err`
Hz off, AWGN, depth 2 and two blocks. Frame loss:

- At 8 dB Eb/N0 (six trials):
  - BCSK256 loses nothing up to 1.5 Hz and everything at 2.0 Hz;
  - BCSK128 loses nothing up to 2.0 Hz and half at 3.0 Hz;
  - CSK256 loses nothing up to 2.0 Hz and half at 3.0 Hz;
  - CSK128 loses nothing up to 3.0 Hz.
- At 4 dB (ten trials), BCSK256 loses nothing up to 1.4 Hz and 20 % at 1.8 Hz.

The measurement shows the half capture range of the derived values above (±1.9 Hz
against ±3.75 Hz for L = 256). The half-loss points are a small distance inside the
derived points.

A start error inside the range does not need the loop:

- the sign bits are a ninth of the coded bits;
- a wrong sign is a small error for the LDPC code;
- the known-chip refinement after the first decoded block learns the carrier again for
  the remaining blocks.

Thus the results are the same with the loop off (`DEBUG_FREEZE=bicsk_loop`, test
only). At 4 dB and 1.8 Hz, the loss was 20 % with the loop and 5 % without it, in ten
trials. That is not a clear difference.

The loop is important for a carrier that moves in a block. The test had a drift of 0.1
Hz/s (1.9 Hz across a BCSK128 block of depth 2, derived), 8 dB and eight trials.
BCSK128 loses nothing with the loop and half its frames without it. BCSK256 loses half
with the loop and half without it (3.4 Hz across its block, more than ±1.9 Hz). CSK256
does the same (near its ±3.75 Hz).

**Slips** (`sync_slip_curve`). The test cuts or repeats 1 to 50 ms in block 2, on AWGN
at 10 dB and on moderate fading at 20 dB, with four seeds. BCSK64 gets 48 of 48 frames
at every size on the two channels, as CSK64 does. (The watch of the rewind examines the
power of the decided code, and the sign does not change that power.)

**The header code it took.** The prototype was on the CSK family bit with spread codes
4 to 7. Then CSK16 and CSK8 took two of these codes (4 and 5) on `main` before the
merge. That family has eight codes and CSK needs six, so two stayed for four BCSK
sizes. The solution, applied at the merge, is the version-2 header above. It has a
2-bit family field, and a bit of the session pays for it (0 to 15 for these modes). No
released build had the codes-4-to-7 form.

`framing::tests::bi_orthogonal_modes_go_in_the_version_2_header` fixes the bits. It
also makes sure that the receiver does not read a CSK header forged as version 2.

**Round trip.** The test
`rx::payload::tests::bi_orthogonal_csk_blocks_decode_on_a_clean_channel` covers BCSK32
½, BCSK64 ⅔, BCSK128 ½ and BCSK256 ¾. A 300-byte file went through
`decdsss tx --mode bcsk64-1/2`, `decdsss channel` and `decdsss rx`. The channel was
−8.5 dB in the band with 3 Hz offset and 15 ppm, and also −2 dB on moderate fading. The
file came back byte for byte.

**Verdict.** BCSK stays, as a step of the ladder and because of its results. On every
measured channel, BCSK was at least as good as CSK of the same L, within the noise of
32 to 64 transmissions. Below the knee, it was clearly better. On AWGN it needs 0.5 to
0.65 dB less Eb/N0, and the same in-band SNR, for 12.5 to 20 % more bit rate.

The sign bit has no measurable penalty. Its cost against a free bit is below 0.15 dB at
threshold. A wrong code or an unrelated phase changes the sign bit into an erasure, not
an error.

The costs:

- about 230 lines of code and comment outside the tests (the soft sign LLR is most of
  the work; the decided-code version of it fails fully);
- a new header code (older builds skip the headers, and that is also the
  backward-compatible answer);
- half the capture range of the carrier (BCSK256 tolerates 1.9 Hz of start error, so a
  header carrier estimate with an error of one hertz is the limit);
- a phase that must hold between symbols (satisfactory here up to 10 Hz of Doppler
  spread);
- twelve more entries in `Mode::all()` (the third Spreading button of the Transmit
  panel).

Limits of the evidence: simulator channels only (Watterson), no off-air recording, 14
transmissions a point on AWGN and 32 to 64 on fading, rate ½ and `2k4` only.

Not tried:

- the use of the sign reference to improve the code decision (the phase of the first
  symbol is a coherent reference for the second, and a noncoherent code metric discards
  it);
- the 3 kHz and 500 Hz profiles;
- rates ⅔ and ¾;
- the CPU cost against CSK.

### A code-multiplexed pilot (2026-10-20)

Rory asked which additional DS modes could add robustness. Then Rory asked how a
code-multiplexed pilot would look, and if it could get lock again without the preamble.
Then Rory asked for it. The answers in the Q&A were: a new family adjacent to DS-PSK,
SF 8 to 64, β = 1/8, and the reacquisition for every family. The modes are `dsc8` to
`dsc64` (`Family::DsCdm`; Chips and codes, Receiver chain).

**Why.** The pilots of DS-PSK are one symbol in eight. Thus they sample the channel at
1/(8·T_sym): 30 a second for DS8 and 3.75 for DS64 on `2k4`, and 6.25 and 0.78 on
`500`. A channel with a Doppler spectrum wider than half that rate aliases, with any
smoothing (derived). The moderate Watterson channel is 0.5 Hz wide and flutter is 10 Hz
wide. Thus DS64 on `500` (±0.39 Hz) cannot follow the first, and DS16 on `2k4`
(±7.5 Hz) cannot follow the second.

A pilot below every chip has the same energy a second for the same overhead, and it has
no sampling limit. The smoothing sets the bandwidth of the estimate.

**Measured** (`decdsss sweep`, full receiver, rate ½, same build for the two families,
commit 12c6cc1):

- `2k4` has depth 4 and two blocks; `500` has depth 2 and two blocks;
- ±3 Hz offset and 10 ppm on the fading channels, ±1 Hz on `500`;
- 24 transmissions a point on AWGN and 32 on fading;
- the frame loss includes the frames of a transmission whose header did not decode.

| Profile | Channel | Eb/N0 | DS8 | DSC8 | DS16 | DSC16 | DS32 | DSC32 | DS64 | DSC64 |
|---|---|---|---|---|---|---|---|---|---|---|
| 2.4 kHz | AWGN, no loss from | | 4.0 | 3.0 | 4.0 | 3.0 | 4.0 | 3.5 | 4.5 | 4.0 |
| | moderate | 6 dB | 27.7 % | 9.4 % | 17.2 % | 6.3 % | | | 53.5 % | 43.8 % |
| | | 9 dB | 3.1 % | 3.1 % | 3.1 % | 1.6 % | | | 0 | 3.1 % |
| | | 12–15 dB | 0 | 0 | 0 | 0 | | | 0–3.1 % | 0 |
| | | 18 dB | 0 | 1.6 % | 6.3 % | 0 | | | 0 | 0 |
| | poor | 6 dB | | | 3.5 % | 6.3 % | | | | |
| | | 9 dB | | | 0 | 3.1 % | | | | |
| | | 12–18 dB | | | 0 | 0 | | | | |
| | flutter | 9 dB | 0.4 % | 0.4 % | 100 % | 23.8 % | | | | |
| | | 12 dB | 3.1 % | 0 | 100 % | 3.1 % | | | | |
| | | 15–21 dB | 0–3.1 % | 0 | 86–96 % | 0 | | | | |
| 500 Hz | AWGN, no loss from | | 4.0 | 3.5 | | | | | | |
| | moderate | 9 dB | | | 26.6 % | 25.0 % | 75.8 % | 37.5 % | 100 % | 92.2 % |
| | | 12 dB | | | 12.5 % | 6.3 % | 35.2 % | 15.6 % | 100 % | 68.8 % |
| | | 15 dB | | | 3.1 % | 3.1 % | 21.9 % | 12.5 % | 100 % | 53.1 % |
| | | 18 dB | | | 6.3 % | 3.1 % | 18.8 % | 15.6 % | 100 % | 40.6 % |

(Eb/N0 is in dB. The value "no loss from" is the lowest point, in 0.5 dB steps, at
which every frame arrived. On flutter, DS8 does not need the help: its pilots come 30 a
second.)

- **AWGN.** `dsc` needs 0.5 to 1 dB less Eb/N0 for no loss at every SF, on the two
  profiles. The in-band SNR is about the same (`dsc` sends 8/7 the bits for the same
  signal, 0.58 dB, derived).

  The probable cause, derived: DS-PSK combines with a pilot-gain estimate smoothed by
  [1 2 1]/4. This estimate carries 0.375 of the noise of a pilot. At the threshold of
  DS8, the Es/N0 of a pilot is about 3.4 dB. Thus the estimate is about 7.7 dB above
  its noise, and it costs coherent detection about 10·log₁₀(1 + 1/5.9) = 0.7 dB. On a
  channel that does not change, the cross-validated triangle of `dsc` is hundreds of
  symbols long and costs almost nothing.
- **Fast fading.** Flutter gives the clearest result of the change: DS16 loses almost
  everything at each measured SNR, and `dsc` loses nothing from 15 dB. On moderate
  fading at `2k4`, the two are equal from 9 dB, and `dsc` is better below. At 6 dB,
  `dsc` has a third of the loss of DS8, and also a third of the loss of DS16. On poor
  fading, they are equal within one or two transmissions (`dsc` 1 to 2 more at 6 and
  9 dB).
- **500 Hz, moderate fading.** DS64 delivers nothing at any SNR. The pilot rate shows
  that it cannot (above). DSC64 delivers. From 15 dB, every transmission with a decoded
  header arrived complete (17 of 32 headers and 60 of 128 frames at 15 dB; 19 and 76 at
  18). Thus the remaining loss is the header. DSC32 is the same from 15 dB (28 and 112,
  27 and 108).

  The header decoded in 15 to 24 of 32 transmissions here, for each payload family.
  That was the next item to correct on `500`. The cause was the end of the preamble,
  not the alphabet of the header. *The 500 Hz header on fading* below has the cause,
  the correction and these sweeps again.
- **Chunks.** The pilot chunks were 64 chips at first. The test used a genie start
  (AWGN, `2k4`, depth 2, two blocks, 24 transmissions, `debug_cdm_floor`). With these
  chunks, DSC64 ½ at 4.5 dB lost 22 of 96 frames. It lost none with the carrier loop
  frozen (`DEBUG_FREEZE=cdm_loop`) and none with chunks of 512 chips. At 3.5 dB with
  512, it lost none, where DS64 ½ lost 14. Thus the chunks are eight symbols
  (`CDM_CHUNK_SYMBOLS`).

  On flutter, that change had no measurable effect. DSC16 with 64-chip chunks
  (`DEBUG_CDM_CHUNK=64`) lost 18.4, 3.1, 0, 0, 0 % at 9 to 21 dB, against 23.8, 3.1, 0,
  0, 0.
- **Round trip.** A 3000-byte file in DSC16 ½ (`decdsss tx`, 334 s) went through
  `decdsss channel --snr 3 --fading moderate --offset 4 --clock-ppm 15` and
  `decdsss rx`. It came back byte for byte (60 of 60 frames). The window decodes it
  with the new plots (`--wav … --plots channel,doppler`).

**Verdict.** `dsc` stays, and it is the mode to use at SF 8 to 64 in the place of
DS-PSK:

- it is never measurably worse, except on poor fading by one or two transmissions;
- it is 0.5 to 1 dB better on AWGN;
- it is better below the knee on moderate fading;
- it operates where DS-PSK cannot operate at all (flutter at SF 16, moderate fading at
  SF 32 and 64 on `500`).

The costs:

- 8/7 the symbols, each despread twice (two correlators a finger, and a Walsh transform
  of the main finger for the Codes plot);
- a peak 0.5 dB higher, with the 99.9th percentile unchanged;
- the last free family code;
- about 400 lines outside the tests;
- no G-RAKE.

Limits of the evidence:

- simulator channels only (Watterson, one or two paths);
- rate ½ only; the 3 kHz profile and rates ⅔ and ¾ were not measured;
- 24 to 32 transmissions a point;
- two paths at most. Thus the leakage of the pilot into the data through a second path
  (about 1/SF of its power) was not measured separately.

### Reacquisition (2026-10-20)

The test is `rx::payload::tests::reacq_fade_curve` (ignored). The conditions are:

- A transmission has about a minute of payload.
- The transmission goes silent 15 s into it for `fade` seconds (50 ms raised-cosine
  edges).
- The audio slips by `slip` ms at the middle of the silence. A negative value cuts audio
  out. A positive value puts silence in.
- The carrier moves by `step` Hz from that point on.
- Then the channel adds AWGN at 10 dB Eb/N0 with a 2 Hz offset and 20 ppm.
- Each case has four seeds.
- The test counts the frames from the blocks that start two seconds or more after the
  fade ends.
- The same build ran with the search and with `DECDSSS_NO_REACQ=1`. `DECDSSS_NO_REACQ=1`
  also gives the watch back its four seconds.

Frames delivered after the fade, with the search / without it:

| Profile | Mode | 2 s | 8 s | 8 s, −20 ms | 8 s, +3 Hz | 8 s, −20 ms, +3 Hz | 20 s, +30 ms, −3 Hz |
|---|---|---|---|---|---|---|---|
| 2.4 kHz | DS8 | 56 / 56 of 56 | 48 / 48 of 48 | 48 / 48 | 48 / 48 | 48 / 48 | **32 / 24** of 32 |
| | DSC8 | 72 / 72 of 72 | 56 / 56 of 56 | 56 / 56 | 56 / 56 | 56 / 56 | 40 / 40 of 40 |
| | DS64 | 12 / 12 of 12 | 8 / 8 of 8 | 8 / 8 | 0 / 0 | 0 / 0 | 0 / 0 of 8 |
| | DSC64 | 12 / 12 of 12 | 8 / 8 of 8 | 8 / 8 | 8 / 8 | 8 / 7 | 6 / 6 of 8 |
| | CSK64 | 28 / 28 of 28 | 24 / 24 of 24 | 24 / 24 | 24 / 24 | 24 / 23 | 16 / 16 of 16 |
| | BCSK64 | 28 / 28 of 28 | 24 / 24 of 24 | 24 / 24 | 24 / 24 | 24 / 24 | **16 / 8** of 16 |
| 500 Hz | DS16 | 12 / 12 of 12 | 12 / 11 of 12 | 10 / 9 | 0 / 0 | 0 / 0 | 2 / 0 of 8 |
| | DSC16 | 12 / 12 of 12 | 8 / 8 of 8 | 8 / 8 | 5 / 7 | 5 / 5 | 6 / 5 of 8 |
| | CSK64 | 12 / 12 of 12 | 11 / 9 of 12 | **12 / 0** | **9 / 6** | **12 / 3** | **4 / 2** of 8 |

The number of frames counted is different between modes, because the blocks of a mode
start at different times. In a row, "of" also applies to the cells to its right. The
table shows these results:

- Sometimes the station comes back at the position where the loops are, after a short
  fade or a long fade. Then nothing changes. The slip search and the loops were
  sufficient before, and the search found nothing to move.
- The search has the largest effect where the receiver had no other way back:
  - Without the search, CSK64 on `500` lost all twelve frames after an 8 s fade with a
    20 ms slip. With the search, it lost none.
  - CSK64 on `500` is better in every case with a slip or a carrier step.
  - Without the search, BCSK64 and DS8 on `2k4` lost half and a quarter of their frames
    after the 20 s fade. With the search, they lost none.
- `dsc` did not need the search in most cases. The watch stayed lost for a longer time,
  and thus the slip search found the slips. The carrier loop of `dsc` pulled the 3 Hz
  steps. `dsc` still has losses on `500` after a carrier step (DSC16: 5 to 7 of 8, with
  the search or without it). The search cannot correct these losses.
- DS-PSK at a deep SF cannot follow a carrier step, with the search or without it:
  - DS64 on `2k4` and DS16 on `500` got nothing after a 3 Hz step.
  - Their pilots are a quarter of a second apart (0.27 s for DS64 on `2k4`, 0.32 s for
    DS16 on `500`, derived).
  - Thus a carrier that is 3 Hz off turns most of a cycle between two pilots, and the
    carrier loop cannot find the direction.
  - The pilot symbols of the search are too short (33 and 40 ms) for a frequency bin
    narrower than its ±4 Hz reach. Thus the search tries only the carrier of the track.
  - DSC64 in the same conditions got every frame.
- The test showed a cost. On `500`, the slip search sometimes moved DS16 and CSK64 to
  and fro dozens of times in a transmission. The count was up to 131 slips without the
  search and 93 with it, and the receiver still delivered frames. This behaviour was
  there before the search, and nobody examined it.

`a_station_that_moved_in_a_long_fade_is_found_again` keeps one case as a default
test: DS8 and DSC8, 20 s, +30 ms, −3 Hz. The test uses the seed on which DS8 without
the search lost all eight frames after the fade.

### The 500 Hz header on fading (2026-10-20)

The header of the weak modes is CSK256 with a rate-¼ n = 512 LDPC. On `500`, this
header decoded in only 15 to 24 of 32 moderate-fading transmissions (*A code-multiplexed
pilot*). But DSC32 and DSC64 delivered every transmission whose header decoded. The
aim was a header that decodes about as well as the payload and keeps the AWGN threshold
of the weak modes. The candidates were:

- a shorter alphabet on `500`;
- noncoherent combining of sub-symbol segments;
- a repeated header.

None of the candidates was the answer. The header was not the problem. The end of the
preamble was the problem.

**Measured first** (`rx::header::tests::header_alphabet_curve_500`, ignored). The
conditions were:

- The preamble and the header alone go through the acquisition, the preamble tracker and
  the header demodulator of the receiver.
- Each point has 16 trials, at an in-band SNR.
- The carrier offsets are 1 ± 6 Hz and the clocks are 10 ± 30 ppm, as the sweeps spread
  them.
- The build was ae62abf.

Headers decoded, in each alphabet alone:

| Channel | Alphabet | −16 | −13 | −10 | −7 | −4 | −1 | +2 dB |
|---|---|---|---|---|---|---|---|---|
| AWGN | 64 | 0 | 1 | 16 | 16 | 16 | 16 | 16 |
| | 128 | 0 | 15 | 16 | 16 | 16 | 16 | 16 |
| | 256 | 3 | 15 | 16 | 16 | 16 | 16 | 16 |
| moderate | 64 | 0 | 0 | 7 | 11 | 13 | 13 | 15 |
| | 128 | 0 | 4 | 7 | 13 | 11 | 13 | 14 |
| | 256 | 0 | 5 | 8 | 12 | 11 | 15 | 15 |

Every alphabet lost about the same share on fading, and CSK64 with its 0.16 s symbols
was not an exception. The alphabets still lost that share at +2 dB in-band. There, a
CSK256 symbol is about 27 dB above the noise (derived: SNR × 500 Hz × 0.64 s). Thus the
symbol length was not the cause.

The carrier was also not the cause:

- The carrier that the preamble gave to the header was within 0.25 Hz in every failure.
- A 0.25 Hz error costs a 0.64 s symbol 0.4 dB (derived: sinc²(0.16) = 0.92).
- The true carrier in its place changed nothing.

The start was the problem. In the failures, the header starts were off by whole
preamble periods of 127 chips, from 9 periods early to 4 periods late. With the true
carrier and the true start, CSK256 decoded in 14 of 16 at −7 and −4 dB, against 12 and
11.

**Why the preamble ended in the wrong place.** The old test found the end as the B
pair, from a per-period ratio z = (p_B − p_A)/(p_B + p_A). The test took the mean z over
two periods and subtracted the mean z over the three periods before. The result had to
exceed 0.7 at a local maximum.

In a period that a fade removes, both powers are noise. Then p_B/(p_A + p_B) of two
equal exponentials is uniform, and thus z is uniform on ±1. Two faded A periods after
strong A periods then pass as the B pair three times in four. This is derived:

- The mean z of the pair must only exceed −0.3.
- The sum of two uniforms on ±1 exceeds −0.6 with probability 1 − 1.4²/8 = 0.755.

On `500` the fading is flat. The second path of the moderate channel is 1 ms, 0.4 chip,
away and gives no diversity. Each path fades 10 dB below its mean about every 4 s, for
about 0.38 s. This is derived:

- Rayleigh level crossings occur at 2√π·σ_f·ρ·e^(−ρ²) a second.
- σ_f is the RMS Doppler spread, 0.25 Hz, and ρ² = 0.1.
- The mean fade is (1 − e^(−ρ²)) divided by that rate.

A fade of 0.38 s is 1.2 preamble periods of 0.32 s. Longer and deeper fades occur
frequently. The 2.4 kHz profile also has this problem, but less frequently.

**The change** (receiver only; Receiver chain, items 2 and 3):

- *End of the preamble.* The end is the period that best fits the full pattern, twelve A
  then two B, by a generalized likelihood.
  - Each period scores x − 1 − ln x for the template that the pattern gives it. Here x is
    the correlation power of that template divided by the noise.
  - The score is maximised over the unknown fading gain of the period. Thus a faded
    period scores nothing, not a random ±1.
  - The noise is the median of the power of the weaker template over the periods up to
    that time, divided by ln 2.
  - The B pair must score 2 nats of its own with B over A. Noise alone passes a period
    1.1 % of the time (derived: e^−4.5).
  - The fit must be at least the fit of the period before, and better than the fits of
    the two periods after.
  - Sometimes no B pair is clear, because the full pair can fade away. Then the receiver
    takes the period with the best fit at the end of the reach of the tracker. The fit
    must be 20 nats or more.
  - Noise alone scores about 2 over the fourteen periods (derived:
    E[x − 1 − ln x]⁺ = e⁻¹ − E₁(1) = 0.15 for an exponential of mean 1).
  - A wrong estimate costs a header that fails its CRC. A lost preamble costs the same.
  - The lock comes one period later than before (two periods of look-ahead, not one).
    This delays nothing: all the chips of the shortest header are in only 2.9 s after
    its start on `2k4` and 13.8 s on `500`.
  - `DECDSSS_OLD_PREAMBLE_END` brings the old test back for measurement.
- *Header tries a period either way.* Sometimes no alphabet decodes at the position
  where the preamble put the header. Then the receiver tries all alphabets again a
  period earlier, then a period later (`header::HEADER_SHIFTS`).
  - An error of one period is the most frequent error that stays.
  - A failed header then costs up to six more demodulations.
  - A header at the wrong start despreads to noise. Thus only the LDPC and the CRC can
    accept a header.
- *The alphabets stay.* The weak modes keep CSK256 on every profile. Its curve on fading
  after the change is below. The air interface does not change. Thus every build reads
  what this build sends, and this build reads what every build sends.

**Preamble ends** (`rx::preamble::tests::end_of_preamble_curve`, ignored). The
conditions were:

- The preamble and a CSK256 header go through acquisition and the tracker.
- Each point has 32 trials, with the same offsets and clocks.
- The end is on a path when it is −1 to +3 chips from the first path. This range
  includes the second path at 1.9 chips on `2k4`.
- The build was 960197e, which includes the slip-search fix 353a2db of main.
- `DECDSSS_OLD_PREAMBLE_END` selected the old test.

Ends on a path / a whole number of periods out, old test → new:

| Profile | Channel | −16 | −13 | −10 | −7 | −4 | −1 | +2 dB |
|---|---|---|---|---|---|---|---|---|
| 500 Hz | AWGN | 9/6 → 9/5 | 26/2 → 28/0 | 32/0 → 32/0 | 32/0 → 32/0 | 32/0 | 32/0 | 32/0 |
| | moderate | 5/4 → 4/6 | 12/12 → 15/9 | 21/10 → 24/7 | 24/8 → 31/1 | 29/3 → 32/0 | 30/2 → 32/0 | 30/2 → 32/0 |
| 2.4 kHz | AWGN | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 |
| | moderate | 15/12 → 18/5 | 23/8 → 28/3 | 24/8 → 31/1 | 25/7 → 32/0 | 29/3 → 32/0 | 30/2 → 32/0 | 32/0 → 32/0 |

The remainder of each 32 had no lock, or a lock that was off by a fraction of a period:

- At −16 dB on `500`, 17 to 23 had no lock with either test. This is the limit of the
  acquisition there.
- At −13 dB on 500 Hz AWGN, 4 locks with either test were off by a fraction of a period.
  The cause is the preamble slip search, which `DECDSSS_NO_PREAMBLE_SLIP` turns off.
  This is a problem of that search, not of the end test.

The alphabet curve ran again on the moderate channel with the new end. It ran without
the header tries, which the curve does not use. From −16 to +2 dB, the results of 16
were:

- CSK256: 0, 6, 15, 15, 16, 16 and 16, against 0, 5, 8, 12, 11, 15 and 15 before;
- CSK128: 0, 5, 14, 16, 16, 16, 16;
- CSK64: 0, 0, 6, 14, 14, 15, 16.

On AWGN, 256 did not change (3 at −16 dB, 15 at −13, 16 from −10). 128 was 15 at −13,
and 64 got none at −13. Thus on fading, CSK256 decodes as well as each shorter alphabet
or better. CSK256 also holds the AWGN threshold that 64 cannot hold.

**The whole receiver** (`decdsss sweep --profile 500 --mode dsc32-1/2` and `dsc64-1/2`,
`--depth 2 --blocks 2 --fading moderate --ebn0 9 18 3 --trials 32 --offset 1 --clock-ppm
10`). Every column has the same seeds. The columns are:

- ae62abf is the build from which the *A code-multiplexed pilot* table came.
- "main" is main at ac25ed2, which has the slip recovery. The measurement used the build
  of this branch with `DECDSSS_OLD_PREAMBLE_END`, which makes it the receiver of main.
- "new" is c996087.

Headers decoded of 32, and frame loss:

| Mode | Eb/N0 (in-band) | ae62abf | main | new |
|---|---|---|---|---|
| DSC32 ½ | 9 dB (−7.0) | 22, 37.5 % | 25, 32.0 % | 30, 17.2 % |
| | 12 dB (−4.0) | 27, 15.6 % | 29, 9.4 % | **32, 0** |
| | 15 dB (−1.0) | 28, 12.5 % | 30, 6.3 % | **32, 0** |
| | 18 dB (+2.0) | 27, 15.6 % | 31, 3.1 % | **32, 0** |
| DSC64 ½ | 9 dB (−10.0) | 15, 92.2 % | 20, 83.6 % | 29, 77.3 % |
| | 12 dB (−7.0) | 12, 68.8 % | 20, 43.8 % | 29, 19.5 % |
| | 15 dB (−4.0) | 17, 53.1 % | 24, 28.1 % | 29, 12.5 % |
| | 18 dB (−1.0) | 19, 40.6 % | 26, 21.9 % | 30, 9.4 % |

The same build without the tries a period either way has the new end alone. It gave
DSC32 30, 32, 30 and 32 headers and DSC64 24, 25, 27 and 29 headers. Thus the tries add
1 to 5 headers a point on DSC64. That build still lost five DSC64 headers at 15 dB
(`sim::tests::debug_header_loss`):

- two locked a period out (one early from the fallback, one late);
- two locked at the correct period and failed the LDPC;
- one was not traced.

**AWGN and 2.4 kHz kept** (`decdsss sweep`, main against new as above):

- DSC64 ½ on `2k4`, AWGN, depth 4, 24 transmissions: no frame lost at 3.5, 4.0 or
  4.5 dB with either build.
- DSC64 ½ on `500`, AWGN, depth 2, 24 transmissions, 3.5 to 5 dB (−15.5 to −14 dB
  in-band):
  - headers: 9, 9, 16 and 19 with main, 10, 10, 17 and 22 new;
  - frame loss: 87.5, 75.0, 44.8 and 35.4 % with main, 90.6, 70.8, 40.6 and 27.1 % new.

  On both builds, acquisition and the header limit the weakest mode on `500` at its AWGN
  threshold. This change is not the limit.
- DSC16 ½ on `2k4`, moderate fading, depth 4, 32 transmissions, 6, 9 and 12 dB: both
  builds gave the same result, every header and 4.69, 1.56 and 0 % frame loss.

**Verdict.** The 500 Hz header problem was the end of the preamble, and the fix is in
the receiver. The results are:

- From −4 dB in-band, the headers of DSC32 now decode in every moderate-fading
  transmission, and DSC32 loses no frame.
- The headers of DSC64 decode in 29 or 30 of 32 at −7 to −1 dB, against 20 to 26 on main.
- There, the header costs 2 or 3 transmissions in 32. After the header is in, the
  payload costs 1 to 3 more (in frames, four a transmission). The two costs are about
  equal, which was the aim.
- CSK256 stays. On `500`, the measurement shows that it is no worse than 64 or 128 on
  fading. It is the only one of the three that decodes at −13 dB on AWGN.
- No AWGN threshold was lost.
- The air interface does not change, and thus all builds stay compatible. An older
  receiver keeps the old end test and loses more headers on fading.

The evidence has these limits:

- the moderate channel only (not poor or flutter, and not 3 kHz);
- 16 to 32 trials a point;
- at −10 dB on `500`, the payload is the limit that stays, not the header.

### The decision-directed equaliser (2026-12-06)

The cause was two off-air I/Q recordings of one AM broadcast transmission on 5850 kHz
(RNEI/RRR, `3k`, DS2 3/4 depth 4, 112 frames of which 56 rebuild the file), made at the
same time on two KiwiSDRs. v0.0.11 decoded the file from neither recording.

*Measured* on those recordings, against the transmitted signal (made again from the
decoded file, which is exact because the transmitter is deterministic):

- The delay profile is a group of paths about 3.6 chips wide that changes all the time.
  The timing has no slips.
- A least-squares fit of a fixed channel (55 taps at 12 kHz) to windows of the upper
  sideband leaves a residual 20.9 dB below the signal for 20 ms windows, 18.4 dB for
  50 ms and 16.7 dB for 100 ms (medians, the first recording). Thus the channel is
  steady for a tenth of a second, and a receiver that knows it can equalise it.
- The pilot-only receiver gave a block SNR near 0 dB on the same signal.

Frames decoded of 112, one branch at a time (`DECDSSS_NO_DDEQ` against the default):

| Recording, branch | Before | With the equaliser |
|---|---|---|
| first, upper sideband | 9 | 112 |
| first, lower sideband | 2 | 112 |
| first, synchronous AM | 4 | 112 |
| second, upper sideband | 52 | 112 |
| second, lower sideband | 27 | 112 |
| second, synchronous AM | 38 | 112 |

On the blocks where it ran, the equaliser's error power was 10 to 17 dB below the
symbol (block medians). Without the turn correction it decoded 96 to 112 frames a
branch: the blocks that stayed lost had an error 6 dB below the symbol, which is clean
data with all pilots wrong.

The sideband merge alone (before the equaliser) completed the file from the second
recording (the best block of each of its four branches adds to 78 frames) and not from
the first (13 frames).

*Measured* on the simulator (`decdsss sweep --profile 3k`, 24 transmissions a point,
192 frames, frame loss without and with the equaliser):

| Mode, channel | Eb/N0 | Without | With |
|---|---|---|---|
| DS2 3/4, poor | 20 dB | 5.21 % | 0.00 % |
| DS2 3/4, poor | 26 dB | 4.69 % | 0.00 % |
| DS1 1/2, moderate | 14 dB | 6.25 % | 2.08 % |
| DS1 1/2, moderate | 20 dB | 6.25 % | 0.00 % |
| DS1 1/2, moderate | 26 dB | 6.25 % | 0.00 % |
| DS4 3/4, moderate | 12 dB | 10.42 % | 0.00 % |
| DS4 3/4, moderate | 18 dB | 7.81 % | 0.00 % |
| DS2 3/4, AWGN | 4 dB | 0.52 % | 0.00 % |

DS2 3/4 on moderate fading (14, 20 and 26 dB) and on AWGN at 6 and 8 dB lost no frames
without it and none with it. The equaliser runs only after a failure and a frame has a
CRC-32, so it cannot lose a frame that the receiver decoded before.

The off-air corpus of 2026-10-19 (27 recordings, `reference/`): no recording decodes
fewer frames, four decode more, and 13 files are complete (11 before).

Speed: the two 77 s recordings decode in 23 s each, four branches included (release
build, 16-thread desktop).

Limits, not measured: a linear equaliser of 25 taps cannot remove a null in the band
(two equal paths); a decision-feedback form was not tried. The equaliser is for DS-PSK
only, not `dsc` or CSK. The I/Q branches are decoded separately; a joint equaliser on
the two sidebands was not built (the channel fit above gives it 6 to 7 dB more than one
sideband).

### The SNR reading (2026-12-06)

The card's symbol SNR and margin read too low for the DS-PSK modes. There were two
causes.

- The strip took the error of a displayed symbol against the nearest QPSK point. The
  displayed symbol is rotated by one pilot's gain. The noise of that gain went into
  the error.
- On a channel with echoes, the echoes of the other symbols count as noise after the
  rake. The channel itself is much better than that at a low spreading factor.

The receiver now measures as follows.

- The strip takes the noise from the second difference of the pilot gains. The signal
  is the power of each finger's gain less its noise, added over the fingers. No
  decision goes into it. The noise is a running mean over 2 s.
- A block that decodes gives the chips that were sent. A least-squares fit of a short
  channel to the samples leaves the noise (`rx/chansnr.rs`). The result is the Es/N0
  of the channel, all paths counted. The block's SNR is this value.
- The strip adds the difference between the channel's value and the rake's value of
  the last decoded block. The difference is never below zero.

Measured with `measure_snr_reading` (`sim.rs`, one transmission of 3 blocks for each
point, 2k4 profile). The values are the reading minus the true Es/N0, in dB, at an
Eb/N0 of 5 dB to 26 dB.

| Mode | Channel | Strip before | Strip now | Block before | Block now |
|---|---|---|---|---|---|
| DS1 1/2 | AWGN | −5.8 to −3.9 | +0.3 | +0.1 to +0.2 | −0.1 to 0.0 |
| DS2 3/4 | AWGN | −4.5 to −3.6 | 0.0 | −0.1 to 0.0 | 0.0 |
| DS16 1/2 | AWGN | −4.7 to −3.3 | +0.3 to +0.4 | +0.1 to +0.3 | 0.0 |
| DS64 1/2 | AWGN | −3.5 to −3.3 | +0.4 to +0.6 | −0.2 | 0.0 |
| dsc16 1/2 | AWGN | not measured | 0.0 to +0.1 | −0.1 to 0.0 | 0.0 to +0.1 |
| DS2 3/4 | moderate, 8 dB to 26 dB | not measured | −3.0 to −1.3 | −24.5 to −8.6 | −0.7 to +0.1 |
| DS16 1/2 | moderate, 8 dB to 26 dB | not measured | −1.1 to +0.4 | −12.7 to −2.8 | +0.4 to +0.6 |

Off the air (the two I/Q recordings of "The decision-directed equaliser", upper
sideband, 28 blocks each): the block's SNR was −7 dB to +4 dB. It is now 21 dB to
23 dB on one recording and 19 dB to 22 dB on the other. A separate fit in Python gave
20.9 dB for a 20 ms window.

Limits:

- The fit uses a window of 20 ms. A channel that moves in that time leaves a part of
  the signal in the noise. Thus on a fast channel the value is a lower limit.
- A block that does not decode has no channel value. Its SNR is the value after the
  rake.
- The strip of the first block has no difference to add. On a channel with echoes it
  reads low until the first block decodes.
- The CSK modes are not changed.

### Not yet measured

These items are not yet measured:

- the 4 kHz RNEI profile on fading, and from a real broadcast;

- the 3 kHz profile for `dsc`, and `dsc` at rates ⅔ and ¾;
- the reacquisition on fading channels (only silence, slips and carrier steps on AWGN
  were measured);
- the new end of the preamble on poor and flutter fading and on the 3 kHz profile (only
  AWGN and the moderate channel were measured, *The 500 Hz header on fading*);
- the 3 kHz and 500 Hz profiles on fading (DS2, DS1, CSK16, CSK8 and bi-orthogonal CSK
  included);
- bi-orthogonal CSK at rates ⅔ and ¾;
- flutter fading beyond the points above;
- the voice modes on fading beyond the Codec2 1200 and 1600 points under *Faster voice*;
- the effect of in-band interference;
- two stations at the same time beyond the functional test in `rx::tests` (equal levels,
  different codes, 12 s apart);
- all operation on a real transmitter or a real Linux machine (CAT and PTT keying, the
  dial and mode reads of the rig strip, the waterfall ID, PipeWire and ALSA streams).
