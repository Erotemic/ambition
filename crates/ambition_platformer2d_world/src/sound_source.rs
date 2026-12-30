//! A sustained cue at a point in a room. Distances use room pixels.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SoundSource {
    pub cue: String,
    pub full: f32,
    pub silent: f32,
    pub gain: f32,
}
