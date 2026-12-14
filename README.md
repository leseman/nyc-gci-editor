# NYC GCI Editor

A small Rust/eframe desktop tool for viewing GTA2 car physics files (`nyc.gci`).

## Status

- **Step 1 (current):** open and view `.gci` car physics records.
- **Step 2:** edit values and save safely with an automatic backup of the original file.
- **Step 3:** link car model IDs to GTA2 `.sty` vehicle sprites/models for better UX.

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

## Notes

- The in-game file is usually named `nyc.gci` (some docs/tools may call it `.cgi`).
- Always keep a backup of the original `nyc.gci` before replacing it (Step 2 will automate this).
