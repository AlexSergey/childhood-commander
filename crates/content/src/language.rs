//! The language a source text is written in, told by its name or its `#!` line; no file is read.

/// The languages known, by the names `@codemirror/language-data` gives them.
pub const LANGUAGES: &[&str] = &[
    "C",
    "C++",
    "C#",
    "CMake",
    "CSS",
    "Clojure",
    "Dart",
    "diff",
    "Dockerfile",
    "Elm",
    "Erlang",
    "F#",
    "Fortran",
    "Go",
    "Groovy",
    "HTML",
    "Haskell",
    "Java",
    "JavaScript",
    "JSON",
    "JSX",
    "Julia",
    "Kotlin",
    "LESS",
    "LaTeX",
    "Lua",
    "Markdown",
    "Nginx",
    "OCaml",
    "Objective-C",
    "PHP",
    "Pascal",
    "Perl",
    "PowerShell",
    "Properties files",
    "ProtoBuf",
    "Python",
    "R",
    "Ruby",
    "Rust",
    "SCSS",
    "SQL",
    "Sass",
    "Scala",
    "Scheme",
    "Shell",
    "Swift",
    "TOML",
    "TSX",
    "Tcl",
    "TypeScript",
    "VB.NET",
    "Verilog",
    "VHDL",
    "Vue",
    "WebAssembly",
    "XML",
    "YAML",
];

/// The files known by all of their name.
const NAMES: &[(&str, &str)] = &[
    (".bash_login", "Shell"),
    (".bash_profile", "Shell"),
    (".bashrc", "Shell"),
    (".profile", "Shell"),
    (".zlogin", "Shell"),
    (".zprofile", "Shell"),
    (".zshenv", "Shell"),
    (".zshrc", "Shell"),
    ("Cargo.lock", "TOML"),
    ("CMakeLists.txt", "CMake"),
    ("Dockerfile", "Dockerfile"),
    ("Gemfile", "Ruby"),
    ("Jenkinsfile", "Groovy"),
    ("nginx.conf", "Nginx"),
    ("Rakefile", "Ruby"),
];

/// The extensions of the plain text and of a log, which have no language whatever their first line says.
const PLAIN: &[&str] = &["log", "txt"];

const EXTENSIONS: &[(&str, &[&str])] = &[
    ("C", &["c", "h"]),
    ("C++", &["c++", "cc", "cpp", "cxx", "h++", "hh", "hpp", "hxx"]),
    ("C#", &["cs"]),
    ("CMake", &["cmake"]),
    ("CSS", &["css"]),
    ("Clojure", &["clj", "cljc"]),
    ("Dart", &["dart"]),
    ("diff", &["diff", "patch"]),
    ("Dockerfile", &["dockerfile"]),
    ("Elm", &["elm"]),
    ("Erlang", &["erl", "hrl"]),
    ("F#", &["fs", "fsi", "fsx"]),
    ("Fortran", &["f", "f03", "f90", "f95", "for"]),
    ("Go", &["go"]),
    ("Groovy", &["gradle", "groovy"]),
    ("HTML", &["htm", "html", "xhtml"]),
    ("Haskell", &["hs"]),
    ("Java", &["java"]),
    ("JavaScript", &["cjs", "js", "mjs"]),
    ("JSON", &["json", "json5"]),
    ("JSX", &["jsx"]),
    ("Julia", &["jl"]),
    ("Kotlin", &["kt", "kts"]),
    ("LESS", &["less"]),
    ("LaTeX", &["sty", "tex"]),
    ("Lua", &["lua"]),
    ("Markdown", &["markdown", "md", "mdown", "mkd"]),
    ("Nginx", &["nginx"]),
    ("OCaml", &["ml", "mli"]),
    ("Objective-C", &["m"]),
    ("PHP", &["php", "phtml"]),
    ("Pascal", &["pas"]),
    ("Perl", &["pl", "pm"]),
    ("PowerShell", &["ps1", "psd1", "psm1"]),
    ("Properties files", &["ini", "properties"]),
    ("ProtoBuf", &["proto"]),
    ("Python", &["py", "pyi", "pyw"]),
    ("R", &["r"]),
    ("Ruby", &["gemspec", "rb"]),
    ("Rust", &["rs"]),
    ("SCSS", &["scss"]),
    ("SQL", &["sql"]),
    ("Sass", &["sass"]),
    ("Scala", &["sc", "scala"]),
    ("Scheme", &["scm", "ss"]),
    ("Shell", &["bash", "ksh", "sh", "zsh"]),
    ("Swift", &["swift"]),
    ("TOML", &["toml"]),
    ("TSX", &["tsx"]),
    ("Tcl", &["tcl"]),
    ("TypeScript", &["cts", "mts", "ts"]),
    ("VB.NET", &["vb"]),
    ("Verilog", &["v"]),
    ("VHDL", &["vhd", "vhdl"]),
    ("Vue", &["vue"]),
    ("WebAssembly", &["wast", "wat"]),
    ("XML", &["plist", "svg", "xml", "xsd", "xsl"]),
    ("YAML", &["yaml", "yml"]),
];

