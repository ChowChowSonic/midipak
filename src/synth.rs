use std::fs;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};

use crate::midi_utils::MidiTrack;

const SAMPLE_RATE: i32 = 44100;

/// Synthesize a single MIDI track to f32 stereo samples.
pub fn synthesize_track(
    sound_font: &Arc<SoundFont>,
    track: &MidiTrack,
    duration_seconds: f64,
    ticks_per_beat: u16,
    bpm: f64,
) -> Result<(Vec<f32>, Vec<f32>)> {
    let mut settings = SynthesizerSettings::new(SAMPLE_RATE);
    settings.block_size = 1024;
    settings.maximum_polyphony = 64;
    settings.enable_reverb_and_chorus = true;

    let synth = Synthesizer::new(sound_font, &settings)
        .map_err(|e| anyhow::anyhow!("creating synthesizer: {:?}", e))?;

    let mut seq = MidiFileSequencer::new(synth);

    // Build a minimal MIDI file from the track's notes
    let midi_data = build_track_midi(track, ticks_per_beat, bpm)?;
    let mut cursor = std::io::Cursor::new(midi_data);
    let midi_file = Arc::new(
        MidiFile::new(&mut cursor).map_err(|e| anyhow::anyhow!("creating MIDI file: {:?}", e))?,
    );

    seq.play(&midi_file, false);

    let total_samples = (duration_seconds * SAMPLE_RATE as f64).ceil() as usize;
    let block_size = 1024;
    let mut left = vec![0.0f32; total_samples];
    let mut right = vec![0.0f32; total_samples];

    let mut block_left = vec![0.0f32; block_size];
    let mut block_right = vec![0.0f32; block_size];

    let mut offset = 0;
    while !seq.end_of_sequence() && offset < total_samples {
        let remaining = total_samples - offset;
        let block_len = remaining.min(block_size);

        block_left.truncate(block_len);
        block_left.resize(block_size, 0.0);
        block_right.truncate(block_len);
        block_right.resize(block_size, 0.0);

        seq.render(&mut block_left, &mut block_right);

        let copy_len = block_len.min(total_samples - offset);
        left[offset..offset + copy_len].copy_from_slice(&block_left[..copy_len]);
        right[offset..offset + copy_len].copy_from_slice(&block_right[..copy_len]);
        offset += copy_len;
    }

    Ok((left, right))
}

/// Synthesize the full MIDI file to stereo samples.
pub fn synthesize_full(
    sound_font: &Arc<SoundFont>,
    midi_path: &Path,
) -> Result<(Vec<f32>, Vec<f32>)> {
    let file = fs::File::open(midi_path)
        .with_context(|| format!("opening MIDI file {}", midi_path.display()))?;
    let mut reader = BufReader::new(file);
    let midi_file = Arc::new(
        MidiFile::new(&mut reader).map_err(|e| anyhow::anyhow!("parsing MIDI file: {:?}", e))?,
    );

    let mut settings = SynthesizerSettings::new(SAMPLE_RATE);
    settings.block_size = 1024;
    settings.maximum_polyphony = 128;
    settings.enable_reverb_and_chorus = true;

    let synth = Synthesizer::new(sound_font, &settings)
        .map_err(|e| anyhow::anyhow!("creating synthesizer: {:?}", e))?;

    let mut seq = MidiFileSequencer::new(synth);
    seq.play(&midi_file, false);

    let mut left = Vec::with_capacity(600 * SAMPLE_RATE as usize);
    let mut right = Vec::with_capacity(600 * SAMPLE_RATE as usize);

    let mut block_left = vec![0.0f32; 1024];
    let mut block_right = vec![0.0f32; 1024];

    while !seq.end_of_sequence() {
        seq.render(&mut block_left, &mut block_right);
        left.extend_from_slice(&block_left);
        right.extend_from_slice(&block_right);
    }

    Ok((left, right))
}

