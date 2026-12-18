//! REQ-0062 and the headless part of REQ-0040.
use crate::common;

use tracewerk_gui::model::ViewModel;

#[test]
fn market_bell_numbers() {
    let model = ViewModel::open(&common::market_bell_manifest());
    assert_eq!(model.error(), None);
    assert_eq!(model.covered(), 3);
    assert_eq!(model.total(), 5);
    assert_eq!(model.tree_rows().len(), 5);
    let state = |title: &str| {
        model
            .requirements()
            .iter()
            .find(|r| r.title == title)
            .unwrap_or_else(|| panic!("no requirement {title}"))
            .verification_state
            .label()
    };
    assert_eq!(state("Show a pickup deadline"), "unverified");
    assert_eq!(state("Print a pickup label"), "skipped");
}

#[test]
fn no_arguments_gives_the_empty_state() {
    let model = ViewModel::open_from_args(&[]);
    assert!(model.needs_chooser());
    assert!(model.report().is_none());
    assert!(model.tree_rows().is_empty());
}

#[test]
fn a_bad_manifest_shows_an_error() {
    let model = ViewModel::open(std::path::Path::new("/nonexistent/tracewerk.toml"));
    assert!(model.error().is_some());
    assert!(model.tree_rows().is_empty());
}
