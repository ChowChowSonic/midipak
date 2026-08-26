use std::fs;
use std::path::Path;

use midly::{Format, Header, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

pub struct TestTrack {
    pub name: String,
    pub program: u8,
    pub channel: u8,
    pub is_drum: bool,
    pub notes: Vec<(u8, u8, u64, u64)>, // (pitch, velocity, start_tick, end_tick)
}

pub fn make_test_midi(path: &Path, tracks: &[TestTrack]) {
    let ticks_per_beat: u16 = 480;

    let header = Header {
        format: Format::Parallel,
        timing: Timing::Metrical(ticks_per_beat.into()),
    };

    let mut all_tracks: Vec<Vec<TrackEvent<'static>>> = Vec::new();

    // Tempo track (track 0 for Format 1)
    {
        let mut tempo_track: Vec<TrackEvent<'static>> = Vec::new();

        // 120 BPM = 500000 microseconds per beat
        tempo_track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(midly::MetaMessage::Tempo(500_000.into())),
        });

        // Time signature 4/4
        tempo_track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(midly::MetaMessage::TimeSignature(4, 2, 24, 8)),
        });

        tempo_track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
        });

        all_tracks.push(tempo_track);
    }

    // Data tracks
    for track in tracks {
        let mut events: Vec<TrackEvent<'static>> = Vec::new();

        // Track name
        let name: &'static [u8] = Box::leak(track.name.clone().into_boxed_str()).as_bytes();
        events.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(midly::MetaMessage::TrackName(name)),
        });

        // Program change
        if !track.is_drum {
            events.push(TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Midi {
                    channel: track.channel.into(),
                    message: MidiMessage::ProgramChange {
                        program: track.program.into(),
                    },
                },
            });
        }

        // Note events sorted by (start_tick, !is_on, pitch)
        let mut note_events: Vec<(u64, bool, u8, u8)> = Vec::new();
        for &(pitch, vel, start, end) in &track.notes {
            note_events.push((start, true, pitch, vel));
            note_events.push((end, false, pitch, 0));
        }
        note_events.sort_by_key(|(tick, is_on, pitch, _)| (*tick, !is_on, *pitch));

        let mut last_tick: u64 = 0;
        for &(tick, is_on, pitch, vel) in &note_events {
            let delta = (tick - last_tick) as u32;
            last_tick = tick;

            let message = if is_on {
                MidiMessage::NoteOn {
                    key: pitch.into(),
                    vel: vel.into(),
                }
            } else {
                MidiMessage::NoteOff {
                    key: pitch.into(),
                    vel: 0.into(),
                }
            };

            events.push(TrackEvent {
                delta: delta.into(),
                kind: TrackEventKind::Midi {
                    channel: track.channel.into(),
                    message,
                },
            });
        }

        // End of track
        events.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
        });

        all_tracks.push(events);
    }

    let smf = Smf {
        header,
        tracks: all_tracks,
    };
    let mut output = Vec::new();
    smf.write(&mut output).expect("writing MIDI");

    fs::write(path, &output).expect("writing test MIDI file");
}

pub fn make_piano_scale(path: &Path) {
    let notes: Vec<(u8, u8, u64, u64)> = vec![
        (60, 80, 0, 240),
        (62, 80, 240, 480),
        (64, 80, 480, 720),
        (65, 80, 720, 960),
        (67, 80, 960, 1200),
        (69, 80, 1200, 1440),
        (71, 80, 1440, 1680),
        (72, 80, 1680, 1920),
    ];

    make_test_midi(
        path,
        &[TestTrack {
            name: "Piano".to_string(),
            program: 0,
            channel: 0,
            is_drum: false,
            notes,
        }],
    );
}

pub fn make_multi_track(path: &Path) {
    make_test_midi(
        path,
        &[
            TestTrack {
                name: "Piano".to_string(),
                program: 0,
                channel: 0,
                is_drum: false,
                notes: vec![(60, 80, 0, 480)],
            },
            TestTrack {
                name: "Guitar".to_string(),
                program: 25,
                channel: 1,
                is_drum: false,
                notes: vec![(64, 80, 0, 480)],
            },
            TestTrack {
                name: "Drums".to_string(),
                program: 0,
                channel: 9,
                is_drum: true,
                notes: vec![(36, 100, 0, 120)],
            },
        ],
    );
}

pub fn make_guitar_track(path: &Path) {
    make_test_midi(
        path,
        &[TestTrack {
            name: "Guitar".to_string(),
            program: 25,
            channel: 0,
            is_drum: false,
            notes: vec![(60, 80, 0, 480), (64, 80, 0, 480), (67, 80, 0, 480)],
        }],
    );
}

pub fn make_bass_track(path: &Path) {
    make_test_midi(
        path,
        &[TestTrack {
            name: "Bass".to_string(),
            program: 33,
            channel: 0,
            is_drum: false,
            notes: vec![(36, 80, 0, 480), (40, 80, 480, 960)],
        }],
    );
}

pub fn make_drum_track(path: &Path) {
    make_test_midi(
        path,
        &[TestTrack {
            name: "Drums".to_string(),
            program: 0,
            channel: 9,
            is_drum: true,
            notes: vec![
                (36, 100, 0, 120),
                (38, 100, 240, 360),
                (42, 80, 480, 540),
                (36, 100, 720, 840),
            ],
        }],
    );
}
