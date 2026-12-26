//! Versioned, private batches. The chain binds order and all frame bytes.
//! Local node numbers only have meaning within that verified prefix.
use super::{
    Archive, Checkpoint, Error, Id, Projection,
    tree::{Builder, Index, MAX_RECORDS, Root, Span},
};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 5] = b"LSIA\x01";
const ROOT_SIZE: usize = 4 + 4 + 32;

pub(super) struct Header {
    pub site: Id,
    pub call: String,
    pub attempt: u16,
    pub roots: [Root; 2],
}

pub(super) struct Batch {
    pub header: Header,
    pub at: Checkpoint,
    pub bytes: Vec<u8>,
}

pub(super) fn origin(source: Id) -> Checkpoint {
    let seal = Sha256::new()
        .chain_update(b"ls-input/origin")
        .chain_update(MAGIC)
        .chain_update(source);
    Checkpoint {
        count: 0,
        seal: seal.finalize().into(),
    }
}

pub(super) fn next(at: Checkpoint, bytes: &[u8]) -> Checkpoint {
    let count = at.count + 1;
    let seal = Sha256::new()
        .chain_update(b"ls-input/batch")
        .chain_update(MAGIC)
        .chain_update(at.seal)
        .chain_update(count.to_le_bytes())
        .chain_update(bytes);
    Checkpoint {
        count,
        seal: seal.finalize().into(),
    }
}

pub(super) fn encode(
    archive: &Archive,
    site: Id,
    input: &Projection,
) -> Result<(Batch, Index), Error> {
    let prior = archive.checkpoint();
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&prior.seal);
    bytes.extend_from_slice(&site);
    bytes.push(input.attempt() as u8);
    bytes.push(input.call_id().len() as u8);
    bytes.extend_from_slice(input.call_id().as_bytes());
    let offset = bytes.len();
    bytes.resize(offset + 2 * ROOT_SIZE, 0);
    let mut builder = Builder {
        bytes,
        prior: &archive.index,
        added: Index::default(),
        batch: prior.count,
    };
    let roots = [
        Root {
            index: builder.document(input.logical())?,
            size: input.logical().len() as u32,
            digest: input.logical_digest(),
        },
        Root {
            index: builder.document(input.prepared())?,
            size: input.prepared().len() as u32,
            digest: input.prepared_digest(),
        },
    ];
    for (slot, root) in builder.bytes[offset..]
        .as_chunks_mut::<ROOT_SIZE>()
        .0
        .iter_mut()
        .zip(roots)
    {
        slot[..4].copy_from_slice(&root.index.to_le_bytes());
        slot[4..8].copy_from_slice(&root.size.to_le_bytes());
        slot[8..].copy_from_slice(&root.digest);
    }
    let at = next(prior, &builder.bytes);
    let header = Header {
        site,
        call: input.call_id().to_owned(),
        attempt: input.attempt(),
        roots,
    };
    Ok((
        Batch {
            header,
            at,
            bytes: builder.bytes,
        },
        builder.added,
    ))
}

struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let (value, rest) = self.0.split_at_checked(len).ok_or(Error::Corrupt)?;
        self.0 = rest;
        Ok(value)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        self.take(N)?.try_into().map_err(|_| Error::Corrupt)
    }
    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.array::<1>()?[0])
    }
    fn root(&mut self) -> Result<Root, Error> {
        let index = u32::from_le_bytes(self.array()?);
        let size = u32::from_le_bytes(self.array()?);
        if !(1..=super::super::BYTES).contains(&(size as usize)) {
            return Err(Error::Corrupt);
        }
        Ok(Root {
            index,
            size,
            digest: self.array()?,
        })
    }
}

pub(super) fn parse(archive: &Archive, bytes: &[u8]) -> Result<(Header, Vec<Span>), Error> {
    let prior = archive.checkpoint();
    let mut reader = Cursor(bytes);
    if reader.take(MAGIC.len())? != MAGIC || reader.array::<32>()? != prior.seal {
        return Err(Error::Corrupt);
    }
    let site = reader.array()?;
    let attempt = u16::from(reader.byte()?);
    let len = usize::from(reader.byte()?);
    let call = std::str::from_utf8(reader.take(len)?).map_err(|_| Error::Corrupt)?;
    if !(1..=3).contains(&attempt)
        || !(1..=128).contains(&len)
        || call.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(Error::Corrupt);
    }
    let roots = [reader.root()?, reader.root()?];
    archive
        .budget
        .extend(bytes.len(), roots[0].size as usize + roots[1].size as usize)?;
    let mut spans = Vec::new();
    while !reader.0.is_empty() {
        if spans.len() >= MAX_RECORDS {
            return Err(Error::Corrupt);
        }
        let level = reader.byte()?;
        let len = u16::from_le_bytes(reader.array()?);
        let offset = bytes.len() - reader.0.len();
        let data = reader.take(usize::from(len))?;
        spans.push(
            archive
                .index
                .validate(&spans, prior.count, offset, level, data)?,
        );
    }
    Ok((
        Header {
            site,
            call: call.to_owned(),
            attempt,
            roots,
        },
        spans,
    ))
}
