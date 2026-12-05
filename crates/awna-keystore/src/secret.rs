use std::fmt;
use zeroize::Zeroizing;

/// A credential value, wiped on drop and redacted in debug output.
///
/// ```compile_fail
/// use awna_keystore::Secret;
/// Secret::new(String::new()).clone();
/// ```
///
/// ```compile_fail
/// use awna_keystore::Secret;
/// format!("{}", Secret::new(String::new()));
/// ```
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Takes ownership of a value without copying it.
    pub fn new(value: String) -> Secret {
        Secret(Zeroizing::new(value))
    }
    /// Borrows the credential's value.
    pub fn expose(&self) -> &str {
        &self.0
    }
}
impl From<Zeroizing<String>> for Secret {
    fn from(value: Zeroizing<String>) -> Self {
        Secret(value)
    }
}
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}
/// The longest value the Windows, Linux and memory stores accept, in bytes; the Windows store takes fewer,
/// see [`storable`]. The macOS store (`SecurityCli`) instead takes any value whose whole `security -i`
/// line fits `SecurityCli::MAX_LINE`.
pub const MAX_SECRET: usize = 3072;
/// Whether a value has 1 to `min(max, MAX_SECRET)` bytes, all ASCII letters,
/// digits, or `. _ ~ : + / = -`. Other bytes, including whitespace, are refused.
/// `SecurityCli` applies the same character rule but bounds the length by its line, not by [`MAX_SECRET`].
/// The Windows store also refuses values over 1,280 characters (its 2,560-byte UTF-16 blob limit), returning
/// [`crate::Error::Failed`] with `why: "too long"` without writing anything.
pub fn storable(value: &Secret, max: usize) -> bool {
    token(value) && value.expose().len() <= max.min(MAX_SECRET)
}

pub(crate) fn token(value: &Secret) -> bool {
    let bytes = value.expose().as_bytes();
    !bytes.is_empty()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"._~:+/=-".contains(b))
}
