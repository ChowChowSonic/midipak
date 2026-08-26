# midipak

A command-line tool that converts Standard MIDI Files into [feedpak](https://github.com/feedpak/feedpak) format packages.

feedpak is an open, hand-editable package format for interactive music notation — guitar/bass tab, standard notation, drum tabs, lyrics, beats, sections, and audio stems. midipak reads a MIDI file and produces a complete feedpak with arrangements, notation, timeline, and (optionally) synthesized audio.

## Installation

```sh
cargo install --path .
```

Or build from source:

```sh
cargo build --release
```

The binary will be at `target/release/midipak`.

## Usage

```sh
# Data-only output (no audio)
midipak song.mid

# With audio synthesis from a SoundFont
midipak song.mid --soundfont /path/to/GeneralMidi.sf2

# Custom output directory and metadata
midipak song.mid -o my_pack/ -t "Song Title" -a "Artist Name"

# Verbose output
midipak song.mid -v
```

### Options

| Flag | Description |
|---|---|
| `-o, --output <DIR>` | Output feedpak directory (default: `<input>.feedpak`) |
| `-s, --soundfont <FILE>` | SF2 SoundFont for audio synthesis |
| `-t, --title <TITLE>` | Song title (default: derived from MIDI track names or filename) |
| `-a, --artist <NAME>` | Artist name (default: "Unknown Artist") |
| `--no-audio` | Skip audio synthesis; produce data-only output |
| `--wav` | Use WAV instead of OGG for stems |
| `-v, --verbose` | Enable verbose logging |

### What it produces

```
song.feedpak/
├── manifest.yaml              # Package index (feedpak v1.19.0)
├── song_timeline.json         # Beats, sections, tempo map
├── arrangements/
│   ├── lead_guitar.json       # Guitar/bass tab (string + fret assignments)
│   ├── notation_lead_guitar.json  # Standard notation (staff, clef, notes)
│   ├── drums.json             # Arrangement per MIDI track
│   └── ...
└── stems/
    ├── full.wav               # Full mix (when --soundfont provided)
    ├── lead_guitar.wav        # Per-track audio stems
    └── ...
```

**Each MIDI track maps to its own arrangement and stem.** Track names, programs, and channels are preserved from the source file.

### Without a SoundFont

When no `--soundfont` is provided, midipak produces placeholder WAV stems and skips synthesis. All data files (arrangements, notation, timeline, manifest) are still generated.

### With a SoundFont

When a SoundFont is provided, midipak synthesizes each MIDI track individually using [rustysynth](https://crates.io/crates/rustysynth) and encodes the audio to WAV. A full mix stem is also produced. Synthesis runs in parallel across tracks using [rayon](https://crates.io/crates/rayon).

## Requirements

- Rust 2024 edition (1.85+)
- A SoundFont file for audio synthesis (any General MIDI SF2 will work)

## Development

### Quick start

```sh
git clone https://github.com/yourname/midipak.git
cd midipak
cargo test
```

### Pre-push hook

A git pre-push hook runs the full CI pipeline before each push. To enable it:

```sh
git config core.hooksPath .githooks
```

This runs `cargo fmt --check`, `cargo clippy`, `cargo test`, and `cargo build --release` before every push.

To run the checks manually:

```sh
./scripts/pre-push.sh
```

### CI

GitHub Actions runs 4 parallel jobs on every push and pull request:

| Job | What it checks |
|---|---|
| **Format** | `cargo fmt --check` |
| **Clippy** | `cargo clippy -- -D warnings` |
| **Test** | `cargo test` |
| **Release Build** | `cargo build --release` |

### Running tests

```sh
# Unit + integration tests
cargo test

# Tests that require a SoundFont (set the env var)
MIDIPAK_TEST_SF2=/path/to/soundfont.sf2 cargo test
```

## Architecture

| Module | Purpose |
|---|---|
| `midi_utils` | MIDI parsing, tempo maps, note extraction |
| `arrangement` | Guitar/bass tab generation (fret/string assignment via backtracking) |
| `notation` | Standard notation JSON (staff, clef, measure layout) |
| `chords` | Chord detection and identification |
| `timeline` | Song-wide beats, sections, and tempo map |
| `synth` | SF2 synthesis via rustysynth (per-track and full mix) |
| `audio_encode` | WAV encoding via hound |
| `manifest` | YAML manifest generation |
| `types` | feedpak serde types |

## License

MIT