/// Build a minimal Standard MIDI File (Format 0) from a track's notes.
fn build_track_midi(track: &MidiTrack, ticks_per_beat: u16, bpm: f64) -> Result<Vec<u8>> {
    use midly::{Header, MidiMessage, Smf, TrackEvent, TrackEventKind};

    let header = Header {
        format: midly::Format::SingleTrack,
        timing: midly::Timing::Metrical(ticks_per_beat.into()),
    };

    let mut events: Vec<TrackEvent<'static>> = Vec::new();

    // Tempo meta event (microseconds per beat)
    let uspb = (60.0 / bpm * 1_000_000.0) as u32;
    events.push(TrackEvent {
        delta: midly::num::u28::new(0),
        kind: TrackEventKind::Meta(midly::MetaMessage::Tempo(midly::num::u24::new(uspb))),
    });

    // Add program change
    events.push(TrackEvent {
        delta: midly::num::u28::new(0),
        kind: TrackEventKind::Midi {
            channel: 0.into(),
            message: MidiMessage::ProgramChange {
                program: track.program.into(),
            },
        },
    });

    // Build note-on/note-off events sorted by tick (no clone of notes)
    let mut note_events: Vec<(u64, bool, u8, u8)> = Vec::with_capacity(track.notes.len() * 2);
    for note in &track.notes {
        note_events.push((note.start_tick, true, note.pitch, note.velocity));
        note_events.push((note.end_tick, false, note.pitch, 0));
    }
    note_events.sort_by_key(|(tick, is_on, _, _)| (*tick, *is_on));

    let mut last_tick: u64 = 0;
    for (tick, is_on, pitch, vel) in &note_events {
        let delta = tick.saturating_sub(last_tick);
        last_tick = *tick;

        let message = if *is_on {
            MidiMessage::NoteOn {
                key: (*pitch).into(),
                vel: (*vel).into(),
            }
        } else {
            MidiMessage::NoteOff {
                key: (*pitch).into(),
                vel: 0.into(),
            }
        };

        events.push(TrackEvent {
            delta: midly::num::u28::new(delta as u32),
            kind: TrackEventKind::Midi {
                channel: 0.into(),
                message,
            },
        });
    }

    // End of track
    events.push(TrackEvent {
        delta: midly::num::u28::new(0),
        kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
    });

    let tracks = vec![events];

    let smf = Smf { header, tracks };
    let mut output = Vec::new();
    smf.write(&mut output)
        .map_err(|e| anyhow::anyhow!("writing MIDI: {:?}", e))?;

    Ok(output)
}

