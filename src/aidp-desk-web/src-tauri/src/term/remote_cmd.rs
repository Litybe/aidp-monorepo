pub(super) enum RemoteCmd {
    Input(Vec<u8>),
    Resize(u16, u16),
}
