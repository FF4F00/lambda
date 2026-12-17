#![forbid(unsafe_code)]
use lambda::transpile;
use std::process::Command;
fn execute(s: &str) -> String {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("test.lm");
    std::fs::write(&src, s).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lambda"))
        .arg("emit")
        .arg(src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    let rs = d.path().join("test.rs");
    std::fs::write(&rs, out.stdout).unwrap();
    let exe = d.path().join("prog");
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(rs)
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap()
            .success()
    );
    let o = Command::new(exe).output().unwrap();
    assert!(o.status.success());
    String::from_utf8(o.stdout).unwrap()
}
#[test]
fn hello() {
    assert_eq!(
        execute(include_str!("../examples/hello.lm")),
        "Hello, Lambda!\n"
    )
}
#[test]
fn native() {
    let s = r###"/* /* */ */ fn f<'a>(x:&'a str) {
let _ = (r#"--"#, br"{}", c"abc", cr#"foo"#, 'é', b'x', "\"");
macro_rules! m { () => { a--b } }
foo!(bar![--]);
}"###;
    for x in [s.to_string(), s.replace('\n', "\r\n")] {
        assert_eq!(transpile(&x).unwrap().source, x)
    }
}
#[test]
fn malformed() {
    for s in ["fn f():", "/*", "r#\"", "(", "]", "\"abc"] {
        assert!(transpile(s).is_err(), "{s}")
    }
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("bad.lm");
    std::fs::write(&p, "/*").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lambda"))
        .arg("emit")
        .arg(p)
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains(":1:1"));
}
#[test]
fn blocks() {
    assert_eq!(execute(include_str!("../examples/blocks.lm")), "3\n4\n")
}
#[test]
fn layout() {
    assert_eq!(
        transpile("fn f():\r\n    loop:\r\n        break;")
            .unwrap()
            .source,
        "fn f() {\r\n    loop {\r\n        break;\r\n    }\r\n}"
    );
    for s in [
        "fn f():\n// x",
        "fn f():\n\tx",
        "fn f():\n    x\n  y",
        "fn f():\nx",
    ] {
        assert!(transpile(s).is_err())
    }
    let s = "fn f<T:\n Copy>() { let x:\n i32 = 1; 'out: loop {break 'out;} a::\n b(); }";
    assert_eq!(transpile(s).unwrap().source, s)
}
#[test]
fn comments() {
    assert_eq!(
        execute(
            r#"-- λ
fn main(): -- test
    {- */ panic!(); /* {- inner -}
    **/ panic!(); -}
    let n = 1 - -2;--/ text
    println!("-- {{- -}} {n}");
"#
        ),
        "-- {- -} 3\n"
    );
    assert!(transpile("{-").is_err());
    assert_eq!(transpile("a--b").unwrap().source, "a// b");
    assert_eq!(
        transpile("m!(x--y, {- z -});").unwrap().source,
        "m!(x--y, {- z -});"
    );
}
