use hypermake::{Generator, HypermakeError, Parser, Result};
use std::env;
use std::fs;
use std::process;

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
        process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    // All arguments are passed to make after ensuring Makefile is fresh
    ensure_makefile_fresh("Hypermakefile", "Makefile")?;

    // Exec make with the provided arguments (replaces current process)
    use std::os::unix::process::CommandExt;
    let mut make_cmd = process::Command::new("make");
    make_cmd.args(&args[1..]);

    let err = make_cmd.exec();
    // If we reach here, exec failed
    Err(HypermakeError::Execution(format!(
        "Failed to exec make: {}",
        err
    )))
}

fn ensure_makefile_fresh(hypermakefile_path: &str, makefile_path: &str) -> Result<()> {
    // Check if Makefile exists and is newer than Hypermakefile
    let hypermakefile_meta = fs::metadata(hypermakefile_path).map_err(|e| {
        HypermakeError::Execution(format!("Cannot read {}: {}", hypermakefile_path, e))
    })?;

    let makefile_meta = fs::metadata(makefile_path);

    let needs_update = match makefile_meta {
        Ok(meta) => {
            // Both files exist, compare modification times
            hypermakefile_meta
                .modified()
                .unwrap_or(std::time::UNIX_EPOCH)
                > meta.modified().unwrap_or(std::time::UNIX_EPOCH)
        }
        Err(_) => {
            // Makefile doesn't exist, needs to be generated
            true
        }
    };

    if needs_update {
        let hypermakefile = Parser::parse_file(hypermakefile_path)?;
        Generator::generate_to_file(&hypermakefile, makefile_path)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn freshness_check_missing_makefile() {
        // Create a temporary hypermakefile
        let test_hypermake = format!("test_hypermake_{}", std::process::id());
        let test_makefile = format!("test_makefile_{}", std::process::id());

        fs::write(
            &test_hypermake,
            "TEST := value\n\nall: test.txt\n\techo $(TEST) > test.txt\n",
        )
        .unwrap();

        // Makefile doesn't exist, should be generated
        let result = ensure_makefile_fresh(&test_hypermake, &test_makefile);

        // Clean up
        let _ = fs::remove_file(&test_hypermake);
        let _ = fs::remove_file(&test_makefile);

        if let Err(e) = &result {
            println!("TODO(claude): cleanup this output");
            println!("Error: {}", e);
        }
        assert!(result.is_ok());
    }

    #[test]
    fn freshness_check_newer_hypermakefile() {
        let test_hypermake = format!("test_hypermake_{}", std::process::id());
        let test_makefile = format!("test_makefile_{}", std::process::id());

        // Create makefile first (older)
        fs::write(&test_makefile, "# old makefile").unwrap();

        // Wait a moment to ensure different timestamps
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Create hypermakefile (newer)
        fs::write(
            &test_hypermake,
            "TEST := value\n\nall: test.txt\n\techo $(TEST) > test.txt\n",
        )
        .unwrap();

        let result = ensure_makefile_fresh(&test_hypermake, &test_makefile);

        // Clean up
        let _ = fs::remove_file(&test_hypermake);
        let _ = fs::remove_file(&test_makefile);

        assert!(result.is_ok());
    }
}
