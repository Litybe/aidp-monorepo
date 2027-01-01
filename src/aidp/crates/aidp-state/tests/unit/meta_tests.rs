use super::*;
use crate::db::StateDb;

#[test]
fn a_row_is_absent_then_written_then_replaced() {
    let database = StateDb::open_in_memory().unwrap();
    database
        .write(|transaction| {
            assert_eq!(meta_get(transaction, "probe")?, None);
            meta_set(transaction, "probe", "")?;
            assert_eq!(meta_get(transaction, "probe")?.as_deref(), Some(""));
            meta_set(transaction, "probe", "Été\r\n")?;
            assert_eq!(meta_get(transaction, "probe")?.as_deref(), Some("Été\r\n"));
            Ok(())
        })
        .unwrap();
}
