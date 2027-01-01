//! The refusal of a stored session id, worded once for every provider.

/// The message for a stored `$noun` of the provider `$key` that cannot be resumed.
#[macro_export]
macro_rules! invalid_session_id_message {
    ($key:literal, $noun:literal) => {
        concat!(
            "cannot resume: stored ",
            $key,
            " ",
            $noun,
            " is not a valid identifier"
        )
    };
}
