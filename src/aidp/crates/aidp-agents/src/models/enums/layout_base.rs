/// The per-user folder a provider path hangs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutBase {
    Home,
    LocalAppData,
}
