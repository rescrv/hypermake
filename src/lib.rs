use std::collections::HashMap;

mod expander;
mod generator;
mod parser;

pub use expander::Expander;
pub use generator::Generator;
pub use parser::Parser;

/// A variable that can have multiple values for hyper-parameter expansion
#[derive(Debug, Clone, PartialEq)]
pub enum Variable {
    /// A regular variable with a single value
    Regular(String),
    /// A hyper-parameter with multiple possible values
    Hyper(Vec<String>),
}

impl Variable {
    pub fn is_hyper(&self) -> bool {
        matches!(self, Variable::Hyper(_))
    }

    pub fn values(&self) -> &[String] {
        match self {
            Variable::Regular(value) => std::slice::from_ref(value),
            Variable::Hyper(values) => values,
        }
    }
}

/// A make-like rule with target, dependencies, and commands
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub target: String,
    pub dependencies: Vec<String>,
    pub commands: Vec<String>,
}

impl Rule {
    pub fn new(target: String, dependencies: Vec<String>, commands: Vec<String>) -> Self {
        Self {
            target,
            dependencies,
            commands,
        }
    }
}

/// A special target type that indicates hyper-expansion
#[derive(Debug, Clone, PartialEq)]
pub enum TargetType {
    /// Regular target
    Regular(String),
    /// Hyper-target that should be expanded for all parameter combinations
    Hyper(String),
}

impl TargetType {
    pub fn from_string(s: String) -> Self {
        if let Some(stripped) = s.strip_prefix('@') {
            Self::Hyper(stripped.to_string())
        } else {
            Self::Regular(s)
        }
    }

    pub fn template(&self) -> &str {
        match self {
            Self::Regular(template) | Self::Hyper(template) => template,
        }
    }

    pub fn is_hyper(&self) -> bool {
        matches!(self, Self::Hyper(_))
    }
}

/// A special directive like .PHONY or .DELETE_ON_ERROR
#[derive(Debug, Clone, PartialEq)]
pub struct Directive {
    pub name: String,
    pub targets: Vec<String>,
}

impl Directive {
    pub fn new(name: String, targets: Vec<String>) -> Self {
        Self { name, targets }
    }
}

/// The complete parsed content of a Hypermakefile
#[derive(Debug, Clone)]
pub struct Hypermakefile {
    pub variables: HashMap<String, Variable>,
    pub rules: Vec<Rule>,
    pub directives: Vec<Directive>,
    pub targets: Vec<TargetType>,
}

impl Hypermakefile {
    pub fn new() -> Self {
        Self {
            variables: HashMap::new(),
            rules: Vec::new(),
            directives: Vec::new(),
            targets: Vec::new(),
        }
    }

    pub fn add_variable(&mut self, name: String, variable: Variable) {
        self.variables.insert(name, variable);
    }

    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }

    pub fn add_directive(&mut self, directive: Directive) {
        self.directives.push(directive);
    }

    pub fn add_target(&mut self, target: TargetType) {
        self.targets.push(target);
    }

    /// Get all hyper-parameters (variables with multiple values)
    pub fn hyper_parameters(&self) -> HashMap<String, Vec<String>> {
        self.variables
            .iter()
            .filter_map(|(name, var)| {
                if let Variable::Hyper(values) = var {
                    Some((name.clone(), values.clone()))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Get all regular variables (single-valued)
    pub fn regular_variables(&self) -> HashMap<String, String> {
        self.variables
            .iter()
            .filter_map(|(name, var)| {
                if let Variable::Regular(value) = var {
                    Some((name.clone(), value.clone()))
                } else {
                    None
                }
            })
            .collect()
    }
}

impl Default for Hypermakefile {
    fn default() -> Self {
        Self::new()
    }
}

/// A specific combination of hyper-parameter values
pub type ParameterCombination = HashMap<String, String>;

/// Errors that can occur during hypermake operations
#[derive(Debug)]
pub enum HypermakeError {
    Parse(String),
    Expansion(String),
    Execution(String),
    Validation(String),
    Generation(String),
    Io(std::io::Error),
}

impl std::fmt::Display for HypermakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HypermakeError::Parse(msg) => write!(f, "Parse error: {}", msg),
            HypermakeError::Expansion(msg) => write!(f, "Expansion error: {}", msg),
            HypermakeError::Execution(msg) => write!(f, "Execution error: {}", msg),
            HypermakeError::Validation(msg) => write!(f, "Validation error: {}", msg),
            HypermakeError::Generation(msg) => write!(f, "Generation error: {}", msg),
            HypermakeError::Io(err) => write!(f, "IO error: {}", err),
        }
    }
}

