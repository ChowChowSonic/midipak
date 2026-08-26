mod arrangement;
mod audio_encode;
mod chords;
mod manifest;
mod midi_utils;
mod notation;
mod synth;
mod timeline;
mod types;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser;
use rayon::prelude::*;
use rustysynth::SoundFont;

use manifest::manifest_to_yaml;
use midi_utils::load_midi;
use notation::generate_notation;
use synth::{load_soundfont, synthesize_full, synthesize_track};
use timeline::generate_timeline;
use types::{ArrangementEntry, Manifest, StemEntry};

/// Convert MIDI files to feedpak format.
#[derive(Parser, Debug)]
#[command(name = "midipak", version, about)]
struct Args {
    /// Input MIDI file path
    input: PathBuf,

    /// Output feedpak directory
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// SF2 SoundFont file for audio synthesis
    #[arg(short, long)]
    soundfont: Option<PathBuf>,

    /// Song title (default: derived from MIDI or filename)
    #[arg(short, long)]
    title: Option<String>,

    /// Artist name
    #[arg(short, long, default_value = "Unknown Artist")]
    artist: String,

    /// Skip audio synthesis (data-only output)
    #[arg(long)]
    no_audio: bool,

    /// Use WAV instead of OGG for stems
    #[arg(long)]
    wav: bool,

    /// Verbose logging
    #[arg(short, long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    if args.verbose {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    } else {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    }

    // Determine output path
    let output_dir = args.output.unwrap_or_else(|| {
        let stem = args.input.file_stem().unwrap_or_default();
        let parent = args.input.parent().unwrap_or(Path::new("."));
        parent.join(format!("{}.feedpak", stem.to_string_lossy()))
    });

    log::info!(
        "Converting {} -> {}",
        args.input.display(),
        output_dir.display()
    );

    // Create output directory structure
    fs::create_dir_all(output_dir.join("arrangements"))
        .context("creating arrangements directory")?;
    fs::create_dir_all(output_dir.join("stems")).context("creating stems directory")?;

    // Parse MIDI
    log::info!("Parsing MIDI file...");
    let midi = load_midi(&args.input).context("loading MIDI file")?;
    log::info!(
        "Found {} tracks, duration: {:.2}s",
        midi.tracks.len(),
        midi.duration_seconds
    );

    // Generate song timeline
    log::info!("Generating song timeline...");
    let tl = generate_timeline(&midi);
    let timeline_json = serde_json::to_string_pretty(&tl).context("serializing timeline")?;
    fs::write(output_dir.join("song_timeline.json"), &timeline_json)
        .context("writing song_timeline.json")?;

    // Load soundfont if audio synthesis is enabled
    let soundfont: Option<Arc<SoundFont>> = if !args.no_audio {
        if let Some(ref sf_path) = args.soundfont {
            log::info!("Loading SoundFont: {}", sf_path.display());
            Some(load_soundfont(sf_path)?)
        } else {
            log::warn!(
                "No SoundFont specified; skipping audio synthesis. Use --soundfont to provide one."
            );
            None
        }
    } else {
        None
    };

