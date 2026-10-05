use std::path::Path;

use cargo_build_doctor::cargo::{load_report, TimingInput};

#[test]
fn imports_stable_cargo_html_fixture() {
    let input = load_report(Path::new("tests/data/cargo-timing.html")).unwrap();
    let TimingInput::Timing(timing) = input else {
        panic!("expected raw timing data");
    };
    assert_eq!(timing.wall_time_seconds, 3.75);
    assert_eq!(timing.units.len(), 2);
    assert_eq!(timing.units[0].name, "fixture-dep");
}
