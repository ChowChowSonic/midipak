use crate::midi_utils::MidiData;
use crate::types::{Beat, SongTimeline};

/// Generate a song_timeline.json from MIDI data.
pub fn generate_timeline(midi: &MidiData) -> SongTimeline {
    let beats = generate_beats(midi);
    let sections = generate_sections(midi);

    SongTimeline {
        version: 1,
        tempos: midi.tempos.clone(),
        time_signatures: midi.time_signatures.clone(),
        beats,
        sections,
    }
}

/// Generate beat positions from the MIDI tempo/time-signature data.
fn generate_beats(midi: &MidiData) -> Vec<Beat> {
    let mut beats = Vec::new();

    // Default time signature 4/4
    let default_ts = vec![4, 4];
    let ts_events = &midi.time_signatures;

    // Build a time->ts mapping
    let mut current_ts = default_ts.clone();
    let mut ts_idx = 0;

    // Generate beats based on tempo and time signature
    if midi.tempos.is_empty() {
        return beats;
    }

    let tempo = &midi.tempos[0];
    let bpm = tempo.bpm;
    let _beat_duration = 60.0 / bpm;

    // Get time signature at each point
    let mut time = 0.0f64;
    let mut measure = 1u32;
    let mut beat_in_measure = 0u32;

    while time < midi.duration_seconds {
        // Check for time signature changes
        while ts_idx < ts_events.len() && ts_events[ts_idx].time <= time {
            current_ts = ts_events[ts_idx].ts.clone();
            ts_idx += 1;
            beat_in_measure = 0;
        }

        // Check for tempo changes
        let mut current_bpm = bpm;
        for t in &midi.tempos {
            if t.time <= time {
                current_bpm = t.bpm;
            }
        }
        let current_beat_duration = 60.0 / current_bpm;

        let is_downbeat = beat_in_measure == 0;
        beats.push(Beat {
            time,
            measure: if is_downbeat { measure as i32 } else { -1 },
        });

        beat_in_measure += 1;
        if beat_in_measure >= current_ts[0] as u32 {
            beat_in_measure = 0;
            measure += 1;
        }

        time += current_beat_duration;
    }

    beats
}

