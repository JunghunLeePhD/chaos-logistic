use chaos_logistic::cli::{parse_args, run_all_batches, usage, Command};
use chaos_logistic::render::Palette;
use std::env;
use std::process;
use std::sync::Arc;

fn main() {
    let cmd = match parse_args(env::args().skip(1)) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("Error: {err}\n\n{}", usage());
            process::exit(2);
        }
    };

    match cmd {
        Command::Help => println!("{}", usage()),
        Command::Version => println!("chaos-logistic v{}", chaos_logistic::VERSION),
        Command::Batch(config) => {
            println!("Running batch export into '{}'...", config.output_dir.display());
            let progress = Arc::new(|done: usize, total: usize| {
                let pct = (done * 100) / total.max(1);
                eprint!("\rOverall progress: {pct}%");
            });
            match run_all_batches(&config, &Palette::default(), Some(progress)) {
                Ok(commands) => {
                    eprintln!("\rOverall progress: 100%");
                    println!("\nAll tasks completed.\nTo create the videos, run:");
                    for c in commands {
                        println!("{c}");
                    }
                }
                Err(err) => {
                    eprintln!("\nBatch export failed: {err}");
                    process::exit(1);
                }
            }
        }
        Command::Gui => {
            #[cfg(feature = "gui")]
            {
                if let Err(err) = chaos_logistic::gui::launch() {
                    eprintln!("GUI failed to launch: {err}");
                    process::exit(1);
                }
            }
            #[cfg(not(feature = "gui"))]
            {
                eprintln!("This binary was built without the `gui` feature. Run with `--batch` or rebuild with `--features gui`.");
                process::exit(1);
            }
        }
    }
}
