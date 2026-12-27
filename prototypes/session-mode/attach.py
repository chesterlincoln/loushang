"""独立 SDK 内仅试验新建文件的权限，不触碰原目录和旧文件。"""
from pathlib import Path

storage = Path("../src/harness/storage")
trial = """
fn protect(file:&File)->Result<(),Error>{
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|_| Error::Io)?;
    safe(file,false)?;
    if file.metadata().map_err(|_|Error::Io)?.mode() & 0o7777 != 0o600 { return Err(Error::Denied); }
    Ok(())
}

"""
paths = [storage.with_suffix(".rs"), storage/"inputs.rs", storage/"discovery/retirement.rs"]
for path, qualifier in zip(paths, ["", "super::", "super::super::"], strict=True):
    text = path.read_text()
    if not qualifier:
        text = text.replace("fn reserve_marker(", trial+"fn reserve_marker(")
        text = text.replace("safe(marker.as_file(), false)?;", "protect(marker.as_file())?;")
    if text.count("tmp.write_all(") != 1:
        raise ValueError(path)
    text = text.replace("tmp.write_all(", qualifier+"protect(tmp.as_file())?;\n        tmp.write_all(")
    path.write_text(text)
