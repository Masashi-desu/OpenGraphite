use og_core::{Args, Failure};
use og_preview::{Cancel, Catalog, Engine};
use std::{
    io::{self, Write},
    process::ExitCode,
};
mod capture;
mod options;

fn execute(argv: &[String]) -> Result<serde_json::Value, Failure> {
    let args = Args::parse(argv)?;
    options::check(&args)?;
    if args.command.starts_with("screenshot ") {
        return capture::capture(&args);
    }
    if args.command.starts_with("engine ") {
        let catalog = Catalog::new(&og_storage::app_support());
        if args.command == "engine list" {
            return Ok(catalog.list());
        }
        let engine = Engine::parse(args.need("engine")?)?;
        return match args.command.as_str() {
            "engine install" => catalog.install(engine, &Cancel::default(), |_, _, _| {}),
            "engine remove" => catalog.remove(engine),
            _ => Err(Failure::usage("Unknown engine command")),
        };
    }
    Ok(og_core::run(&args)?.data)
}

fn main() -> ExitCode {
    let argv = std::env::args().skip(1).collect::<Vec<_>>();
    if matches!(argv.first().map(String::as_str), Some("--version" | "-V")) {
        println!("ogkiln {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if matches!(
        argv.first().map(String::as_str),
        None | Some("help" | "-h" | "--help")
    ) || (argv
        .last()
        .is_some_and(|v| matches!(v.as_str(), "-h" | "--help"))
        && !argv
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|prev| prev.starts_with("--")))
    {
        print!("{}", include_str!("help.txt"));
        return ExitCode::SUCCESS;
    }
    let (code, data) = match execute(&argv) {
        Ok(v) => (0, v),
        Err(e) => match e.result {
            Some(v) => (e.code as u8, v),
            None => {
                eprintln!("{}", e.message);
                return ExitCode::from(e.code as u8);
            }
        },
    };
    let mut stream = io::BufWriter::new(io::stdout().lock());
    if serde_json::to_writer(&mut stream, &data).is_err()
        || writeln!(stream).is_err()
        || stream.flush().is_err()
    {
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}
