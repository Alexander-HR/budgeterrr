mod support;

use support::{fresh_app, open_app};
use tempfile::TempDir;

// The service compares against the real clock, so these dates sit far from today.
const FAR_FUTURE: &str = "9999-12-31";
const LONG_AGO: &str = "2000-01-01";

#[test]
fn future_dated_transactions_need_a_warning_by_default() {
    let (_dir, app) = fresh_app();

    assert!(app.future_date_warnings_enabled().unwrap());
    assert!(app.needs_future_date_warning(FAR_FUTURE).unwrap());
    assert!(!app.needs_future_date_warning(LONG_AGO).unwrap());
}

#[test]
fn turning_off_future_date_warnings_survives_relaunch() {
    let root = TempDir::new().unwrap();
    let data_dir = root.path().join("app-data");

    open_app(&data_dir)
        .set_future_date_warnings_enabled(false)
        .unwrap();
    let relaunched = open_app(&data_dir);

    assert!(!relaunched.future_date_warnings_enabled().unwrap());
    assert!(!relaunched.needs_future_date_warning(FAR_FUTURE).unwrap());

    relaunched.set_future_date_warnings_enabled(true).unwrap();
    assert!(relaunched.needs_future_date_warning(FAR_FUTURE).unwrap());
}