/// Generate section markers from the MIDI data.
/// Since MIDI doesn't have explicit section markers, we generate
/// placeholder sections at regular intervals (every 4 measures).
fn generate_sections(midi: &MidiData) -> Vec<crate::types::Section> {
    let mut sections = Vec::new();

    if midi.tempos.is_empty() {
        return sections;
    }

    let tempo = &midi.tempos[0];
    let beat_duration = 60.0 / tempo.bpm;
    let default_ts_num = if midi.time_signatures.is_empty() {
        4
    } else {
        midi.time_signatures[0].ts[0]
    };
    let measure_duration = beat_duration * default_ts_num as f64;

    let mut time = 0.0f64;
    let mut measure_num = 1u32;

    // Create sections every 8 measures
    let section_interval = 8;
    let section_names = [
        "intro", "verse", "chorus", "verse", "chorus", "bridge", "chorus", "outro",
    ];

    while time < midi.duration_seconds {
        let section_idx = ((measure_num - 1) / section_interval) as usize % section_names.len();
        let name = section_names[section_idx];

        sections.push(crate::types::Section {
            name: name.to_string(),
            number: Some((measure_num - 1) / section_interval + 1),
            time,
        });

        time += measure_duration * section_interval as f64;
        measure_num += section_interval;
    }

    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_utils::MidiData;
    use crate::types::{TempoEvent, TimeSignatureEvent};

    fn make_midi(
        tempos: Vec<TempoEvent>,
        time_signatures: Vec<TimeSignatureEvent>,
        duration_seconds: f64,
    ) -> MidiData {
        MidiData {
            tracks: vec![],
            tempos,
            time_signatures,
            total_ticks: 0,
            ticks_per_beat: 480,
            duration_seconds,
        }
    }

    #[test]
    fn version_is_1() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            2.0,
        );
        let tl = generate_timeline(&midi);
        assert_eq!(tl.version, 1);
    }

    #[test]
    fn tempos_copied_from_input() {
        let tempos = vec![
            TempoEvent {
                time: 0.0,
                bpm: 120.0,
            },
            TempoEvent {
                time: 1.0,
                bpm: 90.0,
            },
        ];
        let midi = make_midi(tempos.clone(), vec![], 3.0);
        let tl = generate_timeline(&midi);
        assert_eq!(tl.tempos.len(), 2);
        assert!((tl.tempos[0].bpm - 120.0).abs() < 1e-9);
        assert!((tl.tempos[1].bpm - 90.0).abs() < 1e-9);
        assert!((tl.tempos[1].time - 1.0).abs() < 1e-9);
    }

    #[test]
    fn time_signatures_copied() {
        let ts = vec![TimeSignatureEvent {
            time: 0.0,
            ts: vec![3, 4],
        }];
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            ts.clone(),
            2.0,
        );
        let tl = generate_timeline(&midi);
        assert_eq!(tl.time_signatures.len(), 1);
        assert_eq!(tl.time_signatures[0].ts, vec![3, 4]);
    }

    #[test]
    fn empty_tempos_empty_beats_and_sections() {
        let midi = make_midi(vec![], vec![], 10.0);
        let tl = generate_timeline(&midi);
        assert!(tl.beats.is_empty());
        assert!(tl.sections.is_empty());
    }

    #[test]
    fn single_tempo_120_bpm_4_4_two_seconds_four_beats() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            2.0,
        );
        let tl = generate_timeline(&midi);
        // 120 BPM → 0.5 s/beat, 2.0 s → 4 beats
        assert_eq!(tl.beats.len(), 4);
    }

    #[test]
    fn downbeat_measure_numbers() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            2.0,
        );
        let tl = generate_timeline(&midi);
        assert_eq!(tl.beats[0].measure, 1);
        assert_eq!(tl.beats[1].measure, -1);
        assert_eq!(tl.beats[2].measure, -1);
        assert_eq!(tl.beats[3].measure, -1);
    }

    #[test]
    fn beats_monotonically_non_decreasing() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 100.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            5.0,
        );
        let tl = generate_timeline(&midi);
        for w in tl.beats.windows(2) {
            assert!(w[0].time <= w[1].time);
        }
    }

    #[test]
    fn beat_count_matches_expected() {
        // 90 BPM → 60/90 = 0.6667 s/beat, 6 s → 9 beats
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 90.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            6.0,
        );
        let tl = generate_timeline(&midi);
        assert_eq!(tl.beats.len(), 9);
    }

    #[test]
    fn sections_exist_for_long_enough_songs() {
        // 120 BPM, 4/4 → measure = 2 s, section every 8 measures = 16 s
        // duration 20 s → at least 2 sections
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            20.0,
        );
        let tl = generate_timeline(&midi);
        assert!(tl.sections.len() >= 2);
    }

    #[test]
    fn first_section_is_intro() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            20.0,
        );
        let tl = generate_timeline(&midi);
        assert_eq!(tl.sections[0].name, "intro");
    }

    #[test]
    fn section_timing_is_correct() {
        // 120 BPM, 4/4 → measure_duration = 2.0 s, section every 8 measures = 16.0 s
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            35.0,
        );
        let tl = generate_timeline(&midi);
        assert!((tl.sections[0].time - 0.0).abs() < 1e-9);
        assert!((tl.sections[1].time - 16.0).abs() < 1e-9);
        assert!((tl.sections[2].time - 32.0).abs() < 1e-9);
    }

    #[test]
    fn different_time_sig_3_4() {
        let midi = make_midi(
            vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![3, 4],
            }],
            3.0,
        );
        let tl = generate_timeline(&midi);
        // 120 BPM → 0.5 s/beat, 3/4 → 3 beats/measure, 3 s → 6 beats
        assert_eq!(tl.beats.len(), 6);
        // Downbeats at measure 1 (time 0.0) and measure 2 (time 1.5)
        assert_eq!(tl.beats[0].measure, 1);
        assert_eq!(tl.beats[1].measure, -1);
        assert_eq!(tl.beats[2].measure, -1);
        assert_eq!(tl.beats[3].measure, 2);
        assert_eq!(tl.beats[4].measure, -1);
        assert_eq!(tl.beats[5].measure, -1);
    }

    #[test]
    fn tempo_change_changes_beat_spacing() {
        // 120 BPM at t=0, then 60 BPM at t=0.5
        let midi = make_midi(
            vec![
                TempoEvent {
                    time: 0.0,
                    bpm: 120.0,
                },
                TempoEvent {
                    time: 0.5,
                    bpm: 60.0,
                },
            ],
            vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            3.0,
        );
        let tl = generate_timeline(&midi);
        // Beat 0 at 0.0, beat 1 at 0.5 (0.5 s spacing @ 120 BPM)
        // Beat 2 at 1.5, beat 3 at 2.5 (1.0 s spacing @ 60 BPM)
        assert!((tl.beats[0].time - 0.0).abs() < 1e-9);
        assert!((tl.beats[1].time - 0.5).abs() < 1e-9);
        assert!((tl.beats[2].time - 1.5).abs() < 1e-9);
        assert!((tl.beats[3].time - 2.5).abs() < 1e-9);
        // Verify spacing actually changed
        let spacing_first = tl.beats[1].time - tl.beats[0].time;
        let spacing_after = tl.beats[2].time - tl.beats[1].time;
        assert!(spacing_after > spacing_first * 1.5);
    }
}
