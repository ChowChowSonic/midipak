use crate::types::ChordTemplate;

/// Standard guitar tuning: E2 A2 D3 G3 B3 E4
const STD_TUNING: [i32; 6] = [40, 45, 50, 55, 59, 64];

/// Bass tuning: E1 A1 D2 G2
const BASS_TUNING: [i32; 4] = [28, 33, 38, 43];

/// A group of MIDI notes sounding simultaneously.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DetectedChord {
    pub time: f64,
    pub pitches: Vec<u8>,
    pub template_index: Option<usize>,
}

/// Detect chords from a list of MIDI notes (sorted by start_time).
/// Notes starting within `window` seconds of each other are grouped as a chord.
pub fn detect_chords(notes: &[(u8, f64, f64, u8)], window: f64) -> Vec<DetectedChord> {
    if notes.is_empty() {
        return Vec::new();
    }

    let mut chords: Vec<DetectedChord> = Vec::new();
    let mut i = 0;

    while i < notes.len() {
        let (pitch, start, _end, _vel) = notes[i];
        let mut group: Vec<u8> = vec![pitch];
        let group_start = start;

        // Find all notes starting within the window of this note
        let mut j = i + 1;
        while j < notes.len() {
            let (p2, s2, _e2, _v2) = notes[j];
            if s2 - group_start <= window {
                group.push(p2);
                j += 1;
            } else {
                break;
            }
        }

        let group_len = group.len();
        let is_chord = group_len >= 2;

        if is_chord {
            group.sort();
            chords.push(DetectedChord {
                time: group_start,
                pitches: group,
                template_index: None,
            });
        }

        i = if is_chord { j } else { i + 1 };
    }

    chords
}

/// Try to map a set of MIDI pitches to guitar fret/string positions.
/// Returns (string, fret) pairs, one per pitch, or None if impossible.
pub fn pitches_to_guitar(pitches: &[u8]) -> Option<Vec<(u32, u32)>> {
    let tuning = &STD_TUNING;
    let mut result: Vec<(u32, u32)> = Vec::new();

    for &pitch in pitches {
        let pitch = pitch as i32;
        let mut best: Option<(u32, u32)> = None;
        let mut best_distance = i32::MAX;

        for (s, &open) in tuning.iter().enumerate() {
            let fret = pitch - open;
            if (0..=24).contains(&fret) {
                // Prefer lower frets (accuracy: closer to open position)
                let distance = fret.abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Some((s as u32, fret as u32));
                }
            }
        }

        result.push(best?);
    }

    // Check for string conflicts (two notes on same string)
    let mut used_strings: Vec<u32> = Vec::new();
    for &(s, _) in &result {
        if used_strings.contains(&s) {
            // Conflict - try alternate string assignments
            return resolve_string_conflicts(pitches, tuning);
        }
        used_strings.push(s);
    }

    Some(result)
}

/// Try to map MIDI pitches to bass fret/string positions.
pub fn pitches_to_bass(pitches: &[u8]) -> Option<Vec<(u32, u32)>> {
    let tuning = &BASS_TUNING;
    let mut result: Vec<(u32, u32)> = Vec::new();

    for &pitch in pitches {
        let pitch = pitch as i32;
        let mut best: Option<(u32, u32)> = None;
        let mut best_distance = i32::MAX;

        for (s, &open) in tuning.iter().enumerate() {
            let fret = pitch - open;
            if (0..=24).contains(&fret) {
                let distance = fret.abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Some((s as u32, fret as u32));
                }
            }
        }

        result.push(best?);
    }

    // Check for string conflicts
    let mut used: Vec<u32> = Vec::new();
    for &(s, _) in &result {
        if used.contains(&s) {
            return resolve_string_conflicts_bass(pitches, tuning);
        }
        used.push(s);
    }

    Some(result)
}

