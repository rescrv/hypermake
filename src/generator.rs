use crate::{Expander, Hypermakefile, Result, Rule};
use std::fs;
use std::path::Path;

pub struct Generator;

impl Generator {
    /// Generate a Makefile from a Hypermakefile
    pub fn generate_makefile(hypermakefile: &Hypermakefile) -> Result<String> {
        let mut makefile = String::new();

        // Add comprehensive header
        makefile.push_str(
            "# =============================================================================\n",
        );
        makefile.push_str("# GENERATED MAKEFILE FROM HYPERMAKEFILE\n");
        makefile.push_str(
            "# =============================================================================\n",
        );
        makefile.push_str("# Do not edit directly - regenerate from Hypermakefile\n");
        makefile.push_str("#\n");

        // Add generation info
        let hyper_params = hypermakefile.hyper_parameters();
        let combinations = Expander::generate_combinations(hypermakefile);
        if !hyper_params.is_empty() {
            makefile.push_str("# Hyper-parameters:\n");
            for (name, values) in &hyper_params {
                makefile.push_str(&format!(
                    "#   {}: {} values ({})\n",
                    name,
                    values.len(),
                    values.join(", ")
                ));
            }
            makefile.push_str(&format!("# Total combinations: {}\n", combinations.len()));
            makefile.push_str("#\n");
        }

        makefile.push_str("# Usage:\n");
        makefile.push_str("#   make                 # Build all targets\n");
        makefile.push_str("#   make clean          # Clean generated files\n");
        makefile.push_str("#   make -j$(nproc)     # Build in parallel\n");
        makefile.push_str(
            "# =============================================================================\n\n",
        );

        // Add regular variables
        let regular_vars = hypermakefile.regular_variables();
        for (name, value) in &regular_vars {
            makefile.push_str(&format!("{} := {}\n", name, value));
        }

        if !regular_vars.is_empty() {
            makefile.push('\n');
        }

        // Add directives
        for directive in &hypermakefile.directives {
            if directive.targets.is_empty() {
                makefile.push_str(&format!("{}:\n", directive.name));
            } else {
                makefile.push_str(&format!(
                    "{}: {}\n",
                    directive.name,
                    directive.targets.join(" ")
                ));
            }
        }

        if !hypermakefile.directives.is_empty() {
            makefile.push('\n');
        }

        // Generate the main target that builds all hyper-targets
        let final_targets = Expander::expand_targets(hypermakefile)?;
        if !final_targets.is_empty() {
            makefile.push_str("all: ");
            makefile.push_str(&final_targets.join(" "));
            makefile.push_str("\n\n");
        }

        // Categorize rules into those that need expansion vs template rules
        let (expanded_rules, template_rules) =
            Expander::categorize_and_expand_rules(hypermakefile)?;

        // Add template rules first (these don't use hyper variables)
        for rule in &template_rules {
            Self::write_rule(&mut makefile, rule);
        }

        // Add expanded rules (these use hyper variables and are expanded for each combination)
        for rule in &expanded_rules {
            Self::write_rule(&mut makefile, rule);
        }

        Ok(makefile)
    }

    /// Write a single rule to the makefile string with validation
    fn write_rule(makefile: &mut String, rule: &Rule) {
        // Validate rule has a non-empty target
        if rule.target.trim().is_empty() {
            eprintln!("Warning: Skipping rule with empty target");
            return;
        }

        // Validate commands are not truncated (common bug indicator)
        for command in &rule.commands {
            if command.trim().ends_with('>') && !command.contains(" > ") {
                eprintln!("Warning: Command appears truncated: '{}'", command);
            }
            if command.trim().ends_with('<') && !command.contains(" < ") {
                eprintln!("Warning: Command appears truncated: '{}'", command);
            }
        }

        // Target and dependencies
        if rule.dependencies.is_empty() {
            makefile.push_str(&format!("{}:\n", rule.target));
        } else {
            makefile.push_str(&format!(
                "{}: {}\n",
                rule.target,
                rule.dependencies.join(" ")
            ));
        }

        // Commands
        for command in &rule.commands {
            makefile.push_str(&format!("\t{}\n", command));
        }

        makefile.push('\n');
    }

    /// Generate and write Makefile to a file with validation
    pub fn generate_to_file<P: AsRef<Path>>(
        hypermakefile: &Hypermakefile,
        output_path: P,
    ) -> Result<()> {
        // Validate input
        if hypermakefile.rules.is_empty() && hypermakefile.targets.is_empty() {
            return Err(crate::HypermakeError::Validation(
                "Hypermakefile contains no rules or targets".to_string(),
            ));
        }

        let makefile_content = Self::generate_makefile(hypermakefile)?;

        // Validate output isn't empty
        if makefile_content.trim().is_empty() {
            return Err(crate::HypermakeError::Generation(
                "Generated Makefile is empty".to_string(),
            ));
        }

        fs::write(output_path, makefile_content)?;
        Ok(())
    }

