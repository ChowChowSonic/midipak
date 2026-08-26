use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

mod integration;
use integration::{make_multi_track, make_piano_scale};

fn run_midipak(args: &[&str]) -> Command {
    let mut cmd = Command::cargo_bin("midipak").unwrap();
    cmd.args(args);
    cmd
}

#[test]
fn test_cli_help() {
    run_midipak(&["--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Convert MIDI"));
}

#[test]
fn test_cli_version() {
    run_midipak(&["--version"])
        .assert()
        .success()
        .stdout(predicate::str::contains("midipak"));
}

#[test]
fn test_cli_no_args() {
    run_midipak(&[]).assert().failure();
}

#[test]
fn test_cli_missing_input() {
    run_midipak(&["nonexistent_file.mid"]).assert().failure();
}

#[test]
fn test_cli_no_audio_creates_output() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("test.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);

    run_midipak(&[
        input.to_str().unwrap(),
        "--no-audio",
        "-o",
        output.to_str().unwrap(),
    ])
    .assert()
    .success();

    assert!(output.join("manifest.yaml").exists());
    assert!(output.join("song_timeline.json").exists());
    assert!(output.join("arrangements").is_dir());
    assert!(output.join("stems").is_dir());
}

#[test]
fn test_cli_with_title() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("test.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);

    run_midipak(&[
        input.to_str().unwrap(),
        "--no-audio",
        "-o",
        output.to_str().unwrap(),
        "--title",
        "My Song",
    ])
    .assert()
    .success();

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(manifest.contains("title: \"My Song\""));
}

#[test]
fn test_cli_with_artist() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("test.mid");
    let output = tmp.path().join("output");

    make_piano_scale(&input);

    run_midipak(&[
        input.to_str().unwrap(),
        "--no-audio",
        "-o",
        output.to_str().unwrap(),
        "--artist",
        "Test Artist",
    ])
    .assert()
    .success();

    let manifest = fs::read_to_string(output.join("manifest.yaml")).unwrap();
    assert!(manifest.contains("artist: \"Test Artist\""));
}

#[test]
fn test_cli_default_output_dir() {
    let tmp = TempDir::new().unwrap();
    let input = tmp.path().join("song.mid");

    make_piano_scale(&input);

    run_midipak(&[input.to_str().unwrap(), "--no-audio"])
        .current_dir(tmp.path())
        .assert()
        .success();

    assert!(tmp.path().join("song.feedpak").is_dir());
    assert!(tmp.path().join("song.feedpak/manifest.yaml").exists());
}
