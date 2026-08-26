/// Simple test that generates a minimal MIDI file and converts it to feedpak.
fn main() {
    use midly::{Header, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind, num::u28};

    let header = Header {
        format: midly::Format::SingleTrack,
        timing: Timing::Metrical(480.into()),
    };

    let mut events: Vec<TrackEvent<'static>> = Vec::new();

    // Add a tempo event: 120 BPM = 500000 microseconds per beat
    events.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(midly::MetaMessage::Tempo(500_000.into())),
    });

    // Time signature 4/4
    events.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(midly::MetaMessage::TimeSignature(4, 2, 24, 8)),
    });

    // Track name
    events.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(midly::MetaMessage::TrackName(b"Piano")),
    });

    // Program change to piano (program 0)
    events.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Midi {
            channel: 0.into(),
            message: MidiMessage::ProgramChange { program: 0.into() },
        },
    });

    // Play a C major scale: C4 D4 E4 F4 G4 A4 B4 C5
    let notes: Vec<(u8, u8)> = vec![
        (60, 100), // C4
        (62, 100), // D4
        (64, 100), // E4
        (65, 100), // F4
        (67, 100), // G4
        (69, 100), // A4
        (71, 100), // B4
        (72, 100), // C5
    ];

    let ticks_per_note: u64 = 480; // quarter note

    let mut current_tick: u64 = 0;
    for (pitch, vel) in &notes {
        // Note on
        events.push(TrackEvent {
            delta: u28::new((current_tick) as u32),
            kind: TrackEventKind::Midi {
                channel: 0.into(),
                message: MidiMessage::NoteOn {
                    key: (*pitch).into(),
                    vel: (*vel).into(),
                },
            },
        });
        current_tick = 0;

        // Note off after half a beat
        events.push(TrackEvent {
            delta: u28::new((ticks_per_note / 2) as u32),
            kind: TrackEventKind::Midi {
                channel: 0.into(),
                message: MidiMessage::NoteOff {
                    key: (*pitch).into(),
                    vel: 0.into(),
                },
            },
        });

        // Wait for remaining half beat
        current_tick = ticks_per_note / 2;
    }

    // End of track
    events.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
    });

    let smf = Smf {
        header,
        tracks: vec![events],
    };

    let mut output = Vec::new();
    smf.write(&mut output).expect("writing MIDI");

    std::fs::write("test_scale.mid", &output).expect("writing file");
    println!("Wrote test_scale.mid ({} bytes)", output.len());
}
