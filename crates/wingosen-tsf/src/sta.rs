//! State owned by one apartment thread.
//!
//! The text service is registered with `ThreadingModel=Apartment` and its COM
//! objects are not agile, so TSF only calls them on the thread that created
//! them. `windows-rs` still requires `Send + Sync` for `#[implement]`; `Sta`
//! provides that by checking the calling thread on every access instead.

use std::cell::{BorrowMutError, Ref, RefCell, RefMut};
use std::thread::ThreadId;

pub struct Sta<T> {
    owner: ThreadId,
    cell: RefCell<T>,
}

// SAFETY: every access goes through `check`, which panics (caught by
// `crate::guard`) on any thread but the owner, so the inner value is never
// touched from two threads.
unsafe impl<T> Send for Sta<T> {}
unsafe impl<T> Sync for Sta<T> {}

impl<T> Sta<T> {
    pub fn new(value: T) -> Self {
        Sta { owner: std::thread::current().id(), cell: RefCell::new(value) }
    }

    fn check(&self) {
        assert_eq!(std::thread::current().id(), self.owner, "called off the apartment thread");
    }

    pub fn borrow(&self) -> Ref<'_, T> {
        self.check();
        self.cell.borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, T> {
        self.check();
        self.cell.borrow_mut()
    }

    pub fn try_borrow_mut(&self) -> Result<RefMut<'_, T>, BorrowMutError> {
        self.check();
        self.cell.try_borrow_mut()
    }
}
