#![forbid(unsafe_code)]
mod support;
use lambda::transpile;
use std::process::Command;
fn execute(s: &str) -> String {
    let d = support::tempdir().unwrap();
    let src = d.path().join("test.lm");
    std::fs::write(&src, s).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_lambda"))
        .arg("emit")
        .arg(src)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    rustc_output(&out.stdout)
}
fn rustc_output(source: &[u8]) -> String {
    let d = support::tempdir().unwrap();
    let rs = d.path().join("test.rs");
    std::fs::write(&rs, source).unwrap();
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
    let d = support::tempdir().unwrap();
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
#[test]
fn semantics() {
    let shared = r#"
#[derive(Debug)]
struct Log(&'static str);
impl Drop for Log { fn drop(&mut self){println!("{}",self.0);} }
macro_rules! identity { ($a:expr)=>{{$a}} }
#[cfg(any())] fn disabled(){}
pub async fn borrowed<'a,T>(x:&'a T)->&'a T where T:Copy {x}
fn number()->Result<i32,std::num::ParseIntError>{Ok("7".parse::<i32>()?)}
"#;
    let lm = r#"fn main():
    let _a=Log("outer");
    let mut n=0;
    if true:
        let _b=Log("inner");
        n=identity!(number().unwrap());
    let sum:i32=(0..n)
        .map(|i| i+1)
        .sum();
    println!("{sum}");
"#;
    let rs = r#"fn main(){let _a=Log("outer");let mut n=0;if true{let _b=Log("inner");n=identity!(number().unwrap());}let sum:i32=(0..n).map(|i|i+1).sum();println!("{sum}");}"#;
    let result = execute(&format!("{shared}{lm}"));
    assert_eq!(result, "inner\n28\nouter\n");
    assert_eq!(result, execute(&format!("{shared}{rs}")));
}
#[test]
fn corpus() {
    let mut seed = 123u32;
    for _ in 0..5000 {
        let chars = [
            'λ', '\n', '\t', '{', '}', '-', '/', '*', '\'', '"', '\\', 'r', '#', '(', ')', ' ',
            ':', '!', 'a',
        ];
        let mut s = String::from("fn f():\n    ");
        for _ in 0..40 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            s.push(chars[seed as usize % chars.len()])
        }
        let out = transpile(&s);
        assert_eq!(out, transpile(&s));
        match out {
            Ok(t) => {
                let mut end = 0;
                for (a, b) in t.map {
                    assert_eq!(a.start, end);
                    end = a.end;
                    assert!(t.source.get(a).is_some() && s.get(b).is_some())
                }
                assert_eq!(end, t.source.len())
            }
            Err(ds) => {
                for d in ds {
                    assert!(s.is_char_boundary(d.offset))
                }
            }
        }
    }
}
#[test]
fn compiler_errors() {
    for (body, code) in [
        ("let x=String::new();drop(x);drop(x);", "E0382"),
        ("let x:u8=true;", "E0308"),
    ] {
        for source in [
            format!("fn main(){{{body}}}"),
            transpile(&format!("fn main():\n    {body}"))
                .unwrap()
                .source,
        ] {
            let d = support::tempdir().unwrap();
            std::fs::write(d.path().join("fail.rs"), source).unwrap();
            let o = Command::new("rustc")
                .current_dir(d.path())
                .arg("fail.rs")
                .output()
                .unwrap();
            assert!(!o.status.success());
            assert!(String::from_utf8_lossy(&o.stderr).contains(code))
        }
    }
}
#[test]
fn protected_continuations() {
    let code = "fn main():\n    let x = r#\"a\nb\"#;\n    println!(\n\"{x}\"\n);";
    assert_eq!(execute(code), "a\nb\n");
}