    /// Generate summary information about the expansion
    pub fn generate_summary(hypermakefile: &Hypermakefile) -> Result<String> {
        let mut summary = String::new();

        let hyper_params = hypermakefile.hyper_parameters();
        let combinations = Expander::generate_combinations(hypermakefile);
        let final_targets = Expander::expand_targets(hypermakefile)?;
        let expanded_rules = Expander::expand_all_rules(hypermakefile)?;

        summary.push_str("# Hypermake Generation Summary\n\n");

        if hyper_params.is_empty() {
            summary.push_str("No hyper-parameters defined.\n");
        } else {
            summary.push_str("## Hyper-parameters:\n");
            for (name, values) in &hyper_params {
                summary.push_str(&format!(
                    "- {}: {} values ({})\n",
                    name,
                    values.len(),
                    values.join(", ")
                ));
            }
            summary.push_str(&format!(
                "\n## Parameter combinations: {}\n",
                combinations.len()
            ));

            if combinations.len() <= 10 {
                for (i, combo) in combinations.iter().enumerate() {
                    let mut parts = Vec::new();
                    let mut sorted_keys: Vec<_> = combo.keys().collect();
                    sorted_keys.sort();
                    for name in sorted_keys {
                        let value = &combo[name];
                        parts.push(format!("{}={}", name, value));
                    }
                    summary.push_str(&format!("{}. {}\n", i + 1, parts.join(", ")));
                }
            } else {
                summary.push_str("(Too many combinations to list)\n");
            }
        }

        summary.push_str(&format!(
            "\n## Generated targets: {}\n",
            final_targets.len()
        ));
        if final_targets.len() <= 20 {
            for target in &final_targets {
                summary.push_str(&format!("- {}\n", target));
            }
        } else {
            for target in final_targets.iter().take(10) {
                summary.push_str(&format!("- {}\n", target));
            }
            summary.push_str(&format!("... and {} more\n", final_targets.len() - 10));
        }

        summary.push_str(&format!(
            "\n## Total rules generated: {}\n",
            expanded_rules.len()
        ));

        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Directive, TargetType, Variable};

    #[test]
    fn generate_simple_makefile() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_directive(Directive::new(
            ".PHONY".to_string(),
            vec!["all".to_string(), "clean".to_string()],
        ));