fn resolve_string_conflicts(pitches: &[u8], tuning: &[i32]) -> Option<Vec<(u32, u32)>> {
    let num_strings = tuning.len();
    let n = pitches.len();

    // For small groups, try all permutations of string assignments
    if n <= 6 {
        // Try greedy with backtracking: assign each pitch to the best available string
        let mut assignment: Vec<Option<(u32, u32)>> = vec![None; n];
        let mut used_strings: Vec<bool> = vec![false; num_strings];

        // Sort pitches by how many string options they have (most constrained first)
        let mut indices: Vec<usize> = (0..n).collect();
        indices.sort_by_key(|&i| {
            let pitch = pitches[i] as i32;
            tuning
                .iter()
                .filter(|&&open| {
                    let fret = pitch - open;
                    (0..=24).contains(&fret)
                })
                .count()
        });

        fn backtrack(
            indices: &[usize],
            pitches: &[u8],
            tuning: &[i32],
            assignment: &mut Vec<Option<(u32, u32)>>,
            used_strings: &mut Vec<bool>,
            depth: usize,
        ) -> bool {
            if depth == indices.len() {
                return true;
            }
            let idx = indices[depth];
            let pitch = pitches[idx] as i32;

            for (s, &open) in tuning.iter().enumerate() {
                if used_strings[s] {
                    continue;
                }
                let fret = pitch - open;
                if (0..=24).contains(&fret) {
                    assignment[idx] = Some((s as u32, fret as u32));
                    used_strings[s] = true;
                    if backtrack(
                        indices,
                        pitches,
                        tuning,
                        assignment,
                        used_strings,
                        depth + 1,
                    ) {
                        return true;
                    }
                    used_strings[s] = false;
                    assignment[idx] = None;
                }
            }
            false
        }

        if backtrack(
            &indices,
            pitches,
            tuning,
            &mut assignment,
            &mut used_strings,
            0,
        ) {
            return Some(assignment.into_iter().map(|a| a.unwrap()).collect());
        }
    }

    None
}

fn resolve_string_conflicts_bass(pitches: &[u8], tuning: &[i32]) -> Option<Vec<(u32, u32)>> {
    let num_strings = tuning.len();
    let n = pitches.len();

    if n <= 4 {
        let mut assignment: Vec<Option<(u32, u32)>> = vec![None; n];
        let mut used_strings: Vec<bool> = vec![false; num_strings];

        let mut indices: Vec<usize> = (0..n).collect();
        indices.sort_by_key(|&i| {
            let pitch = pitches[i] as i32;
            tuning
                .iter()
                .filter(|&&open| {
                    let fret = pitch - open;
                    (0..=24).contains(&fret)
                })
                .count()
        });

        fn backtrack(
            indices: &[usize],
            pitches: &[u8],
            tuning: &[i32],
            assignment: &mut Vec<Option<(u32, u32)>>,
            used_strings: &mut Vec<bool>,
            depth: usize,
        ) -> bool {
            if depth == indices.len() {
                return true;
            }
            let idx = indices[depth];
            let pitch = pitches[idx] as i32;

            for (s, &open) in tuning.iter().enumerate() {
                if used_strings[s] {
                    continue;
                }
                let fret = pitch - open;
                if (0..=24).contains(&fret) {
                    assignment[idx] = Some((s as u32, fret as u32));
                    used_strings[s] = true;
                    if backtrack(
                        indices,
                        pitches,
                        tuning,
                        assignment,
                        used_strings,
                        depth + 1,
                    ) {
                        return true;
                    }
                    used_strings[s] = false;
                    assignment[idx] = None;
                }
            }
            false
        }

        if backtrack(
            &indices,
            pitches,
            tuning,
            &mut assignment,
            &mut used_strings,
            0,
        ) {
            return Some(assignment.into_iter().map(|a| a.unwrap()).collect());
        }
    }

    None
}

/// Map a single MIDI pitch to the best guitar (string, fret) position.
#[allow(dead_code)]
pub fn single_pitch_to_guitar(pitch: u8) -> Option<(u32, u32)> {
    pitches_to_guitar(&[pitch]).map(|v| v[0])
}

/// Map a single MIDI pitch to the best bass (string, fret) position.
#[allow(dead_code)]
pub fn single_pitch_to_bass(pitch: u8) -> Option<(u32, u32)> {
    pitches_to_bass(&[pitch]).map(|v| v[0])
}

