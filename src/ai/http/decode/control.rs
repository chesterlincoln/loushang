//! Non-output frames are extensible only under their designated containers.
use super::*;

pub(super) fn envelope(v: &Value, extras: &[&str]) -> Result {
    for (name, value) in v.as_object().ok_or(Invalid)? {
        if !value.is_null()
            && !matches!(
                name.as_str(),
                "type" | "metadata" | "sequence_number" | "timestamp"
            )
            && !extras.contains(&name.as_str())
        {
            return Err(Invalid);
        }
    }
    Ok(())
}
