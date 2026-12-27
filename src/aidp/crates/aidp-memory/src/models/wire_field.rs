/// One protobuf field: `varint` or `bytes` is filled according to its wire type.
#[derive(Debug, Clone, Copy)]
pub struct WireField<'a> {
    pub number: u64,
    pub wire_type: u64,
    pub varint: u64,
    pub bytes: &'a [u8],
}
