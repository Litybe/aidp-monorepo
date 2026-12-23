use super::context_env_value;
use crate::models::constants::automation_command::{
    MAX_COLLECTED_BYTES, MAX_CONTEXT_ENV_CHARS, OUTPUT_TAIL_CHARS,
};

#[test]
fn a_context_within_the_cap_is_exported() {
    let context = "x".repeat(MAX_CONTEXT_ENV_CHARS);
    assert_eq!(context_env_value(&context), Some(context.as_str()));
}

#[test]
fn a_context_over_the_cap_is_not_exported() {
    let context = "x".repeat(MAX_CONTEXT_ENV_CHARS + 1);
    assert_eq!(context_env_value(&context), None);
}

#[test]
fn the_tail_of_multibyte_text_longer_than_the_limit_is_its_last_characters() {
    let text = format!("{}END", "é".repeat(MAX_COLLECTED_BYTES));
    let kept = aidp_util::text::tail(&text, OUTPUT_TAIL_CHARS);
    assert_eq!(kept.chars().count(), OUTPUT_TAIL_CHARS);
    assert!(kept.ends_with("END"));
    assert!(kept.starts_with('é'));
}

#[test]
fn the_tail_of_a_cut_multibyte_buffer_is_valid() {
    let bytes = "😀".repeat(MAX_COLLECTED_BYTES).into_bytes();
    let cut = &bytes[1..];
    let kept = String::from_utf8_lossy(cut);
    let kept = aidp_util::text::tail(kept.trim(), OUTPUT_TAIL_CHARS);
    assert_eq!(kept.chars().count(), OUTPUT_TAIL_CHARS);
    assert!(kept.chars().all(|character| character == '😀'));
}
