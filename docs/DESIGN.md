<!-- made by CasualArclamp -->
# DecDSSS — design

A narrowband spread-spectrum modem for amateur radio: direct-sequence and
code-shift-keyed spreading inside an SSB voice channel (500 Hz, 2.4 kHz or
3 kHz), carrying digital voice, pictures and files, with a receiver that shows
everything it is doing — acquisition surface, chip-phase correlation, rake
fingers, code tracking, constellations — in the style of DecSAT's DVB-CID card.

This file holds the agreed scope, the air interface, the crate layout and the
milestones. Update it when a decision changes.

## Decisions (Rory, 2026-10-19)

| Question | Answer |
|---|---|
| Payloads | Digital voice (Codec2), SSTV-style pictures, files. (Text was left out at first; a text mode for chat and a header-only CQ packet were added on Rory's request later the same day.) |
| Spreading | Both families as modes: DS-PSK with a spreading-factor ladder, and M-ary code-shift keying (CSK). |
| Channels | HF SSB skywave; sound card / virtual cable first. |
| Bandwidths | 2.4 kHz (300–2700 Hz) and 3 kHz (300–3300 Hz), plus a 500 Hz weak-signal profile. |
| Station ID | Callsign in the header only (no CW ID). An optional *waterfall ID* (the callsign and mode written on the spectrum ahead of the signal, for anyone watching a waterfall; nothing decodes it) was added when Rory asked for it on 2026-10-20: *Radio I/O*. |
| Code use | CDMA: a common *call code* for preambles and headers, then data on a code derived from the station's callsign; the receiver despreads every station it finds at once. |
| Radio I/O | Sound card with VOX/manual PTT; CAT keying for IC-7300 / FT-710 (from voicemodem), any Hamlib rig through `rigctld`, and DTR/RTS keying; WAV and IQ files in and out. |
| Receiver panels | DVB-CID's set, plus acquisition heatmap, rake/multipath profile, waterfall + PSD against the noise floor, chip scope. |
| Link | Both: one-way broadcast with FEC, and an ARQ connected mode for files. |
| FEC | LDPC with a time interleaver. |
| First | The modem and its panels, proven on file transfer through WAV and VB-Audio cables; then pictures; then voice. |
| GitHub | `CasualArclamp/DecDSSS`, private for now. |
| Stack | Rust workspace like DecSAT: egui GUI + CLI, portable exes, CI on Actions, GPL-3.0-or-later. |

**Licence conditions are Rory's call.** Some administrations restrict spread
spectrum below VHF (US Part 97 allows SS emissions only on 222 MHz and up,
§97.305(c)). DecDSSS never keys a transmitter on its own.

## Air interface

### Profiles

Chips are root-raised-cosine shaped with roll-off α = 0.25, so a profile
occupies exactly `chip rate × 1.25`. The chip rates divide 48 kHz, so a
transmitter at 48 kHz runs an integer number of samples per chip.

| Profile | Chip rate | Centre | Occupies | Samples/chip @ 48 kHz | Chip length |
|---|---|---|---|---|---|
| `500` | 400 chip/s | 1500 Hz | 1250–1750 Hz | 120 | 2.5 ms |
| `2k4` | 1920 chip/s | 1500 Hz | 300–2700 Hz | 25 | 0.52 ms |
| `3k` | 2400 chip/s | 1800 Hz | 300–3300 Hz | 20 | 0.42 ms |

**500 Hz slots (FDMA).** The 500 Hz profile can sit in any of three slots, 500 Hz
apart: −500 Hz (audio centre 1000 Hz, band 750–1250), the middle (1500 Hz, 1250–1750)
and +500 Hz (2000 Hz, 1750–2250). The occupied width is 500 Hz, so neighbouring
slots touch with no guard band, and all three fit in a 2.4 kHz filter, so up to three
500 Hz stations can share one SSB channel, as narrow HF modems do. The slot is not
signalled: a transmitter just sends from its slot (`tx --profile 500 --slot +500`, the
Slot selector in the Transmit panel) and a receiver runs one 500 Hz receiver per
slot, each with its front end mixed down from that slot's centre (`rx::Receiver::at`,
`MultiReceiver::with_bands`; `core::Band` is a profile and a slot). Events say which
band heard them. *Measured* (`rx::tests::fdma_neighbour_curve`, ignored; a weak DS4
1/2 station in the middle slot at 8 dB in-band SNR, a DS4 1/2 neighbour in the slot
above or below, louder by the amount given, 16 frames a point, no fading): every
frame delivered with a neighbour up to 40 dB louder at any carrier offset tried (0 and
±25 Hz, the weak station also DS16 1/2); at 50 dB delivered with the neighbour on
frequency or moved away from the weak station, lost with it 25 Hz toward it; at 60 dB
lost, except a neighbour below and 25 Hz further down (delivered, lost at 70 dB). So
the isolation between slots is about 40 to 60 dB in this simulation (the shaping
filter at the transmitter and the matched filter at the receiver, not separated); a
real radio's filter skirts and a neighbour's splatter are not modelled. A station
far above the noise (over a cable, 58 dB symbol SNR) is also found, faintly, by the
other slots' preamble searches, which correlate at one sample a chip, so a signal
500 Hz away folds onto 100 Hz (500 mod the 400 chip/s) after the matched filter has
taken some off it (seen: the middle slot decoding the +500 Hz station at "carrier
+100.00 Hz", symbol SNR 1 dB against 57 dB in its own slot). The same header decoded
in two slots is one transmission, reported by the slot where it is stronger by 6 dB or
more (the first to hear it otherwise), and the other copy's events and channel are
dropped (`MultiReceiver`; `rx::tests::a_strong_station_is_reported_by_its_own_slot_only`).
Three stations at once, one per slot, are all received
(`rx::tests::three_500_hz_stations_share_the_passband`).

*Why a receiver per slot, not one wide receiver.* One front end could cover all
three slots (their 1500 Hz fits the 1600 Hz complex rate of a 500 Hz receiver), but
it would not be cheaper or simpler. *Measured* (release build, 47.9 s of audio through
`decdsss rx`): one 500 Hz receiver 0.65 s, the three slots 1.48 s (including decoding
one transmission), all five bands 2.82 s, so about 1.4 % of a core for the first and
3 % for the three. A wide search would cover ±600 Hz where three narrow ones cover
3 × ±100 Hz, so it would do more work, not less. The search correlates at one
sample a chip, where 100 Hz and 500 Hz are the same frequency (the alias above), so
a wide search would have to work at four samples a chip or in two stages. And each
signal found still needs its own mixer and matched filter, which is what a slot's
receiver already is. What a wide receiver would give is free tuning: a station
anywhere in the passband, not only within ±100 Hz of a slot centre (today a station
at +250 Hz is in no slot's search). That would be a channelizer (one wide search, then
a mixer and filter per candidate) and is the thing to build if the 500 Hz channels
should not sit on a fixed grid.

On `2k4` and `3k`, a chip is short against HF delay spreads (0.5–3 ms), so
multipath resolves into separate paths a rake receiver can combine. On `500`,
it mostly does not (flat fading).

### Chips and codes

The transmitted chip stream is complex: every chip is the modulation symbol
times a QPSK scrambling chip `(±1 ± j)/√2` drawn from two Gold sequences, one
for I and one for Q. A Gold family of degree 15 gives 32 769 sequences.
Index 0 is the **call code**, shared by everyone. A station's **own code** is
picked by a hash of its callsign. The scrambler restarts at each frame
boundary, so a receiver that has the frame timing also has the code phase.

Over the scrambler, the two families modulate differently:

- **DS-PSK** — a QPSK data symbol held for SF chips, with SF in {1, 2, 4, 8, 16,
  32, 64}. Coherent detection with time-multiplexed pilots: one known symbol in
  every 8 (`PILOT_INTERVAL`). The rake estimates each path's gain from the pilots
  and combines them by maximal ratio. SF 2 and 1 (added 2026-10-20, see
  *DS2 and DS1* under Verification) have little or no processing gain left; they
  are modes for a clean, strong channel.
- **CSK** — M-ary orthogonal code keying, as on the IS-95 uplink: a symbol
  sends one of the L Walsh–Hadamard codes of length L, so it carries log₂L
  bits. L is in {8, 16, 32, 64, 128, 256}. Detection is noncoherent: one fast Walsh
  transform of the descrambled chips gives all L correlations, the symbol is
  the largest, bit LLRs come by max-log from the correlation powers, and the
  rake adds the powers across paths, each descrambled at its own delay. No
  pilots are needed, and the phase only has to hold for one symbol, which suits
  HF fading at the robust end.
- **Bi-orthogonal CSK** (`bcsk`, added 2026-10-20, see *Bi-orthogonal CSK* under
  Verification) — CSK with the code's sign as one more bit: log₂L + 1 bits a
  symbol at CSK's symbol rate. The code is found noncoherently as above; the sign is
  the change from the symbol before (differential BPSK), so there are still no pilots,
  and the phase has to hold from one symbol to the next. Sent in the version-2
  header (Over structure).
- **DS-PSK with a code-multiplexed pilot** (`dsc`, added 2026-10-20, see *A
  code-multiplexed pilot* under Verification) — every chip carries the pilot,
  Walsh code 0 (all ones) at β = 1/8 of the power, and the QPSK data symbol spread
  by Walsh code 1 (alternating signs) at the rest, both under the scrambler:
  chip = scr · (√(1−β)·d·W₁ + √β). The two codes are orthogonal over a symbol, so
  on one path the pilot adds nothing to the data's correlator. The overhead is
  DS-PSK's, 10·log₁₀(8/7) = 0.58 dB (derived), taken as power rather than as one
  symbol in eight, so every symbol carries data: 8/7 of DS-PSK's rate at the same
  SF. SF 8 to 64 (`CDM_SPREADS`): the data needs a Walsh code of SF chips other
  than the pilot's, and the deep end is where DS-PSK's pilots are sparse in time
  (DS64 on `500` has 0.78 a second, so a channel changing faster than ±0.39 Hz
  aliases, derived; the moderate Watterson channel's spread is 0.5 Hz). Code 1 has
  the most sign changes of any, so a carrier error, which puts a slow ramp on the
  pilot across a symbol, leaks least of it into the data. A chip is no longer of
  constant amplitude (|a·d ± b|² = 1 ± 2ab·Re d, 0.53 to 1.47, derived); measured
  on the transmitted audio of a block (`tx::tests::papr_of_the_payload`), the peak
  rises about 0.5 dB (8.4–8.5 dB over the RMS against DS-PSK's 7.8–8.0) and the
  99.9th percentile not at all (6.6–6.75 dB for both). Sent in the version-2 header
  as family 3, the last free code (Over structure).

Walsh codes are exactly orthogonal, binary, and cost only adds to detect. Two
other choices were rejected:
- Cyclic shifts of one base sequence (JTIDS-style CCSK) were tried first. An
  m-sequence extended to 2^k chips measured a peak periodic sidelobe of 8/32
  (−12 dB) at L = 32.
- Zadoff–Chu has perfect cyclic autocorrelation, but its delay–Doppler ridge
  turns a frequency error into a wrong symbol.

The scrambler on top keeps the spectrum white whatever code is sent.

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
in-band SNR a mode needs is `Eb/N0 + 10·log₁₀(Rb / B)`, where B is the profile's
occupied width. The CLI prints that offset per mode. The Eb/N0 thresholds
themselves are measured in M1 on the channel simulator, not assumed.

Voice uses the fast end, and that is the price of spreading in 2.4 kHz:

- **Voice on `2k4`:** DS4 ⅔ gives 560 bit/s, enough for Codec2 450.
- **Voice on `3k`:** DS4 ¾ gives 787 bit/s, enough for Codec2 700C.
- **Faster codecs (2026-10-20):** Codec2 1200 on `2k4` rides DS1 ½ (1680 bit/s), 1600
  DS1 ⅔ (2240); on `3k`, 1200 rides DS2 ¾ (1575) and 1600 DS1 ½ (2100) (derived:
  `3k` is 1.25 times `2k4`'s rates). They need a clean, strong channel (DS2 and DS1,
  see *DS2 and DS1* under Verification).
- **`500`:** no voice.

Processing gain against narrowband interference is then about 6 dB. Pictures
and files can use the deep end, or the fast end: DS2 and DS1 double and quadruple
DS4's rates (derived: the symbol rate is the chip rate over SF, the pilots stay one
in eight), 1260 and 2520 info bit/s at rate ¾ on `2k4`, at the price of the
processing gain (3 dB and none) and of fading margin (Verification).

### Over structure

A transmission is one or more *segments*; a segment is:

1. **Preamble** — twelve periods of the profile's m-sequence A (511 chips on
   `2k4`/`3k`, 127 on `500`), then two periods of a second m-sequence B of the
   same length. Real BPSK chips, unscrambled, so every station's preamble is
   the same and any receiver finds it by FFT circular correlation. A body is
   found by A; the two B periods mark exactly where the header starts. (A
   sign-flip pattern was considered and dropped: it breaks the one-period
   windows the search relies on.) 4.3 s on `2k4`, 3.4 s on `3k`, 5.1 s on `500`.
2. **Header** — 128 bits (version, profile, mode, depth, payload type,
   callsign, session, first frame number, blocks in this segment, frames in the
   whole transmission, CRC-16) in a rate-¼ n = 512 LDPC codeword, interleaved,
   as CSK symbols on the call code, in one of three alphabets (`HEADER_ALPHABETS`:
   64, 128 or 256 codes of as many chips, 6 to 8 bits a symbol, the same
   codeword). The weak payload modes (DS32, DS64 and every CSK mode) keep CSK256,
   decodable wherever any payload mode is: 8.5 s on `2k4`, 6.8 s on `3k`, 41 s on
   `500`. The fast modes send a shorter one so decoding starts sooner: DS4 (and
   DS2 and DS1) use CSK64 (86 symbols, 2.9 s on `2k4`) and DS8 and DS16, at every rate, CSK128
   (74 symbols, 4.9 s), where the header still decodes below the payload's own
   threshold. (The mode field's 3-bit spread code keeps the original ladder's
   codes, DS 4 to 64 as 0 to 4, and gives SF 2 and 1 the two that were free, 5
   and 6: a build from before DS2 and DS1 skips a header that names them, and
   every build reads the older ones. The payload type is 3 bits, codes 0 to 7; the
   types from code 8 up, Codec2 1600 speech the first, go in a version-1 header whose
   type field is one bit wider and whose session is one bit narrower (5 bits, 0 to
   31). (The CSK alphabets likewise keep the original codes, 32 to 256 as 0 to 3,
   and 16 and 8 took 4 and 5; an older build skips a header that names them.) Every
   type that fits in 3 bits is still sent in the version-0 header, as
   before, and a build that predates version 1 skips a version-1 header, which is
   all it could do with a type it does not know. Bi-orthogonal CSK (below) does
   not fit the one family bit, so it goes in a version-2 header: the family field
   is 2 bits (0 DS-PSK, 1 CSK, 2 bi-orthogonal CSK, 3 `dsc`, which took the last
   code on 2026-10-20 with SF 8 to 64 as its codes 0 to 3, its header alphabet
   DS-PSK's at the same SF; a v0.0.8 or older build reads family 3 as no header), its alphabets 32 to
   256 are codes 0 to 3 of their own 3-bit ladder, the type field is 4 bits as in
   version 1, and the session is 4 bits (0 to 15) to pay for both. Every DS-PSK and
   CSK header is still version 0 or 1, bit for bit as before, and a v0.0.4 or older
   build skips a version-2 header as it skips any version it does not know. Its
   header is the long CSK256 one, as for every CSK mode.) (16 and 32 were measured too and never chosen, see Verification, so
   the receiver does not try them.) The receiver tries the alphabets shortest
   first, each as soon as its chips are in, so it starts as early as the
   transmitter allows. A longer header seen in a shorter alphabet despreads to
   clean decisions (a Walsh code of 2L chips is a code of L chips twice, the
   second time negated when its top bit is set), so only the LDPC and the CRC
   turn it away; the display tells it by phase instead. The start-up
   (preamble and header) of a DS4 transmission is 6.6 s instead of 12.3 s. (A rate-½
   n = 256 header was built first; it needed about 3.4 dB more signal, which made
   it the limit of the whole system.)
3. **Payload blocks** — `nblocks` blocks on the station's own code, each
   `depth` LDPC codewords interleaved together. DS-PSK blocks carry a known
   pilot every eighth symbol and a closing pilot, so each block decodes alone.
   A bi-orthogonal CSK block's first symbol is the sign reference (it carries
   no sign bit and is sent positive). Each frame is data bytes plus a CRC-32.
4. **Resync** — a long transmission is cut into segments, each a fresh preamble
   and header with its first frame number, so late joiners can start and a
   receiver that lost the signal can find its place. How often is the sender's
   choice (≈ 60 s keeps the overhead near 15 %).
5. **Postamble** — after the last block of the last segment, and of a live stream
   when the talker lets go, one second (four coherent quarter-seconds: 1920 chips on
   `2k4`, 2400 on `3k`, 400 on `500`) of the station's own scrambler run on from the
   last block, times the preamble's B sequence. Real chips at full power, no data.
   A receiver already following the station has its timing, carrier and rake
   fingers; it correlates the chips that come next with this known sequence at the
   delay profile's lags (−6 to +20 chips), sums the four segments' powers, and calls
   the transmission over when the profile's peak is 7 times its median (a live stream
   is asked after every block; a finished segment for the second after it, and only
   a yes is reported). A miss changes nothing: a live stream still closes on its end
   frame or after six empty blocks. The B sequence on top of the scrambler is what
   keeps data from answering: data is the scrambler times a symbol held for SF
   chips, which the bare scrambler would sum up coherently into a peak at the main
   path, while B changes every chip and data sums like noise against it. The
   station's own scrambler keeps one station's postamble from ending another's
   channel. It costs one second of air time per transmission (counted in the
   picture budget). The threshold is derived from the tail of a sum of four
   exponentials: P(X > 7 × 3.67) = 1.5·10⁻⁶ a lag, about 26 independent lags in the
   window, so about 4·10⁻⁵ a test. *Measured* (`rx::tests::eot_curve`, ignored; 2.4
   kHz, genie timing, 24 trials a point, in-band SNR): heard in 23 of 24 trials at
   −18 dB and all from −15 dB without fading (DS4 3/4 and DS8 1/2 alike; the
   weakest payload mode, DS64 1/2, needs −15.6 dB); on moderate fading 9 of 24 at
   −18, 19 of 24 at −15, 23 of 24 at −12 and all from −6 dB. Mistaken for one: 0 in
   576 tests on data (the place of the next block mid-stream) and 0 in 576 on noise
   after a transmission without one, the highest ratio seen 5.5.

