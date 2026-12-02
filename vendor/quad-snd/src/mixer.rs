use crate::{AudioContext, PlaySoundParams};

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;

enum AudioMessage {
    AddSound(u32, Arc<[f32]>),
    Play(u32, u32, bool, f32),
    Stop(u32),
    StopAll(u32),
    SetVolume(u32, f32),
    SetVolumeAll(u32, f32),
    Delete(u32),
}

#[derive(Debug)]
pub struct SoundState {
    sound_id: u32,
    play_id: u32,
    sample: usize,
    data: Arc<[f32]>,
    looped: bool,
    volume: f32,
}

impl SoundState {
    fn get_samples(&mut self, n: usize) -> &[f32] {
        // (rrbtd6) Past the end gives nothing (slicing past it panicked the audio thread).
        let data = self.data.get(self.sample..).unwrap_or(&[]);

        self.sample += n;

        match data.get(..n) {
            Some(data) => data,
            None => data,
        }
    }

    fn rewind(&mut self) {
        self.sample = 0;
    }
}

pub struct Mixer {
    rx: mpsc::Receiver<AudioMessage>,
    sounds: HashMap<u32, Arc<[f32]>>,
    mixer_state: Vec<SoundState>,
}

pub struct MixerBuilder {
    rx: mpsc::Receiver<AudioMessage>,
}

pub struct MixerControl {
    tx: mpsc::Sender<AudioMessage>,
    sound_id: Cell<u32>,
    play_id: Cell<u32>,
}

pub struct Playback {
    play_id: u32,
}

impl Playback {
    pub fn stop(self, ctx: &AudioContext) {
        ctx.mixer_ctrl.send(AudioMessage::Stop(self.play_id));
    }

    pub fn set_volume(&self, ctx: &AudioContext, volume: f32) {
        ctx.mixer_ctrl
            .send(AudioMessage::SetVolume(self.play_id, volume));
    }
}

impl MixerControl {
    pub fn load(&self, data: &[u8]) -> u32 {
        // (rrbtd6) Bytes that don't decode load as a silent sound (was a panic).
        self.load_samples(load_samples_from_file(data).unwrap_or_default().into())
    }

    pub fn load_samples(&self, samples: Arc<[f32]>) -> u32 {
        let sound_id = self.sound_id.get();
        self.tx
            .send(crate::mixer::AudioMessage::AddSound(sound_id, samples))
            .unwrap_or_else(|_| println!("Audio thread died"));
        self.sound_id.set(sound_id + 1);

        sound_id
    }

    pub fn play(&self, sound_id: u32, params: PlaySoundParams) -> Playback {
        let play_id = self.play_id.get();

        self.send(AudioMessage::Play(
            sound_id,
            play_id,
            params.looped,
            params.volume,
        ));

        self.play_id.set(play_id + 1);

        Playback { play_id }
    }

    pub fn stop(&self, play_id: u32) {
        self.send(AudioMessage::Stop(play_id));
    }

    pub fn stop_all(&self, sound_id: u32) {
        self.send(AudioMessage::StopAll(sound_id));
    }

    pub fn set_volume_all(&self, sound_id: u32, volume: f32) {
        self.send(AudioMessage::SetVolumeAll(sound_id, volume));
    }

    pub fn delete(&self, sound_id: u32) {
        self.send(AudioMessage::Delete(sound_id));
    }

    fn send(&self, message: AudioMessage) {
        self.tx
            .send(message)
            .unwrap_or_else(|_| println!("Audio thread died"))
    }
}

impl MixerBuilder {
    pub fn build(self) -> Mixer {
        Mixer {
            rx: self.rx,
            sounds: HashMap::new(),
            mixer_state: vec![],
        }
    }
}

impl Mixer {
    pub fn new() -> (MixerBuilder, MixerControl) {
        let (tx, rx) = mpsc::channel();

        (
            MixerBuilder { rx },
            MixerControl {
                tx,
                sound_id: Cell::new(0),
                play_id: Cell::new(0),
            },
        )
    }

