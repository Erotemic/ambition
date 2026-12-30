//! `ambition_content_check`: the content CLI over Ambition's pack, with the
//! schemas Ambition owns beside the engine's. The package guard runs it.

mod inputs;

fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--slice" || a == "--slice-inputs") {
        return match inputs::run(args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("slice: {error}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("ambition_content_check [pack-dir] --slice FILE --slice-inputs OUTPUT.json");
    }
    ambition_content_cli::main_with(ambition_content_schemas::ambition_schemas)
}
