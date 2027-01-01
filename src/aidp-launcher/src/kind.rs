use crate::spec;

/// Managed services.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Daemon,
    Web,
    Desk,
}

impl Kind {
    pub const COUNT: usize = 3;
    pub const ALL: [Kind; Self::COUNT] = [Kind::Daemon, Kind::Web, Kind::Desk];

    /// Display name.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Daemon => "Daemon",
            Kind::Web => "Web",
            Kind::Desk => "Desk",
        }
    }

    /// Index in status arrays.
    pub fn idx(self) -> usize {
        self as usize
    }

    /// Name of the job object holding the tree of this service (`Spec::job`).
    pub(crate) fn job_name(self) -> Option<&'static str> {
        match self {
            Kind::Daemon => Some(spec::DAEMON_JOB),
            Kind::Web => Some(spec::WEB_JOB),
            Kind::Desk => None,
        }
    }

    pub(crate) fn tag(self) -> &'static str {
        match self {
            Kind::Daemon => "daemon",
            Kind::Web => "web",
            Kind::Desk => "desk",
        }
    }
}
