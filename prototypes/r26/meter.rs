// In the temporary SDK only. Use the existing bounded logical projection.
impl super::Projection {
    pub(in crate::harness) fn estimate(r: &ai::Request<'_>) -> Option<u64> {
        super::validate(r, &Value::Null).ok()?;
        let bytes = logical(r).ok()?;
        u64::try_from(bytes.len()).ok()
    }
}