    // ── Parallel arrangement generation ──────────────────────────────────────
    log::info!("Generating arrangements...");
    let arrangement_entries: Vec<ArrangementEntry> = midi
        .tracks
        .par_iter()
        .filter(|track| !track.notes.is_empty())
        .map(|track| {
            let track_id = arrangement::make_id(&track.name);
            let inst_name = midi_utils::gm_instrument_name(track.program, track.is_drum);

            let arr = arrangement::generate_arrangement(track);
            let mut arr_path_opt: Option<String> = None;

            if let Some(ref a) = arr {
                let json = serde_json::to_string_pretty(a)
                    .with_context(|| format!("serializing arrangement {}", track_id))?;
                let path = format!("arrangements/{}.json", track_id);
                fs::write(output_dir.join(&path), &json)
                    .with_context(|| format!("writing {}", path))?;
                arr_path_opt = Some(path);
            }

            Ok(ArrangementEntry {
                id: track_id,
                name: inst_name.to_string(),
                file: arr_path_opt.unwrap_or_default(),
                tuning: arr.as_ref().and_then(|a| a.tuning.clone()),
                capo: arr.as_ref().and_then(|a| a.capo),
                r#type: if track.is_drum {
                    Some("drums".to_string())
                } else {
                    None
                },
                notation: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // ── Parallel notation generation ─────────────────────────────────────────
    log::info!("Generating notation...");
    let notation_data: Vec<(String, String)> = midi
        .tracks
        .par_iter()
        .filter(|track| !track.notes.is_empty())
        .filter_map(|track| {
            let notation = generate_notation(track, midi.ticks_per_beat)?;
            let id = arrangement::make_id(&track.name);
            Some((id, notation))
        })
        .map(|(id, notation)| {
            let json = serde_json::to_string_pretty(&notation)
                .with_context(|| format!("serializing notation {}", id))?;
            let path = format!("arrangements/notation_{}.json", id);
            fs::write(output_dir.join(&path), &json)
                .with_context(|| format!("writing {}", path))?;
            Ok((id, path))
        })
        .collect::<Result<Vec<_>>>()?;

    // Attach notation paths to arrangement entries (sequential, trivial)
    let mut arrangement_entries = arrangement_entries;
    for (id, notation_path) in &notation_data {
        if let Some(entry) = arrangement_entries.iter_mut().find(|e| e.id == *id) {
            entry.notation = Some(notation_path.clone());
        }
    }

    // ── Parallel audio synthesis ─────────────────────────────────────────────
    let mut stem_entries: Vec<StemEntry> = Vec::new();

    if let Some(ref sf) = soundfont {
        log::info!("Synthesizing audio (parallel)...");

        // Per-track: synthesize + encode WAV in one step (buffer dropped immediately after write)
        stem_entries = midi
            .tracks
            .par_iter()
            .filter(|track| !track.notes.is_empty())
            .filter_map(|track| {
                let track_id = arrangement::make_id(&track.name);
                let stem_path = format!("stems/{}.wav", track_id);

                let (left, right) = match synthesize_track(
                    sf,
                    track,
                    midi.duration_seconds,
                    midi.ticks_per_beat as u16,
                    midi.tempos.first().map_or(120.0, |t| t.bpm),
                ) {
                    Ok(bufs) => bufs,
                    Err(e) => {
                        log::warn!("Failed to synthesize track {}: {}", track.name, e);
                        return None;
                    }
                };

                if let Err(e) =
                    audio_encode::encode_wav(&output_dir.join(&stem_path), &left, &right, 44100)
                {
                    log::warn!("Failed to encode WAV for {}: {}", track.name, e);
                    return None;
                }

                Some(StemEntry {
                    id: track_id,
                    file: stem_path,
                    name: Some(track.name.clone()),
                    default: true,
                })
            })
            .collect();

        // Full mix synthesis — runs on a separate thread concurrently
        let sf_clone = Arc::clone(sf);
        let input_clone = args.input.clone();
        let full_mix_handle = std::thread::spawn(move || synthesize_full(&sf_clone, &input_clone));

        // Wait for full mix and encode
        match full_mix_handle.join() {
            Ok(Ok((left, right))) => {
                let full_path = "stems/full.wav";
                if let Err(e) =
                    audio_encode::encode_wav(&output_dir.join(full_path), &left, &right, 44100)
                {
                    log::warn!("Failed to encode full mix WAV: {}", e);
                } else {
                    stem_entries.insert(
                        0,
                        StemEntry {
                            id: "full".to_string(),
                            file: full_path.to_string(),
                            name: Some("Full Mix".to_string()),
                            default: false,
                        },
                    );
                }
            }
            Ok(Err(e)) => log::warn!("Failed to synthesize full mix: {}", e),
            Err(e) => log::warn!("Full mix synthesis thread panicked: {:?}", e),
        }
    } else if !args.no_audio {
        // No soundfont provided - create placeholder stems
        log::warn!("No SoundFont provided; creating empty WAV stems as placeholders.");
        let empty = vec![0.0f32; (midi.duration_seconds * 44100.0) as usize];

        stem_entries = midi
            .tracks
            .par_iter()
            .filter(|track| !track.notes.is_empty())
            .map(|track| {
                let track_id = arrangement::make_id(&track.name);
                let stem_path = format!("stems/{}.wav", track_id);
                audio_encode::encode_wav(&output_dir.join(&stem_path), &empty, &empty, 44100).ok();
                StemEntry {
                    id: track_id,
                    file: stem_path,
                    name: Some(track.name.clone()),
                    default: true,
                }
            })
            .collect();

        let full_path = "stems/full.wav";
        audio_encode::encode_wav(&output_dir.join(full_path), &empty, &empty, 44100)
            .context("writing placeholder full mix")?;
        stem_entries.insert(
            0,
            StemEntry {
                id: "full".to_string(),
                file: full_path.to_string(),
                name: Some("Full Mix".to_string()),
                default: false,
            },
        );
    } else {
        // --no-audio mode: still need a placeholder stem to satisfy the spec
        let empty = vec![0.0f32; (midi.duration_seconds * 44100.0) as usize];
        let full_path = "stems/full.wav";
        audio_encode::encode_wav(&output_dir.join(full_path), &empty, &empty, 44100)
            .context("writing placeholder stem")?;
        stem_entries.push(StemEntry {
            id: "full".to_string(),
            file: full_path.to_string(),
            name: Some("Full Mix".to_string()),
            default: true,
        });
    }

    // Determine title
    let title = args.title.unwrap_or_else(|| {
        args.input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string())
    });

    // Build manifest
    log::info!("Writing manifest.yaml...");
    let manifest = Manifest::new(
        title,
        args.artist,
        midi.duration_seconds,
        arrangement_entries,
        stem_entries,
        Some("song_timeline.json".to_string()),
    );

    let yaml = manifest_to_yaml(&manifest);
    fs::write(output_dir.join("manifest.yaml"), &yaml).context("writing manifest.yaml")?;

    log::info!("Done! Output written to {}", output_dir.display());
    Ok(())
}
