use std::fs;
use std::io::BufWriter;
use std::path::Path;

use anyhow::{Context, Result};

/// Encode f32 stereo samples to a WAV file.
pub fn encode_wav(path: &Path, left: &[f32], right: &[f32], sample_rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let file =
        fs::File::create(path).with_context(|| format!("creating WAV file {}", path.display()))?;
    let mut writer = hound::WavWriter::new(BufWriter::new(file), spec)
        .with_context(|| format!("initializing WAV writer for {}", path.display()))?;

    for i in 0..left.len().min(right.len()) {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        writer.write_sample(l).context("writing left sample")?;
        writer.write_sample(r).context("writing right sample")?;
    }

    writer.finalize().context("finalizing WAV file")?;
    Ok(())
}

/// Mix two stereo buffers together (additive, clipping).
#[allow(dead_code)]
pub fn mix_stereo(
    left_a: &[f32],
    right_a: &[f32],
    left_b: &[f32],
    right_b: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let len = left_a.len().max(left_b.len());
    let mut left = vec![0.0f32; len];
    let mut right = vec![0.0f32; len];

    for i in 0..len {
        let l_a = left_a.get(i).copied().unwrap_or(0.0);
        let r_a = right_a.get(i).copied().unwrap_or(0.0);
        let l_b = left_b.get(i).copied().unwrap_or(0.0);
        let r_b = right_b.get(i).copied().unwrap_or(0.0);

        left[i] = (l_a + l_b).clamp(-1.0, 1.0);
        right[i] = (r_a + r_b).clamp(-1.0, 1.0);
    }

    (left, right)
}