impl std::error::Error for HypermakeError {}

impl From<std::io::Error> for HypermakeError {
    fn from(err: std::io::Error) -> Self {
        HypermakeError::Io(err)
    }
}

pub type Result<T> = std::result::Result<T, HypermakeError>;

#[cfg(test)]
pub struct TestFileHelper;

#[cfg(test)]
impl TestFileHelper {
    pub fn generate_temp_name_with_timestamp(suffix: &str) -> String {
        format!(
            "{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
            suffix
        )
    }

    pub fn generate_temp_name_with_pid(suffix: &str) -> String {
        format!("{}_{}", suffix, std::process::id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn variable_types() {
        let regular = Variable::Regular("value".to_string());
        assert!(!regular.is_hyper());
        assert_eq!(regular.values(), &["value"]);

        let hyper = Variable::Hyper(vec!["a".to_string(), "b".to_string()]);
        assert!(hyper.is_hyper());
        assert_eq!(hyper.values(), &["a", "b"]);
    }

    #[test]
    fn target_parsing() {
        let regular = TargetType::from_string("target.txt".to_string());
        assert!(!regular.is_hyper());
        assert_eq!(regular.template(), "target.txt");

        let hyper = TargetType::from_string("@report-$(VAR).txt".to_string());
        assert!(hyper.is_hyper());
        assert_eq!(hyper.template(), "report-$(VAR).txt");
    }

    #[test]
    fn hypermakefile_operations() {
        let mut hf = Hypermakefile::new();

        hf.add_variable(
            "REGULAR".to_string(),
            Variable::Regular("value".to_string()),
        );
        hf.add_variable(
            "HYPER".to_string(),
            Variable::Hyper(vec!["a".to_string(), "b".to_string()]),
        );

        let regular_vars = hf.regular_variables();
        assert_eq!(regular_vars.get("REGULAR"), Some(&"value".to_string()));

        let hyper_params = hf.hyper_parameters();
        assert_eq!(
            hyper_params.get("HYPER"),
            Some(&vec!["a".to_string(), "b".to_string()])
        );
    }

    #[test]
    fn variable_clone_and_eq() {
        let regular1 = Variable::Regular("value".to_string());
        let regular2 = Variable::Regular("value".to_string());
        let regular3 = Variable::Regular("other".to_string());
        let hyper1 = Variable::Hyper(vec!["a".to_string(), "b".to_string()]);
        let hyper2 = Variable::Hyper(vec!["a".to_string(), "b".to_string()]);
        let hyper3 = Variable::Hyper(vec!["x".to_string(), "y".to_string()]);

        assert_eq!(regular1, regular2);
        assert_ne!(regular1, regular3);
        assert_ne!(regular1, hyper1);
        assert_eq!(hyper1, hyper2);
        assert_ne!(hyper1, hyper3);

        // Test cloning
        let regular_cloned = regular1.clone();
        assert_eq!(regular1, regular_cloned);
    }

    #[test]
    fn variable_values_single_vs_multiple() {
        let single_regular = Variable::Regular("single".to_string());
        let multi_hyper = Variable::Hyper(vec![
            "first".to_string(),
            "second".to_string(),
            "third".to_string(),
        ]);

        assert_eq!(single_regular.values().len(), 1);
        assert_eq!(single_regular.values()[0], "single");

        assert_eq!(multi_hyper.values().len(), 3);
        assert_eq!(multi_hyper.values(), &["first", "second", "third"]);
    }

    #[test]
    fn target_type_comprehensive() {
        // Test various target patterns
        let regular1 = TargetType::from_string("simple.txt".to_string());
        let regular2 = TargetType::from_string("path/to/file.o".to_string());
        let regular3 = TargetType::from_string("with-dashes_and.underscores".to_string());
        let hyper1 = TargetType::from_string("@output-$(VAR).txt".to_string());
        let hyper2 = TargetType::from_string("@complex-$(A)-$(B)-$(C).bin".to_string());

        // Regular targets
        assert!(!regular1.is_hyper());
        assert!(!regular2.is_hyper());
        assert!(!regular3.is_hyper());
        assert_eq!(regular1.template(), "simple.txt");
        assert_eq!(regular2.template(), "path/to/file.o");
        assert_eq!(regular3.template(), "with-dashes_and.underscores");

        // Hyper targets
        assert!(hyper1.is_hyper());
        assert!(hyper2.is_hyper());
        assert_eq!(hyper1.template(), "output-$(VAR).txt");
        assert_eq!(hyper2.template(), "complex-$(A)-$(B)-$(C).bin");
    }

    #[test]
    fn target_type_edge_cases() {
        // Edge case: @ in middle of string (should be regular)
        let middle_at = TargetType::from_string("file@domain.txt".to_string());
        assert!(!middle_at.is_hyper());
        assert_eq!(middle_at.template(), "file@domain.txt");

        // Edge case: just @
        let just_at = TargetType::from_string("@".to_string());
        assert!(just_at.is_hyper());
        assert_eq!(just_at.template(), "");

        // Edge case: empty string
        let empty = TargetType::from_string("".to_string());
        assert!(!empty.is_hyper());
        assert_eq!(empty.template(), "");
    }

    #[test]
    fn rule_construction_and_manipulation() {
        let rule = Rule::new(
            "target.o".to_string(),
            vec!["source.c".to_string(), "header.h".to_string()],
            vec![
                "gcc -c source.c -o target.o".to_string(),
                "echo 'Compiled'".to_string(),
            ],
        );

        assert_eq!(rule.target, "target.o");
        assert_eq!(rule.dependencies, vec!["source.c", "header.h"]);
        assert_eq!(rule.commands.len(), 2);
        assert_eq!(rule.commands[0], "gcc -c source.c -o target.o");
        assert_eq!(rule.commands[1], "echo 'Compiled'");
    }

    #[test]
    fn rule_empty_components() {
        let minimal_rule = Rule::new("target".to_string(), vec![], vec![]);
        assert_eq!(minimal_rule.target, "target");
        assert!(minimal_rule.dependencies.is_empty());
        assert!(minimal_rule.commands.is_empty());

        let no_deps = Rule::new(
            "phony".to_string(),
            vec![],
            vec!["echo 'No dependencies'".to_string()],
        );
        assert!(no_deps.dependencies.is_empty());
        assert_eq!(no_deps.commands.len(), 1);

        let no_commands = Rule::new("alias".to_string(), vec!["real_target".to_string()], vec![]);
        assert_eq!(no_commands.dependencies.len(), 1);
        assert!(no_commands.commands.is_empty());
    }

    #[test]
    fn directive_construction() {
        let simple_directive = Directive::new(".DELETE_ON_ERROR".to_string(), vec![]);
        assert_eq!(simple_directive.name, ".DELETE_ON_ERROR");
        assert!(simple_directive.targets.is_empty());

        let phony_directive = Directive::new(
            ".PHONY".to_string(),
            vec!["all".to_string(), "clean".to_string(), "test".to_string()],
        );
        assert_eq!(phony_directive.name, ".PHONY");
        assert_eq!(phony_directive.targets, vec!["all", "clean", "test"]);
    }

    #[test]
    fn hypermakefile_comprehensive_operations() {
        let mut hf = Hypermakefile::new();

        // Add multiple variable types
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_variable(
            "CFLAGS".to_string(),
            Variable::Regular("-O2 -Wall".to_string()),
        );
        hf.add_variable(
            "ARCH".to_string(),
            Variable::Hyper(vec![
                "x86".to_string(),
                "arm".to_string(),
                "riscv".to_string(),
            ]),
        );
        hf.add_variable(
            "MODE".to_string(),
            Variable::Hyper(vec!["debug".to_string(), "release".to_string()]),
        );

        // Add rules
        let rule1 = Rule::new(
            "build-$(ARCH)".to_string(),
            vec!["src.c".to_string()],
            vec!["$(CC) $(CFLAGS) src.c -o build-$(ARCH)".to_string()],
        );
        let rule2 = Rule::new(
            "clean".to_string(),
            vec![],
            vec!["rm -f build-*".to_string()],
        );
        hf.add_rule(rule1);
        hf.add_rule(rule2);

        // Add directives
        hf.add_directive(Directive::new(
            ".PHONY".to_string(),
            vec!["clean".to_string()],
        ));

        // Add targets
        hf.add_target(TargetType::Hyper("build-$(ARCH)".to_string()));
        hf.add_target(TargetType::Regular("clean".to_string()));

        // Test accessors
        assert_eq!(hf.variables.len(), 4);
        assert_eq!(hf.rules.len(), 2);
        assert_eq!(hf.directives.len(), 1);
        assert_eq!(hf.targets.len(), 2);

        let regular_vars = hf.regular_variables();
        assert_eq!(regular_vars.len(), 2);
        assert_eq!(regular_vars["CC"], "gcc");
        assert_eq!(regular_vars["CFLAGS"], "-O2 -Wall");

        let hyper_params = hf.hyper_parameters();
        assert_eq!(hyper_params.len(), 2);
        assert_eq!(hyper_params["ARCH"], vec!["x86", "arm", "riscv"]);
        assert_eq!(hyper_params["MODE"], vec!["debug", "release"]);
    }

    #[test]
    fn hypermakefile_default_and_new_equivalence() {
        let hf1 = Hypermakefile::new();
        let hf2 = Hypermakefile::default();

        assert_eq!(hf1.variables.len(), hf2.variables.len());
        assert_eq!(hf1.rules.len(), hf2.rules.len());
        assert_eq!(hf1.directives.len(), hf2.directives.len());
        assert_eq!(hf1.targets.len(), hf2.targets.len());
    }

    #[test]
    fn parameter_combination_type_alias() {
        let mut combo1: ParameterCombination = HashMap::new();
        combo1.insert("TYPE".to_string(), "int".to_string());
        combo1.insert("SIZE".to_string(), "32".to_string());

        let mut combo2: HashMap<String, String> = HashMap::new();
        combo2.insert("TYPE".to_string(), "int".to_string());
        combo2.insert("SIZE".to_string(), "32".to_string());

        // These should be the same type
        assert_eq!(combo1, combo2);
    }

    #[test]
    fn hypermake_error_display() {
        let errors = [
            HypermakeError::Parse("parse error message".to_string()),
            HypermakeError::Expansion("expansion error message".to_string()),
            HypermakeError::Execution("execution error message".to_string()),
            HypermakeError::Validation("validation error message".to_string()),
            HypermakeError::Generation("generation error message".to_string()),
            HypermakeError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "file not found",
            )),
        ];

        let displays = [
            "Parse error: parse error message",
            "Expansion error: expansion error message",
            "Execution error: execution error message",
            "Validation error: validation error message",
            "Generation error: generation error message",
            "IO error: file not found",
        ];

        for (error, expected_display) in errors.iter().zip(displays.iter()) {
            assert_eq!(error.to_string(), *expected_display);
        }
    }

