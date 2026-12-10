//! Tracewerk ID generation: 5 hex chars of UTC hours since 2020 plus 11 hex chars of entropy.
//!
//! The clock and the entropy source are parameters, so tests need no real time or randomness.
//! No counter, file, or network state exists. IDs from different hosts never coordinate.

use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Diagnostic, E_CLOCK, E_IO};

/// `2020-01-01T00:00:00Z` as Unix seconds.
pub const EPOCH_2020_UNIX: u64 = 1_577_836_800;
/// The hour prefix has 20 bits.
pub const MAX_HOUR: u64 = 0xF_FFFF;
/// The entropy suffix has 44 bits.
pub const ENTROPY_MASK: u64 = (1 << 44) - 1;
/// Process exit code for `E_CLOCK`.
pub const EXIT_CODE_CLOCK: u8 = 2;

const SECONDS_PER_HOUR: u64 = 3600;
/// A source that keeps returning one value cannot fill a batch. Stop instead of looping.
const MAX_REDRAWS: u32 = 1000;

fn clock_error(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(E_CLOCK, None, None, message)
}

/// Whole UTC hours since `2020-01-01T00:00:00Z`. `E_CLOCK` outside the 20-bit range.
pub fn hour_offset(now: SystemTime) -> Result<u64, Diagnostic> {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_err(|_| clock_error("system clock is before 1970-01-01T00:00:00Z"))?
        .as_secs();
    let since_2020 = seconds
        .checked_sub(EPOCH_2020_UNIX)
        .ok_or_else(|| clock_error("system clock is before 2020-01-01T00:00:00Z"))?;
    let hour = since_2020 / SECONDS_PER_HOUR;
    if hour > MAX_HOUR {
        return Err(clock_error(
            "system clock is past the 20-bit UTC hour range of Tracewerk IDs",
        ));
    }
    Ok(hour)
}

fn format_id(hour: u64, entropy: u64) -> String {
    format!("{hour:05X}{:011X}", entropy & ENTROPY_MASK)
}

/// Builds one ID from a clock reading and 44 bits taken from the low end of `entropy`.
pub fn pack_id(now: SystemTime, entropy: u64) -> Result<String, Diagnostic> {
    Ok(format_id(hour_offset(now)?, entropy))
}

/// Draws `count` distinct IDs for one clock reading. A repeated 44-bit value is drawn again.
pub fn generate_ids<F>(
    count: u32,
    now: SystemTime,
    mut entropy: F,
) -> Result<Vec<String>, Diagnostic>
where
    F: FnMut() -> Result<u64, Diagnostic>,
{
    let hour = hour_offset(now)?;
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for _ in 0..count {
        let mut redraws = 0;
        let suffix = loop {
            let value = entropy()? & ENTROPY_MASK;
            if seen.insert(value) {
                break value;
            }
            redraws += 1;
            if redraws > MAX_REDRAWS {
                return Err(Diagnostic::error(
                    E_IO,
                    None,
                    None,
                    "entropy source keeps returning repeated values",
                ));
            }
        };
        ids.push(format_id(hour, suffix));
    }
    Ok(ids)
}

/// 64 bits from the operating system. The caller masks them to 44.
pub fn os_entropy() -> Result<u64, Diagnostic> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes)
        .map_err(|e| Diagnostic::error(E_IO, None, None, format!("cannot read OS entropy: {e}")))?;
    Ok(u64::from_be_bytes(bytes))
}

pub fn generate_ids_now(count: u32) -> Result<Vec<String>, Diagnostic> {
    generate_ids(count, SystemTime::now(), os_entropy)
}
