use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use midly::{MidiMessage, Smf, Timing, TrackEventKind};

use crate::types::{TempoEvent, TimeSignatureEvent};

#[derive(Debug, Clone)]
pub struct MidiTrack {
    pub name: String,
    #[allow(dead_code)]
    pub channel: u8,
    pub program: u8,
    pub notes: Vec<MidiNote>,
    pub is_drum: bool,
}

#[derive(Debug, Clone)]
pub struct MidiNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_time: f64,
    pub end_time: f64,
}

pub struct MidiData {
    pub tracks: Vec<MidiTrack>,
    pub tempos: Vec<TempoEvent>,
    pub time_signatures: Vec<TimeSignatureEvent>,
    #[allow(dead_code)]
    pub total_ticks: u64,
    pub ticks_per_beat: u64,
    pub duration_seconds: f64,
}

pub fn load_midi(path: &Path) -> Result<MidiData> {
    let data = fs::read(path).with_context(|| format!("reading MIDI file {}", path.display()))?;
    let smf = Smf::parse(&data).context("parsing MIDI data")?;

    let ticks_per_beat = match smf.header.timing {
        Timing::Metrical(tpb) => tpb.as_int() as u64,
        _ => anyhow::bail!("Time-code based MIDI timing is not supported"),
    };

    // Collect raw events: tempos, time signatures, notes, program changes, track names
    let mut raw_tempos: Vec<(u64, f64)> = Vec::new();
    let mut raw_ts: Vec<(u64, Vec<u32>)> = Vec::new();
    let mut raw_note_on: Vec<(u8, u64, u8, u8)> = Vec::new(); // (channel, tick, pitch, vel)
    let mut raw_note_off: Vec<(u8, u64, u8)> = Vec::new(); // (channel, tick, pitch)
    let mut channel_programs: HashMap<u8, u8> = HashMap::new();
    let mut channel_to_name: HashMap<u8, String> = HashMap::new();

    for track in smf.tracks.iter() {
        let mut tick: u64 = 0;
        let mut current_name: Option<String> = None;
        let mut track_channels: Vec<u8> = Vec::new();
        for event in track.iter() {
            tick += event.delta.as_int() as u64;
            match event.kind {
                TrackEventKind::Meta(meta) => {
                    use midly::MetaMessage::*;
                    match meta {
                        Tempo(t) => {
                            let bpm = 60_000_000.0 / t.as_int() as f64;
                            raw_tempos.push((tick, bpm));
                        }
                        TimeSignature(n, d, _, _) => {
                            raw_ts.push((tick, vec![n as u32, 2u32.pow(d as u32)]));
                        }
                        TrackName(name) => {
                            current_name = Some(String::from_utf8_lossy(name).to_string());
                        }
                        _ => {}
                    }
                }
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } => {
                            if vel.as_int() > 0 {
                                raw_note_on.push((ch, tick, key.as_int(), vel.as_int()));
                                if !track_channels.contains(&ch) {
                                    track_channels.push(ch);
                                }
                            } else {
                                raw_note_off.push((ch, tick, key.as_int()));
                            }
                        }
                        MidiMessage::NoteOff { key, .. } => {
                            raw_note_off.push((ch, tick, key.as_int()));
                        }
                        MidiMessage::ProgramChange { program } => {
                            channel_programs.insert(ch, program.as_int());
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if let Some(name) = current_name {
            for ch in track_channels {
                channel_to_name.entry(ch).or_insert(name.clone());
            }
        }
    }

    // Build tempo map in tick order
    raw_tempos.sort_by_key(|(tick, _)| *tick);
    let mut tempo_map: Vec<(u64, f64, f64)> = Vec::new(); // (tick, accumulated_seconds, bpm)
    {
        let mut acc = 0.0f64;
        let mut last_tick = 0u64;
        let mut current_bpm = 120.0f64;
        tempo_map.push((0, 0.0, 120.0));
        for (tick, bpm) in &raw_tempos {
            if *tick > last_tick {
                acc += (*tick - last_tick) as f64 / ticks_per_beat as f64 * (60.0 / current_bpm);
            }
            current_bpm = *bpm;
            tempo_map.push((*tick, acc, current_bpm));
            last_tick = *tick;
        }
    }

    // tick -> seconds converter
    let tick_to_time = |tick: u64| -> f64 {
        let mut time = 0.0;
        let mut base_tick = 0u64;
        let mut bpm = 120.0f64;
        for (t, acc, b) in &tempo_map {
            if *t > tick {
                break;
            }
            time = *acc;
            base_tick = *t;
            bpm = *b;
        }
        time + (tick - base_tick) as f64 / ticks_per_beat as f64 * (60.0 / bpm)
    };

    // Build note-off index: (channel, pitch) -> sorted list of off-ticks
    let mut off_index: HashMap<(u8, u8), Vec<u64>> = HashMap::new();
    for (ch, tick, pitch) in &raw_note_off {
        off_index.entry((*ch, *pitch)).or_default().push(*tick);
    }
    for offs in off_index.values_mut() {
        offs.sort();
    }

    // Track which off events have been consumed
    let mut off_consumed: HashMap<(u8, u8), usize> = HashMap::new();

    // Group notes by channel
    let mut channel_notes: HashMap<u8, Vec<MidiNote>> = HashMap::new();
    for (ch, tick, pitch, vel) in &raw_note_on {
        let key = (*ch, *pitch);
        let idx = off_consumed.entry(key).or_insert(0);
        let end_tick = if let Some(offs) = off_index.get(&key) {
            offs.iter()
                .skip(*idx)
                .find(|off| **off >= *tick)
                .copied()
                .inspect(|_| {
                    *idx += 1;
                })
                .unwrap_or(*tick + ticks_per_beat / 4)
        } else {
            *tick + ticks_per_beat / 4
        };

        channel_notes.entry(*ch).or_default().push(MidiNote {
            pitch: *pitch,
            velocity: *vel,
            start_tick: *tick,
            end_tick,
            start_time: 0.0,
            end_time: 0.0,
        });
    }

    // Apply tick-to-time and sort
    for notes in channel_notes.values_mut() {
        for note in notes.iter_mut() {
            note.start_time = tick_to_time(note.start_tick);
            note.end_time = tick_to_time(note.end_tick);
        }
        notes.sort_by(|a, b| a.start_time.partial_cmp(&b.start_time).unwrap());
    }

    // Total duration
    let max_tick = raw_note_on
        .iter()
        .map(|(_, tick, _, _)| *tick)
        .max()
        .unwrap_or(0);
    let duration_seconds = tick_to_time(max_tick + ticks_per_beat);

    // Build output tempo/TS events
    let tempos: Vec<TempoEvent> = raw_tempos
        .iter()
        .map(|(tick, bpm)| TempoEvent {
            time: tick_to_time(*tick),
            bpm: *bpm,
        })
        .collect();
    let tempos = if tempos.is_empty() {
        vec![TempoEvent {
            time: 0.0,
            bpm: 120.0,
        }]
    } else {
        tempos
    };

    raw_ts.sort_by_key(|(tick, _)| *tick);
    let time_signatures: Vec<TimeSignatureEvent> = raw_ts
        .iter()
        .map(|(tick, ts)| TimeSignatureEvent {
            time: tick_to_time(*tick),
            ts: ts.clone(),
        })
        .collect();

    // Build tracks
    let mut tracks = Vec::new();
    for (ch, notes) in channel_notes {
        let is_drum = ch == 9;
        let program = channel_programs.get(&ch).copied().unwrap_or(0);
        let name = if is_drum {
            "Drums".to_string()
        } else {
            channel_to_name
                .get(&ch)
                .cloned()
                .unwrap_or_else(|| format!("Channel {}", ch))
        };

        tracks.push(MidiTrack {
            name,
            channel: ch,
            program,
            notes,
            is_drum,
        });
    }

    Ok(MidiData {
        tracks,
        tempos,
        time_signatures,
        total_ticks: max_tick,
        ticks_per_beat,
        duration_seconds,
    })
}

pub fn gm_instrument_name(program: u8, is_drum: bool) -> &'static str {
    if is_drum {
        return "Drums";
    }
    match program {
        0 => "Acoustic Grand Piano",
        1 => "Bright Acoustic Piano",
        2 => "Electric Grand Piano",
        3 => "Honky-tonk Piano",
        4 => "Electric Piano 1",
        5 => "Electric Piano 2",
        6 => "Harpsichord",
        7 => "Clavinet",
        8 => "Celesta",
        9 => "Glockenspiel",
        10 => "Music Box",
        11 => "Vibraphone",
        12 => "Marimba",
        13 => "Xylophone",
        14 => "Tubular Bells",
        15 => "Dulcimer",
        16 => "Drawbar Organ",
        17 => "Percussive Organ",
        18 => "Rock Organ",
        19 => "Church Organ",
        20 => "Reed Organ",
        21 => "Accordion",
        22 => "Harmonica",
        23 => "Tango Accordion",
        24 => "Acoustic Guitar (nylon)",
        25 => "Acoustic Guitar (steel)",
        26 => "Electric Guitar (jazz)",
        27 => "Electric Guitar (clean)",
        28 => "Electric Guitar (muted)",
        29 => "Overdriven Guitar",
        30 => "Distortion Guitar",
        31 => "Guitar Harmonics",
        32 => "Acoustic Bass",
        33 => "Electric Bass (finger)",
        34 => "Electric Bass (pick)",
        35 => "Fretless Bass",
        36 => "Slap Bass 1",
        37 => "Slap Bass 2",
        38 => "Synth Bass 1",
        39 => "Synth Bass 2",
        40 => "Violin",
        41 => "Viola",
        42 => "Cello",
        43 => "Contrabass",
        44 => "Tremolo Strings",
        45 => "Pizzicato Strings",
        46 => "Orchestral Harp",
        47 => "Timpani",
        48 => "String Ensemble 1",
        49 => "String Ensemble 2",
        50 => "Synth Strings 1",
        51 => "Synth Strings 2",
        52 => "Choir Aahs",
        53 => "Voice Oohs",
        54 => "Synth Voice",
        55 => "Orchestra Hit",
        56 => "Trumpet",
        57 => "Trombone",
        58 => "Tuba",
        59 => "Muted Trumpet",
        60 => "French Horn",
        61 => "Brass Section",
        62 => "Synth Brass 1",
        63 => "Synth Brass 2",
        64 => "Soprano Sax",
        65 => "Alto Sax",
        66 => "Tenor Sax",
        67 => "Baritone Sax",
        68 => "Oboe",
        69 => "English Horn",
        70 => "Bassoon",
        71 => "Clarinet",
        72 => "Piccolo",
        73 => "Flute",
        74 => "Recorder",
        75 => "Pan Flute",
        76 => "Blown Bottle",
        77 => "Shakuhachi",
        78 => "Whistle",
        79 => "Ocarina",
        80 => "Lead 1 (square)",
        81 => "Lead 2 (sawtooth)",
        82 => "Lead 3 (calliope)",
        83 => "Lead 4 (chiff)",
        84 => "Lead 5 (charang)",
        85 => "Lead 6 (voice)",
        86 => "Lead 7 (fifths)",
        87 => "Lead 8 (bass + lead)",
        88 => "Pad 1 (new age)",
        89 => "Pad 2 (warm)",
        90 => "Pad 3 (polysynth)",
        91 => "Pad 4 (choir)",
        92 => "Pad 5 (bowed)",
        93 => "Pad 6 (metallic)",
        94 => "Pad 7 (halo)",
        95 => "Pad 8 (sweep)",
        96 => "FX 1 (rain)",
        97 => "FX 2 (soundtrack)",
        98 => "FX 3 (crystal)",
        99 => "FX 4 (atmosphere)",
        100 => "FX 5 (brightness)",
        101 => "FX 6 (goblins)",
        102 => "FX 7 (echoes)",
        103 => "FX 8 (sci-fi)",
        104 => "Sitar",
        105 => "Banjo",
        106 => "Shamisen",
        107 => "Koto",
        108 => "Kalimba",
        109 => "Bagpipe",
        110 => "Fiddle",
        111 => "Shanai",
        112 => "Tinkle Bell",
        113 => "Agogo",
        114 => "Steel Drums",
        115 => "Woodblock",
        116 => "Taiko Drum",
        117 => "Melodic Tom",
        118 => "Synth Drum",
        119 => "Reverse Cymbal",
        120 => "Guitar Fret Noise",
        121 => "Breath Noise",
        122 => "Seashore",
        123 => "Bird Tweet",
        124 => "Telephone Ring",
        125 => "Helicopter",
        126 => "Applause",
        127 => "Gunshot",
        _ => "Unknown",
    }
}

#[allow(dead_code)]
pub fn midi_note_name(pitch: u8) -> String {
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (pitch / 12) as i32 - 1;
    let note = names[(pitch % 12) as usize];
    format!("{}{}", note, octave)
}

#[cfg(test)]
mod tests {
    use super::*;
    use midly::{Format, Header, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind, num};
    // ── gm_instrument_name ──────────────────────────────────────────

    #[test]
    fn gm_drums_returns_drums() {
        assert_eq!(gm_instrument_name(0, true), "Drums");
        assert_eq!(gm_instrument_name(127, true), "Drums");
    }

    #[test]
    fn gm_program_0_is_acoustic_grand_piano() {
        assert_eq!(gm_instrument_name(0, false), "Acoustic Grand Piano");
    }

    #[test]
    fn gm_program_127_is_gunshot() {
        assert_eq!(gm_instrument_name(127, false), "Gunshot");
    }

    #[test]
    fn gm_program_60_is_french_horn() {
        assert_eq!(gm_instrument_name(60, false), "French Horn");
    }

    #[test]
    fn gm_out_of_range_returns_unknown() {
        assert_eq!(gm_instrument_name(128, false), "Unknown");
        assert_eq!(gm_instrument_name(255, false), "Unknown");
    }

    // ── midi_note_name ──────────────────────────────────────────────

    #[test]
    fn note_c4() {
        assert_eq!(midi_note_name(60), "C4");
    }

    #[test]
    fn note_a4() {
        assert_eq!(midi_note_name(69), "A4");
    }

    #[test]
    fn note_c0() {
        assert_eq!(midi_note_name(12), "C0");
    }

    #[test]
    fn note_lowest_c_minus1() {
        assert_eq!(midi_note_name(0), "C-1");
    }

    #[test]
    fn note_c_sharp_4() {
        assert_eq!(midi_note_name(61), "C#4");
    }

    #[test]
    fn note_d_sharp_4() {
        assert_eq!(midi_note_name(63), "D#4");
    }

    #[test]
    fn note_b4() {
        assert_eq!(midi_note_name(71), "B4");
    }

    #[test]
    fn note_high_c8() {
        assert_eq!(midi_note_name(108), "C8");
    }

    // ── load_midi helpers ───────────────────────────────────────────

    fn write_midi(tmp: &std::path::Path, header: Header, tracks: Vec<midly::Track<'_>>) {
        let smf = Smf { header, tracks };
        let mut f = std::fs::File::create(tmp).unwrap();
        smf.write_std(&mut f).unwrap();
    }

    fn note_on(ch: u8, key: u8, vel: u8, delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: num::u4::new(ch),
                message: MidiMessage::NoteOn {
                    key: num::u7::new(key),
                    vel: num::u7::new(vel),
                },
            },
        }
    }

    fn note_off(ch: u8, key: u8, vel: u8, delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: num::u4::new(ch),
                message: MidiMessage::NoteOff {
                    key: num::u7::new(key),
                    vel: num::u7::new(vel),
                },
            },
        }
    }

    fn program_change(ch: u8, program: u8, delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: num::u4::new(ch),
                message: MidiMessage::ProgramChange {
                    program: num::u7::new(program),
                },
            },
        }
    }

    fn tempo_event(uspb: u32, delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Meta(midly::MetaMessage::Tempo(num::u24::new(uspb))),
        }
    }

    fn track_name_event(name: &'static [u8], delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Meta(midly::MetaMessage::TrackName(name)),
        }
    }

    fn end_of_track(delta: u32) -> TrackEvent<'static> {
        TrackEvent {
            delta: num::u28::new(delta),
            kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
        }
    }

    // ── load_midi tests ────────────────────────────────────────────

    #[test]
    fn load_midi_invalid_path() {
        let result = load_midi(std::path::Path::new("/nonexistent/path/test.mid"));
        assert!(result.is_err());
    }

    #[test]
    fn load_midi_invalid_file_contents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.mid");
        std::fs::write(&path, b"not a midi file").unwrap();
        let result = load_midi(&path);
        assert!(result.is_err());
    }

    #[test]
    fn load_midi_single_track_with_120_bpm() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tempo.mid");
        let events = vec![
            track_name_event(b"Tempo Track", 0),
            // 120 BPM = 500_000 us per beat
            tempo_event(500_000, 0),
            // Note C4 (60) on channel 0, vel 100, at tick 0
            note_on(0, 60, 100, 0),
            // Note off after 480 ticks (one beat)
            note_off(0, 60, 0, 480),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        assert_eq!(data.ticks_per_beat, 480);
        assert_eq!(data.tempos.len(), 1);
        assert!((data.tempos[0].bpm - 120.0).abs() < 0.1);
    }

    #[test]
    fn load_midi_note_times() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.mid");
        let events = vec![
            track_name_event(b"Piano", 0),
            // Both note_ons at tick 0, then note_offs later
            note_on(0, 60, 80, 0),   // tick 0
            note_on(0, 64, 90, 0),   // tick 0 (delta 0 from previous)
            note_off(0, 60, 0, 240), // tick 240
            note_off(0, 64, 0, 240), // tick 480
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        let track = &data.tracks[0];
        assert_eq!(track.notes.len(), 2);
        // Both notes start at tick 0
        assert_eq!(track.notes[0].start_tick, 0);
        assert_eq!(track.notes[1].start_tick, 0);
        // First note ends at tick 240
        assert_eq!(track.notes[0].end_tick, 240);
        // Second note ends at tick 480
        assert_eq!(track.notes[1].end_tick, 480);
        // Velocities
        assert_eq!(track.notes[0].velocity, 80);
        assert_eq!(track.notes[1].velocity, 90);
    }

    #[test]
    fn load_midi_default_tempo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("default_tempo.mid");
        let events = vec![
            track_name_event(b"Default", 0),
            note_on(0, 60, 100, 0),
            note_off(0, 60, 0, 480),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        // Default tempo should be 120 BPM
        assert_eq!(data.tempos.len(), 1);
        assert!((data.tempos[0].bpm - 120.0).abs() < 0.1);
    }

    #[test]
    fn load_midi_drum_channel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drums.mid");
        let events = vec![
            note_on(9, 36, 127, 0),
            note_off(9, 36, 0, 480),
            note_on(9, 42, 100, 0),
            note_off(9, 42, 0, 480),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        let drum_track = data.tracks.iter().find(|t| t.is_drum).unwrap();
        assert_eq!(drum_track.name, "Drums");
        assert_eq!(drum_track.channel, 9);
        assert_eq!(drum_track.notes.len(), 2);
    }

    #[test]
    fn load_midi_program_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("program_change.mid");
        let events = vec![
            track_name_event(b"Lead", 0),
            program_change(0, 80, 0),
            note_on(0, 60, 100, 0),
            note_off(0, 60, 0, 480),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        assert_eq!(data.tracks.len(), 1);
        assert_eq!(data.tracks[0].program, 80);
    }

    #[test]
    fn load_midi_velocity() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("velocity.mid");
        let events = vec![
            track_name_event(b"Vel", 0),
            note_on(0, 60, 30, 0),
            note_off(0, 60, 0, 480),
            note_on(0, 62, 127, 0),
            note_off(0, 62, 0, 480),
            note_on(0, 64, 1, 0),
            note_off(0, 64, 0, 480),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        let track = &data.tracks[0];
        assert_eq!(track.notes.len(), 3);
        assert_eq!(track.notes[0].velocity, 30);
        assert_eq!(track.notes[1].velocity, 127);
        assert_eq!(track.notes[2].velocity, 1);
    }

    #[test]
    fn load_midi_two_tempo_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("two_tempo.mid");
        // 120 BPM then 60 BPM
        let events = vec![
            track_name_event(b"Tempo", 0),
            tempo_event(500_000, 0),     // 120 BPM at tick 0
            tempo_event(1_000_000, 480), // 60 BPM at tick 480
            note_on(0, 60, 100, 0),
            note_off(0, 60, 0, 240),
            note_on(0, 60, 100, 0),
            note_off(0, 60, 0, 240),
            end_of_track(0),
        ];
        let header = Header::new(Format::SingleTrack, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![events]);

        let data = load_midi(&path).unwrap();
        assert_eq!(data.tempos.len(), 2);
        assert!((data.tempos[0].bpm - 120.0).abs() < 0.1);
        assert!((data.tempos[1].bpm - 60.0).abs() < 0.1);
        // First tempo at t=0, second at t=0.5s (one beat at 120 BPM)
        assert!(data.tempos[1].time > 0.49 && data.tempos[1].time < 0.51);
    }

    #[test]
    fn load_midi_multi_track_names_match_channels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi_track_names.mid");

        // Track 0: tempo track (no notes)
        let tempo_track = vec![tempo_event(500_000, 0), end_of_track(0)];

        // Track 1: "Piano" on channel 0 with notes
        let piano_track = vec![
            track_name_event(b"Piano", 0),
            program_change(0, 0, 0),
            note_on(0, 60, 80, 0),
            note_off(0, 60, 0, 480),
            end_of_track(0),
        ];

        // Track 2: "Guitar" on channel 1 with notes
        let guitar_track = vec![
            track_name_event(b"Guitar", 0),
            program_change(1, 25, 0),
            note_on(1, 64, 90, 0),
            note_off(1, 64, 0, 480),
            end_of_track(0),
        ];

        // Track 3: "Drums" on channel 9
        let drums_track = vec![
            track_name_event(b"Drums", 0),
            note_on(9, 36, 100, 0),
            note_off(9, 36, 0, 120),
            end_of_track(0),
        ];

        // Track 4: "Bass" on channel 2 with notes
        let bass_track = vec![
            track_name_event(b"Bass", 0),
            program_change(2, 33, 0),
            note_on(2, 36, 70, 0),
            note_off(2, 36, 0, 480),
            end_of_track(0),
        ];

        let header = Header::new(Format::Parallel, Timing::Metrical(num::u15::new(480)));
        write_midi(
            &path,
            header,
            vec![
                tempo_track,
                piano_track,
                guitar_track,
                drums_track,
                bass_track,
            ],
        );

        let data = load_midi(&path).unwrap();
        assert_eq!(data.tracks.len(), 4);

        // Build a map of name -> channel to check correctness
        let mut name_to_channel: Vec<(&str, u8)> = data
            .tracks
            .iter()
            .map(|t| (t.name.as_str(), t.channel))
            .collect();
        name_to_channel.sort();

        assert_eq!(
            name_to_channel,
            vec![("Bass", 2), ("Drums", 9), ("Guitar", 1), ("Piano", 0),]
        );

        // Verify programs match
        let mut name_to_program: Vec<(&str, u8)> = data
            .tracks
            .iter()
            .map(|t| (t.name.as_str(), t.program))
            .collect();
        name_to_program.sort();
        assert_eq!(
            name_to_program,
            vec![("Bass", 33), ("Drums", 0), ("Guitar", 25), ("Piano", 0),]
        );

        // Verify notes per track
        let mut name_to_notes: Vec<(&str, usize)> = data
            .tracks
            .iter()
            .map(|t| (t.name.as_str(), t.notes.len()))
            .collect();
        name_to_notes.sort();
        assert_eq!(
            name_to_notes,
            vec![("Bass", 1), ("Drums", 1), ("Guitar", 1), ("Piano", 1),]
        );
    }

    #[test]
    fn load_midi_empty_track_does_not_shift_names() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty_track_shift.mid");

        // Track 0: name "Empty" but NO notes
        let empty_track = vec![track_name_event(b"Empty", 0), end_of_track(0)];

        // Track 1: "Lead" on channel 0 with notes
        let lead_track = vec![
            track_name_event(b"Lead", 0),
            note_on(0, 60, 80, 0),
            note_off(0, 60, 0, 480),
            end_of_track(0),
        ];

        // Track 2: "Rhythm" on channel 1 with notes
        let rhythm_track = vec![
            track_name_event(b"Rhythm", 0),
            note_on(1, 64, 90, 0),
            note_off(1, 64, 0, 480),
            end_of_track(0),
        ];

        let header = Header::new(Format::Parallel, Timing::Metrical(num::u15::new(480)));
        write_midi(&path, header, vec![empty_track, lead_track, rhythm_track]);

        let data = load_midi(&path).unwrap();
        assert_eq!(data.tracks.len(), 2);

        let mut names: Vec<&str> = data.tracks.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["Lead", "Rhythm"]);
    }
}
