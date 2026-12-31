//! fettle-helper: started elevated by fettle only when a feature needs admin rights.
//!
//!   fettle-helper --serve --client-sid <SID>   pipe server, exits after 60 s idle
//!   fettle-helper --probe-dell                 read only report of the Dell BIOS charge settings
//!   fettle-helper --probe-smart                read only SMART dump of every disk
//!   fettle-helper --install --client-sid <SID>   copy to Program Files and register the start task
//!   fettle-helper --uninstall --client-sid <SID> remove both again

mod dell;
mod disk;
mod install;
mod security;
mod server;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();

    match args.first().map(String::as_str) {
        Some("--probe-dell") => dell::probe(),
        Some("--probe-smart") => disk::probe(),
        Some(flag @ ("--install" | "--uninstall")) => {
            let code = match arg_after("--client-sid").filter(|s| server::is_valid_sid(s)) {
                Some(sid) if flag == "--install" => install::install(&sid),
                Some(sid) => install::uninstall(&sid),
                None => fettle_proto::exit::USAGE,
            };
            std::process::exit(code);
        }
        Some("--serve") => {
            let Some(sid) = arg_after("--client-sid") else {
                eprintln!("--serve needs --client-sid");
                std::process::exit(2);
            };
            if let Err(e) = server::serve(&sid) {
                eprintln!("fettle-helper: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!(
                "fettle-helper {} (protocol {}): use --serve --client-sid <SID>, --probe-dell or --probe-smart",
                env!("CARGO_PKG_VERSION"),
                fettle_proto::PROTOCOL_VERSION
            );
            std::process::exit(2);
        }
    }
}
