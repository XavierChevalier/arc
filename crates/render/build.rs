//! Embeds `assets/icons` as a sorted table of names and SVG sources.

use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let icons = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("../../assets/icons");
    println!("cargo::rerun-if-changed={}", icons.display());
    let mut paths: Vec<PathBuf> = fs::read_dir(&icons)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "svg"));
    let mut named = Vec::new();
    for path in paths {
        let name = path.file_stem().ok_or("an icon without a name")?;
        let path = path.canonicalize()?.to_string_lossy().into_owned();
        named.push((name.to_string_lossy().into_owned(), path));
    }
    // The renderer looks names up by bisection.
    named.sort();
    let mut table = String::from("static ICONS: &[(&str, &[u8])] = &[\n");
    for (name, path) in named {
        writeln!(table, "    ({name:?}, include_bytes!({path:?})),")?;
    }
    table.push_str("];\n");
    fs::write(PathBuf::from(env::var("OUT_DIR")?).join("icons.rs"), table)?;
    Ok(())
}
