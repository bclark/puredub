# PureDub workbench

Light studio surface: warm gray workspace (#F2F1ED), near-white controls and popovers (#FFFFFD), dark ink text (#1E2A2E), and visible gray borders. Teal (#00666C) marks selections and actions; dark amber (#8B4E00) marks audition and unsaved state. Waveforms and meters retain navy canvases with bright cyan (#61D9DD) and amber (#F3B66C) markers. Color always accompanies text or a marker shape.

Two focused modes: Review and Record. A Project menu holds import/open/save actions; Undo/Redo and unsaved state remain visible. Bottom status shows work/error messages. Avoid horizontal scrolling; use the vertical window space. Minimum 980 by 700 logical pixels.

Review puts the current-side track list beside the selected-cut waveform and audition controls. Album details and provider lookup are collapsed. Advanced contains the overview, fine timing, editable track table, cross-side view and suggestions. Fine timing groups waveform view, cut start and cursor playback separately. Export uses a labeled summary of side, track count and source audio above its existing action. No processing or state bindings change with disclosure state.

Record presents connection, live stereo meters, actionable level guidance, sampling and level acceptance in context. Once a take starts, its stop action and warnings lead. Input details contains grouped connection/format data, live/held/clipped measurements, check elapsed time and disconnect. Critical clipping and lock guidance stays outside the disclosure. Disclosures reveal controls without resetting their values.

Use proportional type for labels and track names (16 logical pixels body, 14 minimum secondary), monospace for time and measured audio information. Align related values in labeled grids, use 8-pixel spacing within groups and 12–16 pixels between groups. Native file dialogs. Keyboard focus remains visible with a teal border; controls have descriptive labels and tooltips. Busy work runs away from the UI thread. No fabricated track data in the empty state.

Below 1000 logical pixels of content width, Review stacks the track list above the selected cut. Below 760 pixels, editable track details use label/value rows. Alt+A focuses Advanced, Alt+M Album details, and Alt+D Input details; Space or Enter activates the focused disclosure and Tab reaches its controls. Keep disclosure titles short and put full metadata in labeled fields. Error summaries give a recovery action; technical details remain available in a separate disclosure.

