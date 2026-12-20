mod mirror;
mod targets;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::Path,
    process::Command,
};
use targets::PREFIX;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ROOTS: [&str; 4] = ["src", "tests", "examples", "benches"];
fn exists(p: &str) -> Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_symlink() => Err(format!("symlink refused: {p}").into()),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn scan(dir: &str, files: &mut BTreeSet<String>, native: &mut BTreeSet<String>) -> Result<()> {
    if dir.matches('/').count() > 64 {
        return Err("source directory nesting exceeds 64".into());
    }
    if !exists(dir)? {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        let name = p.to_str().ok_or("non UTF-8 path")?;
        exists(name)?;
        if !entry.file_type()?.is_dir() && !entry.file_type()?.is_file() {
            return Err("nonregular source entry".into());
        }
        if entry.file_type()?.is_dir() {
            if p.join("Cargo.toml").exists() {
                return Err("nested package unsupported".into());
            }
            scan(name, files, native)?
        } else if name.ends_with(".lm") {
            files.insert(name.to_owned());
        } else {
            native.insert(name.to_owned());
        }
    }
    Ok(())
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn write_new(path: &str, data: &str) -> Result<()> {
    let mut f = fs::File::create_new(path)?;
    f.write_all(data.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
fn read_index(file: &str) -> Result<BTreeMap<String, String>> {
    let mut entries = BTreeMap::new();
    if exists(file)? {
        for line in fs::read_to_string(file)?.lines() {
            let (p, h) = line.split_once('\t').ok_or("invalid registry")?;
            if entries.insert(p.to_string(), h.to_string()).is_some() {
                return Err("duplicate record".into());
            }
        }
    }
    Ok(entries)
}
fn generate() -> Result<()> {
    if !exists("Cargo.toml")? {
        return Err("run from a Cargo package root".into());
    }
    let original = fs::read_to_string("Cargo.toml")?;
    let manifest = original.parse::<toml::Table>()?;
    if let Some(workspace) = manifest.get("workspace")
        && let Some(members) = workspace.get("members").and_then(|v| v.as_array())
    {
        for member in members {
            let m = member.as_str().ok_or("expected member path")?;
            if m == "." {
                continue;
            }
            if m.split('/')
                .any(|c| matches!(c, "" | "." | "..") || c.contains(['*', '?', '[', ':', '\\']))
            {
                return Err("use explicit relative workspace members".into());
            }
            for p in Path::new(m).ancestors() {
                exists(p.to_str().unwrap())?;
            }
            if Path::new(m).join("Lambda.toml").exists()
                && !Command::new(std::env::current_exe()?)
                    .current_dir(m)
                    .arg("emit")
                    .status()?
                    .success()
            {
                return Err("member generation failed".into());
            }
        }
    }
    let mut files = BTreeSet::new();
    let mut native = BTreeSet::new();
    for root in ROOTS {
        scan(root, &mut files, &mut native)?
    }
    if files.is_empty() && !exists(".lambda")? {
        return Ok(());
    }
    if !exists(".lambda")? {
        fs::create_dir(".lambda")?
    }
    exists(".lambda/lock")?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(".lambda/lock")?;
    lock.try_lock()?;
    let registry = ".lambda/v2";
    let journal = ".lambda/pending-v2";
    let migrating = !exists(registry)? && (exists(".lambda/v1")? || exists(".lambda/pending")?);
    let mut old = read_index(if migrating { ".lambda/v1" } else { registry })?;
    let legacy_pending = if migrating {
        read_index(".lambda/pending")?
    } else {
        BTreeMap::new()
    };
    let pending = read_index(journal)?;
    for p in pending.keys().chain(legacy_pending.keys()) {
        old.entry(p.clone()).or_default();
    }
    let mut legacy = Vec::new();
    let mut routes = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut next = String::new();
    let mut actions = vec![];
    for p in files.union(&old.keys().cloned().collect()) {
        if !p.ends_with(".lm")
            || !ROOTS.contains(&p.split('/').next().unwrap())
            || p.split('/').any(|x| {
                matches!(x, "" | "." | "..")
                    || !x
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_.- ".contains(&c))
            })
            || !names.insert(p.to_ascii_lowercase())
        {
            return Err(format!("unsafe or duplicate path {p}").into());
        }
        for ancestor in Path::new(p).ancestors().skip(1) {
            exists(ancestor.to_str().unwrap())?;
        }
        let visible = format!("{}.rs", p.strip_suffix(".lm").unwrap());
        if exists(&visible)? {
            let bytes = fs::read(&visible)?;
            let hash = digest(&bytes);
            if !migrating
                || (old.get(p) != Some(&hash) && legacy_pending.get(p) != Some(&hash))
                || !bytes.starts_with(format!("// generated by lambda from {p}\n").as_bytes())
            {
                return Err(format!("collision or edited output: {visible}").into());
            }
            native.remove(&visible);
            legacy.push((visible.clone(), hash));
        }
        if files.contains(p) {
            routes.insert(visible.clone());
        }
        let out = format!("{PREFIX}{visible}");
        mirror::parents(&out)?;
        let current = if exists(&out)? {
            let bytes = fs::read(&out)?;
            let hash = digest(&bytes);
            if ((migrating || old.get(p) != Some(&hash)) && pending.get(p) != Some(&hash))
                || !bytes.starts_with(format!("// generated by lambda from {p}\n").as_bytes())
            {
                return Err(format!("collision or edited output: {out}").into());
            }
            Some(hash)
        } else {
            None
        };
        if files.contains(p) {
            let data = format!("// generated by lambda from {p}\n{}", super::emit(p)?);
            let hash = digest(data.as_bytes());
            next.push_str(&format!("{p}\t{hash}\n"));
            if current.as_ref() != Some(&hash) {
                actions.push((out, Some(data), current))
            }
        } else if current.is_some() {
            actions.push((out, None, current))
        }
    }
    routes.extend(native.iter().filter(|f| f.ends_with(".rs")).cloned());
    let updated = targets::manifest(&original, &routes, false)?;
    mirror::sync(&native)?;
    if updated != original && fs::metadata("Cargo.toml")?.permissions().readonly() {
        return Err("Cargo.toml is read-only".into());
    }
    if exists(registry)?
        && fs::read_to_string(registry)? == next
        && updated == original
        && actions.is_empty()
        && !exists(journal)?
    {
        return Ok(());
    }
    let stage = format!(".lambda/stage-{}", std::process::id());
    fs::create_dir(&stage)?;
    for (i, (_, data, _)) in actions.iter().enumerate() {
        if let Some(data) = data {
            write_new(&format!("{stage}/{i}"), data)?
        }
    }
    let staged_manifest = format!("{stage}/Cargo.toml");
    if updated != original {
        write_new(&staged_manifest, &updated)?;
        fs::set_permissions(&staged_manifest, fs::metadata("Cargo.toml")?.permissions())?;
    }
    let index = format!("{stage}/index");
    write_new(&index, &next)?;
    let staged = format!("{stage}/pending");
    write_new(&staged, &next)?;
    fs::rename(staged, journal)?;
    for (i, (out, data, current)) in actions.into_iter().enumerate() {
        let tmp = format!("{stage}/{i}");
        if let Some(hash) = current {
            if !exists(&out)? || digest(&fs::read(&out)?) != hash {
                return Err("output changed during generation".into());
            }
            if data.is_some() {
                fs::rename(tmp, out)?
            } else {
                fs::remove_file(out)?
            }
        } else {
            fs::hard_link(&tmp, out)?;
            fs::remove_file(tmp)?
        }
    }
    if updated != original {
        if !exists("Cargo.toml")? || fs::read_to_string("Cargo.toml")? != original {
            return Err("manifest changed during generation".into());
        }
        fs::rename(staged_manifest, "Cargo.toml")?;
    }
    // Only retire a legacy sibling once its replacement and target route
    // have been committed. Revalidate the digest immediately before removal.
    for (file, hash) in legacy {
        if !exists(&file)? || digest(&fs::read(&file)?) != hash {
            return Err("legacy output changed during migration".into());
        }
        fs::remove_file(file)?;
    }
    fs::rename(index, registry)?;
    fs::remove_file(journal)?;
    fs::remove_dir(stage)?;
    Ok(())
}
fn invoke(tool: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(tool).args(args).status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1))
    }
    Ok(())
}
pub fn run(args: &[&str]) -> Result<()> {
    let (cmd, rest) = args.split_first().ok_or("see lambda --help")?;
    let mut a = rest.to_vec();
    if a.iter()
        .take_while(|x| **x != "--")
        .any(|x| x.starts_with("--manifest-path") || x.starts_with("--backend"))
    {
        return Err("run at the project root using Cargo".into());
    }
    match *cmd {
        "new" | "init" => {
            let path = a.first().copied().unwrap_or(".");
            let new = *cmd == "new";
            let lib = a.contains(&"--lib");
            if !new && (a.len() > 1 || path.starts_with('-')) {
                return Err("expected init [PATH]".into());
            }
            if lib && a.contains(&"--bin") {
                return Err("choose --lib or --bin".into());
            }
            // Treat a repository containing only metadata as a new package.
            // An existing source tree is always left under its owner's control.
            let fresh = new
                || !exists(path)?
                || fs::read_dir(path)?.all(|e| {
                    e.is_ok_and(|entry| {
                        matches!(
                            entry.file_name().to_str(),
                            Some(".git" | ".gitignore" | ".DS_Store" | "README.md" | "LICENSE")
                        )
                    })
                });
            if new {
                if a.is_empty()
                    || exists(path)?
                    || path.starts_with('-')
                    || !a[1..].iter().all(|v| matches!(*v, "--lib" | "--bin"))
                {
                    return Err("expected new directory and optional --lib or --bin".into());
                }
                invoke(
                    "cargo",
                    &[
                        "new",
                        path,
                        if lib { "--lib" } else { "--bin" },
                        "--vcs",
                        "none",
                        "--edition",
                        "2024",
                    ],
                )?;
            } else if fresh {
                invoke(
                    "cargo",
                    &["init", path, "--bin", "--vcs", "none", "--edition", "2024"],
                )?;
            } else if !Path::new(path).join("Cargo.toml").exists() {
                invoke("cargo", &["init", path])?
            }
            std::env::set_current_dir(path)?;
            write_new("Lambda.toml", "version = 1\n")?;
            if fresh {
                let target = if lib { "lib" } else { "main" };
                write_new(
                    &format!("src/{target}.lm"),
                    if lib {
                        "pub fn add(a:u32,b:u32)->u32\n    a+b\n"
                    } else {
                        include_str!("../examples/hello.lm")
                    },
                )?;
                fs::remove_file(format!("src/{target}.rs"))?;
                fs::create_dir("tests")?;
                write_new(
                    "tests/smoke.lm",
                    "#[test]\nfn smoke()\n    assert_eq!(2+2,4)\n",
                )?;
                if !exists(".gitignore")? {
                    write_new(".gitignore", "/target/\n/.lambda/\n")?;
                } else {
                    eprintln!("Keep /target/ and /.lambda/ in your existing .gitignore.");
                }
                if !exists("README.md")? {
                    write_new("README.md", "Edit .lm files and run lambda test.\n")?;
                }
                generate()?;
                invoke("cargo", &["generate-lockfile"])?;
            }
        }
        "doctor" => {
            println!("Cargo projects, Rust 2024");
            for tool in ["cargo", "rustc"] {
                invoke(tool, &["--version"])?
            }
        }
        "emit" if a.len() == 2 && a[0] == "--out" => {
            generate()?;
            export(a[1])?
        }
        "emit" if a.is_empty() => generate()?,
        "add" | "remove" | "update" | "clean" => {
            a.insert(0, cmd);
            invoke("cargo", &a)?
        }
        "build" | "run" | "test" | "check" => {
            generate()?;
            a.insert(0, cmd);
            if matches!(*cmd, "check" | "build")
                && !a
                    .iter()
                    .any(|v| v.starts_with("--message-format") || *v == "--")
            {
                super::diagnostics::check(&a)?
            } else {
                invoke("cargo", &a)?
            }
        }
        _ => return Err("see lambda --help".into()),
    }
    Ok(())
}