Several stations may transmit at once: their preambles overlap only by
coincidence, their payloads sit on different codes, and the receiver opens one
decoding channel per detected header. Near–far is the limit: a station far
stronger than the processing gain masks a weak one.

### Receiver chain

One receiver per profile, all on the same audio. The front end mixes the audio
down by the profile's centre, resamples to four samples a chip (a polyphase
sinc, 70 dB down at the mixing image) and applies the root-raised-cosine matched
filter, normalised so a chip comes out at its own amplitude.

A fast sound card is first brought down for all the bands at once: a whole-factor
decimator (Kaiser sinc, passing the highest band edge plus the 100 Hz offset margin,
70 dB down from the new Nyquist frequency) leaves at least three times that edge, so
44.1 and 48 kHz go ÷4 to 11 025 and 12 000 Hz with every band on (`rx::shared_decimator`).
The resampler's length grows with its input rate, so this is what made 44.1 kHz cost
what 12 kHz does. The bands then run side by side on rayon's thread pool. Measured with
`cargo run --release -p decdsss-phy --example realtime` (five bands, 20 ms pushes, the
11:00:19Z ironstonerange websdr recording at 44.1 kHz, 16-thread desktop): 18× real
time before, 51× after; each change alone gave about 2× (decimator) and 1.5× (pool).
At threshold the decimated chain decodes the same frames as the plain 48 kHz one to
within 1 % (3 kHz profile, 3 dB Eb/N0, 960 frames, 40 ppm clock), and clock offsets
of ±100 and ±300 ppm change nothing at 4 dB.

1. **Search** (never stops, whatever else is open) — FFT circular correlation of
   the preamble's sequence A across frequency (half-bin steps, ±100 Hz, the
   half-bin ones from a second FFT of the window times e^{-jπn/N}), each window
   scaled by its own median, the last three to eight summed, a gamma-tail
   threshold from a false-alarm rate of 10⁻⁴ a window, and two more windows
   allowed to settle after the first crossing. Normalising each window matters:
   a fading signal changes the level between windows and, unnormalised,
   fattened the sum's tail to six false alarms a minute on payload alone.
2. **Candidates** — up to four preamble candidates in flight at once; a false
   alarm dies on its own and cannot block a real preamble. Each period of the
   preamble is correlated coherently with A and B at early, prompt and late
   timing; a loop follows the boundary, periods with no signal in them are
   ignored (the search window starts early), and the end of the preamble is the
   period that best fits the whole pattern, twelve A then two B, weighed by each
   period's correlation power over the noise (a generalized likelihood with each
   period's fading gain unknown), so a period lost in a fade counts for nothing
   rather than for a random answer. The B pair must show (2 nats of its own
   evidence, B over A), the fit must beat the period before and the two after;
   if no B pair ever stands out, the best-fitting period is taken anyway when the
   pattern fits by 20 nats or more. A line through the period boundaries gives the
   clock and the header start. (See *The 500 Hz header on fading* under
   Verification for why, and the per-period ratio test it replaced.)
3. **Header** — CSK symbols on the call code (alphabets above), the rake fingers from the
   preamble's delay profile, a log-Bessel noncoherent metric, de-interleave, LDPC.
   If no alphabet decodes where the preamble put the header, each is tried again a
   preamble period earlier, then a period later (`header::HEADER_SHIFTS`): a faded B
   pair leaves the preamble's end a period out more often than any other way.
   Once decoded, its chips are known exactly, and they are used to refine timing,
   clock and carrier (a quarter second at a time over a fine lag grid, following
   the timing from segment to segment) and to place the fingers from the profile
   of the header's tail, on the same reference as the end position.
4. **Payload** — one channel per decoded header, on that station's own code,
   several at once. Each block starts with a pre-pass: the delay profile from
   the first pilots (DS-PSK) or from the Walsh peaks of the first symbols
   (CSK), fingers placed on its peaks by deconvolution (CLEAN, with the
   raised-cosine pulse response), reference moved onto the strongest path.
   That wait (four seconds of pilots) is only taken when the fingers are stale: a
   block that follows one that decoded whole starts at once, with the fingers and
   reference its known-chip refinement left (below), and so does the first block,
   with the header's. Otherwise the instruments stand still for the first four
   seconds of every block and then catch up, which for a DS4 block of 4.4 s is most
   of it (`rx::tests::the_channel_keeps_up_with_the_signal_between_blocks`: the
   counter stood still 2.7 s, now under a second). Frame loss through the whole
   receiver, 32 to 48 transmissions a point, waiting against starting at once:
   DS4 2/3 depth 2 on moderate fading (14, 18, 22 dB) and on AWGN (2, 4, 6 dB),
   DS8 1/2 on moderate fading (6, 9, 12 dB): identical, to the frame. CSK64 1/2 on
   moderate fading at 6 dB 65.1 % to 60.9 % lost, at 9 dB 9.4 % to 8.3 %; DS16 3/4
   on good fading with 20 ppm at 9 dB 23.4 % to 21.1 %, the rest equal. The
   pre-pass was not doing work the refinement had not done.
   Then symbol by symbol as samples arrive: rake despreading; an early/late
   timing loop on the sum over all fingers; a carrier loop from pilot gains or
   successive CSK peaks, updated only when the phase steps agree and limited in
   step and excursion; and, every six seconds, a conservative searcher that moves
   the reference only to a path a third of a chip away and 1.8 dB stronger.
   At the end of the block: DS-PSK combines with smoothed, interpolated pilot
   gains (a triangle of the same length in time at every SF: [1 2 1]/4 at SF 4 and
   above, twice that length at SF 2 and 1; see *DS2 and DS1*) shrunk by power
   subtraction where a finger is not clearly above its estimation noise; CSK sums a log-Bessel metric over fingers; then
   de-interleave and LDPC. DS-PSK is combined twice: by a G-RAKE first (below),
   and by the rake for any codeword the G-RAKE's LLRs do not decode.

**G-RAKE** (`rx/grake.rs`; Bottomley, Ottosson and Wang, IEEE JSAC 2000, the
parametric form). The symbols are despread again on a half-chip grid reaching
three chips either side of each finger (at most 40 delays) and combined with
w = Q⁻¹p₀, where p₀ is the paths' composite response on the grid and Q the
neighbouring chips' share of it plus the matched filter's noise. Followed by
despreading this is the chip-level LMMSE equaliser. The paths come from the
smoothed pilot gains by deconvolving the pulse overlap between fingers, so the
weights follow a fade pilot by pilot as the rake's do; the noise is the main
finger's pilot-gain scatter less the model's own inter-chip share. The QPSK
LLRs are then exactly 2√2·L·Re(wᴴy). *Derived* (tests in `grake.rs`): with two
paths a whole chip apart the rake's chip SIR stops at
(|a₀|²+|a₁|²)²/(2|a₀|²|a₁|²), 3 dB for equal paths, at any SNR; the G-RAKE
reaches 10.7 dB there (equal paths leave a null in the band) and 27.9 dB with the
second path at half amplitude, at 30 dB. What it does on the simulator is under
Verification: nothing measurable at SF 4 and above, a good deal at SF 2 and 1
(*DS2 and DS1*). A block whose codewords all decode is re-modulated and
   the refinement above runs on it, so the clock and carrier are re-learned
   every block.

**Slips** (`rx/rewind.rs`, after BinModem's rewind). A sound card or a
network stream that drops or repeats a buffer moves the signal by that much: the
track is then chips off, which the early/late loop cannot pull and the block
pre-pass (−6 to +20 chips, on a few pilots) often cannot see. A watch on each
channel judges, every quarter second (at least 12 symbols), the signal the
fingers collect: the energy less the noise measured the same way where there is
no path (DS: eight chips past the last finger; CSK: the other codes' mean power
times H_L, the mean of the largest of L noise powers). A window 5 dB under the
settled level is a loss. Then a search on the samples kept: over the symbols
since the loss, the despread power at every lag within ±60 ms; a shift of the
fingers' whole pattern that collects twice what it collects where it is, and at
least 0.4 of the settled signal, is a slip if the energy moved in one clean step
(the old lag empty after it and the new lag empty before it, noise taken off; a
fade of one path onto another path fails this). The tracking state goes back
to the snapshot (taken every window) from before the step, the symbols are
despread again from there with the track moved from the step on, and the block's
known-chip refinement starts at the step. A fade is left alone: holding the loops
in it, as BinModem does, cost DS4 whole transmissions on moderate fading, because
the loops were held at the start before they had settled.

**Slips in the preamble and the header** (2026-10-20). Rory's listeners on other
computers lost sync in the preamble and the header, listening to a KiwiSDR's web page
played into VB-Cable: the browser bridges the Kiwi's clock and the sound card's with a
buffer that runs dry or overflows, and the audio after that point arrives a few
milliseconds early or late (seen in their videos: the preamble's A correlation gone
after eight or nine periods with the signal still strong, a second candidate picking
the same preamble up again, the header's Walsh peaks clean and then noise; the
payload's delay profile peaking 6, 13 and 20 chips from the fingers at 3k, close to
multiples of a 128-sample Web Audio block at 48 kHz, 6.4 chips, *derived*). The
preamble and header had nothing to follow it with, and a few slips in a row also beat
the payload's rewind. Now:

- *The simulator slips* (`decdsss_chan::slip`, `sweep --slip-every SECS`): at
  exponential gaps, 1 to 3 blocks of 128 samples are dropped or played as silence,
  with even odds.
- *Preamble* (`rx/preamble.rs`): when a strong preamble drops out (a period under −5
  dB of the strongest), the period and, failing that, the next one are searched over
  ±60 ms, a sample at a time, for A or B. A lag that holds half the strongest period's
  power, with the old lag empty (under a quarter of it) and the new lag empty in the
  period before (a path that was there all along, not a slip), moves the track. The
  period the slip fell in stays out of the clock line, the delay profile and the
  carrier steps; the line is fitted to the boundaries with the slips before each
  taken off, and the header starts after all of them.
- *Header* (`rx/header.rs`): the symbol loop keeps where it stood before each symbol
  and runs the payload's watch on it (windows of a quarter second, four symbols at
  least). On a loss, the symbols since are searched over ±60 ms on the fingers'
  pattern, and a clean step rewinds the loop to the symbol it slipped at, with the
  track moved, and takes the symbols again. The known-chip refinement after the
  header decodes starts at the last slip (it fits one line).
- *CSK's watch and search* take the decided code's power less H_L times the other
  codes' mean, symbol by symbol. At a wrong lag a small alphabet's largest code still
  holds about H_L/L of the chips' energy (a third at CSK8, *derived*), which a
  smoothed noise level let pass for signal: no CSK8 slip was ever seen before.
- *A search at the payload's start*: after the first window of the first block, and
  of a block after one that failed, the slip search runs whether or not the watch saw
  a loss (it has nothing to compare the first window with, and a slip at the end of
  the header leaves the whole payload at the wrong lag). It never starts the
  reacquisition (*Reacquisition*, below).
- *Two slips close together*: a slip found is taken with a snapshot at the symbol it
  is applied at. Without it a second slip rewound to a snapshot from before the
  first, undid it, and the two were found and undone in turn for the rest of the
  block; this alone took CSK64 ½ with a slip every 3 s from 31 % frames lost to 0.
  The in-block path searcher also starts its chunk again at a slip (a chunk across
  one shows the signal at the old lag too).
- *Noise is not a slip*: a shift is taken only if what it collects stands 8 robust
  standard deviations (1.4826 MAD over the lags searched) above their median.
  Near threshold the watch dips by chance, and the best of a thousand noise lags had
  been taken for the signal: DS64 ½ at 3 dB Eb/N0 decoded 8 headers of 24, against 22
  before the header search, until this went in.

Switches for measuring: `DECDSSS_NO_PREAMBLE_SLIP`, `DECDSSS_NO_HEADER_SLIP`,
`DECDSSS_NO_START_SLIP` (and `DECDSSS_NO_REWIND` as before). One thing tried and
taken out: requiring both B periods to carry a tenth of the strongest period's power
before the preamble may end (so that a preamble that slips away into noise does not
look like A then B). On moderate fading a B period is that far down often enough to
cost DS8 ½ seven headers in 32 at 12 dB; the searches make it unnecessary.

**`dsc` blocks** (`rx/payload.rs`, the DS-PSK path with `DsWork::cdm`). Every
symbol is despread once per finger, as for DS-PSK, and correlated twice: with
Walsh code 0 (the pilot; the plain sum) and with code 1 (the data). The pilot is
summed coherently over *chunks* of eight symbols, which hold a DS-PSK pilot
symbol's energy at the same SF and come as often (8·L·β = L chips' worth,
derived), and the chunks drive what DS-PSK's pilots drive: the carrier loop (the
product of successive chunks), the delay profile of the pre-pass and of the
in-block searcher, and the display. (Chunks of 64 chips were tried first: at SF 64
that is one symbol with an eighth of a DS64 pilot's energy, and the carrier loop
went wrong at low SNR, measured under *A code-multiplexed pilot*.) The early/late
loop and the watch take the two codes' power together. The decoder does not use
the chunks: each symbol's own pilot correlation is a raw channel estimate, and the
estimate the data is combined with is those smoothed by a triangle whose width is
chosen per block by leave-one-out cross-validation (`cdm_half_width`): each
symbol's raw estimate is predicted from the others', and the half-width (1 to 256
symbols) with the least squared error, summed over the fingers, is taken. The raw
estimate is the channel plus noise independent of its neighbours', so that error
is the noise (the same at every width) plus the prediction's own error, and the
least is the width that estimates the channel best, at whatever fading rate and
SNR (derived; a still channel at a low SNR takes a long triangle and a fast one at
a high SNR a short one, `cross_validation_picks_…`). DS-PSK's pilots cannot be
smoothed that way to any profit: a channel faster than their Nyquist rate has
aliased before any width is tried. Then power subtraction per finger as for
DS-PSK, maximal-ratio combining of the data code, and the LDPC decoder. No G-RAKE:
it gave DS-PSK nothing measurable at SF 4 and above, and `dsc` is SF 8 to 64.

**Reacquisition** (`rx/reacq.rs`, all four families). The slip search above looks
for the fingers' pattern moved, in one clean step, over the last four seconds and
±60 ms. A fade defeats it when it lasts longer, and so does anything that moves
the carrier while the signal is gone (a rig's drift, the carrier loop walking on
noise) or that moves the timing in a way the step test cannot see. So while the
watch says lost and the slip search has found nothing, a second search looks for
the station on what is known of its signal, a watch window at a time: DS-PSK's
pilot symbols, each coherently; `dsc`'s pilot code coherently over a quarter of a
second; for CSK and bi-orthogonal CSK, whose data is unknown, the largest Walsh
correlation of each symbol. Each is taken at every lag of the fingers' pattern
moved by up to ±60 ms in half chips, and at carrier offsets a bin of
1/(2·coherent length) apart within ±4 Hz (where a unit is long enough for a bin to
be narrower than that: `dsc`'s 2 Hz bins, one bin for most others). Each window's
cells are scaled by their own median, as the preamble search's are, and the last
two seconds or so of windows (at most eight) are summed. With known chips a cell
in noise is a sum of exponential powers, so the threshold is the gamma tail at a
false-alarm rate of 10⁻⁴ a test over all the cells (Wilson–Hilferty); but two
fingers within a chip or so of each other see nearly the same noise, and a sum of
correlated exponentials has a heavier tail than the gamma of that many terms, so
the shape is measured from each window's cells (for a gamma of shape k,
Var(ln X) = ψ₁(k), the trigamma function, whatever the scale; the logarithm keeps
the few cells with signal from pulling it, derived). Without that, `dsc` found
stations that were not there in the middle of a fade, four times in one 20 s fade,
at scores 1.00 to 1.23 times the threshold. The Walsh maxima are not exponential,
and their threshold is a robust z-score (median and MAD over the cells) with a
margin of 1 over the normal quantile. A cell over the threshold that is not where
the loops are, and holds at least twice what their place holds (the slip search's
ratio, noise off both: a path that takes over from another in a fade otherwise
looks like the pattern moved onto it), is where the station is: the tracking state
goes back to before the loss and the symbols are despread again with the track,
and now also the carrier, moved from the window where the station came back (the
same rewind as for a slip). Found where the loops are, the station was only
weaker, and the watch starts again from the level there is. While the search can
still look, the watch stays lost for up to a minute rather than four seconds. A
slip found in a fade, by either search, starts where the signal returns, not where
the split between the two lags falls (in a fade both hold noise and it can fall
anywhere): the block's known-chip refinement starts at the slip, and started in
the silence it fitted the clock to the noise (the next blocks then began chips
off). `DECDSSS_NO_REACQ` switches the search off, and with it the longer watch.
Its cost is small: 334 s of moderate-fading audio through `decdsss rx` on the
2.4 kHz band took 11.4 s for DSC16, 4.7 s for DS8 and 10.0 s for CSK64 with it and
10.1, 6.3 and 13.0 s without (measured; DS8 without it also lost 4 of 60 frames,
which cost rewinds of their own). The GUI shows *searching* on the station's card
while it runs and counts the times it moved the track.