    pub fn fill_audio_buffer(&mut self, buffer: &mut [f32], frames: usize) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                AudioMessage::AddSound(id, data) => {
                    // (rrbtd6) An empty sound is never played: a looped one would rewind forever
                    // without producing a sample (an audio thread spinning at 100%).
                    if !data.is_empty() {
                        self.sounds.insert(id, data);
                    }
                }
                AudioMessage::Play(sound_id, play_id, looped, volume) => {
                    if let Some(data) = self.sounds.get(&sound_id) {
                        self.mixer_state.push(SoundState {
                            sound_id,
                            play_id,
                            sample: 0,
                            data: data.clone(),
                            looped,
                            volume,
                        });
                    }
                }
                AudioMessage::Stop(play_id) => {
                    if let Some(i) = self.mixer_state.iter().position(|s| s.play_id == play_id) {
                        self.mixer_state.swap_remove(i);
                    }
                }
                AudioMessage::StopAll(sound_id) => {
                    for i in (0..self.mixer_state.len()).rev() {
                        if self.mixer_state[i].sound_id == sound_id {
                            self.mixer_state.swap_remove(i);
                        }
                    }
                }
                AudioMessage::SetVolume(play_id, volume) => {
                    if let Some(sound) = self.mixer_state.iter_mut().find(|s| s.play_id == play_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::SetVolumeAll(sound_id, volume) => {
                    for sound in self
                        .mixer_state
                        .iter_mut()
                        .filter(|s| s.sound_id == sound_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::Delete(sound_id) => {
                    for i in (0..self.mixer_state.len()).rev() {
                        if self.mixer_state[i].sound_id == sound_id {
                            self.mixer_state.swap_remove(i);
                        }
                    }
                    self.sounds.remove(&sound_id);
                }
            }
        }

        // zeroize the buffer
        buffer.fill(0.0);

        // Note: Doing manual iteration so we can remove sounds that finished playing
        let mut i = 0;

        while let Some(sound) = self.mixer_state.get_mut(i) {
            let volume = sound.volume;
            let mut remainder = buffer.len();

            loop {
                let samples = sound.get_samples(remainder);

                for (b, s) in buffer.iter_mut().zip(samples) {
                    *b += s * volume;
                }

                remainder -= samples.len();

                if remainder > 0 && sound.looped && !sound.data.is_empty() {
                    sound.rewind();
                    continue;
                }

                break;
            }

            if remainder > 0 {
                self.mixer_state.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// Parse ogg/wav/etc and get  resampled to 44100, 2 channel data
pub fn load_samples_from_file(bytes: &[u8]) -> Result<Vec<f32>, ()> {
    let mut audio_stream = {
        let file = std::io::Cursor::new(bytes);
        audrey::Reader::new(file).map_err(|_| ())?
    };

    let description = audio_stream.description();
    let channels_count = description.channel_count();
    if channels_count != 1 && channels_count != 2 { return Err(()); }

    let mut frames: Vec<f32> = Vec::with_capacity(4096);
    let samples_iterator = audio_stream.samples::<f32>();

    // audrey's frame docs: "TODO: Should consider changing this behaviour to check the audio file's actual number of channels and automatically convert to F's number of channels while reading".
    // lets fix this TODO here
    if channels_count == 1 {
        for sample in samples_iterator { let sample=sample.map_err(|_| ())?;frames.extend_from_slice(&[sample,sample]); }
    } else if channels_count == 2 {
        for sample in samples_iterator { frames.push(sample.map_err(|_| ())?); }
    }

    let sample_rate = description.sample_rate();
    // (rrbtd6) A header with no sample rate is an error (it divided by zero into a huge length).
    if sample_rate == 0 {
        return Err(());
    }

    // stupid nearest-neighbor resampler
    if sample_rate != 44100 {
        let mut new_length = ((44100 as f32 / sample_rate as f32) * frames.len() as f32) as usize;

        // `new_length` must be an even number
        new_length -= new_length % 2;

        let mut resampled = vec![0.0; new_length];

        for (n, sample) in resampled.chunks_exact_mut(2).enumerate() {
            let ix = 2 * ((n as f32 / new_length as f32) * frames.len() as f32) as usize;
            // (rrbtd6) f32 rounding on a very long sound can land on the end: the last frame
            // (indexing past it panicked). Unchanged everywhere it didn't.
            let ix = ix.min(frames.len().saturating_sub(2));
            sample[0] = frames.get(ix).copied().unwrap_or(0.0);
            sample[1] = frames.get(ix + 1).copied().unwrap_or(0.0);
        }
        return Ok(resampled);
    }

    Ok(frames)
}

#[cfg(test)]
mod prepared_tests {
    use super::*;

    #[test]
    fn prepared_samples_use_existing_mixer_and_cleanup() {
        let (builder,control)=Mixer::new();
        let mut mixer=builder.build();
        let id=control.load_samples(vec![-1.0,1.0,0.25,-0.25].into());
        control.play(id,PlaySoundParams{looped:false,volume:0.5});
        let mut output=[0.0;4];
        mixer.fill_audio_buffer(&mut output,2);
        assert_eq!(output,[-0.5,0.5,0.125,-0.125]);
        control.delete(id);
        mixer.fill_audio_buffer(&mut output,2);
        assert_eq!(output,[0.0;4]);
        assert!(mixer.sounds.is_empty());
        assert!(mixer.mixer_state.is_empty());
    }

    /// (rrbtd6) Stress: an empty looped sound (it spun the audio thread forever), hundreds of
    /// voices at once, a voice past its end, and undecodable bytes (a panic before).
    #[test]
    fn empty_looped_many_voices_and_bad_bytes_never_panic_or_hang() {
        let (builder,control)=Mixer::new();
        let mut mixer=builder.build();
        let empty=control.load_samples(Vec::<f32>::new().into());
        control.play(empty,PlaySoundParams{looped:true,volume:1.0});
        let short=control.load_samples(vec![0.5,0.5].into());
        for _ in 0..500{control.play(short,PlaySoundParams{looped:true,volume:0.001});}
        let bad=control.load(b"not a sound file");
        control.play(bad,PlaySoundParams{looped:true,volume:1.0});
        let mut output=vec![0.0;8192];
        for _ in 0..4{mixer.fill_audio_buffer(&mut output,4096);}
        assert!(output.iter().all(|s|s.is_finite()));
        assert_eq!(mixer.mixer_state.len(),500,"the looped short voices keep playing; nothing empty joins");
        let mut state=SoundState{sound_id:0,play_id:0,sample:10,data:vec![1.0,2.0].into(),looped:false,volume:1.0};
        assert!(state.get_samples(4).is_empty());
        assert!(load_samples_from_file(&[]).is_err());
    }
}