fn equivalent(lm: &str, rs: &str) {
    let generated = transpile(lm).unwrap().source;
    let compact = |s: &str| s.split_whitespace().collect::<String>();
    assert_eq!(compact(&generated), compact(rs), "{generated}");
    assert_eq!(execute(lm), rustc_output(rs.as_bytes()));
}
#[test]
fn executable_in_argument() {
    equivalent(
        r#"fn main()
    let a = [1,-1].map(|x| {
        if x > 0
            x * 2
          else
            0
    })
    println!("{a:?}")"#,
        r#"fn main(){let a=[1,-1].map(|x|{if x>0{x*2}else{0}});println!("{a:?}")}"#,
    )
}
#[test]
fn complete_header() {
    equivalent(
        r#"fn main()
    let mut n=1
    while n>0
        && n<3
    {
        n+=1
    }
    println!("{n}")"#,
        r#"fn main(){let mut n=1;while n>0 && n<3 {n+=1} println!("{n}")}"#,
    )
}
#[test]
fn assignment_values() {
    equivalent(
        r#"fn main()
    let x =
        42;
    let y =
        [x,1].iter()
            .sum::<i32>()
    let z =
        let a = x
        y-a
    let unit = {
        let _n = 2
        3;
    }
    println!("{z} {unit:?}")"#,
        r#"fn main(){let x=42;let y=[x,1].iter().sum::<i32>();let z={let a=x;y-a};let unit={let _n=2;3;};println!("{z} {unit:?}")}"#,
    )
}
#[test]
fn literal_or_dot() {
    equivalent(
        r#"fn one()->f32
    1.
fn main()
    let pair=(1.0f32,2.0)
    let a=pair.0
    let b=one().
        abs()
    println!("{a} {b} {:?} {:?}",0..10,0..=10)"#,
        r#"fn one()->f32{1.} fn main(){let pair=(1.0f32,2.0);let a=pair.0;let b=one().abs();println!("{a} {b} {:?} {:?}",0..10,0..=10)}"#,
    )
}
#[test]
fn hybrid_control_flow() {
    let lm = r#"fn choose(mut xs:Vec<i32>)
-> i32 {
    let mut sum = 0
    while let Some(x) = xs.pop()
        && x > 0
    {
        if !xs.is_empty() {
            if x > 1
                sum += x
        }
    }
    for i in
        0..2
    {
        sum += i
    }
    let n =
        if let Some(v) = Some(sum)
            && v>2
        {
            let add = |a:i32| {
                let u =
                    a+1
                u
            }
            add(v)
        } else if sum>0
            && sum<3
        {
            0
        } else {
            -1
        }
    match Some(n)
        .map(|i| i + 1)
    {
        Some(x) => x
        None => 0
    }
}
fn main()
    println!("{}",choose(vec![1,2,3]))"#;
    let rs = r#"fn choose(mut xs:Vec<i32>)->i32 {
 let mut sum=0; while let Some(x)=xs.pop() && x>0 { if !xs.is_empty(){if x>1 {sum+=x}} }
 for i in 0..2 {sum+=i}
 let n=if let Some(v)=Some(sum) && v>2 {let add=|a:i32|{let u=a+1;u};add(v)}else if sum>0 && sum<3 {0}else{-1};
 match Some(n).map(|i|i+1){Some(x)=>x,None=>0,}
}
fn main(){println!("{}",choose(vec![1,2,3]))}"#;
    equivalent(lm, rs)
}

#[test]
fn nested_values() {
    equivalent(
        r#"fn main() {
    let out =
        [1., 2.0f32, 3.]
            .map(|x| {
                let pair =
                    let v = x+1.
                    (v,x)
                if pair.0 > 2.
                    && pair.1 > 1.
                    pair.0
                  else
                    0.
            })
    let value = {
        let a =
            out[0]+out[1];
        a+out[2]
    }
    println!("{value}")
}"#,
        r#"fn main(){let out=[1.,2.0f32,3.].map(|x|{let pair={let v=x+1.;(v,x)};if pair.0>2. && pair.1>1.{pair.0}else{0.}});let value={let a=out[0]+out[1];a+out[2]};println!("{value}")}"#,
    )
}
#[test]
fn preserve_structural_groups() {
    let src = r#"use std::{fmt,io};
macro_rules! untouched { () => {
    if valid:
        abc ++ xyz
} }
struct Pair { x:i32, y:i32 }
fn main() {
    let Pair {
        x,
        y
    } = Pair {
        x:1,
        y:2
    };
    let _ = (x,y);
}"#;
    assert_eq!(transpile(src).unwrap().source, src);
}
