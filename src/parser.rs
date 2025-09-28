use crate::{Directive, HypermakeError, Hypermakefile, Result, Rule, TargetType, Variable};
use std::fs;
use std::path::Path;

pub struct Parser;

impl Parser {
    pub fn parse_file<P: AsRef<Path>>(path: P) -> Result<Hypermakefile> {
        let content = fs::read_to_string(path)?;
        Self::parse_content(&content)
    }

    pub fn parse_content(content: &str) -> Result<Hypermakefile> {
        let mut hypermakefile = Hypermakefile::new();
        let lines: Vec<&str> = content.lines().collect();
        let mut i = 0;

        while i < lines.len() {
            let line = lines[i].trim();

            if line.is_empty() || line.starts_with('#') {
                i += 1;
                continue;
            }

            if line.starts_with('.') {
                let directive = Self::parse_directive(line)?;
                hypermakefile.add_directive(directive);
                i += 1;
            } else if line.contains(':') && !line.contains(" := ") {
                let (rule, consumed) = Self::parse_rule(&lines[i..])?;

                if rule.target == "all" {
                    for dep in rule.dependencies {
                        let target_type = TargetType::from_string(dep);
                        hypermakefile.add_target(target_type);
                    }
                } else {
                    hypermakefile.add_rule(rule);
                }

                i += consumed;
            } else if line.contains(" := ") {
                let (name, variable) = Self::parse_variable(line)?;
                hypermakefile.add_variable(name, variable);
                i += 1;
            } else {
                i += 1;
            }
        }

        Ok(hypermakefile)
    }

    fn parse_variable(line: &str) -> Result<(String, Variable)> {
        let parts: Vec<&str> = line.splitn(2, " := ").collect();
        if parts.len() != 2 {
            return Err(HypermakeError::Parse(format!(
                "Invalid variable assignment: {}",
                line
            )));
        }

        let name = parts[0].trim().to_string();
        let value_part = parts[1].trim();

        if value_part.starts_with('(') && value_part.ends_with(')') {
            let inner = &value_part[1..value_part.len() - 1];
            let values: Vec<String> = inner.split_whitespace().map(|s| s.to_string()).collect();

            if values.is_empty() {
                return Err(HypermakeError::Parse(format!(
                    "Empty hyper-parameter: {}",
                    line
                )));
            }

            Ok((name, Variable::Hyper(values)))
        } else {
            Ok((name, Variable::Regular(value_part.to_string())))
        }
    }

    fn parse_directive(line: &str) -> Result<Directive> {
        if line.contains(':') {
            let parts: Vec<&str> = line.splitn(2, ':').collect();
            let name = parts[0].trim().to_string();
            let targets = if parts.len() > 1 && !parts[1].trim().is_empty() {
                parts[1].split_whitespace().map(|s| s.to_string()).collect()
            } else {
                Vec::new()
            };
            Ok(Directive::new(name, targets))
        } else {
            Ok(Directive::new(line.to_string(), Vec::new()))
        }
    }

