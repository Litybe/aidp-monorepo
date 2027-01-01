use super::*;
use std::path::Path;

const MARKER: &str = "probe_imported";
const PROGRESS: &str = "probe_progress";
const REPORT: &str = "probe_report";

fn batches(stop_after: Option<usize>) -> ImportBatches<'static> {
    ImportBatches {
        progress_key: PROGRESS,
        size: 2,
        stop_after,
    }
}

fn sum(database: &StateDb, stop_after: Option<usize>, total: &mut usize) -> bool {
    write_batches(
        database,
        &batches(stop_after),
        &[1usize, 2, 3],
        total,
        |batch, _| batch.iter().sum::<usize>(),
        |_, _, loaded, total| {
            *total += loaded;
            Ok(())
        },
    )
    .unwrap()
}

#[test]
fn an_early_stop_keeps_the_progress_and_the_finish_drops_it() {
    let database = StateDb::open_in_memory().unwrap();
    let mut total = 0;
    assert!(!sum(&database, Some(1), &mut total));
    assert_eq!(
        read_document::<usize>(&database, PROGRESS).unwrap(),
        Some(3)
    );
    finish_import(&database, MARKER, "now", REPORT, &total, PROGRESS).unwrap();
    finish_import(&database, MARKER, "later", REPORT, &9, PROGRESS).unwrap();
    assert_eq!(read_document::<usize>(&database, REPORT).unwrap(), Some(3));
    assert_eq!(read_document::<usize>(&database, PROGRESS).unwrap(), None);
    let import = BatchedImport {
        label: "probe",
        marker: MARKER,
        kind: "probe",
        source: Path::new("probe"),
    };
    let ran = run_import(&database, &import, || Ok(Some(()))).unwrap();
    assert_eq!(ran, None);
}