**The block-end refinement and the carrier.** The known-chip refinement measures
the carrier error over quarter-second segments, from the carrier the block began
with, so an error near a multiple of 4 Hz is a whole turn a segment and looks like
none, and the fit, which then finds the chips poorly, set the carrier back to the
block's start, undoing what the carrier loop had learnt within it. Seen after a
fade in which the carrier moved 3 Hz: DS8 sat 4 Hz off block after block, and the
timing fitted on it walked chips a block. Where the loop ended the block more than
0.5 Hz from where it began, the refinement is now tried from there too and the fit
that finds the chips better (the larger sum of segment correlation powers) is
kept. With it, the same transmissions held the carrier to 0.03 Hz with no slips.

Why not one early/late loop on one finger: with two paths a chip or so apart the
late arm picks up the next path's correlation tail, and the loop settles
between the paths or walks off them. This was found, not guessed: a stretch of
blocks lost at high SNR on a two-path channel traced to it.

### FEC

DecDSSS's own quasi-cyclic LDPC codes: IRA (a block zig-zag accumulator as the
parity part), so encoding is a running XOR. The payload codes are n = 1152
(Z = 48, 24 block columns) at rates ½, ⅔ and ¾ (k = 576 / 768 / 864); the header
code is rate ¼, n = 512, k = 128 (Z = 32). The payload info part is designed here:
six columns of weight 5 and the rest weight 3 (the best of six weight patterns
tried; the header's four columns all have weight 8, best of 3–12), rows
filled evenly, and circulant shifts drawn from a seeded PCG32 so the lifted
graph has no 4-cycle (tested by brute force). The design seed is the best of 40
on simulated frame errors. The designs are regenerated from the seeds at start-
up and pinned by a fingerprint test, so a change that would make old
transmissions undecodable fails CI.

The decoder is layered normalised min-sum on float LLRs, stopping as soon as
the syndrome is zero. The normalisation α was tuned per code on frame errors
at threshold and 1.2 dB above it: α = 0.9 for the payload codes, 0.85 for the
header (0.8, the first guess, left some frames stuck on a single wrong degree-1
parity bit and plain min-sum lost 2 dB on the header).

Measured on BPSK/AWGN, 400 frames a point, true-LLR input, noise the seed
selection never saw (`cargo test -p decdsss-fec --release -- --ignored
--nocapture sweep`):

| Code | Eb/N0 for FER 10⁻² | Normal-approximation limit | Gap |
|---|---|---|---|
| payload ½ (n = 1152) | ≈ 1.85 dB | 0.85 dB | ≈ 1.0 dB |
| payload ⅔ | ≈ 2.5 dB | 1.65 dB | ≈ 0.85 dB |
| payload ¾ | ≈ 2.9 dB | 2.19 dB | ≈ 0.7 dB |
| header ¼ (n = 512) | ≈ 2.3 dB | 0.52 dB | ≈ 1.8 dB |

The limit is the normal approximation to the finite-length capacity of the
BI-AWGN channel (Polyanskiy–Poor–Verdú: R ≈ C − √(V/n)·Q⁻¹(ε) + log₂n / 2n),
computed by numerical integration for this code size, rate and FER. It is an
approximation, not a bound that a real code cannot beat. The header has the
most room left.

The time interleaver is a golden-ratio stride permutation over a block of
codewords: a run of B consecutive faded bits comes from B coding positions about
N/B apart and from every codeword in equal share (tested). Frame CRCs are
CRC-16 (headers) and CRC-32 (payload frames).

## Payloads and link layer

- **CQ packet** (done): a CQ is only a header. The header already carries the
  callsign (rate-¼ LDPC, CRC-16, CSK on the call code), so a CQ is a preamble and a
  header with `nblocks` 0 and `PayloadType::Cq`: no frames, no container, nothing
  after the header that has to decode too (`link::cq`; the receiver already treated a
  header announcing no blocks as complete). It always uses the long CSK256 header (the
  mode field is fixed at DS64 1/2, which is what picks it) whatever mode is set, and
  is sent in 2 copies by default (`--copies`, up to 8), each decodable alone, so a
  fade or a burst that takes one leaves the other; `frame0` is the copy number and
  `total_frames` the copies. Two copies on 2.4 kHz are 25.5 s of signal (the CLI's count; two
  preambles and headers and the 1 s postamble; `cq::tests` checks the estimate against
  the real chips). The receiver reports it on the header event (`CQ from CALL` in the
  CLI and the GUI's Messages panel, once however many copies arrive). The GUI's CQ
  button (in the chat box under the transmit controls, with Send) sets this up; `tx --cq`
  is the CLI. In the Messages panel a CQ row has a green tint and a CQ tag; a message
  naming the operator's own callsign has an orange tint and the call in an orange chip;
  any callsign (the sender's, or one in the text) is a link that starts a reply in the
  chat box (`app.rs::message_text`). *Measured* (`tests/cq.rs::cq_curve`,
  ignored; 2.4 kHz, 24 trials a point, carrier offset and clock error, in-band SNR,
  number of trials in which the call was heard): on AWGN one copy was heard in 24 of
  24 down to −14 dB and in 24 of 24 for two copies down to −16 dB; on moderate fading
  one copy 21 of 24 at −12 dB, two copies 24 of 24 at −12, 19 at −14 and 5 at −16.
  The text column counts only the header of a text CQ (DS8 1/2) being decoded, which
  flatters it: its data frame has to decode as well. Even so it lost
  the header on AWGN at −16 dB (1 of 24) and on fading at −12 dB (13 of 24, against
  24 for the packet). Not done: soft-combining the copies' headers (each is decoded
  alone today, so two copies help by chance, not by adding up), and a CQ carrying
  anything beyond the callsign (grid, a reply request).
- **Text** (done): a CQ call or a few lines of chat, up to 1000 bytes of UTF-8, as
  a payload of its own (`PayloadType::Text`, `link::text`). It rides the file
  machinery (the container with no file name, erasure-coded frames, `--parity` and
  `--repeat`), so it has the same protection, and the receiver shows it as a message
  (the GUI's Messages panel, `TEXT from …` in the CLI, and a line in `messages.log`
  in the output folder) instead of saving a file. It always goes out at depth 1: a
  message is a frame or two, and a deeper block would pad it with empty frames and
  take that many times the air time. A CQ used to be sent as text ("CQ CQ CQ de CALL CALL CALL pse K");
  that is still `tx --text`, but the CQ button and `tx --cq` now send the CQ packet above. The
  start-up (preamble and header, 6.6 s or more) is most of the air time of a short
  message, so a robust mode costs little extra: a text CQ at DS8 1/2 on 2.4 kHz is 17 s of
  audio including the postamble. Any bandwidth and any 500 Hz slot (checked end to
  end through the simulator on 2.4 kHz and in the +500 Hz slot, `tests/text.rs`, and
  through the cables in the GUI).
- **Files** (done): one-way, erasure-coded. The file goes into a small container
  (name, length, CRC-32), is cut into `K` data shards, and the sender adds coded
  shards (Cauchy Reed–Solomon over GF(2^16), ported from COFDMtv, itself from
  aicodix): any `K` distinct frames rebuild the file, however they are lost. Each
  frame's data is `[ident u16][K u16][shard]`, so a receiver learns `K` from any
  frame it hears and needs no frame numbers. A pass sends the `K` data frames
  then some coded ones (`--parity`, 25 % by default); each further pass
  (`--repeat`) sends *new* coded frames, so every frame of the next pass helps
  whatever the first lost, where the old plain repeat only helped for the frames
  that happened to be the lost ones. Decoding cost follows the number of data
  frames missing, not `K`. A 2400-byte file through slow fading that lost 3–5
  frames of 38 a pass now arrives in one pass with 10 coded frames (4 of 5
  seeds; the fifth lost 13 of 48, more than the code covers).
- **Compression** (done): before a file is cut into shards, the sender tries
  LZMA2 (`lzma-rust2`) and PPMd variant I (`ppmd-rust`, orders 3, 4, 6, 8 and 16,
  a model of 64 times the file size, up to 64 MiB) in parallel threads, and keeps
  the smallest (`link::compress`). Each result is expanded again and compared
  before it is used. It then goes in a second container form, `"DC"`, which adds
  the method (3 bytes) and the original length; the CRC-32 is over the original
  data. A file that does not get smaller (a JPEG, a ZIP) stays in the plain `"DS"`
  form, and pictures always do, so their front still draws while they arrive.
  A message goes compressed only when that takes fewer data frames, because a
  plain message reads out frame by frame and a compressed one only when whole.
  Files over 2 MiB are not tried. Receivers before v0.0.11 know only `"DS"`.
  *Measured* (`compress::tests::measure_sizes`, bytes out for LZMA2 / best PPMd):
  DESIGN.md, first 600 bytes 451 / 375, first 6000 bytes 2977 / 2596, all
  144636 bytes 49897 / 41671; `tx.rs` (82304) 19398 / 16342; the 1 MB PNG
  screenshot 829099 / 757670. Through the modem: a 6000-byte Markdown file went
  out as 2965 bytes, 30 data frames instead of 59 at DS4 3/4 (104-byte frames,
  CLI summary), and came back byte for byte.
- **Pictures** (M3, done): a progressive JPEG, pure Rust (`jpeg-encoder` to write
  it, `zune-jpeg` through `image` to read it; no C code, unlike COFDMtv's
  mozjpeg/libwebp route). The picture is scaled (Lanczos) to the largest size of a
  ladder (√2 steps in pixel count, 256 pixels to 1 M) whose JPEG fits the byte
  budget at a quality of at least `--min-quality` (default 30), found by
  bisection; the budget is what `--air` seconds of one pass carry
  (`max_stream_bytes`, exact: it is the same arithmetic as the sender's plan,
  tested against the real chip count). It is sent as an ordinary erasure-coded
  file with the header's payload type set to Picture. The data frames go first
  and in order, so the front of the file is readable while the rest is on the
  way, and the receiver draws it after every block (`Assembler::front` gives the
  bytes held from the start without a gap; `decode_partial` decodes them with the
  end-of-image marker put on the cut, or up to the last complete scan if the cut
  one will not decode). A JPEG with 6 scans per component (the DC of each
  component, then 5 equal bands of AC coefficients; the encoder's script, not
  tunable) shows the whole picture, blurred, from about a fifth of the file, and
  sharpens from there. Measured on one 192×144 photograph at quality 40
  (4198 bytes): PSNR against the original 18.4 dB with 20 % of the file, 19.7 at
  30 %, 21.3 at 40 %, 22.8 at 50 %, 25.1 at 60 %, 26.9 at 75 %, 28.6 whole; four
  scans per component would be 6 % smaller and 1.4 dB worse at half the file.
  Not done: a custom scan script (successive approximation of the DC and
  low AC first would sharpen the first scans further), and sending only the
  scans that fit with the rest on a later pass.
  Examples (a 797×1200 photograph, 120 s a pass, 25 % coded frames): DS4 ¾ on
  2.4 kHz gives 147×222 at quality 48 in 5319 bytes, DS8 ½ gives 62×93 at 47 in
  1576 bytes.
- **Voice** (M4, link layer and CLI done): Codec2 450 on `2k4`, 700C on `3k`, in
  the mode `Mode::voice` names (DS4 ⅔ and DS4 ¾), as store-and-forward "overs": a
  recording is compressed, sent, and the receiver rebuilds the speech. Codec2 1200
  and 1600 are offered too, on the fast modes (*Faster codecs* below).
  - *Codec.* The pure-Rust `codec2` crate (0.3.1) has no 700C or 450 and upstream
    removed 450 in July 2023, so `decdsss-codec2` vendors the C core of the last
    commit that had it (9f5e2de), compiled with `cc` (no CMake, MSVC and gcc),
    with variable-length arrays turned into a portable macro (MSVC has none) and
    the codebooks pre-generated (README in the crate, `vendor_codec2.py` to
    redo it). LGPL-2.1, linked into a GPL-3.0-or-later program; relinking is
    possible since it builds from source. Modes 3200–1200 are there too.
  - *Framing.* The payload type says the codec (`Voice` = 700C, `Voice450`,
    `Voice1200`, `Voice1600`). The
    codec's frames are packed back to back as bits, a whole number to a modem
    frame (92 bytes at DS4 ⅔ hold 40 frames of 450, 18 bits each; 104 bytes at
    DS4 ¾ hold 29 frames of 700C), so a modem frame that does not decode is a
    silent gap of known length (1.6 s at 450, 1.2 s at 700C) and the next one
    starts on a codec frame. The header's frame number puts a frame in time, so a
    listener who joins at a later segment hears the rest. No erasure coding or
    ARQ for voice: LDPC and the interleaver only.
  - *Rate.* A modem frame carries 720 bits of speech in 1.37 s of signal at DS4 ⅔
    on 2.4 kHz, 1.17 times the codec's 450 bit/s (1.05 at 700C on 3 kHz, 29 × 28
    bits per 1.10 s block of DS4 ¾). The payload therefore keeps up with the
    speech, but only just, and a 6.6 s preamble and header come first (12.3 s before the
    short headers): a live
    stream would need a listener's buffer of about a minute to ride out one
    resync. So this is store-and-forward: a 10 s recording is 23 s of signal
    (6.6 s of preamble and header, then the payload).
  - *Receive.* `Assembler` gathers voice by (call, session) like files; the speech
    so far can be rendered at any time (`voice_speech`: silence where frames are
    missing) and the whole is handed over when every frame is in (`take_voice`).
    The CLI writes `CALL-SESSION.wav` (8 kHz) and a `-partial.wav` for a
    transmission that did not finish.
  - *Keying.* `--vox` (CLI) and the VOX box (GUI) put 0.4 s of 1 kHz and a 0.3 s
    pause ahead of the signal so a radio on VOX is transmitting before the
    preamble; otherwise you key the radio, as for any transmission.
  - *Live.* `Voice: live` in the Transmit panel streams while the PTT is held
    (`link::live`, `phy::tx::LiveTx`, GUI `live.rs`): one very long segment (4095
    blocks, frame total 0) sent without a gap, each modem frame behind a number
    byte (speech 0..253, END, FILLER); a block takes whatever speech frames are
    ready and a filler for the rest, so the signal never stops; the receiver puts
    silence where numbers are missing, ignores fillers, plays what arrives through
    a jitter buffer (a second of speech before it starts, and again after running
    dry) and closes the channel after the end frame, the postamble (Over structure, 5) or six
    blocks with nothing decoded. The microphone is levelled (peak follower, at most +30 dB), brought
    to 8 kHz and encoded as it is spoken; the transmitter starts the preamble and
    header at once, so the speech said during the start-up (6.6 s at DS4) is sent
    afterwards, catching up at 1.17 times the codec's rate until it has caught up,
    then fillers. Simulated end to end (`tests/live.rs`: 12 dB AWGN, offset, clock
    error, 25 s talked): every speech frame arrives, the end is seen (the postamble
    within 3 s of the signal's end), the playout never runs dry, first speech heard 16 s after keying with the long header
    (about 10 s with CSK64). Through VB-Audio cables the GUI streamed from a cable
    "microphone" for 12 s, the CLI received header and five blocks and saved
    12.8 s of speech at the end frame; the speech player was checked by playing a
    tone through it into one cable and recording it from the other.
  - *Faster codecs (2026-10-20).* Codec2 1200 (48 bits per 40 ms) and 1600 (64 bits
    per 40 ms) for the fast modes, where a modem frame carries speech faster than
    it is spoken, so a live stream catches up with its backlog and the speech after
    the start-up waits less. The pairs, `link::voice::voice_mode`, with the payload's
    rate over the codec's (measured by the plan, whole codec frames to a modem
    frame, depth 1):

    | Codec | `2k4` | rate ratio | `3k` | rate ratio |
    |---|---|---|---|---|
    | 1200 | DS1 ½ (11 codec frames a modem frame) | 1.27 | DS2 ¾ (17) | 1.23 |
    | 1600 | DS1 ⅔ (11) | 1.27 | DS1 ½ (8) | 1.15 |

    The other pairs that look close do not keep up: DS2 ¾ on `2k4` carries 1200 at
    0.99 and DS1 ½ on `2k4` carries 1600 at 0.93 (whole codec frames; 1260 and 1680
    bit/s are not enough once the modem frame is cut into 6 and 8 bytes), so the
    link layer does not suggest them. `tx --voice --codec 1200` takes the pair's mode
    unless `--mode` says otherwise; the GUI's Codec2 choice does the same and its
    "Use it" button says which mode suits the codec. 1300, 1400, 2400 and 3200 are in
    the vendored core but not offered. A modem frame lost is a silent gap of 0.44 s
    (11 frames of 40 ms), 0.68 s or 0.32 s. Codec2 1600's type is the first over
    code 7, hence the version-1 header (Over structure, 2); its session is 0 to 31.
    Speech quality of these codecs against 450 and 700C was not measured here; it is
    the codec's, not the modem's.
  - *Keying:* see Radio I/O. *Not yet:* a short preamble.
- **ARQ** (M5): a connected mode for files on both stations' own codes, with
  selective repeat and ACK bitmaps sent at a robust mode.

## Receiver panels (GUI)

Built (egui, glow renderer), in DecSAT's instrument-panel look: dark faces,
hairline frames, one muted hue per quantity.

*Layout.* Tabs in the top bar: **RX**, **TX** and **RX + TX** (the transmit controls
in a left column beside the receiver, as in FreeDV; the last choice is
remembered). The side columns (transmit on the left, the stations' instruments on
the right) run the full height under the bar; the band view, the received
pictures and speech, the files and the log sit in the column between them, so
nothing cuts the instruments off. A recording or a picture being prepared keeps
going when the TX tab is not showing.

*Push to talk.* Voice in the Transmit panel is PTT style: hold the big button (or
the space bar) and speak, let go and what was said (at least half a second, at most
60 s) is sent as one over; "send when I let go" can be switched off to keep the
speech and send it with *Play to the sound card*. Received speech plays by
itself when a transmission is whole (*auto-play speech*). Everything you listen
to (the RF monitor, received speech, the speech previews) plays on the speakers
chosen in the bar, never on the output that feeds the radio. This is
store-and-forward, not live: a 6.6 s preamble and header come before the speech
(see Payloads, Voice); a live, streamed mode needs a shorter start-up first.
Checked through VB-Audio cables (`--ptt-for 6 --mic "CABLE-B Output" --tx-play
"CABLE-A Input"`: six seconds recorded from one cable, sent into the other,
received by the CLI as 6.4 s of speech).

*Waterfall.* A spectrum row is made 60 times a second (a 4096-point window every
800 samples) and written into the next row of a 900-row ring texture with a
one-row upload, so nothing is rebuilt per frame and 15 s of history scrolls at the
rows' own rate; the window is held to 60 frames a second (`DECDSSS_FPS=1` prints
the measured rate; a 165 Hz display would otherwise run the scopes at 165).
*RF monitor.* A button in the bar plays the audio the receiver is hearing on an
output device (volume, device), tapped before decoding; it never touches the
signal. Received speech and the speech previews are for the same speakers, never
the output that feeds the radio. *Stop.* A red **STOP TX** in the bar (and one in
the TX panel) cuts a transmission in progress at once. The release build is a
Windows GUI program (no console window); it attaches to the terminal it was
started from, if any, so `--version` and `--write-demo` still print.

