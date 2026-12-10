//! Ticket tests for REQ-0007 Tracewerk ID generation. Injected clock and entropy.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tracewerk_core::error::{Diagnostic, E_CLOCK, E_IO};
use tracewerk_core::id::{EXIT_CODE_CLOCK, generate_ids, generate_ids_now, os_entropy, pack_id};

const EPOCH_2020: u64 = 1_577_836_800;
const HOUR: u64 = 3600;

fn at(unix_seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(unix_seconds)
}

fn id_at(unix_seconds: u64, entropy: u64) -> String {
    pack_id(at(unix_seconds), entropy).expect("valid clock")
}

fn is_hex16(text: &str) -> bool {
    text.len() == 16
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
}

/// REQ-0007
#[test]
fn req_0007_id_matches_upper_hex16() {
    let id = id_at(EPOCH_2020 + 5 * HOUR + 59 * 60, 0xABC_DEF0_1234);
    assert!(is_hex16(&id), "{id}");
    assert_eq!(id, "00005ABCDEF01234");
}

/// REQ-0007
#[test]
fn req_0007_prefix_is_utc_hour_offset() {
    assert_eq!(&id_at(EPOCH_2020, 0)[..5], "00000");
    assert_eq!(&id_at(EPOCH_2020 + HOUR - 1, 0)[..5], "00000");
    assert_eq!(&id_at(EPOCH_2020 + HOUR, 0)[..5], "00001");
    let unix = 1_796_860_800;
    let expected = format!("{:05X}", (unix - EPOCH_2020) / HOUR);
    assert_eq!(&id_at(unix, 0)[..5], expected);
}

/// REQ-0007
#[test]
fn req_0007_entropy_bit_packing_is_exact() {
    assert_eq!(id_at(EPOCH_2020, 0x0000_0123_4567_89AB), "00000123456789AB");
    assert_eq!(id_at(EPOCH_2020, u64::MAX), "00000FFFFFFFFFFF");
    assert_eq!(id_at(EPOCH_2020 + HOUR, 0), "0000100000000000");
    assert_eq!(id_at(EPOCH_2020, 0).len(), 16);
}

/// REQ-0007
#[test]
fn req_0007_ids_sort_chronologically_across_hours() {
    assert!(id_at(EPOCH_2020, u64::MAX) < id_at(EPOCH_2020 + HOUR, 0));
    let hours = [0_u64, 1, 255, 256, 0xF_FFFF];
    let mut shuffled: Vec<String> = hours
        .iter()
        .rev()
        .enumerate()
        .map(|(i, h)| id_at(EPOCH_2020 + h * HOUR, u64::MAX - i as u64))
        .collect();
    shuffled.sort();
    let expected: Vec<String> = hours.iter().map(|h| format!("{h:05X}")).collect();
    let prefixes: Vec<String> = shuffled.iter().map(|id| id[..5].to_string()).collect();
    assert_eq!(prefixes, expected);
}

fn assert_clock_error(result: Result<String, Diagnostic>) {
    let diagnostic = result.expect_err("must fail");
    assert_eq!(diagnostic.code, E_CLOCK);
    assert!(!diagnostic.message.is_empty());
}

/// REQ-0007
#[test]
fn req_0007_clock_before_2020_is_e_clock() {
    assert_clock_error(pack_id(at(EPOCH_2020 - 1), 0));
    assert_clock_error(pack_id(at(0), 0));
    assert_clock_error(pack_id(UNIX_EPOCH - Duration::from_secs(1), 0));
    assert_eq!(EXIT_CODE_CLOCK, 2);
}

/// REQ-0007
#[test]
fn req_0007_clock_past_20_bit_range_is_e_clock() {
    let last = EPOCH_2020 + 0xF_FFFF * HOUR;
    assert_eq!(&id_at(last, 0)[..5], "FFFFF");
    assert_eq!(&id_at(last + HOUR - 1, 0)[..5], "FFFFF");
    assert_clock_error(pack_id(at(last + HOUR), 0));
}

/// REQ-0007
#[test]
fn req_0007_generate_uses_injected_entropy_and_count() {
    let mut script = vec![0x1_u64, 0x2, 0x2, 0x3].into_iter();
    let ids = generate_ids(3, at(EPOCH_2020), || Ok(script.next().expect("script"))).expect("ids");
    assert_eq!(
        ids,
        ["0000000000000001", "0000000000000002", "0000000000000003"]
    );
}

/// REQ-0007
#[test]
fn req_0007_entropy_is_masked_before_duplicate_check() {
    let mut script = vec![1_u64, 1 | (1 << 44), 2].into_iter();
    let ids = generate_ids(2, at(EPOCH_2020), || Ok(script.next().expect("script"))).expect("ids");
    assert_eq!(ids, ["0000000000000001", "0000000000000002"]);
}

/// REQ-0007
#[test]
fn req_0007_entropy_failure_and_clock_failure_are_diagnostics() {
    let failure = || Err(Diagnostic::error(E_IO, None, None, "entropy unavailable"));
    let error = generate_ids(1, at(EPOCH_2020), failure).expect_err("must fail");
    assert_eq!(error.code, E_IO);
    let mut called = false;
    let error = generate_ids(1, at(EPOCH_2020 - 1), || {
        called = true;
        Ok(0)
    })
    .expect_err("must fail");
    assert_eq!(error.code, E_CLOCK);
    assert!(!called, "the clock is checked before entropy is drawn");
}

/// REQ-0007
#[test]
fn req_0007_os_entropy_smoke() {
    let first = os_entropy().expect("entropy");
    let second = os_entropy().expect("entropy");
    assert!(first != second || os_entropy().expect("entropy") != first);
    let ids = generate_ids_now(64).expect("ids");
    assert_eq!(ids.len(), 64);
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 64);
    assert!(ids.iter().all(|id| is_hex16(id)));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let hour = (now - EPOCH_2020) / HOUR;
    for id in &ids {
        let prefix = u64::from_str_radix(&id[..5], 16).expect("hex");
        assert!(
            prefix == hour || prefix + 1 == hour || prefix == hour + 1,
            "{id}"
        );
    }
}
