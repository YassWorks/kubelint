use std::borrow::Cow;
use std::path::{Path, PathBuf};

use text_size::{TextRange, TextSize};

use crate::LineIndex;

/// Identifies one file within a lint run.
///
/// Diagnostics carry a `FileId` instead of a path so they stay small and cheap to copy.
/// The id is only meaningful together with the table that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// A file's path and its full text.
///
/// Every `TextRange` is a byte range into [`SourceFile::text`]. The text is the file as
/// read, except for a file in UTF-16 or with bytes that do not decode (see
/// [`SourceFile::decode`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    path: PathBuf,
    text: String,
    line_index: LineIndex,
    encoding: Encoding,
    invalid: Option<Invalid>,
}

/// The encoding a file is read in and written back in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// After a byte order mark, which the text keeps as U+FEFF.
    Utf16 {
        big_endian: bool,
    },
}

/// The bytes of a file that did not decode, and the U+FFFD characters of the text that
/// stand for them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Invalid {
    original: Vec<u8>,
    replaced: Vec<TextRange>,
}

impl SourceFile {
    /// Creates a source file and indexes its lines.
    ///
    /// ```
    /// use kubelint_source::SourceFile;
    ///
    /// let file = SourceFile::new("deploy.yaml", "kind: Pod\n");
    /// assert_eq!(file.text(), "kind: Pod\n");
    /// assert_eq!(file.line_index().line_count(), 2);
    /// ```
    pub fn new(path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        Self::build(path.into(), text.into(), Encoding::Utf8, None)
    }

    /// Reads a file's bytes as kubectl does: UTF-16 after a byte order mark, any other
    /// bytes as UTF-8. Each sequence that does not decode becomes U+FFFD, as kubectl
    /// stores it.
    ///
    /// ```
    /// use kubelint_source::{Encoding, SourceFile};
    ///
    /// let file = SourceFile::decode("a.yaml", b"k: caf\xe9\n".to_vec());
    /// assert_eq!(file.text(), "k: caf\u{fffd}\n");
    /// assert_eq!(file.replaced().len(), 1);
    /// assert_eq!(file.bytes().as_ref(), b"k: caf\xe9\n");
    ///
    /// let utf16 = [0xff, 0xfe, b'k', 0, b':', 0, b' ', 0, b'v', 0];
    /// let file = SourceFile::decode("b.yaml", utf16.to_vec());
    /// assert_eq!(file.text(), "\u{feff}k: v");
    /// assert_eq!(file.encoding(), Encoding::Utf16 { big_endian: false });
    /// assert_eq!(file.bytes().as_ref(), utf16);
    /// ```
    pub fn decode(path: impl Into<PathBuf>, bytes: Vec<u8>) -> Self {
        let (encoding, (text, replaced)) = match bytes.as_slice() {
            [0xfe, 0xff, ..] => (
                Encoding::Utf16 { big_endian: true },
                decode_utf16(&bytes, true),
            ),
            [0xff, 0xfe, ..] => (
                Encoding::Utf16 { big_endian: false },
                decode_utf16(&bytes, false),
            ),
            _ => (Encoding::Utf8, decode_utf8(&bytes)),
        };
        let invalid = (!replaced.is_empty()).then_some(Invalid {
            original: bytes,
            replaced,
        });
        Self::build(path.into(), text, encoding, invalid)
    }

    fn build(path: PathBuf, text: String, encoding: Encoding, invalid: Option<Invalid>) -> Self {
        let line_index = LineIndex::new(&text);
        Self {
            path,
            text,
            line_index,
            encoding,
            invalid,
        }
    }

    /// The same file with new text, in the same encoding.
    #[must_use]
    pub fn with_text(&self, text: impl Into<String>) -> Self {
        Self::build(self.path.clone(), text.into(), self.encoding, None)
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The U+FFFD characters of the text that stand for bytes that did not decode.
    pub fn replaced(&self) -> &[TextRange] {
        self.invalid
            .as_ref()
            .map_or(&[], |invalid| invalid.replaced.as_slice())
    }

    /// The file's content in its encoding: the bytes as read, when some did not decode.
    pub fn bytes(&self) -> Cow<'_, [u8]> {
        match (&self.invalid, self.encoding) {
            (Some(invalid), _) => Cow::Borrowed(&invalid.original),
            (None, Encoding::Utf8) => Cow::Borrowed(self.text.as_bytes()),
            (None, Encoding::Utf16 { big_endian }) => Cow::Owned(
                self.text
                    .encode_utf16()
                    .flat_map(|unit| {
                        if big_endian {
                            unit.to_be_bytes()
                        } else {
                            unit.to_le_bytes()
                        }
                    })
                    .collect(),
            ),
        }
    }

    /// The path as given by the user (or `<stdin>`), used for display.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    /// The line ending an edit writes with a line break: the one that ends the first
    /// line, or `\n` in a file of one line.
    ///
    /// ```
    /// use kubelint_source::SourceFile;
    ///
    /// assert_eq!(SourceFile::new("a.yaml", "a: 1\r\nb: 2\n").line_ending(), "\r\n");
    /// assert_eq!(SourceFile::new("a.yaml", "a: 1").line_ending(), "\n");
    /// ```
    pub fn line_ending(&self) -> &'static str {
        match self.text.find('\n') {
            Some(end) if self.text[..end].ends_with('\r') => "\r\n",
            _ => "\n",
        }
    }
}

/// The text and its U+FFFD characters that stand for invalid sequences.
fn decode_utf8(bytes: &[u8]) -> (String, Vec<TextRange>) {
    let mut decoded = Decoded::default();
    for chunk in bytes.utf8_chunks() {
        decoded.text.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            decoded.replace();
        }
    }
    (decoded.text, decoded.replaced)
}

/// Like [`decode_utf8`]. An unpaired surrogate or a last byte without its pair becomes
/// U+FFFD, as kubectl's decoder writes it.
fn decode_utf16(bytes: &[u8], big_endian: bool) -> (String, Vec<TextRange>) {
    let (units, rest) = bytes.as_chunks::<2>();
    let units = units.iter().map(|&pair| {
        if big_endian {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        }
    });
    let mut decoded = Decoded::default();
    for unit in char::decode_utf16(units) {
        match unit {
            Ok(c) => decoded.text.push(c),
            Err(_) => decoded.replace(),
        }
    }
    if !rest.is_empty() {
        decoded.replace();
    }
    (decoded.text, decoded.replaced)
}

#[derive(Default)]
struct Decoded {
    text: String,
    replaced: Vec<TextRange>,
}

impl Decoded {
    fn replace(&mut self) {
        let start = TextSize::of(self.text.as_str());
        self.text.push(char::REPLACEMENT_CHARACTER);
        self.replaced.push(TextRange::at(
            start,
            TextSize::of(char::REPLACEMENT_CHARACTER),
        ));
    }
}