- **Band view** — the audio spectrum 0–4 kHz with the three profile bands
  shaded, the noise floor (15th percentile of 300–3300 Hz), and a label at each
  locked carrier; a waterfall below it (levels from the floor to the strongest
  recent signal).
- **Per profile** — the acquisition search surface as a heatmap (frequency ×
  code phase, scaled to the noise, the peak ringed) and one row per candidate
  preamble with its A/B period bars.
- **Header** (a card per candidate once its preamble has ended, until the header
  decodes): the symbols of the alphabet being tried, despread as they arrive by
  the same per-symbol loop that decodes them (`rx::header::HeaderWatch`):
  - side by side, as on a station card: symbol × previous symbol (main finger,
    decided code), the carrier's mean turn a symbol taken off, and the Walsh
    correlator bank. CSK carries nothing in the phase, so the header being sent
    is one cluster at 1 and noise a ring; a longer header seen in a shorter
    alphabet is two clusters at ±1, about half the points each (derived, see
    Header above). Neighbouring symbols rather than a running phase reference:
    on the moderate channel a reference slipped 180° in a fade and painted the
    real header as the wrong one
  - in place of a progress bar: one bar a symbol across the whole header, its
    height the decision margin (decided code over the runner-up; noise alone is
    about 1 dB, derived, and drawn as a line), green in phase with the symbol
    before, red turned round, amber unclear; the slots still to come empty; the
    seconds in and needed, the alphabets that did not decode, and "a longer
    header?" when a fifth of the points sit at −1 with a median margin of 4 dB or
    more (display choices: `the_watch_tells_the_alphabet_sent_by_its_phase`
    measured 0–3 % for the alphabet sent and 34–41 % for a shorter one, AWGN at
    0 dB and moderate fading at +2 dB in-band)
  - the preamble's delay profile with the fingers the header uses, and
    early/prompt/late timing
- **Per station** (one card per decoding channel; dimmed between segments):
  - the mode and its link margin, laid out as DecSAT's DVB card: the margin is
    the Eb/N0 now less the Eb/N0 the mode needs, red below 0 dB, amber within
    1 dB; under it an Eb/N0 bar on a fixed 0–20 dB scale with a tick at the need,
    and the Eb/N0 and in-band SNR as numbers. The need is the AWGN no-loss figure
    under Verification where that mode was measured on that profile, else 4.0 dB
    (shown as ≈; most measured modes came out there). Eb/N0 is the symbol SNR over
    the last 1.5 s less 10·log10 of the information bits a symbol, pilots counted
    as air time (padding left out). CSK's SNR is the main path's alone, so with
    multipath its margin reads low.
  - symbol SNR, carrier and E−L as numbers
  - two plots side by side, each chosen by its own row of tabs (the choice is
    shared by every card and remembered): DS-PSK's despread constellation (Es/N0
    from the error) or symbol × previous symbol, CSK's Walsh correlator bank (a
    waterfall of the correlators whose bright trace is the decided codes) or the
    last symbol's bars; and for both early/prompt/late timing, the delay profile
    with the rake fingers (multipath, in chips), the chip scope (the last symbol's
    chips as received, and despread), the last codeword's soft bits, and the
    symbol SNR and carrier strips. A strip point is half a second: the signal
    powers summed over the noise powers summed. Left defaults to the
    constellation or the Walsh bank, right to the delay profile. For DS-PSK and
    `dsc` (added 2026-10-20) three more: *Channel*, the main finger's channel as
    the pilots measure it (a pilot symbol, or a `dsc` pilot chunk) drawn as a path
    through the I/Q plane, scaled to its RMS (a fade is the path swinging through
    the middle, a carrier error a steady turn); *Doppler*, the power spectrum of the
    newest 16 to 256 of those points (Hann window) over their own Nyquist range, so
    a channel faster than DS-PSK's pilots shows folded in, with the band of the
    estimate the last block was decoded with marked (half its noise bandwidth: the
    smoothing's Σw²/(Σw)² times the rate of what it smooths), and as its reading the
    spread 2σ from the trace's autocorrelation at one and two points
    (|R(2dt)|/|R(dt)| = exp(−6π²σ²dt²) for a Gaussian Doppler spectrum; white
    noise and a carrier offset do not bias it, derived; within 20 % of 0.5 and
    1 Hz through noise as strong as the channel in `scope::tests`); and for `dsc`,
    *Codes*, the main finger's power on the pilot's Walsh code, the data's and the
    mean of the others, each in dB over the others (on one clean path they hold
    noise only; another path leaks into them about 1/SF of its power).
    `--plots LEFT,RIGHT` (the tabs' saved names, `channel,doppler`) sets them for
    one run, for screenshots.
  - a frame map of the transmission
- **Files** — the received list (click to open), progress bars, the log.
- **Speech** — cards in the same strip: the waveform of the speech so far
  (frames not yet in are shaded red and silent), frames in against frames in
  all, and a *Play* button that plays it on the output device chosen in the
  Transmit window. A completed transmission is saved as `CALL-SESSION.wav`.
- **Pictures** — a strip under the band view with one card per picture (newest
  first, up to 8): the picture as far as it has arrived, upscaled, with bytes in
  against bytes in all and the scans decoded; it sharpens as blocks arrive.
- **Transmit** — *send as* file, picture or voice; callsign, profile, mode (with its rate and the SNR it
  needs), depth, preamble interval, coded frames, passes, level, output device;
  play to the sound card (at that device's own rate) or save a WAV. The spreading
  family is a row of buttons (DS-PSK, CSK, BCSK, DSC) above the mode. Beside the controls
  (under them in the narrow RX + TX column) a preview of what goes on air: the
  audio band with the signal's place (and for 500 Hz the other two slots
  outlined); the transmission to scale, VOX tone, each segment's preamble and
  header, data then coded frames, postamble, with its air time
  (`decdsss_link::timeline`: the sender's arithmetic without encoding a frame,
  tested equal to the planned segments and to `air_seconds`); and the mode's
  information rate, the SNR it needs, a frame's bytes and a block's length. Choosing an
  image switches on *As a picture*: air time a pass and the lowest quality
  accepted, and the window shows the picture exactly as it will arrive (decoded
  from the JPEG that will be sent), its size, quality, bytes and seconds of
  signal. Compression runs off the UI thread. Voice: record from any input
  device (up to 60 s) or choose a WAV, hear it as is or *as Codec2 will send it*
  (compressed and expanded again), pick 450 or 700C (default by profile), see the
  frames, seconds of signal and the payload's rate against the codec's; *Use it*
  switches to the profile's voice mode. Recording was checked through VB-Audio
  cable A (`--record-for 8 --mic "CABLE-A Output"` while the CLI played a
  transmission into the cable: a 7.4 s clip).

Sources: a sound card or virtual cable (stereo is mixed to mono), a WAV file at
any speed, or the built-in demo (two stations, one DS8 and one CSK64, on one
2.4 kHz channel through moderate fading). `--screenshot OUT.png --after SECS`
takes the picture from inside the window, for unattended checks.

## Radio I/O

Sound card in and out (cpal, and MME on Windows), with VOX or manual PTT, or the
transmitter keyed by the program (below). Files: WAV (mono audio, or stereo as I/Q)
and raw `cf32`. Live tests go through VB-Audio cable A, which is silent.

**Windows audio:** MME (WinMM `waveIn`/`waveOut`) is the default; cpal has no MME
backend, so `decdsss-audio/src/mme.rs` is ours: 20 ms blocks (8 on capture, 6 on
playback) on an event-driven worker thread that feeds the same lock-free
`Capturer`/`Renderer` halves as the cpal path, 16-bit PCM on the wire. WASAPI (cpal) is
one choice away: the GUI's AUDIO card lists MME first, then WASAPI, and
`DECDSSS_AUDIO_HOST=wasapi` does it for the CLI. A rate that is asked for is tried as
asked, and Windows converts to the device's own rate, so any time base opens: measured
2026-10-20 through cable A, a 1 kHz tone played at each of 8, 11.025, 16, 22.05, 32, 44.1,
48, 88.2, 96, 176.4 and 192 kHz came back at 1 kHz, and so did mismatched pairs (48 kHz
out / 44.1 kHz in, 44.1 / 96, 96 / 8, 16 / 48): `cargo test -p decdsss-audio --test
mme_live -- --ignored`. Without a rate asked for the device runs at 48 kHz, stereo if it
takes it. MME cuts device names at 31 characters ("CABLE-A Input (VB-Audio Virtual"),
so match by a unique part of the name; a name saved under one API is matched to the
other's by prefix. Playback sits 120 ms behind the renderer (`OutputStream::drain` waits
it out before the key is let go).

**KiwiSDR** (`crates/decdsss-kiwi`; GUI SOURCE *KiwiSDR*, CLI `rx --kiwi HOST --freq
KHZ [--lsb] [--save F.wav]`). The Kiwi's own audio stream over WebSocket, with no
browser and no virtual cable: the samples arrive as the Kiwi made them, on its clock,
at the rate it states (`MSG sample_rate`, 11 998.896 and 11 998.996 Hz from the two
Kiwis tried, *measured*; the receiver runs at that rate), and a frame missing from
the sequence numbers is put back as silence of its own length, so nothing after it
moves. Written from the KiwiSDR server's source (jks-prv/Beagle_SDR_GPS: `rx_server.cpp`,
`rx_sound.cpp`, `rx_sound_cmd.cpp`, `rx_cmd.cpp`); kiwiclient carries no licence, so
nothing is copied from it. A minimal WebSocket client of our own (`ws.rs`: the upgrade,
masked text frames out, frames in, no TLS: a Kiwi serves `ws://`), IMA ADPCM decoding
for a Kiwi that compresses anyway (DecDSSS asks it not to), USB or LSB with a 100 to
3600 Hz passband (every band with the search's margin), the Kiwi's AGC. It identifies
itself honestly: the `/<timestamp>/SND` path of a program, as kiwirecorder uses, and
`ident_user` "DecDSSS CALL". A Kiwi may limit how many programs connect (its owner's
`ext_api_nchans`); it then answers `too_busy`, which the window logs. Checked
2026-10-20: a stand-in Kiwi in the tests (sequence gap filled); live, 15 s from
vk6seg.proxy.kiwisdr.com with nothing missing, its audio flat from 150 to 3500 Hz and
57 to 70 dB down above 3.8 kHz (*measured*), and sdr.ironstonerange.com streamed 20 s,
then on a second connection refused us as a program (`too_busy`).

**Linux audio:** cpal reaches the sound card through PipeWire or ALSA. The `pipewire` feature of `decdsss-audio`
(default on in both apps) adds the PipeWire host, which cpal then prefers when a
PipeWire daemon is running; with no daemon, or built `--no-default-features`, it
is ALSA. `DECDSSS_AUDIO_HOST=alsa` (or `pipewire`) forces one, and `decdsss
devices` says which is in use. Choosing PipeWire costs a build-time dependency
(`libpipewire-0.3-dev`, plus `libclang-dev` for the bindings) and a run-time
link to `libpipewire-0.3.so`, so a system without PipeWire needs the
ALSA-only build. A saved device name from one host will not match the other's
(ALSA `hw:CARD=…` against PipeWire node names). Not yet run on a real Linux
machine: CI builds and tests it, nothing has opened a stream.

**Keying** (`decdsss-rig`, the GUI's *CAT / PTT…* button in the bar; a dialog laid
out as WSJT-X's "CAT and PTT Config"). The program keys the transmitter and reads
the rig's frequency and mode, and sets neither: the operator sets them (USB, or
data) on the radio, as with any sound-card interface. What keys it (*PTT uses*):

- **VOX** (the default): nothing is keyed; the radio is on VOX or keyed by hand.
- **CAT**: a command to the rig, found on its port first. The IC-7300 by CI-V
  (address 94h as it comes) and the FT-710 by Yaesu's ASCII (`TX1;` / `TX0;`, the
  state read back with `TX;`) are driven directly; the code is voicemodem's `rig`
  crate (same author). Any other rig goes through Hamlib's `rigctld` over TCP
  (`T 1` / `T 0`; the model "Hamlib rigctld", address `host:port`, 4532 if none):
  Hamlib itself is C and is not linked in, so this is how the whole Hamlib list is
  reached without it. The CAT rate set is tried first and the rig's other rates
  after it.
- **DTR** or **RTS**: the line of a serial port goes high to transmit and low to
  receive, on the CAT port or on a port of its own (*PTT serial device*). Both
  lines are held low when a port is opened, so opening one never keys the rig.
  *Force RTS / DTR* hold a line of the CAT port high, for an interface that takes
  its power from it.

**Rig strip** (`rig_strip.rs`, across the top of the window, only with CAT on): the
rig's lamp and name, its dial as `14.097.000 MHz`, its mode (`USB-D` is upper
sideband with the radio's data mode on) and RX or TX. The rig's thread asks for
the dial and the mode every 500 ms while it is idle, and not at all while the rig
is keyed, so the line is the key's then. One answer that does not come leaves the
last reading up; three in a row blank it and the reason goes in the strip and its
tooltip. Reading: IC-7300 `03` (frequency, five bytes of BCD, least significant
pair first) and `04` (mode), and `1A 06` for DATA mode (an Icom that refuses it
shows the plain mode); FT-710 `FA;` and `MD0;` (the mode digit: 1 LSB, 2 USB,
3 CW, 4 FM, 5 AM, 6 RTTY, 7 CW-R, 8 LSB data, 9 RTTY-R, A FM data, B FM-N, C USB
data, D AM-N; any other digit is shown as `mode E`); `rigctld` `f` and `m` (its
`PKTUSB` is `USB-D`). `decdsss rig --model … --port …` prints the same after the
rig's ID, and `decdsss-gui --fake-rig` puts a stand-in FT-710 in force to see the
strip with no radio (`--demo --fake-rig --screenshot`). The filter is not read.

The dial and the mode are the rig's controls as well, as on its own panel, and
only when the operator uses them (the program never retunes by itself, and never
while the rig is keyed). *Scroll over a digit* of the nine (`014.097.000`, leading
zeros dimmed) and the rig is tuned by that digit's place, one step per wheel click
(`line_scroll_speed` points; a finer wheel is summed), carrying into the digit
above and stopping at 0 and 999.999.999 Hz. *Type digits over a digit* and they
replace it and everything below, one place at a time (shown amber): the last place
sets it, Enter sets it early, Backspace takes a digit back, Esc or leaving the dial
drops it. *Right-click a digit* and it and every digit below it go to zero
(`dial::clear_from`). To type 7.074 the entry starts at the tens of megahertz and begins with
the 0. *Click the mode* and the rig's other modes (`Model::modes`) slide out to its
right (wiped out and moved 28 points over 0.3 s, cubic ease-out); one clicked puts
the rig in it and the row slides back the way it came, as does a click anywhere
else. The window's side is `dial.rs` (digit arithmetic, typed entry) and
`rig_strip.rs`; `Ptt::tune` queues the retune on the rig's thread, which folds a
run of them into one, so a dial spun fast is not a queue of CAT round trips, and
shows the new dial at once (an answer the rig gave before the latest retune is
dropped, so it does not pull the display back; what the rig says after is what
stays, with the refusal beside it). Setting: IC-7300 `05` (five bytes of BCD) and
`06` with the filter the rig has selected, read first, then `1A 06` for DATA mode;
FT-710 `FA` and nine digits, `MD0` and the mode digit, each read back since the rig
does not answer them; `rigctld` `F hz` and `M mode 0` (passband 0 is the rig's
usual). *Checked* only against the stand-in rigs and `egui` driven headless (the
wheel, typing and the click, `cargo test -p decdsss-gui rig_strip`); the CI-V
filter byte and DATA-mode set are from the manual, **not yet tried on a real
IC-7300 or FT-710**.

A transmission to the radio (files, pictures, text, voice overs, live voice) keys
the transmitter before its first sample and lets go after its last: the rig's
answer is waited for (CAT) and then a lead time (100 ms as it comes), and after the
last sample a tail time (100 ms) passes before the key is let go; both are set in
the dialog. A rig that will not key stops the transmission before any audio, with
the reason in the Transmit panel. STOP TX lets go at once. The transmitter is
never left keyed: the key is held by a guard that lets go however the transmission
ends, the rig's thread lets go when it is dropped, and the window lets go on exit.
Audio to the speakers (the RF monitor, received speech) never keys. *Test PTT* keys
with no audio until it is pressed again, and lets go by itself after 15 s. If the
rig was not found (switched off at start-up), the next transmission looks again.
The settings are remembered (`rig_*` in the preferences file); unattended runs
(`--screenshot`) neither read nor write them. `decdsss rig` lists the serial ports
and, with `--model` and `--port`, checks that a rig answers (it asks "ID;" or its
equivalent and never keys).

