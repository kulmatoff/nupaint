// Legacy project chunks remain readable. NuPaint does not run plugin code.

pub(super) const MAX_BYTES: usize = 256 * 1024 * 1024;
pub(super) const MAX_KEYS: usize = 1024;
pub(super) fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