/// Apply a gain factor to a stereo buffer.
#[allow(dead_code)]
pub fn apply_gain(left: &mut [f32], right: &mut [f32], gain: f32) {
    for s in left.iter_mut() {
        *s = (*s * gain).clamp(-1.0, 1.0);
    }
    for s in right.iter_mut() {
        *s = (*s * gain).clamp(-1.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn encode_wav_creates_file_with_riff_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.wav");
        let left = vec![0.5f32; 10];
        let right = vec![0.5f32; 10];

        encode_wav(&path, &left, &right, 44100).unwrap();

        let mut file = fs::File::open(&path).unwrap();
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).unwrap();

        assert_eq!(&buf[0..4], b"RIFF");
        assert_eq!(&buf[8..12], b"WAVE");
    }

    #[test]
    fn encode_wav_handles_empty_buffers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.wav");
        let left: Vec<f32> = vec![];
        let right: Vec<f32> = vec![];

        encode_wav(&path, &left, &right, 44100).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn encode_wav_handles_different_length_buffers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diff.wav");
        let left = vec![0.5f32; 100];
        let right = vec![0.5f32; 50];

        encode_wav(&path, &left, &right, 44100).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn encode_wav_clips_values_above_1() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clip.wav");
        let left = vec![2.0f32, -2.0f32];
        let right = vec![0.0f32, 0.0f32];

        encode_wav(&path, &left, &right, 44100).unwrap();

        let mut reader = hound::WavReader::open(&path).unwrap();
        let samples: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(samples[0], 32767);
        assert_eq!(samples[1], 0);
        assert_eq!(samples[2], -32767);
        assert_eq!(samples[3], 0);
    }

    #[test]
    fn encode_wav_different_sample_rates() {
        let dir = tempfile::tempdir().unwrap();

        for &rate in &[22050u32, 44100, 48000] {
            let path = dir.path().join(format!("{}.wav", rate));
            let left = vec![0.5f32; 10];
            let right = vec![0.5f32; 10];
            encode_wav(&path, &left, &right, rate).unwrap();

            let reader = hound::WavReader::open(&path).unwrap();
            assert_eq!(reader.spec().sample_rate, rate);
        }
    }

    #[test]
    fn mix_stereo_equal_length_buffers() {
        let la = vec![0.3f32, 0.4];
        let ra = vec![0.1f32, 0.2];
        let lb = vec![0.1f32, 0.2];
        let rb = vec![0.3f32, 0.4];

        let (left, right) = mix_stereo(&la, &ra, &lb, &rb);
        assert!((left[0] - 0.4).abs() < 1e-6);
        assert!((left[1] - 0.6).abs() < 1e-6);
        assert!((right[0] - 0.4).abs() < 1e-6);
        assert!((right[1] - 0.6).abs() < 1e-6);
    }

    #[test]
    fn mix_stereo_different_lengths() {
        let la = vec![0.1f32, 0.2, 0.3, 0.4];
        let ra = vec![0.1f32, 0.2, 0.3, 0.4];
        let lb = vec![0.1f32, 0.2];
        let rb = vec![0.1f32, 0.2];

        let (left, right) = mix_stereo(&la, &ra, &lb, &rb);
        assert_eq!(left.len(), 4);
        assert_eq!(right.len(), 4);
        assert!((left[0] - 0.2).abs() < 1e-6);
        assert!((left[2] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn mix_stereo_clipping() {
        let la = vec![0.8f32];
        let ra = vec![0.8f32];
        let lb = vec![0.8f32];
        let rb = vec![0.8f32];

        let (left, right) = mix_stereo(&la, &ra, &lb, &rb);
        assert_eq!(left[0], 1.0);
        assert_eq!(right[0], 1.0);
    }

    #[test]
    fn mix_stereo_with_silence() {
        let la = vec![0.3f32, -0.5, 0.7];
        let ra = vec![-0.2f32, 0.4, 0.1];
        let lb = vec![0.0f32; 3];
        let rb = vec![0.0f32; 3];

        let (left, right) = mix_stereo(&la, &ra, &lb, &rb);
        for i in 0..3 {
            assert!((left[i] - la[i]).abs() < 1e-6);
            assert!((right[i] - ra[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn mix_stereo_empty_inputs() {
        let (left, right) = mix_stereo(&[], &[], &[], &[]);
        assert!(left.is_empty());
        assert!(right.is_empty());
    }

    #[test]
    fn apply_gain_identity() {
        let mut left = vec![0.5f32, -0.3, 0.0];
        let mut right = vec![0.2f32, -0.7, 1.0];
        apply_gain(&mut left, &mut right, 1.0);
        assert!((left[0] - 0.5).abs() < 1e-6);
        assert!((left[1] - (-0.3)).abs() < 1e-6);
        assert!((right[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn apply_gain_zero() {
        let mut left = vec![0.5f32, -0.3];
        let mut right = vec![0.2f32, -0.7];
        apply_gain(&mut left, &mut right, 0.0);
        for s in left.iter().chain(right.iter()) {
            assert_eq!(*s, 0.0);
        }
    }

    #[test]
    fn apply_gain_amplifies() {
        let mut left = vec![0.3f32];
        let mut right = vec![0.4f32];
        apply_gain(&mut left, &mut right, 2.0);
        assert!((left[0] - 0.6).abs() < 1e-6);
        assert!((right[0] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn apply_gain_clips() {
        let mut left = vec![0.8f32];
        let mut right = vec![-0.8f32];
        apply_gain(&mut left, &mut right, 2.0);
        assert_eq!(left[0], 1.0);
        assert_eq!(right[0], -1.0);
    }

    #[test]
    fn apply_gain_inverts() {
        let mut left = vec![0.5f32, -0.3];
        let mut right = vec![-0.2f32, 0.7];
        apply_gain(&mut left, &mut right, -1.0);
        assert!((left[0] - (-0.5)).abs() < 1e-6);
        assert!((left[1] - 0.3).abs() < 1e-6);
        assert!((right[0] - 0.2).abs() < 1e-6);
        assert!((right[1] - (-0.7)).abs() < 1e-6);
    }

    #[test]
    fn apply_gain_on_silence() {
        let mut left = vec![0.0f32; 5];
        let mut right = vec![0.0f32; 5];
        apply_gain(&mut left, &mut right, 5.0);
        for s in left.iter().chain(right.iter()) {
            assert_eq!(*s, 0.0);
        }
    }
}
