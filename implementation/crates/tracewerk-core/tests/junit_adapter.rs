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
        origin: None,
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

/// REQ-0004
#[test]
fn req_0004_property_tokens_come_only_from_the_properties_of_the_testcase() {
    let xml = format!(
        "<testsuite>\n<testcase name=\"t\"><failure>\n<properties>\n\
         <property name=\"x\" value=\"TW:VER:{B}\"/></properties></failure>\n\
         <properties><property name=\"TW:VER:{A}\" value=\"v\"/></properties>\n\
         <property name=\"loose\" value=\"TW:VER:{C}\"/>\n\
         </testcase></testsuite>"
    );
    let found = extract(&xml);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].target_ids, vec![A.to_string()]);
}

/// REQ-0004
#[test]
fn req_0004_malformed_property_token_has_the_line_of_its_own_attribute() {
    let xml = "<testsuite>\n<testcase name=\"t\"><properties>\n<property\n\
        name=\"TW:VER:tiny\"\n  value=\"ok TW_VER_short\"/>\n</properties></testcase>\n</testsuite>";
    let found = extract_junit("reports/r.xml", xml).expect("parse");
    let seen: Vec<(String, u32)> = found
        .malformed_tokens
        .iter()
        .map(|t| (t.raw.clone(), t.line))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("TW:VER:tiny".to_string(), 4),
            ("TW_VER_short".to_string(), 5)
        ]
    );
}

/// REQ-0004
#[test]
fn req_0004_malformed_token_line_survives_entities_and_cdata_in_system_out() {
    let xml = format!(
        "<testsuite>\n<testcase name=\"t\"><system-out>a &amp; b &#10; TW:VER:{A}\n\
         <![CDATA[x\nTW:VER:bad]]>\nTW:VER:{B} &lt;\nTW_VER_late</system-out></testcase>\n</testsuite>"
    );
    let found = extract_junit("reports/r.xml", &xml).expect("parse");
    assert_eq!(
        found.test_results[0].target_ids,
        vec![A.to_string(), B.to_string()]
    );
    let seen: Vec<(String, u32)> = found
        .malformed_tokens
        .iter()
        .map(|t| (t.raw.clone(), t.line))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("TW:VER:bad".to_string(), 4),
            ("TW_VER_late".to_string(), 6)
        ]
    );
}

/// REQ-0016
#[test]
fn req_0016_plain_doctype_and_declaration_are_accepted_for_an_empty_suite() {
    for xml in [
        "<!DOCTYPE testsuite>\n<testsuite/>",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE testsuites>\n<testsuites/>",
        "\u{feff}<!-- c --><testsuite></testsuite>\n",
    ] {
        let found = extract_junit("reports/r.xml", xml).expect(xml);
        assert!(found.test_results.is_empty(), "{xml:?}");
    }
}

/// REQ-0016: a well-formed report may declare internal entities and use them.
#[test]
fn req_0016_declared_internal_entities_in_an_empty_suite_are_accepted() {
    for xml in [
        "<!DOCTYPE testsuite [<!ENTITY n \"suite\">]>\n<testsuite name=\"&n;\"/>",
        "<!DOCTYPE testsuites [\n<!-- c -->\n<!ELEMENT testsuites ANY>\n<!ENTITY n 'a>b'>\n<?pi x?>\n]>\n\
         <testsuites name=\"&n;\"><testsuite name=\"x&n;\"/></testsuites>",
        "<!DOCTYPE testsuite [<!ENTITY n SYSTEM \"x.ent\">]>\n<testsuite>&n;</testsuite>",
    ] {
        let found =
            extract_junit("reports/r.xml", xml).unwrap_or_else(|e| panic!("{xml:?}: {e:?}"));
        assert!(found.test_results.is_empty(), "{xml:?}");
    }
}

/// REQ-0004: a declared entity is replaced by its text, in identity and in token carriers.
#[test]
fn req_0004_declared_entities_are_replaced_in_names_and_system_out() {
    let id = "TW_VER_0123456789ABCDEF";
    let xml = format!(
        "<!DOCTYPE testsuite [<!ENTITY a \"x\"><!ENTITY b \"&a;&#65;&amp;\"><!ENTITY t \"{id}\">]>\n\
         <testsuite><testcase classname=\"c\" name=\"n&b;\"><system-out>&t;</system-out></testcase></testsuite>"
    );
    let found = extract_junit("reports/r.xml", &xml).expect("parse");
    assert_eq!(found.test_results.len(), 1);
    assert_eq!(found.test_results[0].name, "nxA&");
    assert_eq!(found.test_results[0].target_ids, vec!["0123456789ABCDEF"]);
}

