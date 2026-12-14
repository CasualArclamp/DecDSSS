<!-- made by CasualArclamp -->
# Reception statistics for a radiogram page

A radiogram page is an HTML file that a station sends at the end of a broadcast. The
page can show how well the listener received it. The receiver writes the numbers to a
JavaScript file beside the page. The page loads that file again each second.

The idea is from [EasyDRF](https://github.com/DazDSP/EasyDRF) by Daz Man
(`Logging.cpp`). The pages of the [RNEI-RRR broadcasts](https://dazdsp.org/tech/RRR/index.html)
use it. DecDSSS writes the same line as EasyDRF. Thus those pages work with DecDSSS
with no change. DecDSSS also writes a second object with more data.

The code is in `crates/decdsss-link/src/rxstats.rs`. The CLI (`decdsss rx`) and the GUI
write the files to the folder of the received files.

## Which files get statistics

The rule is that of EasyDRF. The name of the file must start with `RNEI`, `RCAR` or
`SWRG`, in capital letters.

| Received file | Statistics file | Objects |
|---|---|---|
| `RNEI31.html` | `RNEI31.js` | `data00`, `decdsss00` |
| `RCAR-x.htm` | `RCAR-x.js` | `data00`, `decdsss00` |
| `SWRG-123-07.jpg` | `SWRG-123.js` | `data00` to `data20`, and `decdsss07` |

- For `RNEI` and `RCAR`, the name of the statistics file is the name on disk with `.js`
  in place of the extension. A page loads the file that has its own name.
- If a file of that name is there already and has the same bytes, DecDSSS keeps the
  name. A carousel sends a file again, and a page finds its pictures by name.
- If the file there has different bytes, DecDSSS saves the new file as `NAME-1.html`.
  The statistics then go to `NAME-1.js`.
- For `SWRG`, the two digits after the last `-` are the object number (0 to 29).
- A last `.lz` in the name is ignored.

## When the file is written

- The receiver knows the name when the first data frame of the file decodes.
- From then on, the receiver writes the file again after each block.
- The receiver continues after the page is saved, until the station stops. The end
  mark of the station ends all its files (`time.ended`). A page that
  loads the file each second thus shows live numbers.
- A page that did not arrive complete also has a statistics file (`ok:0`).
- The receiver writes a temporary file and renames it. Thus a page never reads half of
  a file.

## The EasyDRF object

```js
data00={ok:1,SNRav:9.6,SNRmax:12.1,ts:168,gs:168,ps:168};
```

| Field | EasyDRF | DecDSSS |
|---|---|---|
| `ok` | 1 when the file is saved | the same |
| `SNRav` | average SNR, dB | mean of the in-band SNR of each block, dB |
| `SNRmax` | maximum SNR, dB | in-band SNR of the best block, dB |
| `ts` | total segments | frames in the transmission, data and coded |
| `gs` | good segments | frames that decoded |
| `ps` | position | one more than the number of the newest frame |

The in-band SNR is the signal power divided by the noise power in the occupied band.
It is the nearest quantity to the SNR that EasyDRF shows. The mean is a mean of dB
values.

DecDSSS adds coded frames, and any `need` frames rebuild the file. Thus `ok` can be 1
while `gs` is less than `ts`.

## The DecDSSS object

```js
decdsss00={v:1,rx:"DecDSSS 0.0.13",file:"RNEI31.html",saved:true,bytes:16264,
call:"RNEI",session:0,mode:"DS2 3/4",depth:4,band:"4 kHz RNEI",bitrate:2100.0,sources:[""],
snr:{av:1.1,max:3.9,min:-1.8,last:-0.8,es:5.1,ebn0:3.9,needs:4.0,measured:false,margin:-0.1},
carrier:{av:0.02,min:-0.11,max:0.18},paths:{av:1.0,max:1},
frames:{total:64,good:41,lost:23,need:51,pos:64,rebuilt:0,map:"ggggxggxxx..."},
time:{first:6.7,last:31.4,written:1796809154,ended:true},
hist:{t:[...],snr:[...],carrier:[...],paths:[...],good:[...],lost:[...],src:[...]}};
```

| Field | Meaning |
|---|---|
| `v` | version of this object (1) |
| `rx` | name and version of the receiver |
| `file`, `saved`, `bytes` | name on disk, whether the file is saved, its length |
| `call`, `session` | callsign and session number from the header |
| `mode`, `depth`, `band` | mode, interleaver depth and band, as text |
| `bitrate` | information rate of the mode, bit/s |
| `sources` | the recordings or sideband branches that gave blocks (`usb`, `lsb`, `sync`, `env`); one empty name for live audio |
| `snr.av`, `max`, `min`, `last` | in-band SNR of the blocks, dB |
| `snr.es`, `snr.ebn0` | mean Es/N0 and Eb/N0, dB |
| `snr.needs` | Eb/N0 that the mode needs, dB; `measured` tells if that is a measurement |
| `snr.margin` | `ebn0` minus `needs`, dB |
| `carrier` | carrier offset of the blocks, Hz |
| `paths` | number of rake fingers (propagation paths) |
| `frames.total`, `good`, `lost` | frames in the transmission, decoded, and not decoded |
| `frames.need` | number of frames that rebuild the file |
| `frames.pos` | one more than the number of the newest frame |
| `frames.rebuilt` | data frames that did not arrive and that the coded frames made again |
| `frames.map` | one character for each frame: `g` good, `x` lost, `r` made again, `.` not yet sent |
| `time.first`, `last` | time of the first and the newest block, seconds of audio |
| `time.written` | time of this file, seconds since 1970 |
| `time.ended` | the station sent its end mark |
| `hist` | one entry for each block: time, in-band SNR, carrier, paths, good and lost frames, and the index into `sources` |

A frame that decoded from one source stays good when a different source loses it.

A short last block of a pass has fill frames. They are not counted.

## A page with pictures: the carousel

A station can send a page and then its pictures:

```
decdsss tx RNEI-demo.html --with RNEI-demo-1.jpg --with RNEI-demo-2.jpg --repeat 2 --call RNEI --profile rnei --mode ds2-3/4 -o show.wav
```

- Each file is a transmission of its own, with the next session number.
- With `--repeat N`, pass 1 of all files goes first, then pass 2 of all files. Each
  later pass has new coded frames. Thus a listener who lost a part of a file gets
  the missing frames in the next round.
- A file goes as it is. The name and the bytes do not change.
- Each picture whose name starts with `RNEI` gets its own statistics file.

## The `.rnei` file: one file that sets up the transmit side

**RNEI maker** is a small program of its own that makes a `.rnei` file from a page,
its pictures and the transmit settings. It does not transmit. It is in its own
repository, [RNEI-Maker](https://github.com/CasualArclamp/RNEI-Maker), and makes files
for DecDSSS and for [DecHAMDRM](https://github.com/CasualArclamp/DecHAMDRM). It can also
make the pictures smaller (AVIF or WebP) to fit an air time.

`decdsss pack` does the same work on the command line.

### A page that was saved from a browser

Do not use "Save page as" in a browser to get a radiogram page, if you can get the
file itself. A radiogram page starts with a script that gives `data00` its first
value. The page then removes that script, so the copy that a browser saves has no
first value. The script of that copy stops with an error, and no animation runs.

The RNEI maker and `decdsss pack` find such a page and put the first value back in the
copy that goes into the `.rnei` file (`carousel::repair_page`). The maker shows
*repaired* beside the page. Your file on disk does not change. The person who makes the radiogram does this one time. The person at the
transmitter loads the file and sends it.

```
decdsss pack RNEI31.html
decdsss tx RNEI31.rnei -o show.wav
```

- `pack` adds the pictures by itself. It looks in the page for the names of files
  that are in the same folder. `--no-scan` stops this. More files can follow the page
  on the command line.
- The defaults are those for RNEI: callsign `RNEI`, profile `4k`, mode `ds2-3/4`, depth
  4, 2 passes, 25 % coded frames. Each has an option (`--call`, `--profile`, `--mode`,
  `--depth`, `--repeat`, `--parity`, `--resync`, `--wfid`).
- `pack` prints the size of each file on the air and the time of the transmission.
  It also tells if a name does not start with `RNEI`, `RCAR` or `SWRG`, because such
  a file gets no statistics.
- `decdsss tx FILE.rnei` uses the settings in the file. `--call`, `--profile`, `--mode`,
  `--depth`, `--repeat`, `--parity` and `--resync` on the command line are ignored.
- In the GUI, *Choose…* in the Transmit panel takes a `.rnei` file. The file sets the
  callsign, bandwidth, mode, depth, passes and coded frames. You can change them
  before you send.

The format is text lines, an empty line, then the bytes of the files:

```
RNEI 2
modem=decdsss
call=RNEI
profile=4k
mode=ds2-3/4
depth=4
repeat=2
parity=25
resync=60
wfid=0
file=8681 4668a090 RNEI-demo.html
file=8777 62d0cbf7 RNEI-demo-1.jpg

(8681 bytes, then 8777 bytes)
```

A `file` line has the length, the CRC-32 in hexadecimal and the name. The loader
refuses a file that is cut short or damaged.

DecDSSS and DecHAMDRM share this format (version 2). The `modem` line tells which
program sends the file (`decdsss` or `hamdrm`). Each program refuses the file of the
other modem with a message that names it. DecDSSS still reads a version 1 file
(first line `DECDSSS-RNEI 1`, no `modem` line). The code is in
`crates/decdsss-link/src/carousel.rs`.

## The example page

[radiogram/RNEI-demo.html](radiogram/RNEI-demo.html) is a page that Daz or a different
author can copy. It has three demo pictures.

- A bar at the bottom shows one tile for each picture. A tile shows the percentage
  while the picture arrives, and the picture when it is saved.
- A click on a tile shows the picture in the page, with its numbers and frame map.
- The *Report* tile lists the numbers of all files. The report opens by itself when
  the station stops.
- The page loads `NAME.js` of each file in turn, four files a second. Each file sets
  the same two objects, so the page loads one file at a time.
- The page also works with EasyDRF, which gives `data00` only, and with DecHAMDRM,
  which writes `dechamdrm00` with the same fields.
- `PICS` at the top of the script is the list of the pictures.

`decdsss rx` prints the same list of all files when it stops. The GUI shows it as
the *Report* table below the received files, and updates it while the station sends.

[radiogram/RNEI-anim.html](radiogram/RNEI-anim.html) is a second test page: CSS and
JavaScript animations in one file of 8 kB (3 kB on the air, measured). It needs no
pictures. It shows the reception numbers in a bar at the bottom.

*Measured* (2026-12-09): the page and three pictures (39 kB), two passes on `4k` DS2 ¾,
through noise with a slow fade from +4.8 to −0.4 dB in-band SNR. All four files were
saved with 77 % of the frames good. The page in a browser showed the pictures, the
frame maps and the report.

All text from the air (callsign, file name) is escaped in the file.