*Checked:* the CAT, line and `rigctld` code against stand-in rigs (`cargo test -p
decdsss-rig`, including `rigctld` over a real local TCP socket, and the dial and
mode reads of all three); the keying around
audio through VB-Audio cable A with a stand-in rig (`cargo test -p decdsss-gui --
--ignored keyed_around`); and, without keying, the real FT-710 on this PC answering
`ID;` with 0800 on both of its COM ports (the Standard one at 4800 baud, the
Enhanced one at 38400). *Not checked:* keying a real transmitter (Rory's to do),
reading the dial and mode from any real rig (the IC-7300's `1A 06` and the FT-710's
mode digits are from memory of the manuals and a search, not from the manuals
themselves),
the IC-7300 against a real one, CI-V and `rigctld` against real rigs, and DTR/RTS
on a real interface. `tx --play` keys the same way, with the same settings: it reads the `rig_*` lines of the GUI's
preferences file, and `--ptt vox|cat|dtr|rts`, `--rig`, `--rig-port`, `--rig-baud`
and `--ptt-port` change them for one run. **So once the dialog is set to key, a plain
`tx --play` keys the radio; a test into a virtual cable passes `--ptt vox`.** Ctrl-C
during playback lets go before the program ends; a settings error is refused before
anything is opened. Checked through cable A with a stand-in `rigctld` on a local
socket: it saw `T 1`, then `T 0` 17.5 s later, and the CLI printed "keyed", "playing"
and "let go" in that order (timing against the first sample was not measured here; the
GUI path's ordering is tested in `engine::tests`). Not done from the WSJT-X dialog: OmniRig, a separate PTT input
(CTS), the left-channel VOX tone (the Transmit panel's VOX box sends a tone ahead
of the signal) and the rest of Hamlib's models other than through `rigctld`.

**Waterfall ID** (`decdsss_phy::banner`; `tx --wfid`, the Transmit panel's *Waterfall ID*
box, `--tx-wfid` for the GUI's screenshot runs). Ahead of the signal, after the VOX
tone if there is one, a few seconds of audio whose spectrogram is the text
`VK2ABC DS8 1/2` (a CQ packet says `VK2ABC CQ`), the way fldigi's waterfall ID does
it. It is not part of the signal: no receiver decodes it and the preamble that
follows is found as before. A 5×7 dot-matrix font; each bitmap column is a tone and
each row 0.2 s (`ROW_S`) in which the tones of its lit pixels sound together, frequency
left to right and, because a waterfall puts the newest line at the top (this one does;
fldigi's and WSJT-X's do as far as is known, not checked here), the bottom row first. It stays inside the
band the signal will fill (tones 10 Hz inside its edges, so a banner in one 500 Hz
slot does not touch the next): 32 Hz between columns at most, and when the text
would need less than 16 Hz it goes one part to a line (the callsign over the mode) instead
of on one. Derived: on 2.4 kHz `VK2ABC DS8 1/2` is 83 columns at 29 Hz (7 rows, 1.4 s,
1.93 s with the ramps and the 0.5 s pause that follows); in a 500 Hz slot it is two
lines, 41 columns at 12 Hz (15 rows, 3.53 s), which a 4096-point spectrum at 48 kHz
(11.7 Hz a bin) only just resolves: it reads, if fuzzily, in this program's waterfall
and better in a display with finer bins. *Level:* every tone has the same
amplitude, so every lit pixel is as bright as the next, and the busiest row would
have the signal's RMS, but a comb of tones has the higher crest factor (measured:
9.8, 10.3 and 11.2 dB for the banner's peak over its busiest row's RMS, drawn at 2.4 kHz
and 500 Hz (`VK2ABC DS8 1/2`) and 3 kHz (`VK2ABC/QRP CSK256 3/4`), with Newman
phases; 18.8 dB with every tone at phase zero) than the signal (7.7-7.9 dB, peak 2.4-2.5
times RMS, 40 000 chips at each profile). A transmitter is set for the signal's
peaks, so the banner is scaled until its peak is no higher than the signal's
(`PEAK_PER_RMS` = 2.5 × the level): measured, its busiest row then comes out 1.8, 2.3
and 3.2 dB under the signal's RMS. Measured out of band: 37.3 dB (2.4 kHz) and 35.7 dB
(500 Hz slot) below the banner's own power. Tested (`phy::banner`,
`link/tests/banner.rs`, `gui tx::tests`): the spectrogram reads back, with a
Hann-windowed DFT of each row, as exactly the bitmap, newest line first; a CQ and a
text behind a banner are heard as without one (a CQ 8 dB under the noise in at least 3
of 4 runs, the bar the same test sets without a banner), only in the band they were sent in; and the banner alone is not
taken for a signal at 30 or 0 dB SNR. Looked at in the GUI's waterfall (a 2.4 kHz
CQ and a 500 Hz +500 slot CQ): both read. *Not done:* a banner at the end, a custom
text, a choice of size or speed (a slow waterfall, such as WSJT-X's, needs a row longer than
0.2 s to resolve the lines), the live-voice path checked on air (it is wired in
`live.rs` the same way; the sound-card start is not exercised by a test).

## Crate layout

| Crate | Role |
|---|---|
| `decdsss-core` | Profiles, modes, rates — the fixed numbers. |
| `decdsss-dsp` | RRC, pulse shaper, resampler, decimator, matched filter, interpolation, Hilbert, a seeded RNG. |
| `decdsss-fec` | QC-LDPC (design, encoder, layered min-sum), the interleaver, CRCs. |
| `decdsss-phy` | Codes, framing, the transmitter, the receiver (search, preamble, header, payload, refinement), the end-to-end simulator. |
| `decdsss-chan` | Channel simulator: AWGN, carrier offset and drift, clock error, Watterson fading with the CCIR presets; audio that slips (blocks dropped or silent). |
| `decdsss-kiwi` | A KiwiSDR as an audio source: its SND stream over a minimal WebSocket client. |
| `decdsss-link` | File container, sender planning (erasure-coded frames, segments, passes, air time and byte budget), voice framing, receive-side assembly (the readable front of a file still arriving, speech so far). |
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
- **M2** — GUI with every receiver panel, live sound card RX/TX, one-way files.
  Checked through VB-Audio cable A (a file sent by the CLI into CABLE-A Input
  and received in the GUI and the CLI from CABLE-A Output, byte-identical).
  Erasure-coded frames followed (any `K` distinct frames rebuild a file; see
  Payloads). *Done.* Left for later: a CI smoke test of the window.
- **M3** — pictures: progressive JPEG sized by air time, drawn as it arrives, in
  the CLI (`tx --picture --air`, a partial PNG saved by `rx` for a picture that
  did not finish) and the GUI. *Done* (see Verification).
- **M4** — voice, VOX/manual PTT, CAT keying. Link layer and CLI (`tx --voice`,
  `rx` writes the speech), GUI (record, send, receive cards, play) and VOX tone
  *done*; CAT/PTT keying *done* (Radio I/O; not yet tried on a real transmitter).
  The fast-mode slip-rewind fix (see *Dropped and repeated audio*) is built and
  measured on branch `claude/elastic-pike-1afe0d`, not yet merged.
- **M5** — ARQ connected mode.
- **M6** — polish and releases. Portable Windows exes are cut from `main` as GitHub
  releases (v0.0.1 to v0.0.4 on 2026-10-19 and -20, v0.0.5 to v0.0.9 on 2026-10-20), each
  with notes that say what was measured and what was not. Linux is build-from-source
  (`docs/LINUX.md`), checked by CI only.

## Verification

The channel simulator is the reference. `decdsss sweep` runs whole transmissions
(preamble, header, payload blocks) through it and the real receiver, so a
threshold here includes acquisition, the preamble, the header and the payload
together, with the carrier offset (±6 Hz) and the clock error (±30 ppm) spread
over the trials. Eb/N0 is per information bit of a codeword (its CRC counted),
with the energy of the pilots and padding counted as air time. Heavy sweeps run
on CI or by hand, not as default tests; live radio tests are Rory's.

### AWGN, full receiver (2026-10-19)

The lowest Eb/N0, in 0.5 dB steps, at which every one of at least 56 frames
(14 transmissions) arrived. The in-band SNR is in the profile's occupied width.
LDPC alone (BPSK, same codewords) needs 1.85 dB for 1 % at rate ½, so the whole
modem is about 2 dB above its code.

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

The long header, a rate-¼ CSK256 codeword, decodes 12 of 12 times from −15 dB to
+5 dB in-band on AWGN and 9 of 12 at −17 dB (the preamble search finds the
preamble at −17 dB with a 50 ppm clock error and 55 Hz offset, and makes no false
detection in a minute of noise or of strong payload).

**Header alphabets** (`cargo test --release -p decdsss-phy header_alphabet_curve --
--ignored --nocapture`; 2.4 kHz, ten trials a point, with offsets and clock errors).
In-band SNR from which the header decoded: AWGN, 16 about −7 dB, 32 −7 dB (5 of 10
at −10), 64 −10 dB, 128 −13 dB, 256 −16 dB; moderate fading, 16 about +8 dB, 32 −1 dB,
64 about +5 dB (8 to 9 of 10 between −4 and +2), 128 −7 dB, 256 −4 dB (8 of 10 at
−13). The alphabets are not all as good for the payload as a long header: over 256
transmissions a point on the moderate channel, DS4 2/3 at 24 dB Eb/N0 lost 1.3 % of
its frames with CSK256, 0.9 % with 64, 1.2 % with 128 and 2.8 % with 32; DS8 1/2 at
10 dB 2.3 %, 3.2 %, 3.2 % with 256, 128, 64 (a short header gives the timing loop
less to start from). Hence 64 for DS4 and 128 for DS8 and DS16, and the receiver
tries only 64, 128 and 256. (These figures were taken with the receiver trying
every alphabet in turn, 16 first; the test now tries each alphabet alone, still
including 16 and 32, and has not been run since.)

### Watterson fading (2.4 kHz, ½ rate, depth 4, two blocks, 24 transmissions a point)

Frame loss against Eb/N0. The paths are equal-power Rayleigh with Gaussian
Doppler spectra: *good* 0.5 ms and 0.1 Hz spread, *moderate* 1 ms and 0.5 Hz,
*poor* 2 ms and 1 Hz.

| Channel | Mode | 9 dB | 13 dB | 17 dB | 21 dB |
|---|---|---|---|---|---|
| good | DS8 | 21 % | 7.8 % | 1.0 % | 0 % |
| | CSK64 | 37 % | 6.3 % | 2.1 % | 0 % |
| moderate | DS8 | 2.1 % | 0 | 0 | 0 |
| | CSK64 | 18.8 % | 0 | 0 | 0 |
| poor | DS8 | 0 | 0 | 0 | 0 |
| | CSK64 | 6.3 % | 0 | 0 | 0 |

The slow *good* channel is the hard one: its fades last seconds, so a block (11 s
for DS8, 25 s for CSK64 at depth 4) can lose a codeword to one. Deeper
interleaving, coded frames (`decdsss tx --parity`), further passes
(`--repeat`) and, later, ARQ are the remedies. With 10 coded frames on a
38-frame file (depth 4, DS8 1/2, 8 dB, drift 0.05 Hz) four of five fading
seeds delivered the file in one pass; the fifth lost 13 of 48 frames and was
left 3 short.

### Pictures

A 797×1200 photograph sent with `tx --picture --air 120` (DS8 ½, 2.4 kHz, depth 4,
25 % coded frames, two segments, 62×93 pixels, 1576 bytes), through moderate
fading with +8 Hz and 20 ppm: the file arrived byte for byte on all of five fading
seeds at both 9 dB and 12 dB in-band SNR. In `crates/decdsss-link/tests/picture.rs`
a 96×72 picture goes through the same chain in the test suite and is drawn after
every block on the way (the front and the scans grow monotonically).

**A limit found (see Voice, "The DS4 floor"):** the same photograph at DS4 3/4
(147×222, 5319 bytes, two segments) through moderate fading was delivered on four
of five seeds at 25 dB (seeds 1, 2, 4, 5); on the fifth the whole second segment
(28 of 68 frames) was lost at every SNR from 6 to 25 dB, so it is not noise. The
delay-spread explanation I first gave for it (self-interference at SF 4) did not
hold up; what was found, and the small change made, is under Voice. That
transmission was not re-run after the change.

### Voice

