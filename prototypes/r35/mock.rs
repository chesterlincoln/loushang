//! 只装入临时 Hosting 副本。复用旧 read 的完整对象核对，试验行段和遗漏报告。
use super::{Cancellation, Digest, Discovery, Error, Found, Report, Sha256, active};
use std::ops::RangeInclusive;

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Omission {
    Excluded,
    TooLarge,
    NonText,
}

impl Report {
    pub fn omissions(&self) -> &[Omission] {
        &self.omitted
    }

    pub(super) fn omit(&mut self, reason: Omission) {
        if !self.omitted.contains(&reason) {
            self.omitted.push(reason);
        }
    }
}

pub struct Lines {
    text: String,
    total: usize,
    digest: [u8; 32],
}

impl Lines {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn total_lines(&self) -> usize {
        self.total
    }

    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}

impl Discovery {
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
