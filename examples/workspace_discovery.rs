//! A trusted local reader. The host accepts .rs text under src, including
//! ignored/untracked files, for this request only. No command or write grant.
use loushang::hosting::{
    Cancellation, Error,
    discovery::{Discovery, Query},
};
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Stand-in for a pre-existing project with a reported rounding problem.
    let project = tempfile::tempdir()?;
    let root = project.path().canonicalize()?;
    fs::create_dir(root.join("src"))?;
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname='store'\nversion='0.1.0'\nedition='2024'\n",
    )?;
    fs::write(
        root.join("src/lib.rs"),
        "mod price;\npub fn checkout(x: u32) -> u32 { price::quote_total(x) }\n",
    )?;
    fs::write(
        root.join("src/price.rs"),
        "// round up\npub fn quote_total(x: u32) -> u32 { x / 10 }\n",
    )?;

    let access = Discovery::open(&root, "src", &["rs"])?;
    let cancel = Cancellation::new();
    let paths = access.inspect(Query::Path("price"), &cancel)?;
    for file in paths.files() {
        println!("candidate {}", file.path());
    }
    let uses = access.inspect(Query::Literal("quote_total"), &cancel)?;
    if paths.has_omissions() || uses.has_omissions() {
        eprintln!("Some entries were excluded. Confirm the search scope.");
    }
    for file in uses.files() {
        for pos in file.locations() {
            println!("{}:{} at byte {}", file.path(), pos.line, pos.byte);
        }
    }
    // Pick a search result, never pass a user-provided path to read.
    let candidate = paths.files().first().ok_or("no price module in scope")?;
    let selected = uses
        .files()
        .iter()
        .find(|f| f.path() == candidate.path())
        .ok_or("no corresponding function in the observed module")?;
    let body = access.read(selected, &cancel)?;
    let pos = selected.locations().first().ok_or("missing location")?;
    let line = body.split('\n').nth(pos.line - 1).ok_or("invalid line")?;
    println!("local preview: {}", line.escape_debug());

    // Simulate an external edit. Re-query instead of showing stale coordinates.
    fs::write(root.join("src/price.rs"), "// edited independently\n")?;
    match access.read(selected, &cancel) {
        Err(Error::Conflict) => println!("changed; discard old locations and search again"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("stale match accepted".into()),
    }
    let fresh = access.inspect(Query::Literal("quote_total"), &cancel)?;
    println!(
        "observed again: {} files, omissions={}",
        fresh.files().len(),
        fresh.has_omissions()
    );
    Ok(())
}
