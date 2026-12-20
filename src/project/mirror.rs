//! Read native modules and relative assets through links in the private
//! tree. Never follow links when creating directories or writing output.
use super::{ROOTS, Result, exists, targets::PREFIX};
use std::{collections::BTreeSet, fs, path::Path};

pub(super) fn parents(file: &str) -> Result<()> {
    let p = Path::new(file);
    for dir in p
        .ancestors()
        .skip(1)
        .filter(|p| !p.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let name = dir.to_str().ok_or("invalid output directory")?;
        if !exists(name)? {
            fs::create_dir(dir)?
        }
        if !dir.is_dir() {
            return Err(format!("expected directory: {name}").into());
        }
    }
    Ok(())
}

fn link(file: &str) -> Result<()> {
    let dest = format!("{PREFIX}{file}");
    parents(&dest)?;
    let rel = Path::new("..").join("..");
    let mut source = rel;
    for _ in file.matches('/') {
        source.push("..")
    }
    source.push(file);
    if let Ok(previous) = fs::read_link(&dest) {
        if previous == source {
            return Ok(());
        }
        return Err(format!("unexpected mirror link: {dest}").into());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(source, dest)?;
    #[cfg(windows)]
    if Path::new(file).is_dir() {
        std::os::windows::fs::symlink_dir(source, dest)?
    } else {
        std::os::windows::fs::symlink_file(source, dest)?
    }
    Ok(())
}

pub(super) fn sync(native: &BTreeSet<String>) -> Result<()> {
    for file in native {
        link(file)?
    }
    // A relative include can also reach a package-level asset directory.
    for entry in fs::read_dir(".")? {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with('.') || ROOTS.contains(&name.as_str()) || name == "target" {
            continue;
        }
        let ty = entry.file_type()?;
        if ty.is_dir() || ty.is_file() {
            link(&name)?
        }
    }
    Ok(())
}
