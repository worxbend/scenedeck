use super::caught_export;

#[test]
fn a_panicking_export_write_becomes_writer_stopped() {
    let Err(error) = caught_export(|| panic!("export")) else {
        panic!("a panicking export must fail");
    };
    assert_eq!(error.to_string(), "writer stopped");
}
