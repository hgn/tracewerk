//! Ticket tests for REQ-0010 token roles. Public API only.

use tracewerk_core::model::LinkRole;
use tracewerk_core::tokens::{TokenMatch, scan_line};

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const ROLES: [(&str, LinkRole); 5] = [
    ("DEF", LinkRole::Def),
    ("REF", LinkRole::Ref),
    ("ARCH", LinkRole::Arch),
    ("IMPL", LinkRole::Impl),
    ("VER", LinkRole::Ver),
];

fn valid(role: LinkRole, id: &str) -> TokenMatch {
    TokenMatch::Valid {
        role,
        id: id.to_string(),
    }
}

fn malformed(raw: &str) -> TokenMatch {
    TokenMatch::Malformed {
        raw: raw.to_string(),
    }
}

/// REQ-0010
#[test]
fn req_0010_colon_tokens_accept_all_five_roles() {
    for (name, role) in ROLES {
        let token = format!("TW:{name}:{PARENT}");
        let expected = vec![valid(role, PARENT)];
        assert_eq!(scan_line(&token), expected, "bare {name}");
        assert_eq!(
            scan_line(&format!("see ({token}), ok")),
            expected,
            "wrapped {name}"
        );
        assert_eq!(
            scan_line(&format!("x {token}")),
            expected,
            "end of line {name}"
        );
    }
}

/// REQ-0010
#[test]
fn req_0010_underscore_tokens_accept_all_five_roles_and_leading_underscore() {
    for (name, role) in ROLES {
        let expected = vec![valid(role, PARENT)];
        assert_eq!(
            scan_line(&format!("TW_{name}_{PARENT}")),
            expected,
            "plain {name}"
        );
        assert_eq!(
            scan_line(&format!("_TW_{name}_{PARENT}")),
            expected,
            "leading _ {name}"
        );
        assert_eq!(
            scan_line(&format!("fn test_TW_{name}_{PARENT}_passes() {{}}")),
            expected,
            "embedded {name}"
        );
    }
}

/// REQ-0010
#[test]
fn req_0010_malformed_colon_tokens_are_flagged_with_exact_raw() {
    for raw in [
        format!("TW:BAD:{PARENT}"),
        "TW:VER:short".to_string(),
        format!("TW:def:{PARENT}"),
        format!("TW:DEF:{}", PARENT.to_lowercase()),
        format!("TW:DEF:{PARENT}0"),
    ] {
        assert_eq!(
            scan_line(&format!("a {raw} b")),
            vec![malformed(&raw)],
            "{raw}"
        );
    }
}

/// REQ-0010
#[test]
fn req_0010_truncated_known_role_underscore_tokens_are_flagged() {
    assert_eq!(scan_line("TW_IMPL_short"), vec![malformed("TW_IMPL_short")]);
    assert_eq!(scan_line("call TW_VER_ now"), vec![malformed("TW_VER_")]);
    assert_eq!(
        scan_line("TW_DEF_A00000000000000"),
        vec![malformed("TW_DEF_A00000000000000")]
    );
}

/// REQ-0010
#[test]
fn req_0010_unrelated_macros_and_unbounded_text_are_ignored() {
    for text in [
        "TW_TIMEOUT".to_string(),
        "TW_STATUS".to_string(),
        "TW_DEFAULT".to_string(),
        format!("XTW:DEF:{PARENT}"),
        format!("ATW_VER_{PARENT}"),
        "TW:".to_string(),
        "plain prose with TW alone".to_string(),
        String::new(),
    ] {
        assert_eq!(scan_line(&text), Vec::<TokenMatch>::new(), "{text:?}");
    }
}

/// REQ-0010
#[test]
fn req_0010_multiple_tokens_on_one_line_keep_column_order() {
    let line = format!("TW_TIMEOUT TW:BAD:{PARENT} TW:IMPL:{CHILD}");
    assert_eq!(
        scan_line(&line),
        vec![
            malformed(&format!("TW:BAD:{PARENT}")),
            valid(LinkRole::Impl, CHILD)
        ]
    );
}
