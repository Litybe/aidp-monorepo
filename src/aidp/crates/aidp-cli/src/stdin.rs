//! Standard input of a command, which an embedded call may replace.

use std::cell::RefCell;
use std::io::Read;

thread_local! {
    static STDIN_OVERRIDE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

pub(crate) struct StdinRestore {
    previous: Option<Vec<u8>>,
}

impl Drop for StdinRestore {
    fn drop(&mut self) {
        let previous = self.previous.take();
        STDIN_OVERRIDE.with(|cell| *cell.borrow_mut() = previous);
    }
}

/// Makes `bytes` the standard input of this thread until the returned guard is dropped.
pub(crate) fn inject(bytes: Option<Vec<u8>>) -> StdinRestore {
    StdinRestore {
        previous: STDIN_OVERRIDE.with(|cell| cell.replace(bytes)),
    }
}

/// Reads standard input from the injected override when present, else from the real process stdin.
pub(crate) fn read_to_string() -> std::io::Result<String> {
    let injected = STDIN_OVERRIDE.with(|cell| cell.borrow_mut().take());
    match injected {
        Some(bytes) => String::from_utf8(bytes)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error)),
        None => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            Ok(text)
        }
    }
}
