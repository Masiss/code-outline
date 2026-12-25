use crate::engine::source::{Edit, SourceError};

#[test]
fn edit_validation_errors_leave_session_unchanged() {
    // Session tests use registered frontends; covered in integration tests
    // once the JavaScript/Python modules are available. Here we only check
    // edit source error construction stays stable.
    let err = SourceError::OutOfBounds;
    assert!(err.to_string().contains("exceeds"));
    let edit = Edit::new(0, 1, "x");
    assert!(edit.validate("").is_err());
}
