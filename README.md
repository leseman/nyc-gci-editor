# NYC GCI Editor

A small Rust/eframe desktop tool for viewing and editing GTA2 car physics files (`nyc.gci`).

## Status

- **Step 1:** open and view `.gci` car physics records. ✅
- **Step 2 (current):** edit values and save safely with an automatic backup of the original file. ✅
- **Step 3:** link car model IDs to GTA2 `.sty` vehicle sprites — car image shown per selection.

## Format

`nyc.gci` is a tokenized text file used by GTA2 for car physics. Each car record contains:

- name (comment)
- `model`, `turbo`, `value`, `pad`
- 17 float physics values (`mass`, `front_drive_bias`, ..., `gear3_speed`)

The parser/writer keeps the record layout compatible with the original game format.

## Run

```bash
cargo run --release
# or open a file directly
cargo run --release -- /path/to/nyc.gci
```

## Car images (STY)

When a `nyc.gci` file is loaded, the editor automatically loads `bil.sty`, `wil.sty`
and `ste.sty` from the same folder (all three are used, so every car model is covered).
The selected car's sprite is shown next to its details, matched via the car model id
(`CARI` entry -> car sprite in the `SPRB` car category). The STY parser is the same
self-contained parser used by the `STY viewer` project.

## Save / backup behavior

- **Save** / **Save As** writes the `.gci` in GTA2-compatible text format.
- Before the first overwrite, the editor creates a backup of the original loaded file as `nyc.gci.bak` (next to the original file).
- If a `.bak` already exists and is different, a timestamped backup is created instead of overwriting it.
- The UI shows diffs against the last saved version and lets you revert a single car.

## Notes

- The in-game file is usually named `nyc.gci` (some docs/tools may call it `.cgi`).
- Always keep a backup of the original `nyc.gci` before replacing it (the app also creates one automatically).
