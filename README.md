# PureDub

**Faithful tape capture. Tracks made simple.**

![PureDub icon](assets/puredub.png)

A Rust desktop workbench for turning cassette and vinyl recordings into named, tagged FLAC archives or MP3 listening files. Application source and original artwork are MIT-licensed; dependency licenses remain their own. See [THIRD_PARTY.md](THIRD_PARTY.md), including the LGPL MP3 encoder components.

## Current preview: 0.1.0

- Windows/macOS GUI built with egui/eframe in Rust; Windows ASIO capture uses a bundled NAudio helper.
- Windows recording setup: live left/right peak meters, clipping and balance guidance, repeatable 10-second listening samples, manual level lock, and untouched stereo 24-bit/48 kHz WAV recording.
- Search MusicBrainz cassette or vinyl editions, or use a CD track list as a reference when the edition is missing.
- Import mono/stereo 16-bit or 24-bit integer PCM WAV (8–192 kHz, RIFF WAV up to approximately 4 GiB; FLAC export through 96 kHz).
- Waveform navigation and 10-second playback; audition across a proposed cut.
- Editable titles, durations, side assignments and millisecond start positions.
- Suggest boundaries from published durations, optionally searching ±8 seconds for a sustained quiet region. Suggestions always need listening review.
- Save/reopen a side project, referencing the original recording. Unsaved edits are marked, with a save/discard/cancel prompt before switching recordings, opening projects or closing. Failed loads preserve the current session.
- Export one side to a **new** folder of numbered, tagged FLAC or MP3 files with a project copy. FLAC is verified sample by sample; lossy MP3 is decoded to check format and duration. No overwrites, normalization, resampling or fades. Failed exports retain partial files and explain where they are.

Album artwork retrieval, fingerprinting, float-WAV/FLAC import, zoomable waveform and signed installers are not implemented yet. Live capture currently requires Windows and an installed ASIO interface driver with two inputs at 48 kHz. macOS and Android still use WAV import. This is an early preview, not a production archival tool.

## Recording level setup (Windows)

Open **Set levels**, find your audio inputs, select the interface's ASIO driver and start the check. Inputs 1 and 2 become left and right. Play a loud section, adjust the player's volume and interface gains, then reset the peak check after each adjustment. A suggested peak range of **−18 to −6 dBFS** leaves room for louder passages; it is guidance, not automatic gain control. A difference over 6 dB prompts a connection/gain check, since some recordings also have natural stereo differences.

Capture a fresh **10-second sample** whenever needed and listen through headphones to avoid feedback. Monitoring does not route the input to speakers. Locking requires at least ten seconds of stereo signal without clipping or peaks above −1 dBFS; the recommended target can be overridden by your decision. **Lock in these levels** records your check, not the physical knob positions. No hardware setting is changed. If clipping appears after locking, setup unlocks for another check. The app continues to flag clipping during a take without interrupting it.

Once locked, continue to **Choose output**, then **Record**. Stop and rewind the tape or cue the record. Choose a new WAV filename with **Start side recording**; wait for **Recording — start playback now** before starting playback. **Stop and open recording** finalizes the WAV and opens Review tracks, with the normal unsaved-project prompt. A take stops automatically after two hours, below the standard RIFF WAV size limit. Existing files are protected. The adjacent `.levels.json` stores the pre-recording level check. It does not certify the levels of the entire take.

The helper and NAudio 1.10.0 .NET Framework assembly are embedded in the executable and extracted into a unique local temporary directory. It uses Windows PowerShell 5.1 and .NET Framework included with Windows; no PowerShell 7 installation is needed. It does not download or install software at runtime. Test samples remain there for this session; side recordings go to your chosen destination. Disconnects and buffer overruns stop capture with an error and finalize the partial WAV; disk errors retain any partial file and attempt to finalize its header. Do not unplug the interface or change driver settings while recording. Capture is local; no audio is uploaded. NAudio 1.10.0's Microsoft Public License is in `capture/vendor/NAudio-LICENSE.txt`.

Developers can run `pwsh -File scripts/check-capture.ps1` for the optional real-interface check. The test runner uses PowerShell 7; the app helper uses built-in Windows PowerShell. It captures a 10-second sample and a short take into a fresh temporary directory and checks stereo format, finalization and overwrite protection. See [capture/VALIDATION.md](capture/VALIDATION.md) for the checked scope.

## Six-screen workflow

