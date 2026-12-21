use super::*;

/// A copy that lost its disk is the same `err.file.gone` as a map that lost it, with the name of the file.
#[test]
fn a_lost_copy_is_a_gone_file() {
    let e = std::io::Error::other(Gone("a.raw".into()));
    let err = crate::rpc::io_error(&e);
    assert!(err.to_string().contains("err.file.gone"), "{err}");
    let plain = crate::rpc::io_error(&std::io::Error::other("disk full"));
    assert!(plain.to_string().contains("err.file.raw"), "{plain}");
}
