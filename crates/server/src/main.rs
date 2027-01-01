use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("openapi") => {
            let json = open_cloze_server::openapi()
                .to_pretty_json()
                .expect("the OpenAPI document serialises");
            println!("{json}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: open-cloze-server openapi");
            ExitCode::from(2)
        }
    }
}
