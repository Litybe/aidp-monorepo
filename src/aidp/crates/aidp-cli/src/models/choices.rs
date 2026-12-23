use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use std::ffi::OsStr;

/// One accepted value of an argument: its name, its help line and what it stands for.
pub type Choice<T> = (&'static str, &'static str, T);

/// Reads an argument straight into a domain type: `listed` is what the help shows, `spelling` reads
/// the other spellings the domain accepts.
#[derive(Clone, Copy)]
pub struct Choices<T: 'static> {
    pub listed: &'static [Choice<T>],
    pub spelling: fn(&str) -> Option<T>,
}

impl<T> Choices<T> {
    /// Accepts exactly the listed names.
    pub const fn exact(listed: &'static [Choice<T>]) -> Self {
        Self {
            listed,
            spelling: |_| None,
        }
    }

    fn values(self) -> impl Iterator<Item = PossibleValue> {
        self.listed
            .iter()
            .map(|(name, help, _)| PossibleValue::new(*name).help(*help))
    }
}

impl<T: Copy + Send + Sync + 'static> TypedValueParser for Choices<T> {
    type Value = T;

    fn parse_ref(
        &self,
        command: &clap::Command,
        argument: Option<&clap::Arg>,
        value: &OsStr,
    ) -> Result<T, clap::Error> {
        let typed = value.to_str().unwrap_or_default();
        self.listed
            .iter()
            .find(|(name, ..)| *name == typed)
            .map(|(.., value)| *value)
            .or_else(|| (self.spelling)(typed))
            .ok_or_else(|| {
                PossibleValuesParser::new(self.values())
                    .parse_ref(command, argument, value)
                    .err()
                    .unwrap_or_else(|| clap::Error::new(clap::error::ErrorKind::InvalidValue))
            })
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(self.values()))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/choices_tests.rs"]
mod tests;