1. **Identify** — Choose cassette/vinyl and a new recording or existing WAV. Enter album details, search for the edition, or use a CD reference. Confirm the track list and assign A/B from the sleeve in Track list & sides. Unknown labels remain `?`.
2. **Set levels** — Connect the input, check loud passages, listen to repeatable samples, and accept the levels. Continue requires a valid level lock.
3. **Choose output** — Pick FLAC or MP3, MP3 quality (192/256/320 kbps), and a destination. MP3 accepts 32/44.1/48 kHz source WAVs; 24-bit input is converted to 16-bit before lossy encoding. No automatic gain, noise reduction or normalization is applied.
4. **Record** — Follow the rewind/cue checklist, start a new WAV, then press Play only when the recording message appears. Navigation is locked during a sample or take. Stop finalizes the WAV and opens Review tracks.
5. **Review tracks** — Suggest cuts under Advanced when reference durations are available, then audition each boundary. Check titles, side assignments and leading/trailing trims. Continue using the fixed button at the bottom.
6. **Validate & save** — Check cut readiness, output format and destination. Save a project copy or export, validate and save the tracks. A successful export includes a project copy; existing exports are protected. Back returns to track review without losing edits.

The numbered step bar and Back/Continue preserve work. Existing WAVs skip levels and recording; opened projects go directly to Review tracks. Output settings can be changed before export. Settings persist while moving between screens in the current session; reopening a project requires choosing the destination and output again.

Changing A/B changes which track rows are exported, **not** which WAV is loaded. The imported source filename is always shown. Keep original WAVs at their saved paths. Saving a project requires a new filename; existing project files and export folders are protected against overwriting.