/// Try to identify a chord from its pitches (in chromatic classes 0-11).
/// Returns an optional (name, template) tuple.
pub fn identify_chord(pitches: &[u8]) -> Option<(String, ChordTemplate)> {
    if pitches.len() < 2 {
        return None;
    }

    // Convert to chromatic classes and sort
    let mut classes: Vec<u8> = pitches.iter().map(|p| p % 12).collect();
    classes.sort();
    classes.dedup();

    if classes.len() < 2 {
        return None;
    }

    // Try each pitch class as root
    let mut best_match: Option<(String, ChordTemplate)> = None;
    let mut best_score = 0usize;

    for &root in &classes {
        let intervals: Vec<u8> = classes.iter().map(|c| (c + 12 - root) % 12).collect();
        let mut intervals = intervals;
        intervals.sort();
        intervals.dedup();

        if let Some((name, template)) = match_intervals(&intervals)
            && intervals.len() > best_score
        {
            best_score = intervals.len();
            best_match = Some((name, template));
        }
    }

    best_match
}

fn match_intervals(intervals: &[u8]) -> Option<(String, ChordTemplate)> {
    let has = |i: u8| intervals.contains(&i);

    let (name, template) = if has(0) && has(7) && has(4) {
        ("maj".to_string(), make_template(intervals, "maj"))
    } else if has(0) && has(7) && has(3) {
        ("m".to_string(), make_template(intervals, "m"))
    } else if has(0) && has(7) && has(4) && has(10) {
        ("maj7".to_string(), make_template(intervals, "maj7"))
    } else if has(0) && has(7) && has(3) && has(10) {
        ("m7".to_string(), make_template(intervals, "m7"))
    } else if has(0) && has(7) && has(4) && has(10) {
        ("7".to_string(), make_template(intervals, "7"))
    } else if has(0) && has(6) && has(9) {
        ("dim".to_string(), make_template(intervals, "dim"))
    } else if has(0) && has(6) && has(9) && has(12) {
        ("dim7".to_string(), make_template(intervals, "dim7"))
    } else if has(0) && has(7) && has(4) && has(11) {
        ("maj7".to_string(), make_template(intervals, "maj7"))
    } else if has(0) && has(3) && has(7) {
        ("m".to_string(), make_template(intervals, "m"))
    } else if has(0) && has(4) && has(7) {
        ("maj".to_string(), make_template(intervals, "maj"))
    } else if has(0) && has(5) && has(7) {
        ("sus4".to_string(), make_template(intervals, "sus4"))
    } else if has(0) && has(2) && has(7) {
        ("sus2".to_string(), make_template(intervals, "sus2"))
    } else if has(0) && has(4) && has(8) {
        ("aug".to_string(), make_template(intervals, "aug"))
    } else if has(0) && has(7) {
        ("5".to_string(), make_template(intervals, "5"))
    } else {
        return None;
    };

    Some((name, template))
}

