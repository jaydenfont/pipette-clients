//! The start-of-text token a model's tokenizer puts before a prompt.
//!
//! `cactus_tokenize` adds none, while Pipette's llama.cpp path counts a prompt
//! with its special tokens, so a model that expects one is given it here.

use anyhow::Context;
use serde_json::Value;

use crate::engine::Engine;

/// The id `tokenizer_json` (a Hugging Face `tokenizer.json`) prepends to a single
/// sequence, if it prepends one.
pub(crate) fn from_tokenizer_json(tokenizer_json: &str) -> anyhow::Result<Option<u32>> {
    let tokenizer: Value =
        serde_json::from_str(tokenizer_json).context("the tokenizer is not JSON")?;
    let Some(template) = tokenizer.get("post_processor").and_then(template) else {
        return Ok(None);
    };
    let Some(name) = template
        .pointer("/single/0/SpecialToken/id")
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    let id = template
        .get("special_tokens")
        .and_then(|tokens| tokens.get(name)?.get("ids")?.get(0)?.as_u64())
        .and_then(|id| u32::try_from(id).ok())
        .with_context(|| format!("the tokenizer opens with {name} but gives it no id"))?;
    Ok(Some(id))
}

/// The `TemplateProcessing` step of a post-processor, which may be one of a
/// sequence of steps.
fn template(post_processor: &Value) -> Option<&Value> {
    if post_processor.get("type").and_then(Value::as_str) == Some("TemplateProcessing") {
        return Some(post_processor);
    }
    post_processor
        .get("processors")?
        .as_array()?
        .iter()
        .find_map(template)
}

/// An engine whose token ids start with the model's start-of-text token.
pub(crate) struct WithStartToken<E> {
    pub(crate) engine: E,
    pub(crate) bos_id: Option<u32>,
}

impl<E: Engine> Engine for WithStartToken<E> {
    fn tokenize(&self, text: &str) -> anyhow::Result<Vec<u32>> {
        let mut ids = self.engine.tokenize(text)?;
        if let Some(start) = self.bos_id {
            ids.insert(0, start);
        }
        Ok(ids)
    }

    fn benchmark_tokens(&mut self, prompt: &[u32], decode_tokens: usize) -> anyhow::Result<String> {
        self.engine.benchmark_tokens(prompt, decode_tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::{WithStartToken, from_tokenizer_json};
    use crate::engine::Engine;

    const WORD: u32 = 7;
    const START: u32 = 1;

    struct OneTokenPerWord;

    impl Engine for OneTokenPerWord {
        fn tokenize(&self, text: &str) -> anyhow::Result<Vec<u32>> {
            Ok(text.split_whitespace().map(|_| WORD).collect())
        }

        fn benchmark_tokens(&mut self, _prompt: &[u32], _decode: usize) -> anyhow::Result<String> {
            anyhow::bail!("not used")
        }
    }

    /// A post-processor template over `single`, declaring `<s>` as id 1.
    fn template(single: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "type": "TemplateProcessing",
            "single": single,
            "special_tokens": { "<s>": { "id": "<s>", "ids": [START], "tokens": ["<s>"] } },
        })
    }

    fn start_of(post_processor: serde_json::Value) -> anyhow::Result<Option<u32>> {
        from_tokenizer_json(&serde_json::json!({ "post_processor": post_processor }).to_string())
    }

    fn special() -> serde_json::Value {
        serde_json::json!({ "SpecialToken": { "id": "<s>", "type_id": 0 } })
    }

    fn sequence() -> serde_json::Value {
        serde_json::json!({ "Sequence": { "id": "A", "type_id": 0 } })
    }

    #[test]
    fn start_token_of_a_template_that_opens_with_one_is_its_id() -> anyhow::Result<()> {
        let found = start_of(template(serde_json::json!([special(), sequence()])))?;

        assert_eq!(found, Some(START));
        Ok(())
    }

    #[test]
    fn start_token_of_a_template_inside_a_processor_sequence_is_found() -> anyhow::Result<()> {
        let found = start_of(serde_json::json!({
            "type": "Sequence",
            "processors": [
                { "type": "ByteLevel" },
                template(serde_json::json!([special(), sequence()])),
            ],
        }))?;

        assert_eq!(found, Some(START));
        Ok(())
    }

    #[test]
    fn start_token_of_a_tokenizer_that_adds_none_is_absent() -> anyhow::Result<()> {
        for post_processor in [
            serde_json::Value::Null,
            serde_json::json!({ "type": "ByteLevel" }),
            template(serde_json::json!([sequence(), special()])),
        ] {
            assert_eq!(start_of(post_processor.clone())?, None, "{post_processor}");
        }
        Ok(())
    }

    #[test]
    fn start_token_that_the_template_does_not_define_is_an_error() {
        let result = start_of(serde_json::json!({
            "type": "TemplateProcessing",
            "single": [special(), sequence()],
            "special_tokens": {},
        }));

        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn tokenize_with_a_start_token_puts_it_first() -> anyhow::Result<()> {
        let engine = WithStartToken {
            engine: OneTokenPerWord,
            bos_id: Some(START),
        };

        assert_eq!(engine.tokenize("two words")?, [START, WORD, WORD]);
        Ok(())
    }

    #[test]
    fn tokenize_without_a_start_token_is_the_engines_own() -> anyhow::Result<()> {
        let engine = WithStartToken {
            engine: OneTokenPerWord,
            bos_id: None,
        };

        assert_eq!(engine.tokenize("two words")?, [WORD, WORD]);
        Ok(())
    }
}