Album lookup accepts a few complete words from the title (for example **Bizarre Ride**); the full title is not required. Artist is optional and narrows the results. Search is explicit, not sent on every keystroke. Results show artist and edition details; choosing a successfully loaded result fills the full title and artist for tags. MusicBrainz matches words/phrases rather than arbitrary fragments inside a word; see its [release search documentation](https://musicbrainz.org/doc/MusicBrainz_API/Search/ReleaseSearch).

If **Search cassettes** cannot find your edition, choose **Try CD track list**.
CD results are labeled as references: titles, order, bonus tracks and lengths
may differ from your cassette. Select a CD edition and use its medium to import
titles and available reference durations. Missing lengths stay Unknown; starts
stay unset, and all CD tracks have side `?`. In **Identify > Track list & sides**
(or **Review tracks > Advanced > Edit track details**),
All album tracks is enabled for this import: assign A/B from the cassette sleeve
and check the order before suggesting cuts. Existing cassette years are retained
when loading a CD reference. Replacing an existing track list still requires
confirmation and is reversible with Undo.

## Navigation and progressive disclosure

The five-step bar is the main navigation. **Project** holds Import side WAV,
Open project and Save project copy. Undo/Redo and unsaved state remain visible;
the same unsaved-change prompts and active-recording guards apply.

Identify shows Album lookup beside Track list & sides, each with one full-height scroll area. Narrow windows use one stacked scroll area. Cut timing stays in Review. Set levels shows controls
when they become usable: sample listening after a sample exists, its stop action
during playback. Record owns the take controls after levels are accepted. **Input details**
retains driver/channel/format information, live and held peak measurements,
clipping counts, elapsed check time and disconnect. Clipping warnings and lock
requirements remain visible even with this section closed. Capture format,
commands, state and file-protection behavior are unchanged.

Export summarizes the selected side, number of tracks and source audio format
in a labeled block before the selected-format export action. FLAC retains its
sample comparison; MP3 is checked by decoding format and duration.

## Reviewing and correcting cuts

Opening a side project selects its first track and shows only that side's rows,
while retaining album track numbers (for example 09–16 on Side B). The current
side's track list sits beside the selected-cut waveform. Album metadata and
MusicBrainz lookup live on **Identify**. **Edit album details** returns there.
Selecting another side does not load another WAV. The recording filename stays
visible.

Use **Previous track / Next track** or select a track from the list. **Listen
across cut**, **Repeat**, **Stop**, **Move start earlier** and **Move start later**
remain visible beside the detailed waveform. The earlier/later buttons move
100 ms per click. **First track begins** is visible on the first track and
**Side ends** on the last. Playback begins only when requested; cut audition
plays three seconds before and after the cut, clamped at the recording edges.

**Advanced** retains all secondary controls. **Recording overview** shows the
whole side. **Fine adjustment** contains 2-, 8- and 30-second spans, centering,
exact cursor/Seek controls, 10-second playback, ±10/100 ms nudges and **Set cut at
cursor**. **Edit track details** contains titles, sides, reference durations,
exact starts, add/remove and **All album tracks**. **Suggest track starts**
contains the offset, side end, nearby-quiet option and automatic suggestions.
The detail reads only the local region in bounded chunks on a background thread.
Keyboard controls remain available: **Alt+Shift+Left/Right** nudge the start
by 10 ms and **Alt+Left/Right** move the cursor by 10 ms. Nudges and **Set cut at
cursor** keep the cut within its neighboring starts. Free-form start fields
remain editable and export validates them.

**Undo / Redo** restores project edits including track removal, replacement,
metadata, starts and side assignments (up to 100 edit groups). Consecutive
typing in a field is grouped. History is scoped to the loaded recording and
is reset on import/open; it is not saved into version-1 project JSON. Text
editors retain their own editing shortcuts; Ctrl+Z / Ctrl+Shift+Z operate on
the project when no text control has focus. Replacing an existing track list
or set of suggested starts also explains its scope before proceeding.

Recording setup hides the unrelated release panel. Meters distinguish **Live**
levels from **Since reset** peaks, historical clipping is explicit, and a visible
message explains exactly why the level lock is unavailable. Secondary text is
at least 14 logical pixels; editable track fields expose their row/column names
through AccessKit. Native screen-reader completion still requires validation.

## Build

For the native Android import/edit/export preview, see
[android/README.md](android/README.md). It includes manual editing, optional
MusicBrainz lookup, waveform/cut previews, project save/reopen, and verified FLAC
export through Android's document picker. Android CI builds an APK from
`.github/workflows/android.yml`; device evidence and current limits are recorded
in [android/VALIDATION.md](android/VALIDATION.md).

Install stable Rust and the platform C/C++ build tools (MSVC on Windows; Xcode command-line tools on macOS).

```sh
cargo run
cargo test --locked
cargo build --release --locked
```

Windows executable: `target/release/puredub.exe`. macOS executable: `target/release/puredub`. A prepared GitHub Actions template is in `ci/desktop-build.yml`: it builds/tests both platforms and packages a Windows ZIP and an unsigned macOS `.app` ZIP. It is **inactive** because the publishing GitHub login lacks workflow scope; move it to `.github/workflows/build.yml` with appropriately authorized credentials to enable it. macOS builds and real-hardware testing have not yet been verified. macOS signing/notarization is not provided. No Python, Node or external FFmpeg is needed to run the app. An optional WAV or PureDub project path can be supplied as the first command-line argument.

## Fidelity and privacy

An analog cassette cannot be extracted bit-perfectly like a CD. PureDub can preserve the **captured PCM samples**, without claiming they exactly reproduce the original tape. Every exported FLAC is decoded and compared sample-by-sample after tagging, before success is reported. Tests cover 16-bit and 24-bit full-scale signals, contiguous cuts, tagging and overwrite protection. The fixed predictor in flacenc 0.5.1 is disabled for 24-bit audio because its cost estimate failed on full-scale transients; LPC and verbatim fallback remain available. No noise reduction, Dolby decoding or speed correction is applied. Your player, alignment, tape condition and ADC determine capture quality.

Audio remains local. Only explicit release searches/lookups contact MusicBrainz over HTTPS with an identifying User-Agent and at most one request per 1.1 seconds per app instance. Hyperlinks open external websites. MusicBrainz edition metadata may be incomplete or inaccurate; review it. Metadata attribution: [MusicBrainz](https://musicbrainz.org/doc/About/Data_License).

Import scans WAV audio in bounded chunks and retains compact waveform/quiet-region summaries. Previews read only the requested region; FLAC export writes and verifies bounded chunks. Keep the source WAV unchanged while open. Busy work runs off the UI thread; keep the app open until it completes. No background service, telemetry or account requirement.

## Development

The reusable libraries now live in independent MIT-licensed repositories:

| Repository | Responsibility |
|---|---|
| [puredub-core](https://github.com/bclark/puredub-core) | Offline WAV analysis, project data, cut suggestions, tagged FLAC export and sample verification |
| [release-metadata](https://github.com/bclark/release-metadata) | Common metadata types and an optional MusicBrainz adapter; other providers can implement its public trait |
| This repository | Existing desktop interface, file dialogs, playback and conversion from provider results into editable projects |

Core has no dependency on metadata services. Manual titles, durations and cut
positions work without making a release search. The desktop app currently enables
MusicBrainz; additional provider selection belongs to future client work. An
Android preview is available in [android/](android/README.md), using a native
Kotlin interface and an app-specific JNI bridge. An iOS client is not included.
Dependencies are pinned to Git
revisions in Cargo.toml so a normal clone can build without sibling checkouts.

Run each library's documented tests in its own repository; `cargo test` here
doesn't run dependency test suites. The Core repository includes a synthetic,
hardware-free offline export demo. Real Scarlett capture and channel routing still
need hardware validation.

For coordinated local edits, clone the libraries beside this checkout and use
Cargo's local patch configuration (do not commit local absolute paths):

```toml
# .cargo/config.toml
[patch."https://github.com/bclark/puredub-core"]
puredub-core = { path = "../puredub-core" }
[patch."https://github.com/bclark/release-metadata"]
release-metadata = { path = "../release-metadata" }
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for ownership and the next validation steps.

See [PRODUCT.md](PRODUCT.md) for product constraints, [DESIGN.md](DESIGN.md) for the workbench design and [assets/ICON.md](assets/ICON.md) for icon provenance. Contributions should include checks for sample preservation, range validation and source safety where relevant.
