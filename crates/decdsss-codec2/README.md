# decdsss-codec2

Codec2 (David Rowe, <https://github.com/drowe67/codec2>) for DecDSSS voice, with
a small safe Rust wrapper (`Codec2`, `Mode`, `pack_frames`/`unpack_frames`).

The C core in `c/` is **Codec2 at commit `9f5e2deebcdf702ae9fd71785879891bc38d2f4e`
(2023-07-16)**. This is the last commit before upstream removed the 450 and
450PWB modes. 450 bit/s is the only mode that fits the 2.4 kHz channel with
margin. 700C needs the 3 kHz profile.

Licence: **LGPL-2.1** (`c/COPYING`). The sources keep their copyright headers.
GPL-3.0-or-later code in the style of DecSAT can link LGPL-2.1 libraries. A new
link is possible because the build makes this crate from source.

## Changes to the upstream sources

The changes are only those that a build with MSVC makes necessary.
`vendor_codec2.py` makes them. Run it with a checkout of that commit and a built
`generate_codebook`.

- MSVC does not have C99 variable-length arrays. Thus `VLA(type, name, n)`
  (`c/decdsss_vla.h`) declares them. On gcc/clang this is a true variable-length
  array. On MSVC it is `_alloca`.
- The one two-dimensional array (`levinson_durbin`) is flat. `M` is an enum where
  the code always sets it to 4.
- The codebooks (`c/codebook*.c`) are the output of the upstream
  `generate_codebook` from `src/codebook/*.txt`. The script generated them one
  time.
- The crate includes only the files that the speech modes need (no
  OFDM/FreeDV/LDPC).

## Things to know

- For speech that is almost noise, the decoder gets random phases from one
  generator for the full process (`codec2_rand`). Thus two decodes of the same
  bits give the same speech, but the samples are not the same.
- Do not decode from more than one thread at the same time.
- Voice uses 8 kHz, 16-bit mono speech.