/// REQ-0004: an entity that is not declared, loops, is too large or breaks an attribute is
/// `E_PARSE`.
#[test]
fn req_0004_bad_entity_use_is_e_parse() {
    let big = "&l9;".repeat(10);
    let mut bomb = String::from("<!ENTITY l0 \"0123456789\">");
    for i in 1..10 {
        bomb.push_str(&format!(
            "<!ENTITY l{i} \"{}\">",
            format!("&l{};", i - 1).repeat(10)
        ));
    }
    for xml in [
        "<testsuite><testcase name=\"&e;\"/></testsuite>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e \"x\">]><testsuite><testcase name=\"&f;\"/></testsuite>"
            .to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e \"&e;\">]><testsuite name=\"&e;\"/>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e \"&f;\"><!ENTITY f \"&e;\">]><testsuite name=\"&e;\"/>"
            .to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e \"a<b\">]><testsuite name=\"&e;\"/>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e SYSTEM \"x\">]><testsuite name=\"&e;\"/>".to_string(),
        format!("<!DOCTYPE testsuite [{bomb}]><testsuite name=\"{big}\"/>"),
        "<!DOCTYPE testsuite [<!ENTITY e \"x>]><testsuite/>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e>]><testsuite/>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY 1e \"x\">]><testsuite/>".to_string(),
        "<!DOCTYPE testsuite [<!ENTITY e \"&;\">]><testsuite/>".to_string(),
    ] {
        let errors = extract_junit("reports/r.xml", &xml).expect_err(&xml);
        assert_eq!(errors.len(), 1, "{xml:?}");
        assert_eq!(errors[0].code, E_PARSE, "{xml:?}");
    }
}

/// REQ-0004: every part of the XML declaration is checked, so a broken one is `E_PARSE`.
#[test]
fn req_0004_malformed_xml_declaration_is_e_parse() {
    let case = "<testsuite><testcase classname=\"c\" name=\"a\"/></testsuite>";
    for decl in [
        "<?xml version=\"1.0\" encoding=\"UTF-8?>",
        "<?xml version=\"1.0\" encoding=UTF-8?>",
        "<?xml version=\"1.0\" encoding=\"\"?>",
        "<?xml version=\"1.0\" encoding=\"8bit\"?>",
        "<?xml version=\"1.0\" standalone=\"maybe\"?>",
        "<?xml version=\"1.0\" standalone=\"yes\" encoding=\"UTF-8\"?>",
        "<?xml version=\"1.0\" junk?>",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" x=\"1\"?>",
        "<?xml version=\"1.0\"encoding=\"UTF-8\"?>",
        "<?xml version=\"1.0\" version=\"1.0\"?>",
        "<?xml encoding=\"UTF-8\"?>",
        "<?xml version=\"2.0\"?>",
        "<?xml version=\"1.\"?>",
        "<?xml version=\"1.0'?>",
        "<?xmlversion=\"1.0\"?>",
    ] {
        let xml = format!("{decl}{case}");
        let errors = extract_junit("reports/r.xml", &xml).expect_err(&xml);
        assert_eq!(errors.len(), 1, "{xml:?}");
        assert_eq!(errors[0].code, E_PARSE, "{xml:?}");
    }
}

/// REQ-0004: valid XML declarations stay accepted.
#[test]
fn req_0004_valid_xml_declarations_are_accepted() {
    let case = "<testsuite><testcase classname=\"c\" name=\"a\"/></testsuite>";
    for decl in [
        "<?xml version=\"1.0\"?>",
        "<?xml version='1.1'?>",
        "<?xml version = \"1.0\" encoding = 'utf-8' ?>",
        "<?xml version=\"1.0\" encoding=\"ISO-8859-1\" standalone=\"no\"?>",
        "<?xml version=\"1.0\" standalone='yes'?>",
        "<?xml\tversion=\"1.0\"\r\n encoding=\"US-ASCII\"\n?>",
    ] {
        let xml = format!("{decl}{case}");
        let found =
            extract_junit("reports/r.xml", &xml).unwrap_or_else(|e| panic!("{xml:?}: {e:?}"));
        assert_eq!(found.test_results.len(), 1, "{xml:?}");
    }
}

