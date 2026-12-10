//! The Đoán dấu store, opened once per process. Every app loads the input
//! method, so the 12 MB table is shared: the service maps the installed file
//! and hands the view here, and each process keeps only what it parses itself
//! (the names list, what it learned).

use std::panic::RefUnwindSafe;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

pub use ngosen_bamboo::typing::Store;

/// The shipped table, shared with every process that maps the same file.
pub type SharedTable = Arc<dyn AsRef<[u8]> + Send + Sync + RefUnwindSafe>;

/// Where the store comes from: the table, the extras list beside it, and the
/// file it learns into.
pub struct StoreFiles {
    pub table: SharedTable,
    pub extras: Vec<u8>,
    pub learned: PathBuf,
}

/// How opening went, for the log: the time it took, or why it failed, and the
/// store's own problem with its learned file.
pub struct Opened {
    pub ms: f64,
    pub result: Result<Option<String>, String>,
}

static STORE: OnceLock<Option<Store>> = OnceLock::new();

/// The store, once a thread has opened it; None before that or when it could
/// not be opened. Never waits.
pub fn store() -> Option<&'static Store> {
    STORE.get().and_then(Option::as_ref)
}

/// Opens the store on a thread of its own, once per process: `files` maps the
/// table and reads the rest, and `done` hears how it went.
pub fn preload_store(
    files: impl FnOnce() -> Result<StoreFiles, String> + Send + 'static,
    done: impl FnOnce(Opened) + Send + 'static,
) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("wingosen-store".into()).spawn(move || {
        let start = Instant::now();
        let result = files().and_then(|f| open(f));
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let (store, result) = match result {
            Ok(store) => {
                let problem = store.problem();
                (Some(store), Ok(problem))
            }
            Err(e) => (None, Err(e)),
        };
        let _ = STORE.set(store);
        done(Opened { ms, result });
    });
}

/// The store `files` describe, learning off until the user's setting turns it on.
pub fn open(files: StoreFiles) -> Result<Store, String> {
    Store::open_shared(files.table, &files.extras, files.learned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of the core's data/ at the pinned commit, found through cargo.
    fn core_data(name: &str) -> PathBuf {
        let out = std::process::Command::new(env!("CARGO"))
            .args(["metadata", "--format-version", "1"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo metadata");
        let text = String::from_utf8(out.stdout).expect("utf-8");
        // The bamboo-rs manifest sits in the core's bamboo-rs/; data/ is beside it.
        let manifest = text
            .split("\"manifest_path\":\"")
            .skip(1)
            .map(|s| &s[..s.find('"').unwrap()])
            .find(|p| p.ends_with("bamboo-rs/Cargo.toml"))
            .expect("ngosen-bamboo in cargo metadata");
        PathBuf::from(manifest).parent().unwrap().parent().unwrap().join("data").join(name)
    }

    #[test]
    fn opens_with_a_shared_table_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("wingosen-guess-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let learned = dir.join("learned-diacritics");
        let table: SharedTable = Arc::new(std::fs::read(core_data("diacritics.timsen")).unwrap());
        let extras = std::fs::read(core_data("diacritics.names")).unwrap();
        let store = open(StoreFiles { table, extras, learned: learned.clone() }).expect("store opens");
        assert_eq!(store.problem(), None);
        // Learning starts off, so saving writes no file.
        store.save_and_wait().unwrap();
        assert!(!learned.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_table_that_does_not_load_fails() {
        let table: SharedTable = Arc::new(vec![0u8; 64]);
        let files = StoreFiles { table, extras: Vec::new(), learned: std::env::temp_dir().join("wingosen-none") };
        assert!(open(files).is_err());
    }
}