fn make_template(intervals: &[u8], _quality: &str) -> ChordTemplate {
    // Create a template showing which frets to play on strings
    // This is a simplified representation
    ChordTemplate {
        name: None,
        frets: intervals.iter().map(|&i| i as i32).collect(),
        fingers: vec![-1; intervals.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── detect_chords ────────────────────────────────────────────────

    #[test]
    fn detect_chords_empty_input() {
        let chords = detect_chords(&[], 0.5);
        assert!(chords.is_empty());
    }

    #[test]
    fn detect_chords_single_note() {
        let chords = detect_chords(&[(60, 0.0, 1.0, 100)], 0.5);
        assert!(chords.is_empty());
    }

    #[test]
    fn detect_chords_two_notes_same_time() {
        let notes = vec![(60, 1.0, 2.0, 100), (64, 1.0, 2.0, 90)];
        let chords = detect_chords(&notes, 0.5);
        assert_eq!(chords.len(), 1);
        assert_eq!(chords[0].time, 1.0);
        assert_eq!(chords[0].pitches.len(), 2);
        assert!(chords[0].pitches.contains(&60));
        assert!(chords[0].pitches.contains(&64));
    }

    #[test]
    fn detect_chords_two_notes_outside_window() {
        let notes = vec![(60, 0.0, 1.0, 100), (64, 10.0, 11.0, 90)];
        let chords = detect_chords(&notes, 0.5);
        assert!(chords.is_empty());
    }

    #[test]
    fn detect_chords_boundary_at_window_edge() {
        // Exactly at the window boundary: included (<=)
        let notes = vec![(60, 0.0, 1.0, 100), (64, 0.5, 1.5, 90)];
        let chords = detect_chords(&notes, 0.5);
        assert_eq!(chords.len(), 1);
        assert_eq!(chords[0].pitches.len(), 2);

        // Just past the window: excluded
        let notes2 = vec![(60, 0.0, 1.0, 100), (64, 0.51, 1.5, 90)];
        let chords2 = detect_chords(&notes2, 0.5);
        assert!(chords2.is_empty());
    }

    #[test]
    fn detect_chords_three_notes() {
        let notes = vec![(60, 0.0, 1.0, 100), (64, 0.05, 1.0, 90), (67, 0.1, 1.0, 80)];
        let chords = detect_chords(&notes, 0.5);
        assert_eq!(chords.len(), 1);
        assert_eq!(chords[0].pitches.len(), 3);
    }

    #[test]
    fn detect_chords_multiple_groups() {
        let notes = vec![
            (60, 0.0, 1.0, 100),
            (64, 0.1, 1.0, 90),
            // gap > 0.5
            (67, 2.0, 3.0, 100),
            (71, 2.1, 3.0, 90),
        ];
        let chords = detect_chords(&notes, 0.5);
        assert_eq!(chords.len(), 2);
        assert_eq!(chords[0].time, 0.0);
        assert_eq!(chords[0].pitches.len(), 2);
        assert_eq!(chords[1].time, 2.0);
        assert_eq!(chords[1].pitches.len(), 2);
    }

    #[test]
    fn detect_chords_pitches_are_sorted() {
        let notes = vec![(71, 0.0, 1.0, 100), (60, 0.05, 1.0, 90), (67, 0.1, 1.0, 80)];
        let chords = detect_chords(&notes, 0.5);
        assert_eq!(chords.len(), 1);
        assert_eq!(chords[0].pitches, vec![60, 67, 71]);
    }

    // ── pitches_to_guitar ────────────────────────────────────────────

    #[test]
    fn guitar_open_strings() {
        for (midi, expected_str) in STD_TUNING.iter().enumerate() {
            let pitch = *expected_str as u8;
            let result = single_pitch_to_guitar(pitch).unwrap();
            assert_eq!(result, (midi as u32, 0), "open string {midi}");
        }
    }

    #[test]
    fn guitar_high_pitch_returns_none() {
        // Above E4+24 = 88
        assert!(pitches_to_guitar(&[89]).is_none());
    }

    #[test]
    fn guitar_impossible_low_returns_none() {
        // Below E2 = 40
        assert!(pitches_to_guitar(&[39]).is_none());
    }

    #[test]
    fn guitar_string_conflict_resolution() {
        // D3 (50) and F#3 (54) both best-map to string 2 (D3=50).
        // Resolver must place them on different strings.
        let result = pitches_to_guitar(&[50, 54]);
        assert!(result.is_some());
        let positions = result.unwrap();
        assert_eq!(positions.len(), 2);
        let strings: Vec<u32> = positions.iter().map(|&(s, _)| s).collect();
        assert_ne!(strings[0], strings[1], "must use different strings");
    }

    #[test]
    fn guitar_normal_triad() {
        // C4 E4 G4
        let result = pitches_to_guitar(&[60, 64, 67]);
        assert!(result.is_some());
        let positions = result.unwrap();
        assert_eq!(positions.len(), 3);
        let strings: Vec<u32> = positions.iter().map(|&(s, _)| s).collect();
        let unique: std::collections::HashSet<u32> = strings.into_iter().collect();
        assert_eq!(unique.len(), 3, "each note on a unique string");
    }

    // ── pitches_to_bass ──────────────────────────────────────────────

    #[test]
    fn bass_open_strings() {
        for (midi, expected_str) in BASS_TUNING.iter().enumerate() {
            let pitch = *expected_str as u8;
            let result = single_pitch_to_bass(pitch).unwrap();
            assert_eq!(result, (midi as u32, 0), "open bass string {midi}");
        }
    }

    #[test]
    fn bass_high_pitch_returns_none() {
        // Above G2+24 = 67
        assert!(pitches_to_bass(&[68]).is_none());
    }

    #[test]
    fn bass_conflict_resolution() {
        // G2 (43) and B2 (47) both best-map to string 3 (G2=43).
        let result = pitches_to_bass(&[43, 47]);
        assert!(result.is_some());
        let positions = result.unwrap();
        assert_eq!(positions.len(), 2);
        let strings: Vec<u32> = positions.iter().map(|&(s, _)| s).collect();
        assert_ne!(strings[0], strings[1], "must use different bass strings");
    }

    // ── single_pitch_to_guitar ───────────────────────────────────────

    #[test]
    fn single_pitch_guitar_known_pitches() {
        // E4 (64) -> string 5, fret 0
        assert_eq!(single_pitch_to_guitar(64).unwrap(), (5, 0));
        // A2 (45) -> string 1, fret 0
        assert_eq!(single_pitch_to_guitar(45).unwrap(), (1, 0));
        // C4 (60) -> string 4 (B3=59), fret 1 (lowest fret distance)
        assert_eq!(single_pitch_to_guitar(60).unwrap(), (4, 1));
        // G3 (55) -> string 3 (G3=55), fret 0
        assert_eq!(single_pitch_to_guitar(55).unwrap(), (3, 0));
    }

    // ── single_pitch_to_bass ─────────────────────────────────────────

    #[test]
    fn single_pitch_bass_known_pitches() {
        // E1 (28) -> string 0, fret 0
        assert_eq!(single_pitch_to_bass(28).unwrap(), (0, 0));
        // A1 (33) -> string 1, fret 0
        assert_eq!(single_pitch_to_bass(33).unwrap(), (1, 0));
        // D2 (38) -> string 2, fret 0
        assert_eq!(single_pitch_to_bass(38).unwrap(), (2, 0));
        // G2 (43) -> string 3, fret 0
        assert_eq!(single_pitch_to_bass(43).unwrap(), (3, 0));
    }

    // ── identify_chord ───────────────────────────────────────────────

    #[test]
    fn identify_chord_single_pitch_returns_none() {
        assert!(identify_chord(&[60]).is_none());
    }

    #[test]
    fn identify_chord_c_major() {
        // C4 E4 G4 -> classes 0,4,7
        let result = identify_chord(&[60, 64, 67]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "maj");
    }

    #[test]
    fn identify_chord_c_minor() {
        // C4 Eb4 G4 -> classes 0,3,7
        let result = identify_chord(&[60, 63, 67]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "m");
    }

    #[test]
    fn identify_chord_power_fifth() {
        // C4 G4 -> classes 0,7
        let result = identify_chord(&[60, 67]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "5");
    }

    #[test]
    fn identify_chord_sus4() {
        // C4 F4 G4 -> classes 0,5,7
        let result = identify_chord(&[60, 65, 67]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "sus4");
    }

    #[test]
    fn identify_chord_sus2() {
        // C4 D4 G4 -> classes 0,2,7
        let result = identify_chord(&[60, 62, 67]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "sus2");
    }

    #[test]
    fn identify_chord_augmented() {
        // C4 E4 G#4 -> classes 0,4,8
        let result = identify_chord(&[60, 64, 68]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "aug");
    }

    #[test]
    fn identify_chord_diminished() {
        // C4 Eb4 Gb4 -> classes 0,3,6
        // Matched via root=Gb (class 6): intervals [0,6,9] -> dim
        let result = identify_chord(&[60, 63, 66]);
        assert!(result.is_some());
        let (name, _) = result.unwrap();
        assert_eq!(name, "dim");
    }
}
