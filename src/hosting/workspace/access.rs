//! Select file grants and bind the optional check to their directory.
use super::{
    BTreeMap, Command, Digest, Duration, Error, File, Grant, Path, Sha256, hash, identity, valid,
    visible,
};

fn executable(arg: &str) -> bool {
    arg.strip_prefix("/usr/bin/")
        .is_some_and(|name| !name.contains('/') && valid(name))
}
fn validate(program: &Command) -> Result<(), Error> {
    if program.timeout.is_zero()
        || program.timeout > Duration::from_secs(60)
        || program.argv.len() > 64
        || program.argv.iter().any(|s| s.len() > 4096)
    {
        return Err(Error::Limit);
    }
    if !program.argv.first().is_some_and(|s| executable(s))
        || program
            .argv
            .iter()
            .any(|s| s.chars().any(char::is_control) || visible(s) != *s)
    {
        return Err(Error::Denied);
    }
    Ok(())
}
pub(super) fn select(
    grants: Vec<Grant>,
    command: Option<&Command>,
) -> Result<BTreeMap<String, bool>, Error> {
    if grants.len() > 64 {
        return Err(Error::Limit);
    }
    if let Some(command) = command {
        validate(command)?;
    }
    if grants.is_empty() {
        return Err(Error::Denied);
    }
    let mut selected = BTreeMap::new();
    for g in grants {
        if !valid(&g.path) || selected.insert(g.path, g.writable).is_some() {
            return Err(Error::Denied);
        }
    }
    Ok(selected)
}
pub(super) fn binding(
    path: &Path,
    root: &File,
    grants: &BTreeMap<String, bool>,
    command: Option<&Command>,
) -> Result<String, Error> {
    let mut binding = Sha256::new();
    hash(&mut binding, path.as_os_str().as_encoded_bytes());
    let (device, inode) = identity(root)?;
    binding.update(device.to_be_bytes());
    binding.update(inode.to_be_bytes());
    for (name, writable) in grants {
        hash(&mut binding, name.as_bytes());
        binding.update([*writable as u8]);
    }
    // Every configured command ends with a strictly positive timeout.
    let nanos = match command {
        Some(check) => {
            for arg in &check.argv {
                hash(&mut binding, arg.as_bytes());
            }
            check.timeout.as_nanos()
        }
        None => 0,
    };
    binding.update(nanos.to_be_bytes());
    Ok(format!("{:x}", binding.finalize()))
}