An 11.2 s clip of real speech (Codec2's `ve9qrp_10s` sample) sent with
`tx --voice` at DS4 ⅔ on 2.4 kHz, depth 2: 7 frames, 23 s of signal; received
through AWGN at 6 dB in-band with all frames, as speech of the same length. Both
voice modes (450 on 2.4 kHz, 700C on 3 kHz) run through the simulator with noise,
offset and clock error in `crates/decdsss-link/tests/voice.rs`.

On the Watterson channels (12 and 20 dB in-band SNR, six seeds each): *good*
12 of 12 transmissions complete; *moderate* 10 of 12 (seed 5 lost one block, two
frames, at both SNRs).

**The DS4 floor.** The loss at high SNR is not noise. Over 64 transmissions at
24 and at 30 dB Eb/N0 on the moderate channel (`decdsss sweep ... --trials 64`),
DS4 2/3 lost 0.39 % of its frames (one block, at either SNR), DS4 3/4 0.59 %, and
DS8 1/2 nothing. My first explanation, interference between two paths 2 chips
apart at spreading factor 4, did not survive a closer look: a hunt with a
genie start (true timing, carrier and paths given, so the preamble and header are
out of it; `cargo test --release -p decdsss-phy debug_genie_floor -- --ignored
--nocapture`, with `DEBUG_TRIAL`, `DEBUG_NONOISE`, `DEBUG_FADE`, `DEBUG_ERRS` and
`DEBUG_FREEZE=refresh|adopt|ghosts|all` to look into one) loses 2 frames in 960 at
30 dB, with the same block failing without any noise at all. The failing block
had lost its second finger (two paths, both faded for about a second, one block
after another), and freezing the post-block refresh (the refinement of timing,
clock and carrier from the decoded chips, and the re-pick of the fingers) makes the
loss go away, so the refresh and the fingers are implicated, not the SNR.
*Change made:* a path that drops out of the measured profile stays a finger for
three blocks (`set_fingers`, a ghost at 0.3 of the main path), as a path in a fade
comes back. Measured over the same 64 transmissions (moderate fading, offset 5 Hz,
10 ppm): DS4 2/3 at 30 dB 0.39 % to 0, at 14 dB Eb/N0 0.59 % to 0.20 %, at 10 dB
8.59 % to 8.20 %; DS8 1/2 at 10 dB 1.95 % to 0.78 %, at 6 dB 31.3 % to 30.1 %;
CSK64 and the high-SNR points unchanged at 0. The genie hunt still loses its two
frames, so the cause is not fully understood: the refined track after a fade is the
next thing to look at.

### G-RAKE against the rake (2026-10-19)

One build, the G-RAKE switched off by `DECDSSS_RAKE_ONLY` for the comparison,
`decdsss sweep --trials 128 --offset 5 --clock-ppm 10`, depth 4, 2.4 kHz, Eb/N0
6 to 30 dB in 4 dB steps: DS4 3/4, 2/3, 1/2 and DS8 1/2 on moderate and on good
fading, and DS4 3/4 and DS8 1/2 on AWGN. Frame loss was the same to the frame at
every point but three, where the G-RAKE lost one or two frames fewer (DS4 3/4:
good 18 dB 7.81 % to 7.32 %, moderate 6 dB 89.06 % to 88.96 %, AWGN 4 dB
34.38 % to 33.79 %). The receiver took 1.6 % longer.

Why so little: the Watterson paths are 0.96 and 1.92 chips apart, near whole
chips, and CLEAN puts the fingers on them, so the rake's decisions are already
nearly clean where the frames are lost (at 30 dB on moderate fading 0 to 5 of
2310 hard bits differ between the two). The loss at high SNR is whole
transmissions: 3.12 % of DS4 3/4 on moderate fading is four of 128 transmissions,
headers decoded. That is the receiver losing the signal, not combining badly.
The G-RAKE is kept on: it can only add frames, and it is what a faster mode (SF 2
or 1) would need, where the rake's 3 dB ceiling is the whole symbol SINR.

Off air (40 m, VK4SUS heard on the ironstonerange WebSDR, nine recordings), an
offline study against the known preamble (a least-squares channel fit in 30 ms
windows, held-out chips) put the in-band SNR at 1 to 5.5 dB: the WebSDR's AGC
and SSB filter make the band look 25 dB above a floor that is outside the
filter. There a chip-level LMMSE gained 0.7 dB of chip SINR over a rake on
average (0 to 1.2 dB a recording), and the receiver decoded the same frames with
and without the G-RAKE.

### Dropped and repeated audio (2026-10-19)

`rx::payload::tests::sync_slip_curve` (ignored): six blocks of depth 2, a stretch
of audio cut out (−) or silence put in (+) in the middle of block 2, four seeds,
offset 3 Hz, 20 ppm; AWGN at Eb/N0 10 dB, moderate fading at 20 dB. Frames
received of 48:

| Mode, channel | before | with the rewind |
|---|---|---|
| DS4 2/3 AWGN, ±1 to ±50 ms | 16 (every block after the cut lost) | 48 at every size |
| DS8 1/2 AWGN, ±1 to ±50 ms | 16 to 30 (16 from 5 ms) | 48 at every size |
| CSK64 1/2 AWGN, ±1 to ±50 ms | 40 at ±1 and +5 ms, 16 at −5 ms and from ±20 ms | 48 at every size |
| DS4 2/3 moderate, ±5 to ±50 ms | 14 | 32 to 40 |
| DS8 1/2 moderate, ±5 to ±50 ms | 16 to 22 | 44 to 46 |
| CSK64 1/2 moderate, ±5 to ±50 ms | 16 to 40 | 48 |
| no cut (AWGN; moderate) | 48; DS4 46, DS8 42, CSK64 48 | 48; DS4 46, DS8 46, CSK64 48 |

On moderate fading DS4 still often loses the block the slip is in (the search
needs the signal back from a fade to see where it went) but no longer the blocks
after. DS8 on moderate fading reports a few slips with no cut at all; they cost
nothing there (46 against 42 frames without the rewind). The on-air recordings in
`reference/` (27, from two WebSDRs and a KiwiSDR on 40 and 20 m) decode exactly
the same frames with and without it.

With no cut at all it is never worse and sometimes better: one build, the
rewind switched off by `DECDSSS_NO_REWIND` for the comparison, `decdsss sweep
--trials 128 --offset 5 --clock-ppm 10`, depth 4, Eb/N0 6 to 30 dB. Frame loss,
off → on, where it moved:

| Mode | Channel | Eb/N0 | off | on |
|---|---|---|---|---|
| CSK64 1/2 | good | 14 / 18 / 22 / 26 / 30 dB | 10.55 / 4.30 / 5.86 / 4.59 / 3.71 % | 4.79 / 0.78 / 1.56 / 0.78 / 0 % |
| CSK64 1/2 | moderate | 10 / 14-22 dB | 5.27 / 0.39 % | 3.52 / 0 % |
| DS4 3/4 | good | 14 to 30 dB | 14.06 to 5.18 % | 13.28 to 4.39 % (0.8 less at each) |
| DS4 2/3 | good | 14 to 30 dB | 10.35 to 4.00 % | 9.57 to 3.22 % |
| DS4 2/3 | moderate | 10 / 14 dB | 8.11 / 4.39 % | 7.52 / 3.22 % |
| DS8 1/2 | moderate, good | 10 dB | 2.54, 5.37 % | 1.17, 4.59 % |

Everything else (DS4 3/4 moderate, the rest of DS8, AWGN DS4 3/4 and CSK64 1/2
at their thresholds) the same to the frame. So part of the floor at high SNR on
fading was the track losing the signal for good after a deep fade, which the
search now finds again. What is left of it (DS4 about 3 % on moderate fading at
any SNR) is still to be found.

Not covered then: a slip in the preamble or the header (followed since
2026-10-20, *Slips from a live web SDR*), one larger than 60 ms, and one in the last
quarter second or so of a block, which costs that block (a block cannot be
rewound once decoded).

### Slips from a live web SDR (2026-10-20)

The changes under *Slips in the preamble and the header*, measured with `decdsss sweep
--slip-every SECS` (1 to 3 blocks of 128 samples at 48 kHz dropped or silent, even odds,
exponential gaps), 2.4 kHz unless marked, depth 4 and two blocks (CSK8 on 3k: depth 1,
six blocks), offset 5 Hz, 24 transmissions a point; headers decoded and frames lost.
All *measured*.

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

On moderate fading at 12 dB, the same build with the three new searches switched off
(`DECDSSS_NO_PREAMBLE_SLIP`, `_HEADER_SLIP`, `_START_SLIP`; the CSK watch and the
snapshot fix cannot be switched, so this is better than before them) against on:

| Mode | every 8 s, off → on | every 3 s, off → on |
|---|---|---|
| DS8 ½ | 18/24, 27.1 % → 24/24, 2.1 % | 10/24, 62.5 % → 20/24, 20.8 % |
| CSK64 ½ | 18/24, 60.4 % → 22/24, 35.4 % | 8/24, 85.9 % → 18/24, 45.8 % |

What is left: DS1 (the payload's slip watch is blind at SF 2 and 1, *DS2 and DS1*: its
energy statistic ignores the scrambler's alignment there; a fix exists on an unmerged
branch); 500 Hz near threshold, where a 128-sample slip is about a chip (1.07 chips at
400 chip/s, *derived*), close to the loop's own reach; and slips during a fade, which
the search cannot see until the signal comes back. A 128-sample slip every 3 s is
harsher than the videos showed (a few a minute). The KiwiSDR source (*Radio I/O*) has
none of these, where a Kiwi lets it connect.

With no slips nothing moved: the full receiver against main ae62abf on the same
sweeps (`--offset 5 --clock-ppm 10`), AWGN near threshold for DS4 ⅔, DS8 ½, DS64 ½,
CSK64 ½, CSK8 ¾ (3k), BCSK64 ½, DS1 ½ and DS8 ½ on 500, moderate fading for DS4 ⅔,
DS8 ½, CSK64 ½ and CSK8 ¾, good fading for DS16 ¾, flutter for CSK64 ½: the same
frames to within three in 256 either way (DS16 ¾ good: 31 → 32 headers, 198 → 202
frames; DS64 ½ at 2 dB: 4 → 3 headers, none of either decoding a frame). The 27
on-air recordings in `reference/` decode the same headers and frames.

### DS2 and DS1 (2026-10-20)

SF 2 and 1 extend the DS-PSK ladder: on `2k4`, DS2 is 840 / 1120 / 1260 bit/s and
DS1 1680 / 2240 / 2520 bit/s at rates ½ / ⅔ / ¾ (derived: twice and four times
DS4's; `decdsss modes`). The air interface is otherwise as it was: the same header
(CSK64, which `header_alphabet_for` already gave every SF up to 4), the same codes,
the same G-RAKE. DS1 ¾ is 2520 bit/s in 2400 Hz, +0.2 dB between its in-band SNR and
its Eb/N0 (derived, `snr_offset_db`).

**AWGN** (table above; `decdsss sweep --mode ds1-3/4 --ebn0 1 8 0.5 --trials 24`,
192 frames a point, the carrier and the clock spread as for the other rows): both
decode with no change to the receiver, and need no more Eb/N0 than DS4 does (DS4 ½
re-measured with the same command: 4.0 dB, as before). On `3k` and `500`, DS2 ½ and
DS1 ½ delivered all 96 frames of 12 transmissions at 7 dB Eb/N0 — a check, not a
threshold.

**Moderate fading broke them, and the cause was the channel estimate.** First run
(moderate fading, 30 dB Eb/N0, the whole receiver, 32 transmissions, 8 frames each):
DS4 ¾ lost 0 %, DS2 ¾ 28 %, DS1 ¾ 89 %, with every header decoded (DS1 ½, 48
transmissions: 43 % with or without the rewind and the G-RAKE); a genie start (true
timing, carrier and paths, `debug_genie_floor`) lost 654 of 960 DS1 ¾ frames, so the
fault was in combining, not in acquisition. The pilot gains were smoothed over three
pilots ([1 2 1]/4) at every SF. A pilot gain is a sum over L chips, and the thermal
noise and the other paths' chips both average down as 1/L, so a raw gain is 1/L as
good (derived); pilots are one symbol in eight, so at SF 1 they come four times as
often as at SF 4 and three of them span 8 ms, not 33 ms: the estimate was 6 dB worse
than SF 4's (10·log₁₀ 4, derived) and, with the other path's unknown data chips in
it, sat at an error that more signal does not lessen. Now the triangle spans the
same time at every SF (SF 2: 7 pilots either side, SF 1: 15; SF 4 and above are as
they were), and the carrier is measured from pilots the same interval apart (SF 1:
four pilots, not one). DS4 was checked frame for frame against the old build
(moderate fading, 6 to 30 dB, 32 transmissions a point: identical). DS1 ¾ then lost
15 % at 30 dB, DS2 ¾ 12 %.

*A longer span helps the slow fades and hurts the fast ones.* Triangle span as a
multiple of SF 4's, 64 transmissions, DS1 ¾ at 30 dB on moderate fading and DS1 ½
and DS2 ½ at 26 dB on flutter fading (frames lost):

| Span | DS1 ¾ moderate | DS1 ½ flutter | DS2 ½ flutter |
|---|---|---|---|
| ×1 | 13.7 % | 35 % | 2.3 % |
| ×2 (kept) | 6.3 % | 45 % | 3.1 % |
| ×3 | 6.1 % | 77 % | 18 % |
| ×4 | 5.7 % | 96 % | 54 % |

×2 is the compromise (`SMOOTH_STRETCH_FAST`). An estimator that picked the span from
the pilots themselves (leave-one-out) would get the best of both; it was not built,
because it gains under a point on moderate fading over ×2.

**Moderate fading, frame loss (%)**, 2.4 kHz, depth 4, two blocks (8 frames), 128
transmissions a point (1024 frames), carrier offset 5 Hz and clock 10 ppm around
which the trials are spread (the settings of the G-RAKE study above); `decdsss sweep
--mode ds1-3/4 --ebn0 6 30 4 --trials 128 --fading moderate --offset 5 --clock-ppm
10`:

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

DS4's floor (0 to 3.9 % from 18 dB up; the 3 % found earlier) is about the height
of the new modes' at ½ and ⅔: DS2 1.6 to 3.7 %, DS1 3.5 to 4.6 % from 18 dB up. At ¾
they are higher, DS2 6.6 to 7.2 % and DS1 5.1 to 5.7 % from 22 dB up, against DS4's
2.3 to 3.1 %. The loss does not come down with a deeper interleaver: at depth 8 (one block
is then 2.7 s at DS1, derived) DS2 ½ is 2.1 to 3.7 % from 14 dB up, DS1 ½ 3.7 to 4.7
%, DS2 ¾ 4.7 to 6.3 %, DS1 ¾ 8.1 to 8.3 % from 18 dB up (the same sweep with
`--depth 8`, 2048 frames a point), so it is not the outage of a short block but the
equaliser's limit: the symbol SINR at SF 1 is the chip SINR, and the channel
estimate is the pilots' (derived: no despreading gain to average the estimate's
error).

**The G-RAKE matters here.** The same sweeps with `DECDSSS_RAKE_ONLY=1` (the rake
alone, maximal-ratio combining), frame loss at 10 / 18 / 30 dB:

| Mode | rake, 10 dB | 18 | 30 | G-RAKE, 10 dB | 18 | 30 |
|---|---|---|---|---|---|---|
| DS4 ¾ | 16.2 % | 3.1 | 2.3 | 16.2 % | 3.1 | 2.3 |
| DS2 ½ | 4.3 % | 1.6 | 3.7 | 3.6 % | 1.6 | 3.7 |
| DS1 ½ | 24.0 % | 6.7 | 5.5 | 13.5 % | 4.6 | 3.7 |
| DS2 ¾ | 37.3 % | 7.9 | 6.9 | 23.0 % | 7.2 | 6.6 |
| DS1 ¾ | 83.4 % | 58.8 | 53.4 | 40.7 % | 6.9 | 5.1 |

DS4 does not care, as measured before. At SF 1 the rake's chip SIR stops at 3 dB for
two equal paths a chip apart (derived, `grake.rs`), which is the symbol SINR there,
and DS1 ¾ loses half its frames at any SNR; the G-RAKE removes the ceiling. This is
the fast mode the G-RAKE was kept for.

**Other channels** (½ rate, 26 dB Eb/N0, 64 transmissions, depth 4; frames lost):

| Channel | DS4 ½ | DS2 ½ | DS1 ½ |
|---|---|---|---|
| good | 0.6 % | 6.1 % | 3.5 % |
| moderate | 0 | 3.9 % | 3.3 % |
| poor | 3.1 % (2 headers missed) | 0 | 0 |
| flutter | 3.9 % (1 header missed) | 3.1 % | 44.5 % |

DS1 does not survive flutter fading (it lost 35 % even with SF 4's span, so the
longer span is not the whole of it; the cause was not looked into); DS2 does.
Neither is measured on `500` under fading; `3k` is below (*Faster voice*).

**Not covered: a slip in the audio.** `sync_slip_curve`
(`SLIP_MODES=ds2-1/2,ds1-1/2`) cuts or repeats 1 to 50 ms in the middle of block 2
on AWGN at 10 dB Eb/N0: DS4 and DS8 get every frame (Dropped and repeated audio,
above); DS2 ½ gets 16 to 32 of 48 frames at most sizes (46 at +5 ms): the blocks
before the cut and none after, except in about half the transmissions, where the
rewind followed it. DS1 ½ gets 16 of 48 at every size, every block after the cut
lost. (On moderate fading at 20 dB the same, except a 1 ms cut or repeat: DS2 ½ 48
and 41 of 48, DS1 ½ 40 and 27.) The rewind's watch judges the energy a symbol
collects, and at SF 1 that is |r|² whatever the scrambler's alignment (derived: the
scrambler chips have unit modulus), so a lost signal looks like a present one; at SF
2 the aligned sum is 3 dB over the misaligned one (derived) and the test caught the
slip in about half the transmissions (measured above). A coherent statistic across
pilots (the gain products) would see it; it was not built. Until then a glitch in
the audio costs a DS2 or DS1 transmission the rest of its segment, so shorten
`--resync` for them.

### Faster voice: Codec2 1200 and 1600 (2026-10-20)

**Speech through the whole chain** (`tests/voice.rs`, the CLI): 6 s (test) or 12 s
(CLI) of speech, 12 to 14 dB in-band SNR on AWGN, a carrier offset of 4 Hz and a
clock error of 10 ppm, depth 2. All four pairs arrive with no frame lost and the
speech the length that was sent (the CLI's 12 s of speech took 28, 28, 18 and 38
modem frames for `2k4` 1200, `2k4` 1600, `3k` 1200 and `3k` 1600; the plan's rate
ratios at depth 2 were 1.28, 1.28, 1.24 and 1.16, a little off the depth-1 ratios in
the table above).

**The modes' thresholds**, the same method as the AWGN table (24 transmissions a
point, 0.5 dB steps; no frame lost from): `2k4` DS1 ½ 3.0 dB Eb/N0, DS1 ⅔ 3.5 dB
(those two are in the table above); `3k` DS2 ¾ 4.5 dB (in-band +1.7 dB) and DS1 ½
3.0 dB (+1.4 dB). On moderate fading (128 transmissions a point, depth 4, 8 frames
each, offset 5 Hz, clock 10 ppm; frame loss % at 6 / 10 / 14 / 18 / 22 / 26 / 30 dB
Eb/N0):