/// REQ-0004
#[test]
fn req_0004_structurally_broken_xml_is_e_parse_with_a_line() {
    for xml in [
        "<testsuite>\n<testcase name=\"a\"/>\n",
        "<testsuite/><testsuite/>",
        "<testsuite/>\ntrailing text",
        "<testsuite><testcase name=\"a\" name=\"b\"/></testsuite>",
        "<testsuite><testcase name=\"&bogus;\"/></testsuite>",
        "<testsuite></other>",
        "<!-- only a comment -->",
    ] {
        let errors = extract_junit("reports/r.xml", xml).expect_err(xml);
        assert_eq!(errors.len(), 1, "{xml:?}");
        assert_eq!(errors[0].code, E_PARSE, "{xml:?}");
        assert!(errors[0].line.is_some(), "{xml:?}");
    }
}

/// REQ-0004
#[test]
fn req_0004_syntax_errors_in_unread_attributes_are_e_parse() {
    let token = format!("<testcase name=\"t_TW_VER_{A}\"/>");
    for xml in [
        format!("<testsuite tests=1>{token}</testsuite>"),
        format!("<testsuite tests>{token}</testsuite>"),
        format!("<testsuite tests=\"1\" tests=\"2\">{token}</testsuite>"),
        format!("<testsuite time=\"a<b\">{token}</testsuite>"),
        format!("<testsuite note=\"&bogus;\">{token}</testsuite>"),
        format!("<testsuite>{token}<system-out other=1/></testsuite>"),
        "<testsuite><testcase name=\"t\" extra=1/></testsuite>".to_string(),
    ] {
        let errors = extract_junit("reports/r.xml", &xml).expect_err(&xml);
        assert_eq!(errors.len(), 1, "{xml:?}");
        assert_eq!(errors[0].code, E_PARSE, "{xml:?}");
    }
}

/// REQ-0004, REQ-0020
#[test]
fn req_0020_identity_uses_xml_normalized_attribute_values() {
    let xml = "<testsuite>\n\
        <testcase classname=\"a b\" name=\"x y\"/>\n\
        <testcase classname=\"a\tb\" name=\"x\ny\"><failure/></testcase>\n\
        <testcase classname=\"a\r\nb\" name=\"x\ry\"/>\n\
        <testcase classname=\"a&#9;b\" name=\"x&#10;y\"/>\n\
        </testsuite>";
    let found = extract(xml);
    let identities: Vec<(&str, &str)> = found
        .iter()
        .map(|t| (t.classname.as_str(), t.name.as_str()))
        .collect();
    assert_eq!(
        identities,
        vec![
            ("a b", "x y"),
            ("a b", "x y"),
            ("a b", "x y"),
            ("a\tb", "x\ny")
        ]
    );
}

/// REQ-0004
#[test]
fn req_0004_malformed_token_line_in_multiline_attribute_survives_entities() {
    let xml = "<testsuite>\n<testcase name=\"t\"><properties>\n<property\n\
        name=\"n\"\n  value=\"a &amp; b\n\
        c\n TW:VER:tiny\"/>\n</properties></testcase>\n</testsuite>";
    let found = extract_junit("reports/r.xml", xml).expect("parse");
    let seen: Vec<(String, u32)> = found
        .malformed_tokens
        .iter()
        .map(|t| (t.raw.clone(), t.line))
        .collect();
    assert_eq!(seen, vec![("TW:VER:tiny".to_string(), 7)]);
}

