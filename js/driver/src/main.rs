use std::process::ExitCode;

fn main() -> ExitCode {
    test_compositor::drive_command(env!("TARGET"))
}
