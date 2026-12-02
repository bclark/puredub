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

## Track-review and clarity follow-up

The Windows review UI was checked with the saved 30:28 Side B project in a
separate app instance, preserving the original unsaved session and WAVs.

- Opening selects album track 09, filters the table to Side B and enables
  audition immediately. The detailed waveform reads the local cut region
  rather than reusing the coarse whole-side summary.
- Next track selects Officer and centers its 8-second detail at 0:22.321.
  Both the +10 ms button and Alt+Shift+Right produce 0:22.331. Undo restores
  0:22.321 and removes the unsaved-change indication. No project was saved.
- Loop audition continues across the selected cut beyond one six-second
  pass and stops on request. Playback controls were exercised; audio quality
  and the musical correctness of the cassette cuts were not assessed.
- The native accessibility tree exposes Artist, Album, Year and Cursor names,
  as well as numbered track title, side, reference-duration and start fields.
  Recording setup omits the release sidebar and stale search status. Secondary
  text uses a 14-logical-pixel minimum. NVDA and full keyboard-only completion
  have not been tested.
- Tests cover selected-side indices, waveform windows at recording edges,
  cut ordering and side-end bounds, a transient beyond the first 65,536-frame
  read chunk, history grouping/redo/track removal/list replacement, and visible
  lock reasons for historical clipping, missing input and incomplete checks.
- Six Rust tests, formatting and Clippy with warnings denied pass. The Windows
  preview compiles separately so an already-running user's app need not close.

The editor has a whole-workbench vertical scrolling fallback for smaller windows;
visual inspection was performed at approximately 1242×880. The original navy,
cyan and amber design is retained. No recording helper or Android changes were
needed for this follow-up.

## Simplified Review layout

The next Review-only pass replaces the permanent release sidebar and always-open
editing table with a current-side track list beside the selected-cut waveform.
Album details/MusicBrainz lookup and Advanced start collapsed. Advanced retains
the overview, fine timing, editable track table, cross-side view and cut suggestions.
The first-track start and last-track end remain contextual primary controls.

Checked in a separate Windows preview with the saved Side B project:

- Tracks 09–16 appear in the primary list; selecting Otha Fish shows the Side
  ends field at 30:28.000, while the first track shows First track begins.
- The default 1242×880 view shows the list, selected-cut detail, audition,
  Repeat/Stop, earlier/later controls, navigation, Advanced and the existing
  export action. The original unsaved app session was preserved.
- Advanced opens to Recording overview, Fine adjustment, Edit track details and
  Suggest track starts. The native tree confirms span/centering, ±10/100 ms,
  Cursor/Seek and 10-second playback controls remain available in Fine adjustment.
- Move start later changes 0:00.000 to 0:00.100; Undo restores 0:00.000. No
  project or source recording was written during the UI check.
- Six existing tests and Clippy pass; the separate Windows preview compiles.
  Recording and export processing are unchanged. Smaller-window and full NVDA
  testing remain outside this pass.

## Application hierarchy and disclosure follow-up

The subsequent presentation-only pass consolidates file operations under Project,
keeps Review/Record and Undo/Redo visible, groups fine timing into labeled sections,
and shows side/track-count/source-format values in an export summary. Record
retains live meters, actionable warnings, reset, sample and lock guidance up front;
Input details holds connection/configuration and live/held/clipped measurements.
Sample listening and stopping appear when usable. During a take, its Stop action
and warnings lead while unavailable setup/sample controls are hidden.

Validation used a clearly labeled one-second synthetic stereo 24-bit/48 kHz WAV
and two-segment project in a separate native preview. The source recordings and
original unsaved session were preserved. The native tree/screens verified the
default Review hierarchy, export summary, all three Project menu actions, Record
entry and the expanded Input details configuration grid. No real capture or
export was started in this pass; connected/locked/recording paths were checked
against their retained source handlers and existing tests, not exercised anew.

A before/after source audit found no removed literal button/checkbox actions and
identical counts for existing import/save/confirmation/suggestion/nudge/audition/
playback/stop/command callbacks. The project/session processing prefix and capture
state/protocol/lock logic before their UI methods are byte-for-byte unchanged.
No state fields, history behavior, keyboard bindings or project formats changed.
Six tests, formatting, Clippy with warnings denied and Windows compilation pass.
Full screen-reader and small-window visual validation remain unexercised.

