use std::process::ExitCode;

fn main() -> ExitCode {
    match cargo_build_doctor::run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}
