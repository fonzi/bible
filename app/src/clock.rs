//! What day it is. One place to ask, so that a state (`--state`) can say
//! which day it's to be: a picture of Today is then the same tomorrow.

use chrono::NaiveDate;
use std::sync::RwLock;

static AS_IF: RwLock<Option<NaiveDate>> = RwLock::new(None);

pub fn today() -> NaiveDate {
    AS_IF.read().ok().and_then(|d| *d).unwrap_or_else(|| chrono::Local::now().date_naive())
}

/// The app runs as if it were this day; None: as it is.
pub fn pretend(day: Option<NaiveDate>) {
    if let Ok(mut d) = AS_IF.write() {
        *d = day;
    }
}

/// Whether the day is one it was told: what else changes by itself (the room
/// on the disk) stands still too.
pub fn is_still() -> bool {
    AS_IF.read().is_ok_and(|d| d.is_some())
}