## Clarity and keyboard polish — December 1, 2026

Shortened Review guidance and album headers, clarified loading and search-empty
messages, and added recovery summaries with technical error details. Empty ASIO
discovery now releases its helper session so Find audio inputs can be retried.

Native preview checks used the labeled synthetic fixture and a fresh empty
session. Verified the default layout, empty Review and Record entry, Alt+A/M/D
focus targets, Space activation of Advanced, and Tab reaching its first enabled
child. At 130% UI zoom the track list stacked above the selected waveform with
its audition and timing controls reachable through vertical scrolling. Compact
track field reflow and failure messages were checked in source; minimum native
window sizing and full screen-reader behavior were not validated. No hardware
capture, network failure injection, or real export was performed in this pass.

Six existing tests, formatting, Clippy with warnings denied, and Windows preview
compilation passed. Recording samples, project schema, and export processing
were not changed.

## Light theme — December 1, 2026

Changed the desktop palette to a warm light workspace, near-white controls,
dark text, teal selection/focus borders, dark amber audition labels, and dark
red errors. Waveform and meter canvases retain their bright-on-navy palette.
Native inspection confirmed the real trimmed Pharcyde Side B project loaded
with all eight tracks and visible waveform, selection, timing and export
controls. No project edits, playback, capture, or exports were initiated.
Body and semantic text colors exceed 4.5:1 against the workspace (calculated
contrast); this is not a full accessibility audit. Six tests and Clippy with
warnings denied pass; Windows preview compilation succeeds.

## CD metadata fallback — December 1, 2026

Desktop Album details now offers explicit Search cassettes and Try CD track list
requests using the existing rate-limited MusicBrainz client. Results and medium
buttons identify their format. CD imports retain titles and available lengths,
leave starts empty, and force all sides to ?; All album tracks is enabled so
users can assign sides from the cassette sleeve. Existing years are preserved
for CD references. Starting a new search or loading another edition clears old
medium choices. Replacement confirmation and Undo remain in place.

Live native verification searched the Pharcyde album in a separate synthetic
one-second WAV/empty-track fixture. MusicBrainz returned ten CD editions; one
loaded a 16-track medium. Import and the Advanced editor exposed titles,
reference durations (including 41.826 and 273.613 seconds), unknown sides and
empty starts. No real project was edited or saved. Offline tests cover mixed
format filtering, absent durations, forced unknown CD sides, empty search
messages and preservation of the cassette year. Seven tests, formatting, Clippy
with warnings denied, and Windows compilation pass. Network failures and the
replacement-confirmation dialog were not exercised anew.

## Five-screen desktop workflow — December 1, 2026

Identify, Set levels, Choose output, Record, and Review & save now have separate
screens, a numbered step bar and persistent Back/Continue controls. Identify owns
cassette/vinyl lookup, CD reference fallback and manual tracks. Vinyl lookup
accepts generic and sized vinyl formats. Existing WAVs skip capture steps;
opened projects enter Review. Continue from levels requires an accepted check;
Record requires accepted levels and a destination, and sample/take activity
locks navigation. Returning through screens preserves metadata and output choices.
Output settings are session state and must be chosen again after reopening.

Choose output offers lossless FLAC or MP3 at 192/256/320 kbps and a destination.
MP3 accepts 32/44.1/48 kHz WAVs, streams 8192 frames per chunk, converts 24-bit PCM
to 16-bit for LAME, flushes each independent track, writes its delay/padding
header and ID3 metadata, then decodes to check channels/rate/duration. This is
lossy structural validation, not PCM equality. FLAC continues to use core's
sample-by-sample verification. Successful exports include a project copy;
MP3 also includes an output-settings manifest. Sources and existing exports are
protected; incomplete output is retained with its location in the error.

Native checks covered fresh Identify, Set levels with disabled Continue before
acceptance, FLAC/MP3 output controls, and an opened synthetic project in Review
with levels/recording marked skipped and export disabled until a destination
is chosen. The retained waveform, audition, timing and save controls were
visible. No real capture or real album export was started. Record's ready,
pending and active paths were checked in source and existing readiness tests;
new hardware capture and full keyboard/screen-reader audits remain unperformed.