    #[test]
    fn hypermake_error_from_io_error() {
        let io_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let hypermake_error = HypermakeError::from(io_error);

        match hypermake_error {
            HypermakeError::Io(_) => { /* expected */ }
            _ => panic!("Expected HypermakeError::Io variant"),
        }

        assert!(
            hypermake_error
                .to_string()
                .contains("IO error: access denied")
        );
    }

    #[test]
    fn result_type_alias() {
        let success: Result<String> = Ok("success".to_string());
        let failure: Result<String> = Err(HypermakeError::Parse("error".to_string()));

        assert!(success.is_ok());
        assert!(failure.is_err());
        if let Ok(value) = success {
            assert_eq!(value, "success");
        }
    }

    #[test]
    fn hypermakefile_variable_overwrite() {
        let mut hf = Hypermakefile::new();

        // Add initial variable
        hf.add_variable("VAR".to_string(), Variable::Regular("first".to_string()));
        assert_eq!(hf.variables.len(), 1);
        assert_eq!(
            hf.variables.get("VAR"),
            Some(&Variable::Regular("first".to_string()))
        );

        // Overwrite with different value
        hf.add_variable("VAR".to_string(), Variable::Regular("second".to_string()));
        assert_eq!(hf.variables.len(), 1); // Should still be 1
        assert_eq!(
            hf.variables.get("VAR"),
            Some(&Variable::Regular("second".to_string()))
        );

        // Overwrite with hyper variable
        hf.add_variable(
            "VAR".to_string(),
            Variable::Hyper(vec!["a".to_string(), "b".to_string()]),
        );
        assert_eq!(hf.variables.len(), 1);
        assert_eq!(
            hf.variables.get("VAR"),
            Some(&Variable::Hyper(vec!["a".to_string(), "b".to_string()]))
        );
    }
}
