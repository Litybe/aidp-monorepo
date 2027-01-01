/// What the index recorded of one file when it last read it.
pub(crate) struct StoredFile {
    pub(crate) hash: String,
    pub(crate) mtime: i64,
    pub(crate) size: i64,
}
