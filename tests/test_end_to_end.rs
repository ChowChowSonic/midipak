use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

mod integration;
use integration::{
    make_bass_track, make_drum_track, make_guitar_track, make_multi_track, make_piano_scale,
};

fn run_midipak_no_audio(input: &std::path::Path, output: &std::path::Path) {
    Command::cargo_bin("midipak")
        .unwrap()
        .args([
            input.to_str().unwrap(),
            "--no-audio",
            "-o",
            output.to_str().unwrap(),
        ])
        .assert()
        .success();
}

fn run_midipak_no_soundfont(input: &std::path::Path, output: &std::path::Path) {
    // No --no-audio, no --soundfont — creates placeholder stems
    Command::cargo_bin("midipak")
        .unwrap()
        .args([input.to_str().unwrap(), "-o", output.to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn test_e2e_piano_scale_no_audio() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(manifest.contains("arrangements:"));
    assert!(manifest.contains("stems:"));
    assert!(output.join("song_timeline.json").exists());
}

#[test]
fn test_e2e_multi_track_no_audio() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_multi_track(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    // Should have 3 arrangement entries (piano, guitar, drums)
    let arrangement_count = manifest.matches("  - id:").count();
    assert!(
        arrangement_count >= 3,
        "Expected >=3 arrangements, got {}",
        arrangement_count
    );
}

#[test]
fn test_e2e_timeline_json_valid() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output);

    let json = fs::read_to_string(output.join("song_timeline.json")).unwrap();
    let timeline: midipak::types::SongTimeline = serde_json::from_str(&json).unwrap();
    assert_eq!(timeline.version, 1);
}

#[test]
fn test_e2e_arrangement_json_valid() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_guitar_track(&input);
    run_midipak_no_audio(&input, &output);

    let entries = fs::read_dir(output.join("arrangements")).unwrap();
    let json_files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path().extension().map_or(false, |ext| ext == "json")
                && !e
                    .path()
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("notation_")
        })
        .collect();

    assert!(!json_files.is_empty(), "No arrangement JSON files found");

    for entry in &json_files {
        let json = fs::read_to_string(entry.path()).unwrap();
        let _arr: midipak::types::Arrangement = serde_json::from_str(&json).unwrap();
    }
}

#[test]
fn test_e2e_guitar_has_tuning() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_guitar_track(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(
        manifest.contains("tuning: [0, 0, 0, 0, 0, 0]"),
        "Guitar tuning not found in manifest:\n{}",
        manifest
    );
}

#[test]
fn test_e2e_bass_has_tuning() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_bass_track(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(
        manifest.contains("tuning: [0, 0, 0, 0]"),
        "Bass tuning not found in manifest:\n{}",
        manifest
    );
}

#[test]
fn test_e2e_piano_no_arrangement_file() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    // Piano arrangement should have no file: line (empty file field skipped)
    // Find the piano arrangement section and check it has no file: line
    let lines: Vec<&str> = manifest.lines().collect();
    let mut in_piano = false;
    let mut has_file = false;
    for line in &lines {
        if line.contains("- id: piano") {
            in_piano = true;
        } else if in_piano && line.starts_with("  - id:") {
            break; // next arrangement
        } else if in_piano && line.trim().starts_with("file:") {
            has_file = true;
        }
    }
    assert!(!has_file, "Piano arrangement should not have a file field");
}

#[test]
fn test_e2e_drum_type() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_drum_track(&input);
    run_midipak_no_audio(&input, &output);

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(
        manifest.contains("type: drums"),
        "Drum type not found in manifest:\n{}",
        manifest
    );
}

#[test]
fn test_e2e_placeholder_stems() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_soundfont(&input, &output);

    let stems_dir = output.join("stems");
    assert!(stems_dir.is_dir());

    let wav_files: Vec<_> = fs::read_dir(&stems_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "wav"))
        .collect();

    assert!(!wav_files.is_empty(), "No WAV stem files created");
}

#[test]
fn test_e2e_notation_valid() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output);

    let entries = fs::read_dir(output.join("arrangements")).unwrap();
    let notation_files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("notation_")
        })
        .collect();

    assert!(!notation_files.is_empty(), "No notation files found");

    for entry in &notation_files {
        let json = fs::read_to_string(entry.path()).unwrap();
        let notation: midipak::types::Notation = serde_json::from_str(&json).unwrap();
        assert_eq!(notation.version, 1);
        assert!(!notation.measures.is_empty());
    }
}

#[test]
fn test_e2e_output_directory_structure() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output);

    assert!(output.join("manifest.yaml").is_file());
    assert!(output.join("song_timeline.json").is_file());
    assert!(output.join("arrangements").is_dir());
    assert!(output.join("stems").is_dir());
}

#[test]
fn test_e2e_deterministic() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("input.mid");
    let output1 = tmp.path().join("output1");
    let output2 = tmp.path().join("output2");

    make_piano_scale(&input);
    run_midipak_no_audio(&input, &output1);
    run_midipak_no_audio(&input, &output2);

    let m1 = fs::read_to_string(output1.join("manifest.yaml")).unwrap();
    let m2 = fs::read_to_string(output2.join("manifest.yaml")).unwrap();
    assert_eq!(m1, m2, "Manifests differ between runs");

    let t1 = fs::read_to_string(output1.join("song_timeline.json")).unwrap();
    let t2 = fs::read_to_string(output2.join("song_timeline.json")).unwrap();
    assert_eq!(t1, t2, "Timelines differ between runs");
}