    fn parse_rule(lines: &[&str]) -> Result<(Rule, usize)> {
        if lines.is_empty() {
            return Err(HypermakeError::Parse("Empty rule".to_string()));
        }

        let header = lines[0];
        let colon_pos = header
            .find(':')
            .ok_or_else(|| HypermakeError::Parse(format!("Rule missing colon: {}", header)))?;

        let target = header[..colon_pos].trim().to_string();
        let deps_part = header[colon_pos + 1..].trim();
        let dependencies: Vec<String> = if deps_part.is_empty() {
            Vec::new()
        } else {
            deps_part
                .split_whitespace()
                .map(|s| s.to_string())
                .collect()
        };

        let mut commands = Vec::new();
        let mut consumed = 1;

        for &line in &lines[1..] {
            if line.starts_with('\t') || line.starts_with("    ") {
                let command = if let Some(stripped) = line.strip_prefix('\t') {
                    stripped.to_string()
                } else {
                    line[4..].to_string()
                };
                commands.push(command);
                consumed += 1;
            } else if line.trim().is_empty() {
                consumed += 1;
                continue;
            } else {
                break;
            }
        }

        Ok((Rule::new(target, dependencies, commands), consumed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parse_regular_variable() {
        let (name, var) = Parser::parse_variable("FOO := bar").unwrap();
        assert_eq!(name, "FOO");
        assert_eq!(var, Variable::Regular("bar".to_string()));
    }

    #[test]
    fn parse_hyper_variable() {
        let (name, var) = Parser::parse_variable("TYPE := ( bool number string )").unwrap();
        assert_eq!(name, "TYPE");
        assert_eq!(
            var,
            Variable::Hyper(vec![
                "bool".to_string(),
                "number".to_string(),
                "string".to_string()
            ])
        );
    }

    #[test]
    fn parse_numeric_hyper_variable() {
        let (name, var) = Parser::parse_variable("NUM := ( 0 1 2 3 )").unwrap();
        assert_eq!(name, "NUM");
        assert_eq!(
            var,
            Variable::Hyper(vec![
                "0".to_string(),
                "1".to_string(),
                "2".to_string(),
                "3".to_string()
            ])
        );
    }

    #[test]
    fn parse_simple_rule() {
        let lines = vec!["target: dep1 dep2", "\tcommand1", "\tcommand2"];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert_eq!(rule.dependencies, vec!["dep1", "dep2"]);
        assert_eq!(rule.commands, vec!["command1", "command2"]);
        assert_eq!(consumed, 3);
    }

    #[test]
    fn parse_rule_with_spaces() {
        let lines = vec!["target: dep", "    command"];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert_eq!(rule.dependencies, vec!["dep"]);
        assert_eq!(rule.commands, vec!["command"]);
        assert_eq!(consumed, 2);
    }

    #[test]
    fn parse_directive() {
        let directive = Parser::parse_directive(".PHONY: all clean").unwrap();
        assert_eq!(directive.name, ".PHONY");
        assert_eq!(directive.targets, vec!["all", "clean"]);

        let simple_directive = Parser::parse_directive(".DELETE_ON_ERROR:").unwrap();
        assert_eq!(simple_directive.name, ".DELETE_ON_ERROR");
        assert!(simple_directive.targets.is_empty());
    }

    #[test]
    fn parse_complete_hypermakefile() {
        let content = r#"
# Comments are ignored
VAR1 := value1
VAR2 := ( a b c )

.DELETE_ON_ERROR:
.PHONY: all

all: @report-$(VAR2).txt

target1: dep1
	command1

target2: dep2 dep3
	command2
	command3
"#;

        let hf = Parser::parse_content(content).unwrap();

        assert_eq!(hf.variables.len(), 2);
        assert_eq!(hf.rules.len(), 2);
        assert_eq!(hf.directives.len(), 2);
        assert_eq!(hf.targets.len(), 1);

        let var2 = hf.variables.get("VAR2").unwrap();
        assert!(var2.is_hyper());
        assert_eq!(var2.values(), &["a", "b", "c"]);

        let target = &hf.targets[0];
        assert!(target.is_hyper());
        assert_eq!(target.template(), "report-$(VAR2).txt");
    }

    #[test]
    fn parse_invalid_variable_assignment() {
        let result = Parser::parse_variable("FOO bar");
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("Invalid variable assignment"));
        }
    }

    #[test]
    fn parse_empty_hyper_variable() {
        let result = Parser::parse_variable("EMPTY := ( )");
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("Empty hyper-parameter"));
        }
    }

    #[test]
    fn parse_single_value_hyper_variable() {
        let (name, var) = Parser::parse_variable("SINGLE := ( value )").unwrap();
        assert_eq!(name, "SINGLE");
        assert_eq!(var, Variable::Hyper(vec!["value".to_string()]));
    }

    #[test]
    fn parse_variable_with_spaces() {
        let (name, var) = Parser::parse_variable("  SPACED  :=  value with spaces  ").unwrap();
        assert_eq!(name, "SPACED");
        assert_eq!(var, Variable::Regular("value with spaces".to_string()));
    }

    #[test]
    fn parse_hyper_variable_with_complex_values() {
        let (name, var) =
            Parser::parse_variable("COMPLEX := ( file-1.txt data_2.json config-v3.yaml )").unwrap();
        assert_eq!(name, "COMPLEX");
        assert_eq!(
            var,
            Variable::Hyper(vec![
                "file-1.txt".to_string(),
                "data_2.json".to_string(),
                "config-v3.yaml".to_string()
            ])
        );
    }

    #[test]
    fn parse_rule_missing_colon() {
        let lines = vec!["target dep1 dep2"];
        let result = Parser::parse_rule(&lines);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("Rule missing colon"));
        }
    }

    #[test]
    fn parse_empty_rule() {
        let lines = vec![];
        let result = Parser::parse_rule(&lines);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("Empty rule"));
        }
    }

    #[test]
    fn parse_rule_no_dependencies() {
        let lines = vec!["target:", "\tcommand1", "\tcommand2"];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert!(rule.dependencies.is_empty());
        assert_eq!(rule.commands, vec!["command1", "command2"]);
        assert_eq!(consumed, 3);
    }

    #[test]
    fn parse_rule_no_commands() {
        let lines = vec!["target: dep1 dep2"];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert_eq!(rule.dependencies, vec!["dep1", "dep2"]);
        assert!(rule.commands.is_empty());
        assert_eq!(consumed, 1);
    }

    #[test]
    fn parse_rule_with_empty_lines() {
        let lines = vec![
            "target: dep",
            "\tcommand1",
            "",
            "\tcommand2",
            "",
            "next_rule: dep2",
        ];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert_eq!(rule.dependencies, vec!["dep"]);
        assert_eq!(rule.commands, vec!["command1", "command2"]);
        assert_eq!(consumed, 5);
    }

    #[test]
    fn parse_rule_mixed_indentation() {
        let lines = vec![
            "target: dep",
            "\tcommand1",
            "    command2", // 4 spaces instead of tab
            "\tcommand3",
        ];
        let (rule, consumed) = Parser::parse_rule(&lines).unwrap();

        assert_eq!(rule.target, "target");
        assert_eq!(rule.commands, vec!["command1", "command2", "command3"]);
        assert_eq!(consumed, 4);
    }

    #[test]
    fn parse_directive_no_targets() {
        let directive = Parser::parse_directive(".DELETE_ON_ERROR").unwrap();
        assert_eq!(directive.name, ".DELETE_ON_ERROR");
        assert!(directive.targets.is_empty());
    }

    #[test]
    fn parse_directive_with_colon_no_targets() {
        let directive = Parser::parse_directive(".SILENT:").unwrap();
        assert_eq!(directive.name, ".SILENT");
        assert!(directive.targets.is_empty());
    }

    #[test]
    fn parse_directive_multiple_targets() {
        let directive = Parser::parse_directive(".PRECIOUS: file1.o file2.o file3.o").unwrap();
        assert_eq!(directive.name, ".PRECIOUS");
        assert_eq!(directive.targets, vec!["file1.o", "file2.o", "file3.o"]);
    }

    #[test]
    fn parse_content_with_comments() {
        let content = r#"
# This is a comment
        # Indented comment
VAR := value
# Another comment
target: dep
\tcommand
"#;

        let hf = Parser::parse_content(content).unwrap();

        assert_eq!(hf.variables.len(), 1);
        assert_eq!(hf.rules.len(), 1);
        assert_eq!(
            hf.variables.get("VAR"),
            Some(&Variable::Regular("value".to_string()))
        );
    }

    #[test]
    fn parse_content_empty() {
        let hf = Parser::parse_content("").unwrap();

        assert!(hf.variables.is_empty());
        assert!(hf.rules.is_empty());
        assert!(hf.directives.is_empty());
        assert!(hf.targets.is_empty());
    }

    #[test]
    fn parse_content_only_comments() {
        let content = "# Comment 1\n# Comment 2\n";
        let hf = Parser::parse_content(content).unwrap();

        assert!(hf.variables.is_empty());
        assert!(hf.rules.is_empty());
    }

    #[test]
    fn parse_content_all_rule_dependency() {
        let content = "VAR := val\nall: @target-$(VAR).txt regular-target.txt";
        let hf = Parser::parse_content(content).unwrap();

        assert_eq!(hf.targets.len(), 2);
        assert!(hf.targets[0].is_hyper());
        assert_eq!(hf.targets[0].template(), "target-$(VAR).txt");
        assert!(!hf.targets[1].is_hyper());
        assert_eq!(hf.targets[1].template(), "regular-target.txt");
    }

    #[test]
    fn parse_malformed_line_skipped() {
        let content = "VAR := value\n random text without structure\ntarget: dep\n\tcommand";
        let hf = Parser::parse_content(content).unwrap();

        // Should parse the valid parts and skip the malformed line
        assert_eq!(hf.variables.len(), 1);
        assert_eq!(hf.rules.len(), 1);
    }

    #[test]
    fn parse_file_nonexistent() {
        let result = Parser::parse_file("nonexistent_file.hyper");
        assert!(result.is_err());
    }

    #[test]
    fn parse_file_success() {
        let test_filename =
            crate::TestFileHelper::generate_temp_name_with_timestamp("parse_test.hyper");

        let content = r#"VAR := value
HYPER := ( a b c )

target: dep
	command"#;
        fs::write(&test_filename, content).unwrap();

        let hf = Parser::parse_file(&test_filename).unwrap();

        assert_eq!(hf.variables.len(), 2);
        assert_eq!(hf.rules.len(), 1);

        // Cleanup
        let _ = fs::remove_file(&test_filename);
    }
}
