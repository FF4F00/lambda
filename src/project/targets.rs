//! Keep Cargo in the original package, with explicit paths for hidden targets.
//! Only target tables are edited. Cargo still owns dependency resolution,
//! workspace discovery, build scripts, the lock file and the target directory.
use super::Result;
use std::collections::BTreeSet;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

pub(super) const PREFIX: &str = ".lambda/rust/";

fn target<'a>(file: &'a str, package: &'a str) -> Option<(&'static str, &'a str)> {
    let stem = file.strip_suffix(".rs")?;
    match stem {
        "src/main" => return Some(("bin", package)),
        "src/lib" => return Some(("lib", package)),
        _ => {}
    }
    for (root, kind) in [
        ("src/bin/", "bin"),
        ("tests/", "test"),
        ("examples/", "example"),
        ("benches/", "bench"),
    ] {
        if let Some(rest) = stem.strip_prefix(root) {
            let name = rest.strip_suffix("/main").unwrap_or(rest);
            if !name.contains('/') && !name.starts_with('.') {
                return Some((kind, name));
            }
        }
    }
    None
}

fn path(t: &Table) -> Option<&str> {
    t.get("path")?.as_str()
}

fn route(table: &mut Table, files: &BTreeSet<String>, export: bool) {
    let Some(p) = path(table) else { return };
    let p = p.strip_prefix("./").unwrap_or(p);
    if export {
        if let Some(original) = p.strip_prefix(PREFIX) {
            table["path"] = value(original)
        }
    } else if files.contains(p) {
        table["path"] = value(format!("{PREFIX}{p}"));
    }
}

pub(super) fn manifest(text: &str, files: &BTreeSet<String>, export: bool) -> Result<String> {
    let mut doc = text.parse::<DocumentMut>()?;
    let Some(package) = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(Item::as_str)
        .map(str::to_owned)
    else {
        return Ok(text.into());
    };
    let stale = |t: &Table| {
        !export
            && path(t)
                .and_then(|p| p.strip_prefix(PREFIX))
                .is_some_and(|p| !files.contains(p))
            && t.iter().all(|(key, _)| matches!(key, "name" | "path"))
    };
    if let Some(lib) = doc.get_mut("lib").and_then(Item::as_table_mut) {
        route(lib, files, export);
        if stale(lib) {
            doc.remove("lib");
        }
    }
    for kind in ["bin", "test", "example", "bench"] {
        let Some(entry) = doc.get_mut(kind) else {
            continue;
        };
        let tables = entry
            .as_array_of_tables_mut()
            .ok_or("use Cargo [[target]] tables")?;
        for table in tables.iter_mut() {
            route(table, files, export)
        }
        tables.retain(|t| !stale(t));
        if tables.is_empty() {
            doc.remove(kind);
        }
    }
    if !export {
        for file in files {
            let Some((kind, name)) = target(file, &package) else {
                continue;
            };
            // Respect packages that opt out of Cargo target discovery.
            let setting = match kind {
                "lib" => "autolib",
                "bin" => "autobins",
                "test" => "autotests",
                "example" => "autoexamples",
                "bench" => "autobenches",
                _ => unreachable!(),
            };
            let automatic = doc["package"]
                .get(setting)
                .and_then(Item::as_bool)
                .unwrap_or(true);
            if !automatic && !doc.contains_key(kind) {
                continue;
            }
            let dest = format!("{PREFIX}{file}");
            if kind == "lib" {
                let lib = doc
                    .entry("lib")
                    .or_insert(Item::Table(Table::new()))
                    .as_table_mut()
                    .ok_or("expected [lib] table")?;
                if path(lib).is_none() {
                    lib["path"] = value(dest)
                }
                continue;
            }
            let tables = doc
                .entry(kind)
                .or_insert(Item::ArrayOfTables(ArrayOfTables::new()))
                .as_array_of_tables_mut()
                .ok_or("expected Cargo target list")?;
            if tables.iter().any(|t| path(t) == Some(&dest)) {
                continue;
            }
            if let Some(t) = tables
                .iter_mut()
                .find(|t| t.get("name").and_then(Item::as_str) == Some(name))
            {
                if path(t).is_some() {
                    return Err(format!("duplicate {kind} target {name}").into());
                }
                t["path"] = value(dest);
            } else if automatic {
                let mut t = Table::new();
                t["name"] = value(name);
                t["path"] = value(dest);
                tables.push(t);
            }
        }
    }
    Ok(doc.to_string())
}
