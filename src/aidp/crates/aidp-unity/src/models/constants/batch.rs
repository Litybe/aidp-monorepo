//! Command line of the Unity batchmode test run.

pub const DEFAULT_EDITOR: &str = "C:/Unity_Install/6000.6.8f1/Editor/Unity.exe";
pub const FLAG_BATCH_MODE: &str = "-batchmode";
/// Tests do not need Burst; its compiler server holds about 1 GB of RAM.
pub const FLAG_NO_BURST: &str = "--burst-disable-compilation";
pub const FLAG_NO_GRAPHICS: &str = "-nographics";
pub const FLAG_PROJECT_PATH: &str = "-projectPath";
pub const FLAG_RUN_TESTS: &str = "-runTests";
pub const FLAG_TEST_PLATFORM: &str = "-testPlatform";
pub const FLAG_TEST_RESULTS: &str = "-testResults";
pub const FLAG_LOG_FILE: &str = "-logFile";
pub const FLAG_TEST_FILTER: &str = "-testFilter";
pub const EXIT_OK: i32 = 0;
pub const EXIT_TESTS_FAILED: i32 = 2;
pub const FILTER_SEPARATOR: &str = ";";
pub const FILTER_ANY_CHARACTER: &str = ".";
pub const FILTER_START: &str = "^";
pub const FILTER_END: &str = "$";
pub const XML_EXTENSION: &str = "xml";
pub const LOG_EXTENSION: &str = "log";
pub const RERUN_SUFFIX: &str = "-rerun";
