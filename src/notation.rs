use crate::midi_utils::MidiTrack;
use crate::types::{Measure, MeasureStaff, Notation, NotationBeat, NotationNote, Staff, Voice};

/// Generate standard notation JSON from a MIDI track.
pub fn generate_notation(track: &MidiTrack, _ticks_per_beat: u64) -> Option<Notation> {
    if track.notes.is_empty() {
        return None;
    }

    let instrument = if track.is_drum {
        "percussion"
    } else {
        crate::midi_utils::gm_instrument_name(track.program, track.is_drum)
    };

    let clef = if track.is_drum {
        "neutral"
    } else if track.program >= 32 && track.program <= 39 {
        "F4" // bass clef for bass instruments
    } else {
        "G2" // treble clef for most others
    };

    let staves = vec![Staff {
        id: "main".to_string(),
        clef: clef.to_string(),
        label: Some(track.name.clone()),
    }];

    // Default time signature: 4/4
    let beats_per_measure = 4u32;
    let beat_duration = 60.0 / 120.0; // Assume 120 BPM default

    // Find the total duration
    let max_time = track
        .notes
        .iter()
        .map(|n| n.end_time)
        .fold(0.0f64, f64::max);

    let measure_duration = beat_duration * beats_per_measure as f64;
    let num_measures = (max_time / measure_duration).ceil() as u32 + 1;

    let mut measures = Vec::new();

    for measure_idx in 0..num_measures {
        let measure_start = measure_idx as f64 * measure_duration;
        let measure_end = (measure_idx + 1) as f64 * measure_duration;

        // Collect notes in this measure
        let measure_notes: Vec<&crate::midi_utils::MidiNote> = track
            .notes
            .iter()
            .filter(|n| n.start_time >= measure_start && n.start_time < measure_end)
            .collect();

        // Group notes by their beat position
        let mut beat_groups: std::collections::BTreeMap<u32, Vec<&crate::midi_utils::MidiNote>> =
            std::collections::BTreeMap::new();

        for note in &measure_notes {
            let offset_in_measure = note.start_time - measure_start;
            let beat = (offset_in_measure / beat_duration).floor() as u32;
            beat_groups.entry(beat).or_default().push(note);
        }

        let mut beats_out = Vec::new();

        for (beat_pos, notes_in_beat) in &beat_groups {
            let beat_time = *beat_pos as f64 * beat_duration;

            let notation_notes: Vec<NotationNote> = notes_in_beat
                .iter()
                .map(|n| NotationNote {
                    midi: n.pitch as u32,
                    tied: None,
                })
                .collect();

            let dur = 4; // quarter note

            beats_out.push(NotationBeat {
                t: beat_time,
                dur,
                rest: None,
                notes: notation_notes,
            });
        }

        if beats_out.is_empty() {
            beats_out.push(NotationBeat {
                t: 0.0,
                dur: beats_per_measure * 4, // whole note
                rest: Some(true),
                notes: Vec::new(),
            });
        }

        let mut staves_map = std::collections::BTreeMap::new();
        staves_map.insert(
            "main".to_string(),
            MeasureStaff {
                voices: vec![Voice {
                    v: 1,
                    beats: beats_out,
                }],
            },
        );

        measures.push(Measure {
            idx: measure_idx + 1,
            t: measure_start,
            ts: if measure_idx == 0 {
                Some(vec![4, 4])
            } else {
                None
            },
            ks: None,
            tempo: None,
            staves: staves_map,
        });
    }

    Some(Notation {
        version: 1,
        instrument: instrument.to_string(),
        staves,
        measures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_utils::{MidiNote, MidiTrack};

    fn make_note(pitch: u8, start_time: f64, end_time: f64) -> MidiNote {
        MidiNote {
            pitch,
            velocity: 80,
            start_tick: 0,
            end_tick: 0,
            start_time,
            end_time,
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

    #[test]
    fn empty_track_returns_none() {
        let track = make_track("Empty", 0, false, vec![]);
        assert!(generate_notation(&track, 480).is_none());
    }

    #[test]
    fn non_empty_returns_version_1() {
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.version, 1);
    }

    #[test]
    fn instrument_name_matches_program() {
        let track = make_track("Bass", 33, false, vec![make_note(36, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.instrument, "Electric Bass (finger)");
    }

    #[test]
    fn drum_track_percussion_instrument() {
        let track = make_track("Drums", 0, true, vec![make_note(36, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.instrument, "percussion");
    }

    #[test]
    fn drum_track_neutral_clef() {
        let track = make_track("Drums", 0, true, vec![make_note(36, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.staves[0].clef, "neutral");
    }

    #[test]
    fn bass_track_f4_clef() {
        let track = make_track("Bass", 33, false, vec![make_note(36, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.staves[0].clef, "F4");
    }

    #[test]
    fn piano_track_g2_clef() {
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.staves[0].clef, "G2");
    }

    #[test]
    fn has_one_staff_with_id_main() {
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.staves.len(), 1);
        assert_eq!(n.staves[0].id, "main");
    }

    #[test]
    fn staff_label_matches_track_name() {
        let track = make_track("My Guitar", 25, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.staves[0].label.as_deref(), Some("My Guitar"));
    }

    #[test]
    fn first_measure_has_time_signature_4_4() {
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.measures[0].ts.as_ref().unwrap(), &vec![4, 4]);
    }

    #[test]
    fn later_measures_have_no_time_sig() {
        let track = make_track(
            "Piano",
            0,
            false,
            vec![
                make_note(60, 0.0, 0.5),
                make_note(60, 2.0, 2.5),
                make_note(60, 4.0, 4.5),
            ],
        );
        let n = generate_notation(&track, 480).unwrap();
        for m in &n.measures[1..] {
            assert!(m.ts.is_none());
        }
    }

    #[test]
    fn measure_count_is_reasonable() {
        // ~1.5 seconds at 120 BPM (0.5s per beat, 2s per measure) => 2 measures min
        let track = make_track(
            "Piano",
            0,
            false,
            vec![make_note(60, 0.0, 0.5), make_note(60, 1.0, 1.5)],
        );
        let n = generate_notation(&track, 480).unwrap();
        assert!(n.measures.len() >= 2);
        assert!(n.measures.len() <= 4);
    }

    #[test]
    fn notes_have_correct_midi_pitch() {
        let track = make_track("Piano", 0, false, vec![make_note(72, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        let first_measure = &n.measures[0];
        let voice = &first_measure.staves["main"].voices[0];
        assert_eq!(voice.beats[0].notes[0].midi, 72);
    }

    #[test]
    fn empty_measures_have_rest_beat() {
        // One note at t=0, so measure 1 (idx 2) should be empty => rest
        let track = make_track("Piano", 0, false, vec![make_note(60, 0.0, 0.5)]);
        let n = generate_notation(&track, 480).unwrap();
        assert!(n.measures.len() >= 2);
        let last = n.measures.last().unwrap();
        let voice = &last.staves["main"].voices[0];
        assert_eq!(voice.beats.len(), 1);
        assert_eq!(voice.beats[0].rest, Some(true));
    }

    #[test]
    fn measure_idx_starts_at_1() {
        let track = make_track(
            "Piano",
            0,
            false,
            vec![make_note(60, 0.0, 0.5), make_note(60, 2.0, 2.5)],
        );
        let n = generate_notation(&track, 480).unwrap();
        assert_eq!(n.measures[0].idx, 1);
        assert_eq!(n.measures[1].idx, 2);
    }

    #[test]
    fn measure_timing_is_correct() {
        // At 120 BPM, beat_duration = 0.5, measure_duration = 2.0
        let track = make_track(
            "Piano",
            0,
            false,
            vec![make_note(60, 0.0, 0.5), make_note(60, 4.0, 4.5)],
        );
        let n = generate_notation(&track, 480).unwrap();
        assert!((n.measures[0].t - 0.0).abs() < 1e-9);
        assert!((n.measures[1].t - 2.0).abs() < 1e-9);
        assert!((n.measures[2].t - 4.0).abs() < 1e-9);
    }
}