fn export(dest: &str) -> Result<()> {
    let manifest = fs::read_to_string("Cargo.toml")?.parse::<toml::Table>()?;
    fn external(t: &toml::Table) -> bool {
        t.iter()
            .any(|(k, v)| k == "path" || v.as_table().is_some_and(external))
    }
    if external(&manifest)
        || manifest.contains_key("workspace")
        || exists(".cargo")?
        || !exists("Cargo.lock")?
    {
        return Err("export requires a locked standalone package without path overrides or local Cargo configuration".into());
    }
    let mut files = vec!["Cargo.toml".to_string(), "Cargo.lock".to_string()];
    if exists("build.rs")? {
        files.push("build.rs".into())
    }
    fn collect(dir: &str, files: &mut Vec<String>) -> Result<()> {
        if dir.matches('/').count() > 64 {
            return Err("source directory nesting exceeds 64".into());
        }
        if !exists(dir)? {
            return Ok(());
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            let s = p.to_str().ok_or("invalid path")?;
            exists(s)?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if !entry.file_type()?.is_dir() && !entry.file_type()?.is_file() {
                return Err("nonregular source entry".into());
            }
            if entry.file_type()?.is_dir() {
                collect(s, files)?
            } else if entry.file_type()?.is_file()
                && matches!(p.extension().and_then(|s| s.to_str()), Some("rs" | "txt"))
            {
                files.push(s.to_string())
            }
        }
        Ok(())
    }
    for root in ROOTS {
        collect(root, &mut files)?
    }
    let mut generated = BTreeSet::new();
    for lm in read_index(".lambda/v2")?.keys() {
        let rs = Path::new(lm)
            .with_extension("rs")
            .to_str()
            .unwrap()
            .to_owned();
        if !rs.split('/').any(|part| part.starts_with('.')) {
            generated.insert(rs);
        }
    }
    files.extend(generated.iter().cloned());
    fs::create_dir(dest)?;
    for file in files {
        let source = if generated.contains(&file) {
            format!("{PREFIX}{file}")
        } else {
            file.clone()
        };
        if !exists(&source)? {
            return Err("missing file".into());
        }
        let to = Path::new(dest).join(&file);
        fs::create_dir_all(to.parent().unwrap())?;
        let mut f = fs::File::create_new(to)?;
        if file == "Cargo.toml" {
            f.write_all(
                targets::manifest(&fs::read_to_string(source)?, &generated, true)?.as_bytes(),
            )?;
        } else {
            f.write_all(&fs::read(source)?)?;
        }
    }
    Ok(())
}