/// Load a SoundFont file.
pub fn load_soundfont(path: &Path) -> Result<Arc<SoundFont>> {
    let mut file =
        fs::File::open(path).with_context(|| format!("opening SoundFont {}", path.display()))?;
    let sf =
        SoundFont::new(&mut file).map_err(|e| anyhow::anyhow!("loading SoundFont: {:?}", e))?;
    Ok(Arc::new(sf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_utils::MidiNote;

    fn get_test_soundfont() -> Option<std::path::PathBuf> {
        std::env::var("MIDIPAK_TEST_SF2")
            .ok()
            .map(std::path::PathBuf::from)
    }

    // ── load_soundfont ────────────────────────────────────────────

    #[test]
    fn load_soundfont_invalid_path_returns_err() {
        let result = load_soundfont(std::path::Path::new("/nonexistent/path/soundfont.sf2"));
        assert!(result.is_err());
    }

    #[test]
    fn load_soundfont_corrupt_file_returns_err() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.sf2");
        std::fs::write(&path, b"not a soundfont file").unwrap();
        let result = load_soundfont(&path);
        assert!(result.is_err());
    }

    // ── synthesize_track ──────────────────────────────────────────

    #[test]
    #[ignore = "requires MIDIPAK_TEST_SF2 env var pointing to a valid .sf2 file"]
    fn synthesize_track_returns_correct_length_buffers() {
        let sf_path = get_test_soundfont().expect("MIDIPAK_TEST_SF2 not set");
        let sf = load_soundfont(&sf_path).unwrap();

        let track = crate::midi_utils::MidiTrack {
            name: "Piano".into(),
            channel: 0,
            program: 0,
            notes: vec![MidiNote {
                pitch: 60,
                velocity: 100,
                start_tick: 0,
                end_tick: 480,
                start_time: 0.0,
                end_time: 0.5,
            }],
            is_drum: false,
        };

        let duration = 1.0;
        let (left, right) = synthesize_track(&sf, &track, duration, 480, 120.0).unwrap();

        let expected = (duration * SAMPLE_RATE as f64).ceil() as usize;
        assert_eq!(left.len(), expected);
        assert_eq!(right.len(), expected);
    }

    #[test]
    #[ignore = "requires MIDIPAK_TEST_SF2 env var pointing to a valid .sf2 file"]
    fn synthesize_track_left_and_right_buffers_match_length() {
        let sf_path = get_test_soundfont().expect("MIDIPAK_TEST_SF2 not set");
        let sf = load_soundfont(&sf_path).unwrap();

        let track = crate::midi_utils::MidiTrack {
            name: "Piano".into(),
            channel: 0,
            program: 0,
            notes: vec![MidiNote {
                pitch: 60,
                velocity: 80,
                start_tick: 0,
                end_tick: 480,
                start_time: 0.0,
                end_time: 0.5,
            }],
            is_drum: false,
        };

        let (left, right) = synthesize_track(&sf, &track, 0.5, 480, 120.0).unwrap();
        assert_eq!(left.len(), right.len());
    }

    #[test]
    #[ignore = "requires MIDIPAK_TEST_SF2 env var pointing to a valid .sf2 file"]
    fn synthesize_track_has_nonzero_samples_for_notes_with_velocity() {
        let sf_path = get_test_soundfont().expect("MIDIPAK_TEST_SF2 not set");
        let sf = load_soundfont(&sf_path).unwrap();

        let track = crate::midi_utils::MidiTrack {
            name: "Piano".into(),
            channel: 0,
            program: 0,
            notes: vec![MidiNote {
                pitch: 60,
                velocity: 100,
                start_tick: 0,
                end_tick: 480,
                start_time: 0.0,
                end_time: 0.5,
            }],
            is_drum: false,
        };

        let (left, right) = synthesize_track(&sf, &track, 1.0, 480, 120.0).unwrap();

        let has_nonzero_left = left.iter().any(|&s| s.abs() > 1e-6);
        let has_nonzero_right = right.iter().any(|&s| s.abs() > 1e-6);
        assert!(
            has_nonzero_left,
            "left buffer should contain non-zero samples"
        );
        assert!(
            has_nonzero_right,
            "right buffer should contain non-zero samples"
        );
    }

    // ── synthesize_full ───────────────────────────────────────────

    #[test]
    #[ignore = "requires MIDIPAK_TEST_SF2 env var pointing to a valid .sf2 file"]
    fn synthesize_full_returns_buffers() {
        let sf_path = get_test_soundfont().expect("MIDIPAK_TEST_SF2 not set");
        let sf = load_soundfont(&sf_path).unwrap();

        // Build a minimal MIDI file in a temp dir
        let dir = tempfile::tempdir().unwrap();
        let midi_path = dir.path().join("test.mid");
        let header = midly::Header {
            format: midly::Format::SingleTrack,
            timing: midly::Timing::Metrical(480.into()),
        };
        let events: Vec<midly::TrackEvent<'static>> = vec![
            midly::TrackEvent {
                delta: midly::num::u28::new(0),
                kind: midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(midly::num::u24::new(
                    500_000,
                ))),
            },
            midly::TrackEvent {
                delta: midly::num::u28::new(0),
                kind: midly::TrackEventKind::Midi {
                    channel: 0.into(),
                    message: midly::MidiMessage::NoteOn {
                        key: 60.into(),
                        vel: 100.into(),
                    },
                },
            },
            midly::TrackEvent {
                delta: midly::num::u28::new(480),
                kind: midly::TrackEventKind::Midi {
                    channel: 0.into(),
                    message: midly::MidiMessage::NoteOff {
                        key: 60.into(),
                        vel: 0.into(),
                    },
                },
            },
            midly::TrackEvent {
                delta: midly::num::u28::new(0),
                kind: midly::TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
            },
        ];
        let smf = midly::Smf {
            header,
            tracks: vec![events],
        };
        let mut f = std::fs::File::create(&midi_path).unwrap();
        smf.write_std(&mut f).unwrap();

        let (left, right) = synthesize_full(&sf, &midi_path).unwrap();
        assert!(!left.is_empty());
        assert!(!right.is_empty());
        assert_eq!(left.len(), right.len());
    }

    #[test]
    #[ignore = "requires MIDIPAK_TEST_SF2 env var pointing to a valid .sf2 file"]
    fn synthesize_full_invalid_path_returns_err() {
        let sf_path = get_test_soundfont().expect("MIDIPAK_TEST_SF2 not set");
        let sf = load_soundfont(&sf_path).unwrap();

        let result = synthesize_full(&sf, std::path::Path::new("/nonexistent/path/test.mid"));
        assert!(result.is_err());
    }
}
