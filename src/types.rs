use serde::{Deserialize, Serialize};

// ── Manifest ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub feedpak_version: String,
    pub title: String,
    pub artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    pub duration: f64,
    pub arrangements: Vec<ArrangementEntry>,
    pub stems: Vec<StemEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song_timeline: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrangementEntry {
    pub id: String,
    pub name: String,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capo: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StemEntry {
    pub id: String,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub default: bool,
}

// ── Arrangement JSON (guitar tab) ────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Arrangement {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capo: Option<u32>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub chords: Vec<Chord>,
    #[serde(default)]
    pub templates: Vec<ChordTemplate>,
    #[serde(default)]
    pub beats: Vec<Beat>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub t: f64,
    pub s: u32,
    pub f: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sus: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ho: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub po: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bn: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chord {
    pub t: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<usize>,
    #[serde(default)]
    pub notes: Vec<ChordNote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChordNote {
    pub s: u32,
    pub f: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sus: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChordTemplate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub frets: Vec<i32>,
    #[serde(default)]
    pub fingers: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beat {
    pub time: f64,
    pub measure: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    pub time: f64,
}

// ── Notation JSON ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notation {
    pub version: u32,
    pub instrument: String,
    #[serde(default)]
    pub staves: Vec<Staff>,
    pub measures: Vec<Measure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Staff {
    pub id: String,
    pub clef: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measure {
    pub idx: u32,
    pub t: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ts: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ks: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tempo: Option<f64>,
    #[serde(default)]
    pub staves: std::collections::BTreeMap<String, MeasureStaff>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasureStaff {
    pub voices: Vec<Voice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voice {
    pub v: u32,
    pub beats: Vec<NotationBeat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotationBeat {
    pub t: f64,
    pub dur: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<bool>,
    #[serde(default)]
    pub notes: Vec<NotationNote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotationNote {
    pub midi: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tied: Option<bool>,
}

// ── Song Timeline ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongTimeline {
    pub version: u32,
    #[serde(default)]
    pub tempos: Vec<TempoEvent>,
    #[serde(default)]
    pub time_signatures: Vec<TimeSignatureEvent>,
    #[serde(default)]
    pub beats: Vec<Beat>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempoEvent {
    pub time: f64,
    pub bpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSignatureEvent {
    pub time: f64,
    pub ts: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_roundtrip() {
        let m = Manifest {
            feedpak_version: "1.0".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            album: Some("Album".into()),
            year: Some(2024),
            duration: 180.5,
            arrangements: vec![ArrangementEntry {
                id: "arr1".into(),
                name: "Standard".into(),
                file: "arr1.json".into(),
                tuning: Some(vec![64, 59, 55, 50, 45, 40]),
                capo: Some(2),
                r#type: Some("guitar".into()),
                notation: Some("n1.json".into()),
            }],
            stems: vec![StemEntry {
                id: "st1".into(),
                file: "st1.wav".into(),
                name: Some("Guitar".into()),
                default: true,
            }],
            song_timeline: Some("timeline.json".into()),
        };
        let json = serde_json::to_string(&m).unwrap();
        let back: Manifest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.feedpak_version, m.feedpak_version);
        assert_eq!(back.title, m.title);
        assert_eq!(back.artist, m.artist);
        assert_eq!(back.album, m.album);
        assert_eq!(back.year, m.year);
        assert_eq!(back.duration, m.duration);
        assert_eq!(back.arrangements.len(), 1);
        assert_eq!(back.stems.len(), 1);
        assert_eq!(back.song_timeline, m.song_timeline);
    }

    #[test]
    fn arrangement_roundtrip() {
        let a = Arrangement {
            name: "Standard".into(),
            tuning: Some(vec![64, 59, 55, 50, 45, 40]),
            capo: None,
            notes: vec![Note {
                t: 0.0,
                s: 0,
                f: 5,
                sus: None,
                v: Some(100),
                ho: None,
                po: None,
                bn: None,
            }],
            chords: vec![],
            templates: vec![],
            beats: vec![Beat {
                time: 0.0,
                measure: 0,
            }],
            sections: vec![Section {
                name: "Intro".into(),
                number: Some(1),
                time: 0.0,
            }],
        };
        let json = serde_json::to_string(&a).unwrap();
        let back: Arrangement = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name, a.name);
        assert_eq!(back.tuning, a.tuning);
        assert_eq!(back.capo, a.capo);
        assert_eq!(back.notes.len(), 1);
        assert_eq!(back.beats.len(), 1);
        assert_eq!(back.sections.len(), 1);
    }

    #[test]
    fn notation_roundtrip() {
        let n = Notation {
            version: 1,
            instrument: "guitar".into(),
            staves: vec![Staff {
                id: "s1".into(),
                clef: "treble".into(),
                label: Some("Guitar".into()),
            }],
            measures: vec![Measure {
                idx: 0,
                t: 0.0,
                ts: Some(vec![4, 4]),
                ks: None,
                tempo: Some(120.0),
                staves: {
                    let mut m = std::collections::BTreeMap::new();
                    m.insert(
                        "s1".into(),
                        MeasureStaff {
                            voices: vec![Voice {
                                v: 0,
                                beats: vec![NotationBeat {
                                    t: 0.0,
                                    dur: 4,
                                    rest: None,
                                    notes: vec![NotationNote {
                                        midi: 60,
                                        tied: Some(true),
                                    }],
                                }],
                            }],
                        },
                    );
                    m
                },
            }],
        };
        let json = serde_json::to_string(&n).unwrap();
        let back: Notation = serde_json::from_str(&json).unwrap();
        assert_eq!(back.version, n.version);
        assert_eq!(back.instrument, n.instrument);
        assert_eq!(back.staves.len(), 1);
        assert_eq!(back.measures.len(), 1);
        let bm = &back.measures[0];
        assert_eq!(bm.ts, Some(vec![4, 4]));
        assert_eq!(bm.ks, None);
        assert_eq!(bm.tempo, Some(120.0));
        let bv = &bm.staves["s1"].voices[0];
        assert_eq!(bv.beats[0].notes[0].midi, 60);
        assert_eq!(bv.beats[0].notes[0].tied, Some(true));
    }

    #[test]
    fn song_timeline_roundtrip() {
        let st = SongTimeline {
            version: 1,
            tempos: vec![TempoEvent {
                time: 0.0,
                bpm: 120.0,
            }],
            time_signatures: vec![TimeSignatureEvent {
                time: 0.0,
                ts: vec![4, 4],
            }],
            beats: vec![Beat {
                time: 0.0,
                measure: 0,
            }],
            sections: vec![Section {
                name: "Verse".into(),
                number: None,
                time: 0.0,
            }],
        };
        let json = serde_json::to_string(&st).unwrap();
        let back: SongTimeline = serde_json::from_str(&json).unwrap();
        assert_eq!(back.version, st.version);
        assert_eq!(back.tempos.len(), 1);
        assert_eq!(back.time_signatures.len(), 1);
        assert_eq!(back.beats.len(), 1);
        assert_eq!(back.sections.len(), 1);
        assert_eq!(back.sections[0].number, None);
    }

    #[test]
    fn note_none_fields_skipped() {
        let note = Note {
            t: 1.0,
            s: 2,
            f: 3,
            sus: None,
            v: None,
            ho: None,
            po: None,
            bn: None,
        };
        let json = serde_json::to_string(&note).unwrap();
        assert!(json.contains("\"t\":1.0"));
        assert!(json.contains("\"s\":2"));
        assert!(json.contains("\"f\":3"));
        assert!(!json.contains("sus"));
        assert!(!json.contains("\"v\""));
        assert!(!json.contains("\"ho\""));
        assert!(!json.contains("\"po\""));
        assert!(!json.contains("\"bn\""));
    }

    #[test]
    fn note_some_fields_included() {
        let note = Note {
            t: 1.0,
            s: 2,
            f: 3,
            sus: Some(0.5),
            v: Some(80),
            ho: Some(true),
            po: Some(false),
            bn: Some(0.25),
        };
        let json = serde_json::to_string(&note).unwrap();
        assert!(json.contains("\"sus\":0.5"));
        assert!(json.contains("\"v\":80"));
        assert!(json.contains("\"ho\":true"));
        assert!(json.contains("\"po\":false"));
        assert!(json.contains("\"bn\":0.25"));
    }

    #[test]
    fn stem_entry_default_field_serialized() {
        let stem = StemEntry {
            id: "s1".into(),
            file: "s1.wav".into(),
            name: None,
            default: true,
        };
        let json = serde_json::to_string(&stem).unwrap();
        assert!(json.contains("\"default\":true"));

        let back: StemEntry = serde_json::from_str(&json).unwrap();
        assert!(back.default);

        let stem2 = StemEntry {
            id: "s2".into(),
            file: "s2.wav".into(),
            name: Some("Drums".into()),
            default: false,
        };
        let json2 = serde_json::to_string(&stem2).unwrap();
        assert!(json2.contains("\"default\":false"));

        let back2: StemEntry = serde_json::from_str(&json2).unwrap();
        assert!(!back2.default);
        assert_eq!(back2.name, Some("Drums".into()));
    }

    #[test]
    fn arrangement_entry_roundtrip() {
        let ae = ArrangementEntry {
            id: "a1".into(),
            name: "Fingerstyle".into(),
            file: "a1.json".into(),
            tuning: Some(vec![64, 59, 55, 50, 45, 40]),
            capo: Some(3),
            r#type: Some("guitar".into()),
            notation: Some("n1.json".into()),
        };
        let json = serde_json::to_string(&ae).unwrap();
        let back: ArrangementEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, ae.id);
        assert_eq!(back.name, ae.name);
        assert_eq!(back.file, ae.file);
        assert_eq!(back.tuning, ae.tuning);
        assert_eq!(back.capo, ae.capo);
        assert_eq!(back.r#type, ae.r#type);
        assert_eq!(back.notation, ae.notation);
    }
}