        let rule = Rule::new(
            "hello.o".to_string(),
            vec!["hello.c".to_string()],
            vec!["$(CC) -c hello.c -o hello.o".to_string()],
        );
        hf.add_rule(rule);
        hf.add_target(TargetType::Regular("hello.o".to_string()));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains("CC := gcc"));
        assert!(makefile.contains(".PHONY: all clean"));
        assert!(makefile.contains("all: hello.o"));
        assert!(makefile.contains("hello.o: hello.c"));
        assert!(makefile.contains("\t$(CC) -c hello.c -o hello.o"));
    }

    #[test]
    fn generate_hyper_makefile() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec!["int".to_string(), "float".to_string()]),
        );

        let rule = Rule::new(
            "test-$(TYPE).o".to_string(),
            vec!["test-$(TYPE).c".to_string()],
            vec!["gcc -c test-$(TYPE).c -o test-$(TYPE).o".to_string()],
        );
        hf.add_rule(rule);
        hf.add_target(TargetType::Hyper("test-$(TYPE).o".to_string()));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains("all: test-int.o test-float.o"));
        assert!(makefile.contains("test-int.o: test-int.c"));
        assert!(makefile.contains("test-float.o: test-float.c"));
        assert!(makefile.contains("\tgcc -c test-int.c -o test-int.o"));
        assert!(makefile.contains("\tgcc -c test-float.c -o test-float.o"));
    }

    #[test]
    fn generate_summary() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec!["a".to_string(), "b".to_string()]),
        );
        hf.add_variable(
            "SIZE".to_string(),
            Variable::Hyper(vec!["1".to_string(), "2".to_string()]),
        );
        hf.add_target(TargetType::Hyper("output-$(TYPE)-$(SIZE).txt".to_string()));

        let summary = Generator::generate_summary(&hf).unwrap();

        assert!(summary.contains("TYPE: 2 values"));
        assert!(summary.contains("SIZE: 2 values"));
        assert!(summary.contains("Parameter combinations: 4"));
        assert!(summary.contains("Generated targets: 4"));
        assert!(summary.contains("SIZE=1, TYPE=a"));
    }

    #[test]
    fn no_hyper_params() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_target(TargetType::Regular("main.o".to_string()));

        let summary = Generator::generate_summary(&hf).unwrap();
        assert!(summary.contains("No hyper-parameters defined"));
    }

    #[test]
    fn generate_makefile_empty() {
        let hf = Hypermakefile::new();
        let makefile = Generator::generate_makefile(&hf).unwrap();

        // Should still generate header even for empty file
        assert!(makefile.contains("GENERATED MAKEFILE FROM HYPERMAKEFILE"));
        assert!(makefile.contains("Do not edit directly"));
    }

    #[test]
    fn generate_makefile_only_variables() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_variable(
            "CFLAGS".to_string(),
            Variable::Regular("-O2 -Wall".to_string()),
        );
        hf.add_variable(
            "UNUSED_HYPER".to_string(),
            Variable::Hyper(vec!["a".to_string(), "b".to_string()]),
        );

        let makefile = Generator::generate_makefile(&hf).unwrap();

        // Should contain variables
        assert!(makefile.contains("CC := gcc"));
        assert!(makefile.contains("CFLAGS := -O2 -Wall"));

        // Should contain hyper-parameter info in header
        assert!(makefile.contains("UNUSED_HYPER: 2 values"));
        assert!(makefile.contains("Total combinations: 2"));
    }

    #[test]
    fn generate_makefile_only_rules() {
        let mut hf = Hypermakefile::new();
        let rule = Rule::new(
            "clean".to_string(),
            vec![],
            vec!["rm -f *.o *.so".to_string(), "echo 'Cleaned'".to_string()],
        );
        hf.add_rule(rule);

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains("clean:"));
        assert!(makefile.contains("\trm -f *.o *.so"));
        assert!(makefile.contains("\techo \"Cleaned\""));
    }

    #[test]
    fn generate_makefile_with_directives() {
        let mut hf = Hypermakefile::new();
        hf.add_directive(Directive::new(".DELETE_ON_ERROR".to_string(), vec![]));
        hf.add_directive(Directive::new(
            ".PHONY".to_string(),
            vec!["clean".to_string(), "all".to_string()],
        ));
        hf.add_directive(Directive::new(
            ".PRECIOUS".to_string(),
            vec!["%.o".to_string()],
        ));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains(".DELETE_ON_ERROR:"));
        assert!(makefile.contains(".PHONY: clean all"));
        assert!(makefile.contains(".PRECIOUS: %.o"));
    }

    #[test]
    fn generate_makefile_complex_expansion() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_variable(
            "ARCH".to_string(),
            Variable::Hyper(vec!["x86".to_string(), "arm".to_string()]),
        );
        hf.add_variable(
            "OPT".to_string(),
            Variable::Hyper(vec!["debug".to_string(), "release".to_string()]),
        );

        // Rule that uses only one hyper parameter
        let rule1 = Rule::new(
            "lib-$(ARCH).so".to_string(),
            vec!["src-$(ARCH).o".to_string()],
            vec!["$(CC) -shared $< -o $@".to_string()],
        );
        hf.add_rule(rule1);

        // Rule that uses both hyper parameters
        let rule2 = Rule::new(
            "test-$(ARCH)-$(OPT)".to_string(),
            vec!["test.c".to_string()],
            vec!["$(CC) -DARCH=$(ARCH) -DOPT=$(OPT) $< -o $@".to_string()],
        );
        hf.add_rule(rule2);

        // Rule that uses no hyper parameters
        let rule3 = Rule::new(
            "clean".to_string(),
            vec![],
            vec!["rm -f *.o *.so test-*".to_string()],
        );
        hf.add_rule(rule3);

        hf.add_target(TargetType::Hyper("lib-$(ARCH).so".to_string()));
        hf.add_target(TargetType::Hyper("test-$(ARCH)-$(OPT)".to_string()));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        // Check header info
        assert!(makefile.contains("Total combinations: 4"));
        assert!(makefile.contains("ARCH: 2 values"));
        assert!(makefile.contains("OPT: 2 values"));

        // Check main target includes all expanded targets
        assert!(makefile.contains("all: lib-x86.so lib-arm.so test-x86-debug test-x86-release test-arm-debug test-arm-release"));

        // Check rule expansions
        assert!(makefile.contains("lib-x86.so: src-x86.o"));
        assert!(makefile.contains("lib-arm.so: src-arm.o"));
        assert!(makefile.contains("test-x86-debug: test.c"));
        assert!(makefile.contains("test-arm-release: test.c"));

        // Check template rule (no hyper vars)
        assert!(makefile.contains("clean:"));
        assert!(makefile.contains("\trm -f *.o *.so test-*"));

        // Regular variables should be preserved
        assert!(makefile.contains("$(CC) -shared $< -o $@"));
    }

    #[test]
    fn generate_to_file_validation_empty() {
        let hf = Hypermakefile::new();
        let result = Generator::generate_to_file(&hf, "test_output.mk");

        // Should fail because empty hypermakefile has no rules or targets
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("contains no rules or targets"));
        }
    }

    #[test]
    fn generate_to_file_success() {
        let test_filename =
            crate::TestFileHelper::generate_temp_name_with_timestamp("test_output.mk");

        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_rule(Rule::new(
            "test.o".to_string(),
            vec!["test.c".to_string()],
            vec!["$(CC) -c test.c -o test.o".to_string()],
        ));
        hf.add_target(TargetType::Regular("test.o".to_string()));

        let result = Generator::generate_to_file(&hf, &test_filename);
        assert!(result.is_ok());

        // Verify file was created and has content
        let content = std::fs::read_to_string(&test_filename).unwrap();
        assert!(content.contains("CC := gcc"));
        assert!(content.contains("test.o: test.c"));

        // Cleanup
        let _ = std::fs::remove_file(&test_filename);
    }

    #[test]
    fn generate_summary_large_combinations() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "A".to_string(),
            Variable::Hyper((0..5).map(|i| i.to_string()).collect()),
        );
        hf.add_variable(
            "B".to_string(),
            Variable::Hyper((0..5).map(|i| i.to_string()).collect()),
        );
        // 5 * 5 = 25 combinations (> 10 limit for detailed listing)

        let summary = Generator::generate_summary(&hf).unwrap();
        assert!(summary.contains("Parameter combinations: 25"));
        assert!(summary.contains("(Too many combinations to list)"));
    }

    #[test]
    fn generate_summary_large_targets() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "NUM".to_string(),
            Variable::Hyper((0..25).map(|i| i.to_string()).collect()),
        );
        hf.add_target(TargetType::Hyper("file-$(NUM).txt".to_string()));
        // 25 targets (> 20 limit for full listing)

        let summary = Generator::generate_summary(&hf).unwrap();
        assert!(summary.contains("Generated targets: 25"));
        assert!(summary.contains("... and 15 more"));
    }

    #[test]
    fn write_rule_validation_warnings() {
        let mut makefile = String::new();

        // Test rule with empty target
        let empty_rule = Rule::new(
            "".to_string(),
            vec!["dep".to_string()],
            vec!["command".to_string()],
        );
        Generator::write_rule(&mut makefile, &empty_rule);
        // Should skip the rule (makefile should be empty)
        assert!(makefile.is_empty());

        // Test rule with potentially truncated commands
        let suspicious_rule = Rule::new(
            "target".to_string(),
            vec![],
            vec!["command >".to_string(), "other <".to_string()],
        );
        Generator::write_rule(&mut makefile, &suspicious_rule);
        // Should still write the rule despite warnings
        assert!(makefile.contains("target:"));
        assert!(makefile.contains("\tcommand >"));
        assert!(makefile.contains("\tother <"));
    }

    #[test]
    fn generate_makefile_rule_no_dependencies() {
        let mut hf = Hypermakefile::new();
        let rule = Rule::new(
            "phony-target".to_string(),
            vec![], // No dependencies
            vec!["echo 'This is a phony target'".to_string()],
        );
        hf.add_rule(rule);
        hf.add_target(TargetType::Regular("phony-target".to_string()));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains("all: phony-target"));
        assert!(makefile.contains("phony-target:"));
        assert!(makefile.contains("\techo \"This is a phony target\""));
    }

    #[test]
    fn generate_makefile_rule_no_commands() {
        let mut hf = Hypermakefile::new();
        let rule = Rule::new(
            "dependency-only".to_string(),
            vec!["file1.txt".to_string(), "file2.txt".to_string()],
            vec![], // No commands
        );
        hf.add_rule(rule);
        hf.add_target(TargetType::Regular("dependency-only".to_string()));

        let makefile = Generator::generate_makefile(&hf).unwrap();

        assert!(makefile.contains("dependency-only: file1.txt file2.txt"));
        // Should not contain any tab-indented commands
        let lines: Vec<&str> = makefile.lines().collect();
        let rule_line_idx = lines
            .iter()
            .position(|&line| line.contains("dependency-only:"))
            .unwrap();
        // Next line after rule should not start with tab (no commands)
        if rule_line_idx + 1 < lines.len() {
            assert!(!lines[rule_line_idx + 1].starts_with('\t'));
        }
    }
}
