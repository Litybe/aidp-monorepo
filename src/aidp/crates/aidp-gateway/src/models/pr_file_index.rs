use aidp_integrations::models::pr_file::PrFile;
use std::collections::HashMap;

/// The files of one PR listed so far in a request, so each listing page is read once.
#[derive(Debug, Default)]
pub struct PrFileIndex {
    pub files: HashMap<String, PrFile>,
    pub pages_read: u32,
    pub complete: bool,
}