/// REQ-0004: a report that is not well-formed XML is `E_PARSE`, never a passing testcase.
#[test]
fn req_0004_ill_formed_xml_is_e_parse_and_gives_no_results() {
    let case = "<testcase classname=\"c\" name=\"a\"/>";
    let cases = [
        // XML declaration anywhere but the very start.
        format!("<testsuite><?xml version=\"1.0\"?>{case}</testsuite>"),
        format!(" <?xml version=\"1.0\"?><testsuite>{case}</testsuite>"),
        format!("<!-- c --><?xml version=\"1.0\"?><testsuite>{case}</testsuite>"),
        format!("<testsuite>{case}</testsuite><?xml version=\"1.0\"?>"),
        format!("<?xml?><testsuite>{case}</testsuite>"),
        // Comments.
        format!("<testsuite><!-- a -- b -->{case}</testsuite>"),
        format!("<testsuite><!-- a --->{case}</testsuite>"),
        format!("<testsuite>{case}</testsuite><!-- a -- b -->"),
        // Names of elements, attributes and processing instructions.
        format!("<testsuite><bad!/>{case}</testsuite>"),
        format!("<testsuite><1a/>{case}</testsuite>"),
        format!("<testsuite><bad!>x</bad!>{case}</testsuite>"),
        format!("<testsuite>{case}<a b!=\"1\"/></testsuite>"),
        format!("<testsuite>{case}<a 1b=\"1\"/></testsuite>"),
        format!("<testsuite><?1bad x?>{case}</testsuite>"),
        format!("<testsuite><?xml foo?>{case}</testsuite>"),
        format!("<testsuite><? x?>{case}</testsuite>"),
        // Structure of tags.
        String::from("<testsuite><testcase classname=\"c\"name=\"a\"/></testsuite>"),
        format!("<testsuite>{case}</testsuite x=\"1\">"),
        format!("<testsuite>{case}</ testsuite>"),
        format!("< testsuite>{case}</testsuite>"),
        format!("<testsuite>{case}<a / ></testsuite>"),
        // Character data.
        format!("<testsuite>{case}]]></testsuite>"),
        format!("<testsuite>{case} & </testsuite>"),
        String::from("<testsuite><testcase name=\"a & b\"/></testsuite>"),
        format!("<testsuite>{case}\u{1}</testsuite>"),
        String::from("<testsuite><testcase name=\"a\u{1}\"/></testsuite>"),
        format!("<testsuite><!-- \u{1} -->{case}</testsuite>"),
        String::from("<testsuite><testcase name=\"a&#1;\"/></testsuite>"),
        String::from("<testsuite><testcase name=\"a&#0;\"/></testsuite>"),
        String::from("<testsuite><testcase name=\"a&#xD800;\"/></testsuite>"),
        String::from(
            "<testsuite><testcase name=\"a\"><system-out>&#x1;</system-out></testcase></testsuite>",
        ),
        String::from(
            "<testsuite><testcase name=\"a\"><system-out>&#xFFFE;</system-out></testcase></testsuite>",
        ),
        // Document type declaration.
        format!("<testsuite><!DOCTYPE x>{case}</testsuite>"),
        format!("<testsuite>{case}</testsuite><!DOCTYPE x>"),
        format!("<!DOCTYPE x><!DOCTYPE y><testsuite>{case}</testsuite>"),
    ];
    for xml in &cases {
        let errors = extract_junit("reports/r.xml", xml).expect_err(&format!("accepted {xml:?}"));
        assert_eq!(errors.len(), 1, "{xml:?}");
        assert_eq!(errors[0].code, E_PARSE, "{xml:?}");
        assert_eq!(errors[0].file.as_deref(), Some("reports/r.xml"), "{xml:?}");
    }
}

/// REQ-0004: the strict checks must not reject well-formed reports.
#[test]
fn req_0004_well_formed_edge_cases_are_accepted() {
    let case = "<testcase classname=\"c\" name=\"a\"/>";
    for xml in [
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><testsuite>{case}</testsuite>"
        ),
        format!("\u{feff}<?xml version='1.0'?>\n<testsuite>{case}</testsuite>\n"),
        format!("<!-- a - b --><testsuite>{case}</testsuite><!-- end -->"),
        format!("<testsuite>{case}<?xml-stylesheet href=\"a\"?></testsuite>"),
        format!("<testsuite>{case}<?target?></testsuite >"),
        format!("<testsuite xmlns:x=\"u\" x:a=\"1\" _b-c.d=\"2\">{case}<x:y/></testsuite>"),
        format!("<testsuite>{case}<a\n b = \"1\"\t/></testsuite>"),
        format!("<testsuite>{case}<![CDATA[ ]]> ]] > &amp; &#x41; &#65; &lt;</testsuite>"),
        format!("<testsuite>{case}\u{e9}\u{4e2d}\u{1F600}\t\r\n</testsuite>"),
        String::from("<testsuite><testcase name=\"\u{e9}&#x1F600;\"/></testsuite>"),
        format!("<!DOCTYPE testsuite [<!ENTITY e \"x\">]><testsuite>{case}</testsuite>"),
    ] {
        let found =
            extract_junit("reports/r.xml", &xml).unwrap_or_else(|e| panic!("{xml:?}: {e:?}"));
        assert_eq!(found.test_results.len(), 1, "{xml:?}");
    }
}