| `3k` mode | 6 | 10 | 14 | 18 | 22 | 26 | 30 |
|---|---|---|---|---|---|---|---|
| DS4 ¾ (700C's mode) | 81.0 | 17.0 | 1.9 | 1.9 | 1.9 | 1.9 | 1.9 |
| DS2 ¾ (1200) | 61.8 | 16.9 | 4.6 | 4.0 | 2.7 | 2.4 | 2.4 |
| DS1 ½ (1600) | 39.5 | 12.1 | 2.7 | 2.7 | 2.7 | 2.7 | 2.7 |

(`2k4` DS1 ½ and ⅔ are in the DS2 and DS1 table: floors 3.5 to 4.6 %.) For speech a
lost frame is a gap, not a retransmission: from 18 dB Eb/N0 up, 2.4 to 4.6 % of the
modem frames silent on a moderate HF path for these four pairs, against 1.9 % for
700C on DS4 ¾.

**Live voice** (`tests/live.rs`, in simulated time, 12 dB AWGN, offset 5 Hz): all
the speech arrives, the end frame and the postamble are seen (within 3 s of the
signal's end), the playout never runs dry. `2k4` 1200 on DS1 ½, 25 s talked: first
speech heard 8.4 s into the signal (the lead is 6.6 s), 57 speech frames, 2 fillers
(the backlog of the start-up is worked off). `3k` 1600 on DS1 ½, 50 s talked: first
speech at 6.9 s (lead 5.3 s), 157 speech frames, 14 fillers; at 1.155 times the
codec's rate the 5.3 s backlog takes 5.3 / 0.155 = 34 s to work off (derived), so a
25 s talk would send none.

*A fault found on the way:* the postamble that ends a live stream is asked about a
second into each block (Over structure, 5), and a DS1 or DS2 block at depth 2 is
shorter than that (0.69 s at DS1 ½ on `2k4`), so the block ended before the samples
for the question were in and the postamble was never reported: the stream still
closed on its end frame, but not on the postamble. The question now stays open
across such a block (`eot_pending`) and is answered when the samples are in. A block
longer than the postamble and its lags never takes that path: the live streams that
existed, DS4 ⅔ and DS4 ¾ from depth 1 up, have blocks of 1.1 s or more.

### CSK16 and CSK8 (2026-10-20)

CSK16 and CSK8 extend the CSK ladder at the fast end: 120 and 240 symbols a second
of 4 and 3 bits on `2k4`, so 240 and 360 info bit/s at rate ½ and 540 at ¾ for CSK8
(derived: 1920 / L symbols a second × log₂ L bits × the code rate; `decdsss modes`).
Nothing else in the air interface changed: the receiver already did every alphabet,
the header is CSK256 as for every CSK mode, and the header's alphabet code took two
of the free codes.

**AWGN** (table above; 24 transmissions a point, 0.5 dB steps): CSK16 needs 4.5 dB
Eb/N0 at all three rates and CSK8 5.0 to 5.5 dB, against 4.0 dB for DS4 ½: the
textbook trend, that noncoherent orthogonal signalling needs more Eb/N0 the smaller
the alphabet and approaches the Shannon limit as it grows.

**Moderate fading, frame loss (%)**, 2.4 kHz, depth 4, two blocks (8 frames), 128
transmissions a point, carrier offset 5 Hz and clock 10 ppm around which the trials
are spread (`decdsss sweep --mode csk8-3/4 --ebn0 6 30 4 --trials 128 --fading
moderate --offset 5 --clock-ppm 10`):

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

CSK16 ½ has no floor to speak of from 14 dB and CSK8 ½ under one per cent; CSK8 ¾
costs about 8 dB more Eb/N0 than DS4 ¾ to get there but then sits at under 1 % where
DS4 ¾ stays at about 3 %. So at the rates between CSK32 and DS4 the fast CSK modes
are floor-free options on a moderate HF path, at 0.5 to 1.5 dB more Eb/N0 on AWGN
and several dB more on fading. They are not better on every channel: frame loss at
14 / 26 dB Eb/N0 (the same sweep with `--depth 2 --trials 64`, ½ rate, 256 frames a
point):

| Channel | DS4 ½ | CSK32 ½ | CSK16 ½ | CSK8 ½ |
|---|---|---|---|---|
| moderate | 1.2 / 0.8 | 0 / 0 | 0 / 0 | 0 / 0 |
| flutter | 0 / 0 | 1.6 / 0 | 3.1 / 0 | 1.6 / 1.6 |
| poor | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| good | 6.6 / 2.3 | 2.3 / 0 | 3.5 / 1.6 | 10.2 / 0.8 |

On flutter fading, the fast Doppler that noncoherent detection is meant for, DS4 ½
is no worse than the CSK modes (measured above: the differences are a few frames of
256); the case for CSK is the lower floor on moderate and good fading, not flutter.

**The header stays CSK256.** A shorter header would save the start-up (the CSK64
header is 2.9 s against 8.5 s, as for DS4), and was measured for the fast CSK modes
(moderate fading, depth 2, 128 transmissions, Eb/N0 14 / 22 / 30 dB, frame loss %):
CSK16 ½ with the CSK256 header 0 / 0 / 0, CSK128 2.2 / 0.4 / 0.4, CSK64 2.3 / 1.2 /
1.2; CSK8 ½ 1.4 / 0 / 0, 5.1 / 3.1 / 3.1, 3.1 / 1.6 / 1.2. The shorter headers give
the timing loop less to start from (as measured for DS8, above), and cost the very
floor that is the point of these modes.

**CSK4 was built and is not offered.** An alphabet of 4 (2 bits in 4 chips, 480 info
bit/s at rate ½) decodes on AWGN from 6.0 dB Eb/N0, 2 dB above DS4 ½ for 14 % more
rate, and on moderate fading (depth 4, ½ rate) lost 16 % of its frames at 14 dB, 8.6
% at 18 dB and about 7 % from 22 dB up, against 0 to 1.6 % for CSK8 ½ and DS4 ½. A
path delayed by two chips overlaps half of a 4-chip symbol, so the neighbouring
symbol's Walsh code leaks into the decision (derived; not tested further). Its loss
also depended oddly on the interleaver (26 dB, 64 transmissions: 1.6 / 0.8 / 8.2 /
1.3 % at depth 1 / 2 / 4 / 8); that was not understood, and DS4 ½ beats it at nearly
the same rate in any case. The header's alphabet code 6 is left for it.

Not measured: `3k` and `500` for these modes (AWGN or fading), and what they do in
the presence of interference.
### Bi-orthogonal CSK (2026-10-20)

CSK has no high-SNR floor and its detector already follows successive peak phases, so
the bit CSK leaves unused is the sign of the Walsh code: BPSK on the code, detected
against the symbol before. `bcsk32` to `bcsk256` (`Family::BiCsk`, `decdsss modes`
lists them; prototyped on a branch and merged for v0.0.5).

**The mode.** A symbol takes log₂L bits for the code number (most significant first)
and then one bit for the sign: 0 keeps the sign of the symbol before, 1 turns it
over. A block's first symbol takes no sign bit and is sent positive, the reference
the second is judged against (so a block holds one bit fewer than whole symbols
and each block still decodes alone). Same symbol rate as CSK, one more bit a symbol, no
pilots. Rates on `2k4` at rate ½ (derived, `mode::tests`): BCSK32 180, BCSK64 105,
BCSK128 60, BCSK256 33.75 info bit/s against CSK's 150, 90, 52.5, 30; that is (log₂L +
1)/log₂L times the rate, 1.20, 1.17, 1.14 and 1.125. The same bits a symbol as the
next alphabet up at twice its rate (BCSK64 and CSK128: 7 bits, 105 against 52.5 bit/s).
It is sent in the version-2 header, whose 2-bit family field has room for it (Over
structure).

**The receiver.** The code bits are CSK's, unchanged (the log-Bessel metric and
max-log). Three things are new, all in `rx/payload.rs` and `rx/despread.rs`:

- *The sign bit's LLR* (`despread::sign_llr`) is taken from the two symbols' whole
  Walsh outputs, not from their decided codes. *Derived* (comment on the function):
  with the same channel gain h in two successive symbols the likelihood of a sign
  change d against noise is exp(−κA)·I0(κ|y₁ + d·y₂|) per finger for codes a and b; the
  posterior of d is the sum over all L² pairs. The pairs of the six largest codes of
  each symbol are summed outright; the rest of the pairs, where neither correlation is
  the signal, do not depend on d and sum to the product of the two single-symbol sums
  of exp(Λ) less the six-by-six block (Graf's addition theorem averages the Bessel
  function over the relative phase to a product of two). A symbol whose code is in
  doubt then has a sign LLR near zero instead of a confidently wrong one.
- *The carrier loop* cannot take the plain CSK product y[n]·conj(y[n−1]), whose phase
  the sign turns by π about half the time. It takes the product summed over the rake
  fingers (the fingers' own channel phases cancel in it) with the sign wiped by
  squaring: Σ z²/|z| has twice the phase step and no sign, and the angle is halved when
  it is applied. A decision-directed wipe (z times the sign of Re z) was the first idea
  and was not built: it turns every noise product into the right half-plane, where
  their sum looks 64 % coherent (derived: the mean of |cos| over a half turn is 2/π
  ≈ 0.64), above `FREQ_COHERENCE` (0.4), so the loop would take random steps at low
  SNR; a square has a random phase for noise and the existing gate turns it away.
  *Derived:* the squared phase wraps at ±π, so the step the loop can follow is ±π/2,
  half of CSK's ±π: the capture range is ±1/(4T) for a symbol time T = L/1920 s,
  ±15, ±7.5, ±3.75 and ±1.9 Hz for L = 32 to 256 (CSK: twice that).
- *A wrong code* (the question of the "previous index"): the sign is differential
  between neighbours, so a wrong code in symbol n spoils the signs of n and n+1 and no
  more, with no run of errors after it. Measured below. In the loop, a wrong code makes
  z noise, which the squaring turns away.

**AWGN, full receiver** (`decdsss sweep --mode … --ebn0 1.5 5.5 0.5 --trials 14
--offset 0 --clock-ppm 0`, 2.4 kHz, rate ½, depth 4, two blocks, 14 transmissions
(112 frames) a point, offset ±6 Hz and clock ±30 ppm spread over the trials; *measured*).
Frames delivered of 112:

| Eb/N0 | 2.5 dB | 3.0 | 3.5 | 4.0 |
|---|---|---|---|---|
| CSK32 / BCSK32 | 0 / 3 | 0 / 86 | 58 / 112 | 112 / 112 |
| CSK64 / BCSK64 | 0 / 10 | 4 / 106 | 105 / 112 | 112 / 112 |
| CSK128 / BCSK128 | 0 / 32 | 26 / 111 | 112 / 112 | 112 / 112 |
| CSK256 / BCSK256 | 0 / 25 | 17 / 104 | 94 / 112 | 112 / 112 |

Every BCSK size delivers everything from 3.5 dB; CSK from 4.0 dB (CSK128 also from
3.5 here, where the table above has 4.0 for it from the earlier run; one 0.5 dB step
and 14 transmissions do not tell them apart). The Eb/N0 at which half the frames are
lost, by straight lines between the points (*measured*, to about 0.1 dB): CSK 3.48,
3.26, 3.17, 3.25 dB and BCSK 2.82, 2.74, 2.65, 2.70 dB for L = 32, 64, 128, 256, so
BCSK needs 0.66, 0.52, 0.52 and 0.55 dB less Eb/N0 than the same L. *Derived:* a bit
that costs no energy lowers Eb/N0 by 10·log₁₀((log₂L + 1)/log₂L) = 0.79, 0.67, 0.58
and 0.51 dB at the same symbol energy; the measured gain is that less 0.13, 0.15,
0.06 and −0.04 dB. So the sign bit's own cost, against a free bit, is under 0.15 dB
at threshold; it is not a penalty on top of CSK. In the in-band SNR a mode needs the
two are about the same (BCSK −7.7, −10.1, −12.5, −15.0 dB at 3.5 dB against CSK's
−8.0, −10.3, −12.6, −15.0 at 4.0), so what BCSK buys is the 12.5 to 20 % more bit rate.
Against the equal-bits mode: BCSK64 (7 bits a symbol, 105 bit/s) needs 2.74 dB against
CSK128's 3.17 (7 bits, 52.5 bit/s), 0.43 dB less Eb/N0 for twice the rate; CSK128 is
3 dB more sensitive in the band (−13.1 against −10.1 dB at 3.5 dB) for half the rate,
which is the ordinary trade of chips for bits, not an advantage of either.

**Why the sign LLR must be soft** (genie start, payload only, 24 blocks a point,
frame loss; `DECDSSS_BICSK_SIGN`, a test-only switch; *measured*): BCSK64 at 3.0 / 3.5
dB, full rule 5.2 / 0 %, the decided pair plus the closed-form rest 8.3 / 0 %, the
decided pair alone (`naive`, no allowance for a wrong code) 100 / 96.9 %; BCSK256 2.1 / 0,
2.1 / 0 and 100 / 91.7 %. The sign decided from the decided codes alone is confidently
wrong whenever either code is, and the LDPC decoder is lost; summing the six largest
codes instead of one is worth a little (BCSK64, 3.0 dB). What a wrong code does to the
sign (genie, AWGN, BCSK64, six blocks of depth 4; hard errors of the sign bit, mean
|LLR| in brackets):

| Eb/N0 | codes right | both codes right | previous wrong | this wrong | both wrong |
|---|---|---|---|---|---|
| 2 dB | 65.5 % | 2.8 % (2.7) | 41.2 % (1.1) | 38.7 % (1.1) | 51.3 % (0.7) |
| 3 dB | 77.5 % | 2.3 % (3.8) | 37.5 % (1.4) | 36.4 % (1.4) | 53.9 % (0.8) |
| 4 dB | 88.2 % | 1.0 % (5.3) | 34.5 % (1.9) | 34.2 % (1.9) | 38.1 % (0.9) |

At threshold one symbol in five has a wrong code, and a sign next to one is wrong
about 35 to 40 % of the time (not 50 %: the true code is often the runner-up, which
the soft sum uses), with an LLR a third the size of a good one's, which is why the
decoder copes.

**Fading, full receiver** (`decdsss sweep --fading moderate --offset 5 --clock-ppm 10
--ebn0 6 22 4 --trials 32`, 256 frames a point; frame loss %; *measured*, CSK / BCSK):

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

Loss comes mostly in whole blocks of four frames (0.8 % of 512), so a difference of a
few points is a few blocks and not a result: at 10 dB BCSK32 (3.7 %) and BCSK256 (10.2 %)
read worse than CSK and BCSK64 and BCSK128 read better. Read as a whole BCSK is as
good as CSK at the knee and better below it, and showed no floor on moderate fading;
plain CSK128 did (3 to 8 % from 10 to 22 dB, in both runs), which was not looked into
and is not BCSK's to claim. Good fading, 32 transmissions (6, 10,
14, 18, 22 dB; slow fades take whole blocks, so this is noisy): CSK64 81.3, 18.4, 6.2,
0, 0 against BCSK64 79.7, 32.8, 0, 0, 0; CSK128 94.5, 26.6, 6.2, 3.1, 3.1 against BCSK128
78.5, 28.9, 4.7, 0, 0. Flutter fading (10 Hz spread, so the phase of neighbouring
symbols is largely unrelated and the sign bits carry little; 32 transmissions, 6, 8, 10,
12 dB): CSK32 93.8, 3.1, 3.1, 0 against BCSK32 55.5, 4.3, 0, 0; CSK64 93.0, 13.3, 3.1, 0
against BCSK64 66.8, 7.4, 6.2, 6.2. From 14 to 26 dB all four lose nothing. So BCSK is
better at 6 dB, level at 8 and, for BCSK64, a few blocks worse at 10 and 12 dB (6.2 %
against 3.1 and 0): noise-level, not a win. The sign LLR's size under flutter was not
looked at; the presumption is that it is near zero there, an erased bit that costs the
others nothing.

**The carrier** (genie start with the carrier `err` Hz off, AWGN, depth 2, two blocks,
frame loss; *measured*). At 8 dB Eb/N0 (six trials) BCSK256 loses nothing up to 1.5 Hz
and everything at 2.0 Hz, BCSK128 nothing up to 2.0 Hz and half at 3.0 Hz, CSK256 nothing
up to 2.0 Hz and half at 3.0 Hz, CSK128 nothing up to 3.0 Hz; at 4 dB BCSK256 loses
nothing up to 1.4 Hz and 20 % at 1.8 Hz (ten trials). That is the halving of the capture
range in the derived figures above, showing in the measurement (±1.9 Hz against ±3.75
Hz for L = 256; the half-loss points sit a little inside the derived ones). A start
error inside the range needs no loop: the sign bits are a ninth of the coded bits, a
wrong sign is a small error for the LDPC code, and the known-chip refinement after the
first decoded block re-learns the carrier for the rest, so with the loop switched off
(`DEBUG_FREEZE=bicsk_loop`, test only) the results are the same (at 4 dB and 1.8 Hz 20 %
lost with the loop and 5 % without, ten trials: nothing to choose). The loop matters
for a carrier that moves within a block: at 0.1 Hz/s of drift (1.9 Hz across a BCSK128
block of depth 2, derived), 8 dB, eight trials, BCSK128 loses nothing with the loop and
half its frames without it; BCSK256 loses half with it and half without (3.4 Hz across
its block, beyond ±1.9 Hz), and so does CSK256 (near its ±3.75 Hz).

**Slips** (`sync_slip_curve`, 1 to 50 ms cut or repeated in block 2, AWGN at 10 dB and
moderate fading at 20 dB, four seeds): BCSK64 gets 48 of 48 frames at every size on
both channels, as CSK64 does (the rewind's watch judges the decided code's power,
which the sign does not touch).

**The header code it took.** The prototype sat on the CSK family bit with spread codes
4 to 7, which CSK16 and CSK8 then took (4 and 5) on `main` before it was merged: eight
codes in that family and six wanted by CSK left two for four BCSK sizes. The way out,
taken at the merge, is the version-2 header above: a 2-bit family field paid for with a
bit of the session (0 to 15 for these modes). No build shipped the codes-4-to-7 form.
`framing::tests::bi_orthogonal_modes_go_in_the_version_2_header` pins the bits and
checks a CSK header forged as version 2 is not read.

**Round trip.** `rx::payload::tests::bi_orthogonal_csk_blocks_decode_on_a_clean_channel`
(BCSK32 ½, BCSK64 ⅔, BCSK128 ½, BCSK256 ¾); `decdsss tx --mode bcsk64-1/2` through
`decdsss channel` (−8.5 dB in the band with 3 Hz offset and 15 ppm; and −2 dB on
moderate fading) and `decdsss rx` gave a 300-byte file back byte for byte.

