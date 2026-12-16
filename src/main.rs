//! Command line front end for the ANSI sequence stripper.
//!
//! Input is streamed through a `BufReader`, stripped line by line, and written
//! straight to stdout. Statistics go to stderr so redirected output stays
//! clean.

mod report;
mod scan;

use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;

use scan::Scanner;

const USAGE: &str = "\
usage: ansistrip [OPTIONS] <FILE|->

Strip ANSI escape sequences from a log and count them.

options:
  -q, --quiet   suppress the summary on stderr
  -c, --count   print only the number of sequences removed
  -h, --help    show this message
";

/// Parsed command line.
#[derive(Debug, Default)]
struct Options {
    path: Option<String>,
    quiet: bool,
    count_only: bool,
}

/// Result of parsing the argument vector.
enum Parsed {
    Run(Options),
    Help,
}

fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut opts = Options::default();
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "-q" | "--quiet" => opts.quiet = true,
            "-c" | "--count" => opts.count_only = true,
            "-" => opts.path = Some(String::from("-")),
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other => {
                if opts.path.is_some() {
                    return Err(String::from("only one input path is accepted"));
                }
                opts.path = Some(other.to_string());
            }
        }
    }
    if opts.path.is_none() {
        return Err(String::from("missing input path"));
    }
    Ok(Parsed::Run(opts))
}

fn run(opts: &Options, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<()> {
    let path = opts.path.as_deref().unwrap_or("-");
    let (reader, label): (Box<dyn BufRead>, String) = if path == "-" {
        (Box::new(BufReader::new(io::stdin())), String::from("<stdin>"))
    } else {
        let file = File::open(path)?;
        (Box::new(BufReader::new(file)), path.to_string())
    };

    let mut reader = reader;
    let mut scanner = Scanner::new();
    let mut line = Vec::new();
    let mut cleaned = Vec::new();
    let mut input_bytes: u64 = 0;

    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if read == 0 {
            break;
        }
        input_bytes += read as u64;
        cleaned.clear();
        scanner.push(&line, &mut cleaned);
        if !opts.count_only {
            out.write_all(&cleaned)?;
        }
    }

    let counts = scanner.finish();
    if opts.count_only {
        writeln!(out, "{}", counts.sequences)?;
    } else if !opts.quiet {
        write!(err, "{}", report::render(counts, input_bytes, &label))?;
    }
    out.flush()
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Parsed::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Parsed::Run(opts)) => {
            let stdout = io::stdout();
            let stderr = io::stderr();
            let mut out = stdout.lock();
            let mut err = stderr.lock();
            match run(&opts, &mut out, &mut err) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    let _ = writeln!(err, "ansistrip: {error}");
                    ExitCode::from(1)
                }
            }
        }
        Err(message) => {
            eprintln!("ansistrip: {message}");
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn defaults_to_streaming_mode() {
        match parse_args(&argv(&["log.txt"])) {
            Ok(Parsed::Run(opts)) => {
                assert_eq!(opts.path.as_deref(), Some("log.txt"));
                assert!(!opts.quiet);
                assert!(!opts.count_only);
            }
            _ => panic!("expected run options"),
        }
    }

    #[test]
    fn count_flag_is_recorded() {
        match parse_args(&argv(&["--count", "-"])) {
            Ok(Parsed::Run(opts)) => assert!(opts.count_only),
            _ => panic!("expected run options"),
        }
    }

    #[test]
    fn rejects_unknown_flags() {
        assert!(parse_args(&argv(&["--nope", "log.txt"])).is_err());
    }

    #[test]
    fn help_short_circuits_parsing() {
        assert!(matches!(parse_args(&argv(&["--help"])), Ok(Parsed::Help)));
    }
}
