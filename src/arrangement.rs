use crate::chords::{detect_chords, identify_chord, pitches_to_bass, pitches_to_guitar};
use crate::midi_utils::{MidiTrack, gm_instrument_name};
use crate::types::{Arrangement, Chord, ChordNote, Note};

/// Determine the instrument type from GM program number.
#[allow(dead_code)]
pub fn instrument_type(program: u8, is_drum: bool) -> &'static str {
    if is_drum {
        return "drums";
    }
    match program {
        0..=7 => "piano",
        8..=15 => "mallet",
        16..=23 => "organ",
        24..=31 => "guitar",
        32..=39 => "bass",
        40..=47 => "strings",
        48..=55 => "ensemble",
        56..=63 => "brass",
        64..=71 => "reed",
        72..=79 => "pipe",
        80..=87 => "synth_lead",
        88..=95 => "synth_pad",
        96..=103 => "synth_fx",
        104..=111 => "ethnic",
        112..=119 => "percussive",
        120..=127 => "sound_effects",
        _ => "unknown",
    }
}

/// Check if this track should be treated as a guitar-like instrument
/// that can produce fret/string arrangements.
#[allow(dead_code)]
pub fn is_guitar_like(program: u8) -> bool {
    matches!(program, 24..=31)
}

/// Check if this track should be treated as a bass-like instrument.
pub fn is_bass_like(program: u8) -> bool {
    matches!(program, 32..=39)
}

/// Generate a guitar/bass tab arrangement from a MIDI track.
pub fn generate_arrangement(track: &MidiTrack) -> Option<Arrangement> {
    // Drums don't get fret/string arrangements
    if track.is_drum {
        return None;
    }

    let is_bass = is_bass_like(track.program);

    // Only generate fret/string tab for guitar-like and bass-like instruments
    // For other instruments, notation is generated separately
    if !is_guitar_like(track.program) && !is_bass {
        return None;
    }

    let tuning = if is_bass {
        Some(vec![0, 0, 0, 0]) // Bass standard tuning
    } else {
        Some(vec![0, 0, 0, 0, 0, 0]) // Guitar standard tuning
    };

    // Convert MIDI notes to (pitch, start, end, velocity) tuples
    let note_tuples: Vec<(u8, f64, f64, u8)> = track
        .notes
        .iter()
        .map(|n| (n.pitch, n.start_time, n.end_time, n.velocity))
        .collect();

    // Detect chords (notes starting within 30ms)
    let detected_chords = detect_chords(&note_tuples, 0.030);

    // Build a set of notes that belong to chords (by time)
    let mut chord_notes_set: std::collections::HashSet<(u8, u64)> =
        std::collections::HashSet::new();
    for chord in &detected_chords {
        for (pitch, start, _end, _vel) in &note_tuples {
            if (start - chord.time).abs() < 0.001 {
                chord_notes_set.insert((*pitch, start.to_bits()));
            }
        }
    }

    let mut notes = Vec::new();
    let mut chords = Vec::new();
    let mut templates: Vec<crate::types::ChordTemplate> = Vec::new();

    // Process chords
    for detected in &detected_chords {
        let positions = if is_bass {
            pitches_to_bass(&detected.pitches)
        } else {
            pitches_to_guitar(&detected.pitches)
        };

        if let Some(pos) = positions {
            let chord_notes: Vec<ChordNote> = detected
                .pitches
                .iter()
                .zip(pos.iter())
                .map(|(&pitch, &(s, f))| {
                    let sus = note_tuples
                        .iter()
                        .find(|(p, t, _, _)| *p == pitch && (*t - detected.time).abs() < 0.001)
                        .map(|(_, _, end, _)| end - detected.time)
                        .unwrap_or(0.25);
                    ChordNote {
                        s,
                        f,
                        sus: Some(sus),
                    }
                })
                .collect();

            let template_index = templates.len();
            let template = crate::types::ChordTemplate {
                name: identify_chord(&detected.pitches).map(|(name, _)| name),
                frets: pos.iter().map(|&(_, f)| f as i32).collect(),
                fingers: vec![-1; pos.len()],
            };
            templates.push(template);

            chords.push(Chord {
                t: detected.time,
                id: Some(template_index),
                notes: chord_notes,
            });
        }
    }

    // Process individual notes (not part of chords)
    for (pitch, start, end, vel) in &note_tuples {
        let in_chord = chord_notes_set.contains(&(*pitch, start.to_bits()));
        if in_chord {
            continue;
        }

        let pos = if is_bass {
            pitches_to_bass(&[*pitch])
        } else {
            pitches_to_guitar(&[*pitch])
        };

        if let Some(positions) = pos {
            let (s, f) = positions[0];
            notes.push(Note {
                t: *start,
                s,
                f,
                sus: Some(end - start),
                v: Some(*vel as u32),
                ho: None,
                po: None,
                bn: None,
            });
        }
    }

    let name = gm_instrument_name(track.program, track.is_drum).to_string();

    Some(Arrangement {
        name,
        tuning,
        capo: Some(0),
        notes,
        chords,
        templates,
        beats: Vec::new(),
        sections: Vec::new(),
    })
}

