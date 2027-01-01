use crate::models::constants::effect::ID_SEPARATOR;
use std::fmt;

/// The parts of a `<step>:<iteration>:<kind>` step effect id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectId<'a> {
    pub step: &'a str,
    pub iteration: u32,
    pub kind: &'a str,
}

impl<'a> EffectId<'a> {
    /// `None` when `id` is not a step effect id.
    pub fn parse(id: &'a str) -> Option<Self> {
        let mut parts = id.rsplitn(3, ID_SEPARATOR);
        let kind = parts.next()?;
        let iteration = parts.next()?.parse().ok()?;
        let step = parts.next()?;
        Some(EffectId {
            step,
            iteration,
            kind,
        })
    }
}

impl fmt::Display for EffectId<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let EffectId {
            step,
            iteration,
            kind,
        } = self;
        write!(
            formatter,
            "{step}{ID_SEPARATOR}{iteration}{ID_SEPARATOR}{kind}"
        )
    }
}
