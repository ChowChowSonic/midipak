use crate::types::{ArrangementEntry, Manifest, StemEntry};

/// Generate the manifest YAML string manually (avoids a YAML dependency).
pub fn manifest_to_yaml(manifest: &Manifest) -> String {
    let mut out = String::new();

    out.push_str(&format!(
        "feedpak_version: \"{}\"\n",
        manifest.feedpak_version
    ));
    out.push_str(&format!("title: \"{}\"\n", escape_yaml(&manifest.title)));
    out.push_str(&format!("artist: \"{}\"\n", escape_yaml(&manifest.artist)));

    if let Some(ref album) = manifest.album {
        out.push_str(&format!("album: \"{}\"\n", escape_yaml(album)));
    }
    if let Some(year) = manifest.year {
        out.push_str(&format!("year: {}\n", year));
    }

    out.push_str(&format!("duration: {:.3}\n", manifest.duration));

    // Arrangements
    out.push_str("arrangements:\n");
    for arr in &manifest.arrangements {
        out.push_str(&format!("  - id: {}\n", arr.id));
        out.push_str(&format!("    name: \"{}\"\n", escape_yaml(&arr.name)));
        if !arr.file.is_empty() {
            out.push_str(&format!("    file: {}\n", arr.file));
        }
        if let Some(ref tuning) = arr.tuning {
            let vals: Vec<String> = tuning.iter().map(|v| v.to_string()).collect();
            out.push_str(&format!("    tuning: [{}]\n", vals.join(", ")));
        }
        if let Some(capo) = arr.capo {
            out.push_str(&format!("    capo: {}\n", capo));
        }
        if let Some(ref r#type) = arr.r#type {
            out.push_str(&format!("    type: {}\n", r#type));
        }
        if let Some(ref notation) = arr.notation {
            out.push_str(&format!("    notation: {}\n", notation));
        }
    }

    // Stems
    out.push_str("stems:\n");
    for stem in &manifest.stems {
        out.push_str(&format!("  - id: {}\n", stem.id));
        out.push_str(&format!("    file: {}\n", stem.file));
        if let Some(ref name) = stem.name {
            out.push_str(&format!("    name: \"{}\"\n", escape_yaml(name)));
        }
        out.push_str(&format!(
            "    default: {}\n",
            if stem.default { "true" } else { "false" }
        ));
    }

    // Song timeline
    if let Some(ref path) = manifest.song_timeline {
        out.push_str(&format!("song_timeline: {}\n", path));
    }

    out
}

fn escape_yaml(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

impl Manifest {
    /// Create a manifest from the given data.
    pub fn new(
        title: String,
        artist: String,
        duration: f64,
        arrangements: Vec<ArrangementEntry>,
        stems: Vec<StemEntry>,
        song_timeline: Option<String>,
    ) -> Self {
        Manifest {
            feedpak_version: "1.19.0".to_string(),
            title,
            artist,
            album: None,
            year: None,
            duration,
            arrangements,
            stems,
            song_timeline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ArrangementEntry, StemEntry};

    fn make_arr(id: &str, name: &str, file: &str) -> ArrangementEntry {
        ArrangementEntry {
            id: id.to_string(),
            name: name.to_string(),
            file: file.to_string(),
            tuning: None,
            capo: None,
            r#type: None,
            notation: None,
        }
    }

    fn make_stem(id: &str, file: &str, default: bool) -> StemEntry {
        StemEntry {
            id: id.to_string(),
            file: file.to_string(),
            name: None,
            default,
        }
    }

    // ── Manifest::new ──────────────────────────────────────────────────────

    #[test]
    fn new_sets_feedpak_version_and_none_optional_fields() {
        let m = Manifest::new("Title".into(), "Artist".into(), 120.0, vec![], vec![], None);
        assert_eq!(m.feedpak_version, "1.19.0");
        assert_eq!(m.title, "Title");
        assert_eq!(m.artist, "Artist");
        assert_eq!(m.duration, 120.0);
        assert!(m.album.is_none());
        assert!(m.year.is_none());
        assert!(m.song_timeline.is_none());
        assert!(m.arrangements.is_empty());
        assert!(m.stems.is_empty());
    }

    // ── manifest_to_yaml – basic fields ────────────────────────────────────

    #[test]
    fn yaml_contains_required_top_level_fields() {
        let m = Manifest::new(
            "My Song".into(),
            "Artist Name".into(),
            63.456,
            vec![make_arr("a1", "Lead", "lead.mid")],
            vec![make_stem("s1", "vocals.ogg", true)],
            None,
        );
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("feedpak_version: \"1.19.0\""));
        assert!(yaml.contains("title: \"My Song\""));
        assert!(yaml.contains("artist: \"Artist Name\""));
        assert!(yaml.contains("duration: 63.456"));
    }

    #[test]
    fn yaml_duration_has_three_decimal_places() {
        let m = Manifest::new("T".into(), "A".into(), 10.1, vec![], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("duration: 10.100"));
    }

    // ── Optional fields: album, year, song_timeline ────────────────────────

    #[test]
    fn yaml_with_album_and_year() {
        let mut m = Manifest::new("T".into(), "A".into(), 1.0, vec![], vec![], None);
        m.album = Some("My Album".into());
        m.year = Some(2024);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("album: \"My Album\""));
        assert!(yaml.contains("year: 2024"));
    }

    #[test]
    fn yaml_without_album_and_year() {
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(!yaml.contains("album:"));
        assert!(!yaml.contains("year:"));
    }

    #[test]
    fn yaml_with_song_timeline() {
        let m = Manifest::new(
            "T".into(),
            "A".into(),
            1.0,
            vec![],
            vec![],
            Some("timeline.json".into()),
        );
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("song_timeline: timeline.json"));
    }

    #[test]
    fn yaml_without_song_timeline() {
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(!yaml.contains("song_timeline:"));
    }

    // ── Arrangements ───────────────────────────────────────────────────────

    #[test]
    fn arrangement_with_all_optional_fields() {
        let arr = ArrangementEntry {
            id: "a1".into(),
            name: "Jazz".into(),
            file: "jazz.mid".into(),
            tuning: Some(vec![64, 59, 55, 50, 45, 40]),
            capo: Some(2),
            r#type: Some("lead".into()),
            notation: Some("notation.json".into()),
        };
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![arr], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("  - id: a1"));
        assert!(yaml.contains("    name: \"Jazz\""));
        assert!(yaml.contains("    file: jazz.mid"));
        assert!(yaml.contains("    tuning: [64, 59, 55, 50, 45, 40]"));
        assert!(yaml.contains("    capo: 2"));
        assert!(yaml.contains("    type: lead"));
        assert!(yaml.contains("    notation: notation.json"));
    }

    #[test]
    fn arrangement_empty_file_omits_file_line() {
        let arr = ArrangementEntry {
            id: "a2".into(),
            name: "Rhythm".into(),
            file: String::new(),
            tuning: None,
            capo: None,
            r#type: None,
            notation: None,
        };
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![arr], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(!yaml.contains("    file: "));
    }

    // ── Stems ──────────────────────────────────────────────────────────────

    #[test]
    fn stem_with_name() {
        let stem = StemEntry {
            id: "s1".into(),
            file: "vocals.ogg".into(),
            name: Some("Vocals".into()),
            default: true,
        };
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![], vec![stem], None);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("  - id: s1"));
        assert!(yaml.contains("    file: vocals.ogg"));
        assert!(yaml.contains("    name: \"Vocals\""));
        assert!(yaml.contains("    default: true"));
    }

    #[test]
    fn stem_without_name() {
        let stem = StemEntry {
            id: "s2".into(),
            file: "drums.ogg".into(),
            name: None,
            default: false,
        };
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![], vec![stem], None);
        let yaml = manifest_to_yaml(&m);
        assert!(!yaml.contains("    name:"));
        assert!(yaml.contains("    default: false"));
    }

    // ── YAML escaping ──────────────────────────────────────────────────────

    #[test]
    fn title_with_quotes_and_backslashes() {
        let m = Manifest::new(
            r#"He said \"hi\""#.into(),
            "A".into(),
            1.0,
            vec![],
            vec![],
            None,
        );
        let yaml = manifest_to_yaml(&m);
        // backslash escaped first, then quote
        assert!(yaml.contains(r#"title: "He said \\\"hi\\\"""#));
    }

    #[test]
    fn artist_with_backslash() {
        let m = Manifest::new(
            "T".into(),
            r#"C:\path\name"#.into(),
            1.0,
            vec![],
            vec![],
            None,
        );
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains(r#"artist: "C:\\path\\name""#));
    }

    // ── Multiple arrangements and stems ────────────────────────────────────

    #[test]
    fn multiple_arrangements_and_stems() {
        let arrs = vec![
            ArrangementEntry {
                id: "a1".into(),
                name: "Lead".into(),
                file: "lead.mid".into(),
                tuning: None,
                capo: None,
                r#type: None,
                notation: None,
            },
            ArrangementEntry {
                id: "a2".into(),
                name: "Rhythm".into(),
                file: "rhythm.mid".into(),
                tuning: Some(vec![60, 55, 50]),
                capo: Some(3),
                r#type: Some("rhythm".into()),
                notation: None,
            },
        ];
        let stems = vec![
            make_stem("s1", "bass.ogg", false),
            make_stem("s2", "drums.ogg", true),
        ];
        let m = Manifest::new("T".into(), "A".into(), 1.0, arrs, stems, None);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains("  - id: a1"));
        assert!(yaml.contains("  - id: a2"));
        assert!(yaml.contains("    capo: 3"));
        assert!(yaml.contains("  - id: s1"));
        assert!(yaml.contains("  - id: s2"));
    }

    // ── Arrangement name escaping ──────────────────────────────────────────

    #[test]
    fn arrangement_name_with_quotes() {
        let arr = make_arr("a1", r#"Rock "n" Roll"#, "file.mid");
        let m = Manifest::new("T".into(), "A".into(), 1.0, vec![arr], vec![], None);
        let yaml = manifest_to_yaml(&m);
        assert!(yaml.contains(r#"    name: "Rock \"n\" Roll""#));
    }
}
