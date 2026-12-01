# Windows level setup validation

Checked locally on Windows with the attached Scarlett 2i2 (4th Gen), Focusrite
USB ASIO driver and the built-in Windows PowerShell 5.1 / .NET Framework host.
The session was accessed through RDP. This is capture-path evidence; the tape
was stopped during these checks. It is not an auditory approval of new samples.

- `cargo test --locked`: guidance for silence, hot/quiet input, channel imbalance,
  clipping, baseline timing and the manual lock prerequisites; existing project
  replacement/unsaved-edit protection also passes.
- `cargo clippy --all-targets --locked -- -D warnings`: passes.
- `cargo build --locked`: passes on Windows.
- `pwsh -File scripts/check-capture.ps1`: driver enumeration, two named inputs,
  live meter updates, reset command, exactly 480,000 sample frames (10 seconds),
  a manually stopped take, finalized stereo 24-bit/48 kHz WAV headers, and an
  overwrite attempt that fails without changing the existing WAV.
- App UI: device discovery selects Focusrite USB ASIO; connects and displays
  independent live/held peak values; stopped-tape input displays the waiting
  guidance and disables locking. Capture-sample progress completes, enables
  listening and supports playback through the Windows output device without
  an error. The listening action was exercised; no claim of audible quality.
- Layout: the recording setup inherits the navy/cyan/amber workbench, uses
  numeric/text labels alongside meter colors, exposes controls to AccessKit,
  and uses a vertical scroll area for smaller windows. The Impeccable detector
  returned no findings on the two Rust UI files (limited Rust coverage).

Not exercised: a full two-hour take with this new helper, physical disconnect,
disk-full conditions, other ASIO devices, macOS capture, Android capture, or an
end-to-end lock/rewind/tape playback test through the UI. These remain explicit
hardware validation limits; normal WAV import/export retains its existing tests.

The helper rejects unsupported native sample formats, has a bounded queue with
an explicit overrun failure, and watches for absent callbacks. Source input is
converted to 24-bit integer PCM; it does not certify the ADC's original precision,
clock accuracy, uninterrupted analog playback or the sound of the tape.