Nine tests pass, including import/capture routing, navigation guards, output
choice preservation, vinyl/CD media filtering, and streamed mono 16-bit/stereo
24-bit MP3 export with tag inspection, decode validation and overwrite refusal.
Formatting and Clippy with warnings denied pass. Windows preview compilation
succeeds. Dependency notices and encoder license texts are included in the repo.

## Identify layout and scrolling — December 1, 2026

Identify now uses two width-aware panes: album lookup and all album tracks with
side assignments. Each pane owns one scroll area; nested release/table scrollers
and the enclosing page scroller are removed from this desktop layout. Below
900 logical pixels, both sections share one stacked scroll area. Source/import
controls use compact rows, metadata fields fill their pane, and timing fields
remain in Review. Selected-track reveal is consumed once in Identify so it
cannot repeatedly pull manual scrolling back to the selected row. Loaded medium
actions precede the alternative editions, which collapse under Change edition.

Native checks used the real 16-track metadata with an explicitly synthetic WAV
fixture. Verified populated side-by-side panes, larger visible track coverage,
independent track scrolling while the form stayed in place, and column layouts
through 130% zoom. At 140%, the sections stacked under one scroller while Continue
remained visible. Existing source/project files were untouched. No new provider
requests, captures or exports were made for this layout check. New edition-choice
placement was checked in source; live provider import was not repeated.

Nine existing tests, formatting, Clippy with warnings denied, and Windows
compilation pass. The final preview was also opened with the saved Side B
project so Bryan can try the populated Identify layout.

## Separate final validation and saving — December 1, 2026

The workflow now has six screens. Step 5 is Review tracks; its waveform,
audition, timing and Advanced controls remain there. Export/save content moves
to Step 6, Validate & save, reached through a fixed Continue action. The final
screen checks cut ranges, displays the selected output/destination and retains
project saving and verified export. Invalid or missing cut ranges disable
export and give a path back to Review. Back from Save returns to Review while
preserving edits and output choices.

Native checks with the synthetic two-track fixture confirmed that the primary
Review controls and Continue action were visible without scrolling to an
export panel. The separate final screen showed cut readiness, source/output
summary, save controls, and a disabled export when no destination was selected.
A small height adjustment then reserved more room below the Review panes.
The saved real Side B project was opened in the final build for Bryan to try.
No project files were saved, exports written, or hardware recordings started.
Nine tests, formatting, Clippy with warnings denied, and Windows builds pass;
route assertions now cover Review to Save and Save back to Review for both
new recordings and imported WAVs. Small-window/expanded-Advanced layouts can
still need scrolling; save controls no longer contribute to Review height.

## Partial-title lookup — December 1, 2026

Album lookup now accepts an album title or artist individually; the artist is
optional. The album field leads the form with partial-wording examples. Results
retain and show the credited artist. A successful release lookup fills the full
selected title/artist so search phrases do not become final export tags. The
provider's existing quoted-word/phrase matching and request pacing are unchanged;
this does not add arbitrary within-word wildcard matching or automatic requests
on each keystroke.

Nine offline tests and Clippy pass. The session test verifies full title/artist
population and retained cassette year. An opt-in live title-only test searched
Bizarre Ride in CD format twice; MusicBrainz returned HTTP 503 both times, so
live results could not be validated in this pass. The ignored-by-default check
can be retried with cargo test --locked live_partial_title_without_artist -- --ignored.
Windows compilation succeeds. No real project or recording was modified.

## Track row alignment and length wording — December 1, 2026

Track tables now use consistent 28-pixel controls and matching row heights,
fixed number/side/length/action columns, and a title width calculated from the
remaining pane width. Headers align with their field edges. Remove is a full
row-height button; side dropdowns and numeric fields share the same vertical
spacing. Compact layouts keep labeled rows. Title, side, length, start, selection
and remove callbacks remain bound to the same project state.

Reference (s) is renamed Track length (s). Helper text and numeric-field tooltip
explain that this is the published release length used for cut suggestions,
not a measured start/boundary. Millisecond precision and Unknown/zero behavior
are unchanged.

Native verification used a labeled synthetic WAV with 16 tracks, unknown sides
and representative fractional-second lengths. Verified row bounds, aligned
headers, and readable title/length/Remove columns at 100% and 110% zoom. The
user's unsaved lookup/capture session was not edited. Nine offline tests and
Clippy with warnings denied pass; the opt-in live MusicBrainz test was not run.
Windows compilation succeeds. No capture, project save or export was performed.