/// Generate all arrangements from MIDI tracks.
#[allow(dead_code)]
pub fn generate_all_arrangements(tracks: &[MidiTrack]) -> Vec<(String, Arrangement)> {
    let mut results = Vec::new();

    for track in tracks {
        if track.notes.is_empty() {
            continue;
        }

        if let Some(arrangement) = generate_arrangement(track) {
            let id = make_id(&track.name);
            results.push((id, arrangement));
        }
    }

    results
}

/// Create a filesystem-safe ID from a track name.
pub fn make_id(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_utils::{MidiNote, MidiTrack};

    fn make_note(pitch: u8, start: f64, end: f64, velocity: u8) -> MidiNote {
        MidiNote {
            pitch,
            velocity,
            start_tick: 0,
            end_tick: 0,
            start_time: start,
            end_time: end,
        }
    }

    fn make_track(name: &str, program: u8, is_drum: bool, notes: Vec<MidiNote>) -> MidiTrack {
        MidiTrack {
            name: name.to_string(),
            channel: 0,
            program,
            notes,
            is_drum,
        }
    }

    // --- instrument_type ---

    #[test]
    fn instrument_type_drums() {
        assert_eq!(instrument_type(0, true), "drums");
        assert_eq!(instrument_type(127, true), "drums");
    }

    #[test]
    fn instrument_type_piano() {
        assert_eq!(instrument_type(0, false), "piano");
        assert_eq!(instrument_type(7, false), "piano");
    }

    #[test]
    fn instrument_type_guitar() {
        assert_eq!(instrument_type(24, false), "guitar");
        assert_eq!(instrument_type(31, false), "guitar");
    }

    #[test]
    fn instrument_type_bass() {
        assert_eq!(instrument_type(32, false), "bass");
        assert_eq!(instrument_type(39, false), "bass");
    }

    #[test]
    fn instrument_type_all_families_boundary_check() {
        let expected = [
            (0, "piano"),
            (7, "piano"),
            (8, "mallet"),
            (15, "mallet"),
            (16, "organ"),
            (23, "organ"),
            (24, "guitar"),
            (31, "guitar"),
            (32, "bass"),
            (39, "bass"),
            (40, "strings"),
            (47, "strings"),
            (48, "ensemble"),
            (55, "ensemble"),
            (56, "brass"),
            (63, "brass"),
            (64, "reed"),
            (71, "reed"),
            (72, "pipe"),
            (79, "pipe"),
            (80, "synth_lead"),
            (87, "synth_lead"),
            (88, "synth_pad"),
            (95, "synth_pad"),
            (96, "synth_fx"),
            (103, "synth_fx"),
            (104, "ethnic"),
            (111, "ethnic"),
            (112, "percussive"),
            (119, "percussive"),
            (120, "sound_effects"),
            (127, "sound_effects"),
        ];
        for (prog, family) in expected {
            assert_eq!(instrument_type(prog, false), family);
        }
    }

    // --- is_guitar_like ---

    #[test]
    fn is_guitar_like_boundaries() {
        assert!(!is_guitar_like(23));
        assert!(is_guitar_like(24));
        assert!(is_guitar_like(31));
        assert!(!is_guitar_like(32));
    }

    // --- is_bass_like ---

    #[test]
    fn is_bass_like_boundaries() {
        assert!(!is_bass_like(31));
        assert!(is_bass_like(32));
        assert!(is_bass_like(39));
        assert!(!is_bass_like(40));
    }

    // --- make_id ---

    #[test]
    fn make_id_simple_names() {
        assert_eq!(make_id("Acoustic Guitar"), "acoustic_guitar");
        assert_eq!(make_id("Bass"), "bass");
    }

    #[test]
    fn make_id_special_chars() {
        assert_eq!(make_id("Lead 1 (square)"), "lead_1_square");
        assert_eq!(make_id("hello world!@#"), "hello_world");
    }

    #[test]
    fn make_id_already_clean() {
        assert_eq!(make_id("already_clean"), "already_clean");
    }

    #[test]
    fn make_id_empty() {
        assert_eq!(make_id(""), "");
    }

    #[test]
    fn make_id_uppercase() {
        assert_eq!(make_id("MIDI TRACK"), "midi_track");
    }

    #[test]
    fn make_id_consecutive_underscores_collapsed() {
        assert_eq!(make_id("a___b"), "a_b");
        assert_eq!(make_id("  spaced  "), "spaced");
    }

    // --- generate_arrangement ---

    #[test]
    fn generate_arrangement_returns_none_for_drums() {
        let track = make_track("Drums", 0, true, vec![make_note(60, 0.0, 0.5, 80)]);
        assert!(generate_arrangement(&track).is_none());
    }

    #[test]
    fn generate_arrangement_returns_none_for_piano() {
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5, 80)]);
        assert!(generate_arrangement(&track).is_none());
    }

    #[test]
    fn generate_arrangement_returns_some_for_guitar() {
        let track = make_track("Guitar", 24, false, vec![make_note(60, 0.0, 0.5, 80)]);
        assert!(generate_arrangement(&track).is_some());
    }

    #[test]
    fn generate_arrangement_returns_some_for_bass() {
        let track = make_track("Bass", 32, false, vec![make_note(36, 0.0, 0.5, 80)]);
        assert!(generate_arrangement(&track).is_some());
    }

    #[test]
    fn generate_arrangement_empty_notes() {
        let track = make_track("Guitar", 24, false, vec![]);
        let result = generate_arrangement(&track);
        assert!(result.is_some());
        let arr = result.unwrap();
        assert!(arr.notes.is_empty());
        assert!(arr.chords.is_empty());
    }

    #[test]
    fn generate_arrangement_guitar_tuning_length() {
        let track = make_track("Guitar", 24, false, vec![make_note(60, 0.0, 0.5, 80)]);
        let arr = generate_arrangement(&track).unwrap();
        assert_eq!(arr.tuning, Some(vec![0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn generate_arrangement_bass_tuning_length() {
        let track = make_track("Bass", 32, false, vec![make_note(36, 0.0, 0.5, 80)]);
        let arr = generate_arrangement(&track).unwrap();
        assert_eq!(arr.tuning, Some(vec![0, 0, 0, 0]));
    }

    #[test]
    fn generate_arrangement_capo_is_zero() {
        let track = make_track("Guitar", 24, false, vec![make_note(60, 0.0, 0.5, 80)]);
        let arr = generate_arrangement(&track).unwrap();
        assert_eq!(arr.capo, Some(0));
    }

    // --- generate_all_arrangements ---

    #[test]
    fn generate_all_arrangements_filters_empty_tracks() {
        let tracks = vec![
            make_track("Empty Guitar", 24, false, vec![]),
            make_track("Drums", 0, true, vec![make_note(60, 0.0, 0.5, 80)]),
        ];
        let results = generate_all_arrangements(&tracks);
        assert!(results.is_empty());
    }

    #[test]
    fn generate_all_arrangements_mixes_types() {
        let tracks = vec![
            make_track("Guitar", 24, false, vec![make_note(60, 0.0, 0.5, 80)]),
            make_track("Bass", 32, false, vec![make_note(36, 0.0, 0.5, 80)]),
            make_track("Drums", 0, true, vec![make_note(60, 0.0, 0.5, 80)]),
            make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5, 80)]),
        ];
        let results = generate_all_arrangements(&tracks);
        assert_eq!(results.len(), 2);
        let ids: Vec<&str> = results.iter().map(|(id, _)| id.as_str()).collect();
        assert!(ids.contains(&"guitar"));
        assert!(ids.contains(&"bass"));
    }
}