**Verdict.** Worth keeping, as a rung and on the merits. On every channel measured BCSK
did at least as well as CSK of the same L within the noise of 32 to 64 transmissions,
and below the knee clearly better; on AWGN it needs 0.5 to 0.65 dB less Eb/N0, the
same in-band SNR, for 12.5 to 20 % more bit rate. The sign bit has no measurable penalty:
what it costs against a free bit is under 0.15 dB at threshold, and a wrong code or an
unrelated phase turns it into an erasure instead of an error. The prices: about 230
lines of code and comment outside the tests (the soft sign LLR is the real work; the decided-code version of it fails
outright), a new header code (older builds skip the headers, which is also the
backward-compatible answer), the capture range of the carrier halved (BCSK256 tolerates
1.9 Hz of start error, so a header carrier estimate off by a hertz is the limit), a
phase that has to hold between symbols (fine here up to 10 Hz of Doppler spread), twelve
more entries in `Mode::all()` (the Transmit panel's third Spreading button). Limits of the
evidence: simulator channels only (Watterson), no recording off air, 14 transmissions a
point on AWGN and 32 to 64 on fading, rate ½ and `2k4` only. Not tried: using the
sign reference to improve the code decision itself (the first symbol's phase is a
coherent reference for the second, which a noncoherent code metric throws away), the 3 kHz
and 500 Hz profiles, rates ⅔ and ¾, and the CPU cost against CSK.

### A code-multiplexed pilot (2026-10-20)

Rory asked what more DS modes could add robustness, then how a code-multiplexed
pilot would look and whether it could regain lock without the preamble, and then
for it (Q&A: a new family beside DS-PSK, SF 8 to 64, β = 1/8, the reacquisition for
every family). `dsc8` to `dsc64` (`Family::DsCdm`; Chips and codes, Receiver chain).

**Why.** DS-PSK's pilots are one symbol in eight, so they sample the channel at
1/(8·T_sym): 30 a second for DS8 and 3.75 for DS64 on `2k4`, 6.25 and 0.78 on `500`.
A channel whose Doppler spectrum is wider than half that aliases, whatever the
smoothing (derived). The moderate Watterson channel is 0.5 Hz wide and flutter 10 Hz,
so DS64 on `500` (±0.39 Hz) cannot follow the first and DS16 on `2k4` (±7.5 Hz) not
the second. A pilot under every chip has the same energy a second for the same
overhead and no sampling limit: the estimate's bandwidth is the smoothing's choice.

**Measured** (`decdsss sweep`, whole receiver, rate ½, `2k4` depth 4 two blocks,
`500` depth 2 two blocks; ±3 Hz offset and 10 ppm on the fading channels, ±1 Hz on
`500`; 24 transmissions a point on AWGN and 32 on fading; frame loss, which counts
the frames of a transmission whose header did not decode; same build for both
families, commit 12c6cc1):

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

(Eb/N0 in dB; "no loss from" is the lowest point, in 0.5 dB steps, at which every
frame arrived. On flutter DS8 does
not need the help there, its pilots come 30 a second.)

- **AWGN.** 0.5 to 1 dB less Eb/N0 for no loss at every SF, on both profiles. The
  in-band SNR is about the same (`dsc` sends 8/7 the bits for the same signal, 0.58 dB,
  derived). The likely reason, derived: DS-PSK combines with a pilot-gain estimate
  smoothed by [1 2 1]/4, which carries 0.375 of a pilot's noise; at DS8's threshold a
  pilot's Es/N0 is about 3.4 dB, so the estimate is about 7.7 dB over its noise and
  costs coherent detection about 10·log₁₀(1 + 1/5.9) = 0.7 dB. `dsc`'s
  cross-validated triangle on a still channel is hundreds of symbols long and costs
  almost nothing.
- **Fast fading.** Flutter is the clearest result of the change: DS16 loses nearly
  everything at any SNR measured, `dsc` loses nothing from 15 dB. On moderate fading at
  `2k4` the two are level from 9 dB and `dsc` is better below (a third of DS8's loss
  at 6 dB, of DS16's too). On poor fading they are level within a transmission or
  two (`dsc` 1 to 2 more at 6 and 9 dB).
- **500 Hz, moderate fading.** DS64 delivers nothing at any SNR, as the pilot rate
  says it cannot (above). DSC64 delivers, and from 15 dB every transmission whose
  header decoded was delivered whole (17 of 32 headers and 60 of 128 frames at 15 dB;
  19 and 76 at 18): what is left is the header. DSC32 the same from 15 dB (28 and 112,
  27 and 108). The header decoded in 15 to 24 of 32 transmissions here whichever
  the payload family. That was the next thing to fix on `500`, and it turned out to
  be the preamble's end, not the header's alphabet: *The 500 Hz header on fading*
  below has the cause, the fix and these sweeps again.
- **Chunks.** The pilot chunks were 64 chips at first. On a genie start (AWGN,
  `2k4`, depth 2, two blocks, 24 transmissions, `debug_cdm_floor`), DSC64 ½ at 4.5 dB
  lost 22 of 96 frames with them, none with the carrier loop frozen
  (`DEBUG_FREEZE=cdm_loop`) and none with chunks of 512 chips; at 3.5 dB with 512, none,
  where DS64 ½ lost 14. So the chunks are eight symbols (`CDM_CHUNK_SYMBOLS`). On
  flutter that changed nothing measurable (DSC16 with 64-chip chunks, `DEBUG_CDM_CHUNK=64`:
  18.4, 3.1, 0, 0, 0 % at 9 to 21 dB against 23.8, 3.1, 0, 0, 0).
- **Round trip.** A 3000-byte file in DSC16 ½ (`decdsss tx`, 334 s), through
  `decdsss channel --snr 3 --fading moderate --offset 4 --clock-ppm 15` and `decdsss rx`,
  came back byte for byte (60 of 60 frames); the GUI decodes it with the new plots
  (`--wav … --plots channel,doppler`).

**Verdict.** Worth keeping, and the mode to use at SF 8 to 64 where DS-PSK would be:
never measurably worse but on poor fading by a transmission or two, 0.5 to 1 dB better
on AWGN, better below the knee on moderate fading, and it works where DS-PSK cannot at
all (flutter at SF 16, moderate fading at SF 32 and 64 on `500`). The prices: 8/7 the
symbols despread twice (two correlators a finger, and a Walsh transform of the main
finger for the Codes plot), a peak 0.5 dB higher with the 99.9th percentile unchanged,
the last free family code, about 400 lines outside the tests, and no G-RAKE. Limits of
the evidence: simulator channels only (Watterson, one or two paths), rate ½ only, the
3 kHz profile and rates ⅔ and ¾ not measured, 24 to 32 transmissions a point, and two
paths at most, so the pilot's leakage into the data through a second path (about 1/SF
of its power) was not measured on its own.

### Reacquisition (2026-10-20)

`rx::payload::tests::reacq_fade_curve` (ignored): a transmission of about a minute
of payload goes silent 15 s into it for `fade` seconds (50 ms raised-cosine edges),
the audio slips by `slip` ms at the middle of the silence (cut out when negative,
silence put in when positive), and the carrier moves by `step` Hz from there on;
then AWGN at 10 dB Eb/N0 with a 2 Hz offset and 20 ppm. Four seeds a case; frames
counted from the blocks that start two seconds or more after the fade ends. Run with
the search and with `DECDSSS_NO_REACQ=1` (which also gives the watch back its four
seconds); the same build.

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

(The frames counted differ between modes because a mode's blocks start at different
times; "of" is the same for the cells to its right in the row.) What it shows:

- Where the station comes back where the loops are, after a short fade or a long
  one, nothing changes: the slip search and the loops were enough before, and the
  search found nothing to move.
- It matters most where the receiver had no other way back. CSK64 on `500` lost all
  twelve frames after an 8 s fade with a 20 ms slip without it and none with it, and
  is better in every case with a slip or a carrier step; BCSK64 and DS8 on `2k4` lost
  half and a quarter of theirs after the 20 s fade without it, none with it.
- `dsc` mostly did not need it: the watch staying lost longer let the slip search
  find the slips, and its carrier loop pulled the 3 Hz steps. Its remaining losses
  on `500` after a carrier step (DSC16: 5 to 7 of 8, either way) are not the search's
  to fix.
- DS-PSK at a deep SF cannot follow a carrier step, with the search or without:
  DS64 on `2k4` and DS16 on `500` got nothing after a 3 Hz step. Their pilots are a
  quarter of a second apart (0.27 s for DS64 on `2k4`, 0.32 s for DS16 on `500`,
  derived), so a carrier 3 Hz off turns most of a cycle between two of them and the
  carrier loop cannot tell which way; the search's pilot symbols are too short (33
  and 40 ms) for a frequency bin narrower than its ±4 Hz reach, so it tries the
  track's own carrier only. DSC64 at the same place got every frame.
- A cost seen here: on `500` the slip search sometimes moved DS16 and CSK64 to and
  fro dozens of times in a transmission (up to 131 slips counted without the search,
  93 with it), with frames still delivered; it was there before the search and was
  not looked into.

`a_station_that_moved_in_a_long_fade_is_found_again` keeps one case as a default
test (DS8 and DSC8, 20 s, +30 ms, −3 Hz, the seed on which DS8 without the search
lost all eight frames after the fade).

### The 500 Hz header on fading (2026-10-20)

The weak modes' header (CSK256, rate-¼ n = 512 LDPC) decoded in only 15 to 24 of 32
moderate-fading transmissions on `500` (*A code-multiplexed pilot*), while DSC32 and
DSC64 delivered every transmission whose header decoded. The brief was a header that
decodes about as well as the payload without losing the weak modes' AWGN threshold.
The candidates were a shorter alphabet on `500`, noncoherent combining of sub-symbol
segments, and a repeated header. It turned out to be none of them: the header was not
the problem, the end of the preamble was.

**Measured first** (`rx::header::tests::header_alphabet_curve_500`, ignored: preamble and
header alone through the receiver's acquisition, preamble tracker and header
demodulator; 16 trials a point, in-band SNR; carrier offsets 1 ± 6 Hz and clocks 10 ±
30 ppm as the sweeps spread them; built at ae62abf). Headers decoded, in each alphabet
alone:

| Channel | Alphabet | −16 | −13 | −10 | −7 | −4 | −1 | +2 dB |
|---|---|---|---|---|---|---|---|---|
| AWGN | 64 | 0 | 1 | 16 | 16 | 16 | 16 | 16 |
| | 128 | 0 | 15 | 16 | 16 | 16 | 16 | 16 |
| | 256 | 3 | 15 | 16 | 16 | 16 | 16 | 16 |
| moderate | 64 | 0 | 0 | 7 | 11 | 13 | 13 | 15 |
| | 128 | 0 | 4 | 7 | 13 | 11 | 13 | 14 |
| | 256 | 0 | 5 | 8 | 12 | 11 | 15 | 15 |

Every alphabet lost about the same share on fading, CSK64's 0.16 s symbols included,
and kept losing it at +2 dB in-band, where a CSK256 symbol is about 27 dB over the noise
(derived: SNR × 500 Hz × 0.64 s). So it was not the symbol length. The carrier the
preamble handed over was within 0.25 Hz in every failure (a 0.25 Hz error costs a
0.64 s symbol 0.4 dB, derived: sinc²(0.16) = 0.92), and the true carrier in its place changed
nothing. The start was the problem: the failures' header starts were off by whole
preamble periods, 127 chips, from 9 periods early to 4 late. With the true carrier and
start, CSK256 decoded in 14 of 16 at −7 and −4 dB, against 12 and 11.

**Why the preamble ended in the wrong place.** The end was the B pair found from a
per-period ratio z = (p_B − p_A)/(p_B + p_A): the mean z over two periods, less the mean
over the three before, had to exceed 0.7 at a local maximum. In a period lost in a fade
both powers are noise, p_B/(p_A + p_B) of two equal exponentials is uniform, and so z
is uniform on ±1. Two faded A periods after strong ones then pass for the B pair three
times in four (derived: the pair's mean z need only exceed −0.3, and the sum of two
uniforms on ±1 exceeds −0.6 with probability 1 − 1.4²/8 = 0.755). On `500` the fading
is flat: the moderate channel's second path is 1 ms, 0.4 chip, away and gives no
diversity. Each path fades 10 dB under its mean about every 4 s, for about 0.38 s
(derived: Rayleigh level crossings at 2√π·σ_f·ρ·e^(−ρ²) a second, σ_f the RMS Doppler
spread, 0.25 Hz, and ρ² = 0.1; the mean fade (1 − e^(−ρ²)) over that), 1.2 preamble
periods of 0.32 s, and longer and deeper ones often enough. The 2.4 kHz profile has it
too, less often.

**The change** (receiver only; Receiver chain, items 2 and 3):

- *End of the preamble.* The period that best fits the whole pattern, twelve A then two
  B, by a generalized likelihood. Each period scores x − 1 − ln x for the template it is
  given, where x is that template's correlation power over the noise, maximised over the
  period's unknown fading gain, so a faded period scores nothing rather than a random
  ±1. The noise is the median of the weaker template's power over the periods so far,
  over ln 2. The B pair must score 2 nats of its own with B over A (noise alone passes a
  period 1.1 % of the time, derived: e^−4.5), and the fit must be at least the period
  before's and better than the two after. If no B pair ever stands out (it can fade away
  whole), the best-fitting period is taken at the end of the tracker's reach, provided
  the fit is 20 nats or more. Noise alone scores about 2 over the fourteen periods,
  derived: E[x − 1 − ln x]⁺ = e⁻¹ − E₁(1) = 0.15 for an exponential of mean 1. A wrong
  guess costs a header that fails its CRC, which a lost preamble costs anyway. The lock
  comes one period later than before (two periods of look-ahead instead of one), which
  delays nothing: the shortest header's chips are not all in until 2.9 s after its start
  on `2k4` and 13.8 s on `500`. `DECDSSS_OLD_PREAMBLE_END` brings the old test back for
  measurement.
- *Header tries a period either way.* If no alphabet decodes where the preamble put the
  header, all are tried again a period earlier, then a period later
  (`header::HEADER_SHIFTS`). One period out is the commonest miss left. A failed header
  then costs up to six more demodulations, and a header at the wrong start despreads to
  noise, so only the LDPC and the CRC can accept one.
- *The alphabets stay.* The weak modes keep CSK256 on every profile; its curve on fading
  after the change is below. The air interface does not change, so every build reads
  what this one sends and the reverse.

**Preamble ends** (`rx::preamble::tests::end_of_preamble_curve`, ignored: preamble and a
CSK256 header through acquisition and the tracker; 32 trials a point, the same offsets
and clocks; the end on a path is −1 to +3 chips from the first, which takes in the
second path at 1.9 chips on `2k4`; built at 960197e, main's slip-search fix 353a2db
included, the old test by `DECDSSS_OLD_PREAMBLE_END`). Ends on a path / a whole number
of periods out, old test → new:

| Profile | Channel | −16 | −13 | −10 | −7 | −4 | −1 | +2 dB |
|---|---|---|---|---|---|---|---|---|
| 500 Hz | AWGN | 9/6 → 9/5 | 26/2 → 28/0 | 32/0 → 32/0 | 32/0 → 32/0 | 32/0 | 32/0 | 32/0 |
| | moderate | 5/4 → 4/6 | 12/12 → 15/9 | 21/10 → 24/7 | 24/8 → 31/1 | 29/3 → 32/0 | 30/2 → 32/0 | 30/2 → 32/0 |
| 2.4 kHz | AWGN | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 | 32/0 |
| | moderate | 15/12 → 18/5 | 23/8 → 28/3 | 24/8 → 31/1 | 25/7 → 32/0 | 29/3 → 32/0 | 30/2 → 32/0 | 32/0 → 32/0 |

(The rest of each 32 had no lock or a lock off by a fraction of a period: 17 to 23 had no
lock at −16 dB on `500` with either test, which is the acquisition's limit there. At
−13 dB on 500 Hz AWGN, 4 locks with either test were off by a fraction of a period: the
preamble slip search, which `DECDSSS_NO_PREAMBLE_SLIP` turns off. That search's issue,
not this one's.)

CSK256 on the moderate channel with the new end (the alphabet curve again, on the
new end without the header tries, which the curve does not use): 0, 6, 15, 15, 16, 16 and 16 of 16 from −16 to +2 dB, against 0, 5, 8, 12, 11,
15 and 15. CSK128 got 0, 5, 14, 16, 16, 16, 16 and CSK64 0, 0, 6, 14, 14, 15, 16. On
AWGN, 256 was unchanged (3 at −16 dB, 15 at −13, 16 from −10), 128 was 15 at −13, and
64 got none at −13. So CSK256 decodes on fading as well as either shorter alphabet or
better, and holds the AWGN threshold that 64 cannot.

**The whole receiver** (`decdsss sweep --profile 500 --mode dsc32-1/2` and `dsc64-1/2`,
`--depth 2 --blocks 2 --fading moderate --ebn0 9 18 3 --trials 32 --offset 1 --clock-ppm
10`; the same seeds in every column; ae62abf is the build the *A code-multiplexed pilot*
table came from; "main" is main at ac25ed2, which has the slip recovery, measured as this
branch's build with `DECDSSS_OLD_PREAMBLE_END`, which leaves it main's receiver; "new"
is c996087). Headers decoded of 32, and frame loss:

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

The new end alone, without the tries a period either way (the same build less them),
gave DSC32 30, 32,
30 and 32 headers and DSC64 24, 25, 27 and 29, so the tries add 1 to 5 headers a point on
DSC64. Of the five DSC64 headers that build still lost at 15 dB
(`sim::tests::debug_header_loss`), two locked a period out (one early from the fallback,
one late), two locked right and failed the LDPC, and one was not traced.

**AWGN and 2.4 kHz kept** (`decdsss sweep`, main against new as above):

- DSC64 ½ on `2k4`, AWGN, depth 4, 24 transmissions: no frame lost at 3.5, 4.0 or
  4.5 dB with either.
- DSC64 ½ on `500`, AWGN, depth 2, 24 transmissions, 3.5 to 5 dB (−15.5 to −14 dB
  in-band): headers 9, 9, 16 and 19 with main, 10, 10, 17 and 22 new; frame loss 87.5,
  75.0, 44.8 and 35.4 % with main, 90.6, 70.8, 40.6 and 27.1 % new. The weakest mode on
  `500` is limited at its AWGN threshold by acquisition and the header on both builds,
  not by this change.
- DSC16 ½ on `2k4`, moderate fading, depth 4, 32 transmissions, 6, 9 and 12 dB: the
  same on both, every header and 4.69, 1.56 and 0 % frame loss.

**Verdict.** The 500 Hz header problem was the end of the preamble, and the fix is in
the receiver. From −4 dB in-band, DSC32's headers now decode in every moderate-fading
transmission and it loses no frame. DSC64's headers decode in 29 or 30 of 32 at −7 to
−1 dB, against 20 to 26 on main. There the header costs 2 or 3 transmissions in 32 and
the payload, once the header is in, 1 to 3 more (in frames, four a transmission):
about level, which was the aim. CSK256
stays, measured on `500` as no worse than 64 or 128 on fading and the only one of the
three that decodes at −13 dB on AWGN. No AWGN threshold was lost. The air interface is
unchanged, so nothing breaks between builds; an older receiver keeps the old end test
and simply loses more headers on fading. Limits of the evidence: the moderate channel
only (not poor or flutter, nor 3 kHz), 16 to 32 trials a point, and at −10 dB on `500`
the payload, not the header, is what is left.

### Not yet measured

The 3 kHz profile for `dsc`, `dsc` at rates ⅔ and ¾, and the reacquisition on fading
channels (only silence, slips and carrier steps on AWGN were measured); the new end
of the preamble on poor and flutter fading and on the 3 kHz profile (only AWGN and
the moderate channel were measured, *The 500 Hz header on fading*); the 3 kHz and 500 Hz profiles on fading (DS2, DS1, CSK16, CSK8 and bi-orthogonal
CSK included); bi-orthogonal CSK at rates ⅔ and ¾; flutter fading beyond the
points above; the voice modes on fading beyond the Codec2 1200 and 1600 points
under *Faster voice*; the effect of in-band interference; two stations at once
beyond the functional test in `rx::tests` (equal levels, different codes, 12 s
apart); anything on a real transmitter or a real Linux machine (CAT and PTT
keying, the rig strip's dial and mode reads, the waterfall ID, PipeWire and ALSA
streams).
