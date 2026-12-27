//! Identities allocated by the trusted session writer, never by a plugin.
use super::Error;
use uuid::Uuid;

/// Do not fall back to another identifier or unwind on source failure.
pub(super) fn allocate() -> Result<Uuid, Error> {
    let mut bytes = [0; 16];
    fill(&mut bytes).map_err(|_| Error::Io)?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}

fn fill(bytes: &mut [u8; 16]) -> Result<(), getrandom::Error> {
    #[cfg(test)]
    if let Some(outcome) = tests::SOURCE.get() {
        *bytes = outcome?;
        return Ok(());
    }
    getrandom::fill(bytes)
}

#[cfg(test)]
mod recovery;
#[cfg(test)]
mod retirement;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) fn during_outage<T>(operation: impl FnOnce() -> T) -> T {
    tests::with_source(Err(getrandom::Error::UNSUPPORTED), operation)
}
