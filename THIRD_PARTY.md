# Desktop audio dependencies

PureDub application source is MIT-licensed. Dependencies keep their own licenses.

- [mp3lame-encoder 0.3.0](https://github.com/DoumanAsh/mp3lame-encoder) and [mp3lame-sys 0.2.0](https://crates.io/crates/mp3lame-sys) provide the desktop MP3 encoder under LGPL-3.0. License texts are in `licenses/`.
- The bundled [LAME](https://lame.sourceforge.io/) encoder has its own LGPL notices, copied into `licenses/LAME-COPYING.txt` and `licenses/LAME-LICENSE.txt`. No LAME source was modified.
- [minimp3 0.6.1](https://github.com/germangb/minimp3-rs) is MIT-licensed and decodes finished MP3 files for structural validation.
- Lofty (MIT/Apache-2.0) writes audio tags. The shared puredub-core library retains its own dependency notices for FLAC encoding and verification.
- The Windows capture helper's NAudio license remains in `capture/vendor/NAudio-LICENSE.txt`.

Cargo.lock records the exact dependency versions. `cargo build --locked --release`
rebuilds the desktop executable, including the statically linked encoder, from
the application and dependency sources. Modified compatible encoder dependencies
can be selected through Cargo patches and the executable rebuilt. When distributing
binaries, include these notices and the corresponding source/rebuild materials
required by their licenses; the application's MIT license does not replace them.
