use super::{Cancellation, Digest, Discovery, Error, Found, Sha256, active};
use std::ops::RangeInclusive;

/// A selection from a revalidated file. Keep the original Found for continued use.
pub struct Lines {
    text: String,
    total: usize,
    digest: [u8; 32],
}

impl Lines {
    /// Selected UTF-8 bytes, preserving all original line endings.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whole-file line count. Empty files have zero lines. A final LF adds no extra line.
    pub fn total_lines(&self) -> usize {
        self.total
    }

    /// SHA-256 of the whole file, including unselected lines. Not an object ID or grant.
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}

impl Discovery {
    /// Read the intersection with a one-based inclusive span of LF-delimited lines.
    /// Zero starts and empty ranges are denied. Starting past EOF returns empty text.
    /// Revalidates the whole file as in [Self::read]. For List and Path candidates
    /// compare the returned digest with the first read before using later selections.
    pub fn read_lines(
        &self,
        found: &Found,
        span: RangeInclusive<usize>,
        cancel: &Cancellation,
    ) -> Result<Lines, Error> {
        active(cancel)?;
        if *span.start() == 0 || span.is_empty() {
            return Err(Error::Denied);
        }
        let source = self.read(found, cancel)?;
        let mut text = String::new();
        let mut total = 0;
        for line in source.split_inclusive('\n') {
            total += 1;
            if span.contains(&total) {
                text.push_str(line);
            }
        }
        // read has already checked any digest from a literal search.
        let digest = found
            .digest
            .unwrap_or_else(|| Sha256::digest(source).into());
        self.verify()?;
        active(cancel)?;
        Ok(Lines {
            text,
            total,
            digest,
        })
    }
}