/// The programs a `#!` line runs, without their version.
const PROGRAMS: &[(&str, &[&str])] = &[
    ("Shell", &["ash", "bash", "dash", "ksh", "sh", "zsh"]),
    ("Erlang", &["escript"]),
    ("Groovy", &["groovy"]),
    ("Haskell", &["runghc", "runhaskell"]),
    ("JavaScript", &["node", "nodejs"]),
    ("Julia", &["julia"]),
    ("Lua", &["lua"]),
    ("OCaml", &["ocaml"]),
    ("Perl", &["perl"]),
    ("PHP", &["php"]),
    ("PowerShell", &["pwsh"]),
    ("Python", &["python", "pypy"]),
    ("R", &["rscript"]),
    ("Ruby", &["ruby"]),
    ("Scala", &["scala"]),
    ("Scheme", &["guile"]),
    ("Swift", &["swift"]),
    ("Tcl", &["tclsh", "wish"]),
    ("TypeScript", &["deno", "ts-node"]),
];

/// By the whole name (`Dockerfile`), else the extension, else the program of a `#!` line; the case is ignored.
pub fn language_of(name: &str, first_line: &str) -> Option<&'static str> {
    if let Some((_, language)) = NAMES.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)) {
        return Some(language);
    }
    // A name that starts with its only dot has no extension.
    let extension = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).map(|(_, extension)| extension);
    if let Some(extension) = extension {
        if PLAIN.iter().any(|plain| plain.eq_ignore_ascii_case(extension)) {
            return None;
        }
        if let Some(language) = found_in(EXTENSIONS, extension) {
            return Some(language);
        }
    }
    found_in(PROGRAMS, program_of(first_line)?)
}

fn found_in(table: &[(&'static str, &[&str])], wanted: &str) -> Option<&'static str> {
    let has = |known: &&str| known.eq_ignore_ascii_case(wanted);
    table.iter().find(|(_, all)| all.iter().any(has)).map(|(language, _)| *language)
}

/// The program that the `#!` line `line` runs, by its name without its version.
fn program_of(line: &str) -> Option<&str> {
    let mut words = line.strip_prefix("#!")?.split_whitespace();
    let mut program = base_name(words.next()?);
    if program == "env" {
        program = base_name(words.find(|word| !word.starts_with('-') && !word.contains('='))?);
    }
    Some(program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'))
}

fn base_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn a_text_and_a_log_have_no_language() {
            for name in ["a.txt", "server.log", "NOTES.TXT", "README", "a.unknown"] {
                assert_eq!(language_of(name, "hello"), None, "{name}");
            }
            assert_eq!(language_of("run.log", "#!/bin/sh"), None);
        }

        #[test]
        fn a_name_that_is_only_an_extension_has_none() {
            assert_eq!(language_of(".rs", ""), None);
            assert_eq!(language_of("rs", ""), None);
        }

        #[test]
        fn an_unknown_program_has_none() {
            for line in ["#!/usr/bin/awk -f", "#!", "#!/usr/bin/env", "#!/usr/bin/env -S", "# !/bin/sh", "#!/"] {
                assert_eq!(language_of("run", line), None, "{line}");
            }
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn tells_by_the_whole_name() {
            assert_eq!(language_of("Dockerfile", ""), Some("Dockerfile"));
            assert_eq!(language_of("dockerfile", ""), Some("Dockerfile"));
            assert_eq!(language_of("CMakeLists.txt", ""), Some("CMake"));
            assert_eq!(language_of(".zshrc", ""), Some("Shell"));
        }

        #[test]
        fn tells_by_the_extension_in_any_case() {
            assert_eq!(language_of("main.rs", ""), Some("Rust"));
            assert_eq!(language_of("MAIN.RS", ""), Some("Rust"));
            assert_eq!(language_of("a.test.tsx", ""), Some("TSX"));
            assert_eq!(language_of("run.py", "#!/bin/sh"), Some("Python"), "the name goes first");
        }

        #[test]
        fn tells_by_the_first_line() {
            for (line, language) in [
                ("#!/usr/bin/env python3", "Python"),
                ("#!/usr/local/bin/python3.12 -u", "Python"),
                ("#!/bin/bash -e", "Shell"),
                ("#! /bin/sh", "Shell"),
                ("#!/usr/bin/env -S LANG=C node --inspect", "JavaScript"),
                ("#!/usr/bin/env Rscript", "R"),
            ] {
                assert_eq!(language_of("run", line), Some(language), "{line}");
            }
        }

        #[test]
        fn every_answer_is_in_the_list() {
            let answers = NAMES.iter().map(|(_, language)| language);
            let answers = answers.chain(EXTENSIONS.iter().chain(PROGRAMS).map(|(language, _)| language));
            for language in answers {
                assert!(LANGUAGES.contains(language), "{language}");
            }
        }

        #[test]
        fn the_list_is_the_golden() {
            let golden = include_str!("../../../fixtures/viewer/languages.json");
            let names: Vec<String> = LANGUAGES.iter().map(|name| format!("  \"{name}\"")).collect();

            assert_eq!(golden, format!("[\n{}\n]\n", names.join(",\n")));
        }
    }
}
