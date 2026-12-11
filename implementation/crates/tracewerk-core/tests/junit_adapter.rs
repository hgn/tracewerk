//! Ticket tests for the JUnit report adapter. Public API only.

use tracewerk_core::adapters::junit::extract_junit;
use tracewerk_core::error::E_PARSE;
use tracewerk_core::model::TestResult;

const A: &str = "A000000000000001";
const B: &str = "A000000000000002";
const C: &str = "A000000000000003";

fn extract(xml: &str) -> Vec<TestResult> {
    extract_junit("reports/r.xml", xml)
        .expect("parse")
        .test_results
}

fn result(classname: &str, name: &str, outcome: &str, line: u32) -> TestResult {
    TestResult {
        classname: classname.to_string(),
        name: name.to_string(),
        outcome: outcome.to_string(),
        target_ids: Vec::new(),
        file: "reports/r.xml".to_string(),
        line,
    }
}

/// REQ-0004
#[test]
fn req_0004_single_testsuite_extracts_identity_outcome_and_testcase_start_line() {
    let xml = "<testsuite>\n\
        <testcase classname=\"c\" name=\"p\"/>\n\
        <testcase classname=\"c\" name=\"f\"><failure/></testcase>\n\
        <testcase classname=\"c\" name=\"e\"><error/></testcase>\n\
        <testcase classname=\"c\" name=\"s\">\n<skipped/></testcase>\n\
        <testcase classname=\"c\" name=\"both\"><failure/><error/></testcase>\n\
        </testsuite>\n";
    assert_eq!(
        extract(xml),
        vec![
            result("c", "p", "passed", 2),
            result("c", "f", "failed", 3),
            result("c", "e", "errored", 4),
            result("c", "s", "skipped", 5),
            result("c", "both", "errored", 7),
        ]
    );
}

/// REQ-0004
#[test]
fn req_0004_nested_testsuites_are_traversed() {
    let xml = "<testsuites>\n<testsuites><testsuite>\n\
        <testcase classname=\"b\" name=\"x\"/>\n\
        </testsuite></testsuites>\n\
        <testsuite><testcase classname=\"a\" name=\"y\"/></testsuite>\n\
        </testsuites>\n";
    assert_eq!(
        extract(xml),
        vec![result("b", "x", "passed", 3), result("a", "y", "passed", 5)]
    );
}

/// REQ-0004
#[test]
fn req_0004_missing_classname_is_empty_string() {
    assert_eq!(
        extract("<testsuite><testcase name=\"n\"/></testsuite>"),
        vec![result("", "n", "passed", 1)]
    );
}

/// REQ-0004
#[test]
fn req_0004_ver_tokens_from_name_property_name_value_and_system_out() {
    let xml = format!(
        "<testsuite>\n<testcase classname=\"c\" name=\"t_TW_VER_{C}\">\n\
         <properties><property name=\"TW:VER:{B}\" value=\"TW:VER:{A}\"/>\
         <property name=\"x\" value=\"TW:VER:{B}\"/></properties>\n\
         <system-out>log TW:VER:{A} end</system-out>\n</testcase>\n</testsuite>"
    );
    let found = extract_junit("reports/r.xml", &xml).expect("parse");
    assert_eq!(found.test_results.len(), 1);
    assert_eq!(found.test_results[0].target_ids, vec![A, B, C]);
    assert!(found.links.is_empty());
    assert!(found.requirements.is_empty());
    assert!(found.malformed_tokens.is_empty());
}

/// REQ-0004
#[test]
fn req_0004_non_ver_roles_in_carriers_are_ignored() {
    let xml = format!(
        "<testsuite><testcase name=\"n\"><system-out>TW:IMPL:{A} TW:REF:{B} TW:DEF:{C}\
         </system-out></testcase></testsuite>"
    );
    let found = extract_junit("reports/r.xml", &xml).expect("parse");
    assert!(found.test_results[0].target_ids.is_empty());
    assert!(found.links.is_empty());
    assert!(found.requirements.is_empty());
}

/// REQ-0004
#[test]
fn req_0004_malformed_tokens_in_each_carrier_recorded_with_line() {
    let xml = format!(
        "<testsuite>\n<testcase name=\"TW_VER_short\"/>\n\
         <testcase name=\"p\"><properties>\n\
         <property name=\"v\" value=\"TW:VER:short\"/></properties></testcase>\n\
         <testcase name=\"o\"><system-out>first\nsecond TW:WRONG:{A}\n</system-out></testcase>\n\
         </testsuite>"
    );
    let found = extract_junit("reports/r.xml", &xml).expect("parse");
    let seen: Vec<(String, u32)> = found
        .malformed_tokens
        .iter()
        .map(|t| (t.raw.clone(), t.line))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("TW_VER_short".to_string(), 2),
            ("TW:VER:short".to_string(), 4),
            (format!("TW:WRONG:{A}"), 6),
        ]
    );
    assert!(
        found
            .malformed_tokens
            .iter()
            .all(|t| t.file == "reports/r.xml")
    );
}

/// REQ-0004
#[test]
fn req_0004_zero_byte_whitespace_and_unparsable_xml_are_e_parse() {
    for xml in [
        "",
        "  \n",
        "<testsuite><testcase\n",
        "<testsuite><testcase></testsuite>",
        "<report/>",
        "plain text",
    ] {
        let errors = extract_junit("reports/r.xml", xml).expect_err(xml);
        assert!(!errors.is_empty(), "{xml:?}");
        for error in errors {
            assert_eq!(error.code, E_PARSE, "{xml:?}");
            assert_eq!(error.file.as_deref(), Some("reports/r.xml"));
        }
    }
}

/// REQ-0016
#[test]
fn req_0016_well_formed_report_with_zero_testcases_returns_empty_ok() {
    for xml in ["<testsuite/>", "<testsuites><testsuite/></testsuites>"] {
        let found = extract_junit("reports/r.xml", xml).expect(xml);
        assert!(found.test_results.is_empty());
    }
}
