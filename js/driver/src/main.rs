use std::process::ExitCode;

fn main() -> ExitCode {
    thinpane_testing::drive_command(env!("TARGET"))
}
