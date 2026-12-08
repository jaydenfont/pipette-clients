//! What a measurement needs from an engine, and how to get Cactus.

use std::path::Path;

pub trait Engine {
    /// The token ids of `text` under the model's tokenizer.
    fn tokenize(&self, text: &str) -> anyhow::Result<Vec<u32>>;

    /// Prefills `prompt` from an empty cache, generates `decode_tokens`, and
    /// returns the engine's JSON reply.
    fn benchmark_tokens(&mut self, prompt: &[u32], decode_tokens: usize) -> anyhow::Result<String>;
}

#[cfg(target_os = "android")]
pub fn load(model_dir: &Path) -> anyhow::Result<impl Engine> {
    crate::ffi::Model::load(model_dir)
}

#[cfg(not(target_os = "android"))]
pub fn load(_model_dir: &Path) -> anyhow::Result<Unavailable> {
    anyhow::bail!("Cactus runs on Android only")
}

/// The engine of a platform without one: it has no values.
#[cfg(not(target_os = "android"))]
pub enum Unavailable {}

#[cfg(not(target_os = "android"))]
impl Engine for Unavailable {
    fn tokenize(&self, _text: &str) -> anyhow::Result<Vec<u32>> {
        match *self {}
    }

    fn benchmark_tokens(&mut self, _prompt: &[u32], _decode: usize) -> anyhow::Result<String> {
        match *self {}
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use std::path::Path;

    use super::load;

    #[test]
    fn load_off_android_says_cactus_needs_android() {
        let error = load(Path::new("/nowhere"))
            .err()
            .map(|err| err.to_string())
            .unwrap_or_default();

        assert!(error.contains("Android only"), "{error}");
    }
}
