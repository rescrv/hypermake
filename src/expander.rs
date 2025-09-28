use crate::{HypermakeError, Hypermakefile, ParameterCombination, Result, Rule};
use std::collections::HashMap;

pub struct Expander;

impl Expander {
    /// Return a single empty parameter combination (used when no hyper-parameters are present)
    fn empty_combination() -> Vec<ParameterCombination> {
        vec![HashMap::new()]
    }

    /// Generate all possible combinations of hyper-parameter values
    pub fn generate_combinations(hypermakefile: &Hypermakefile) -> Vec<ParameterCombination> {
        let hyper_params = hypermakefile.hyper_parameters();

        if hyper_params.is_empty() {
            return Self::empty_combination();
        }

        let mut param_names: Vec<String> = hyper_params.keys().cloned().collect();
        param_names.sort(); // Ensure deterministic ordering
        let param_values: Vec<Vec<String>> = param_names
            .iter()
            .map(|name| hyper_params[name].clone())
            .collect();

        Self::cartesian_product(&param_names, &param_values)
    }

    fn cartesian_product(names: &[String], values: &[Vec<String>]) -> Vec<ParameterCombination> {
        if names.is_empty() || values.is_empty() {
            return Self::empty_combination();
        }

        let mut combinations = Vec::new();
        Self::generate_recursive(names, values, 0, HashMap::new(), &mut combinations);
        combinations
    }

    fn generate_recursive(
        names: &[String],
        values: &[Vec<String>],
        index: usize,
        current: ParameterCombination,
        combinations: &mut Vec<ParameterCombination>,
    ) {
        if index == names.len() {
            combinations.push(current);
            return;
        }

        for value in &values[index] {
            let mut new_combination = current.clone();
            new_combination.insert(names[index].clone(), value.clone());
            Self::generate_recursive(names, values, index + 1, new_combination, combinations);
        }
    }

    /// Expand a template string with given variables
    pub fn expand_template(
        template: &str,
        combination: &ParameterCombination,
        regular_vars: &HashMap<String, String>,
    ) -> Result<String> {
        let mut vars = HashMap::new();

        // Add only hyper-parameter variables for expansion
        // Regular Make variables should be left as $(VAR) for Make to handle
        for (name, value) in combination {
            vars.insert(name.clone(), value.clone());
        }

        // Add regular Make variables as literal values so they pass through unchanged
        for name in regular_vars.keys() {
            vars.insert(name.clone(), format!("$({})", name));
        }

        // Add Make automatic variables as literal values so they pass through unchanged
        vars.insert("<".to_string(), "$<".to_string()); // First prerequisite
        vars.insert("@".to_string(), "$@".to_string()); // Target
        vars.insert("^".to_string(), "$^".to_string()); // All prerequisites

        match shvar::expand(&vars, template) {
            Ok(expanded) => Ok(expanded),
            Err(e) => Err(HypermakeError::Expansion(format!(
                "Template expansion failed for '{}': {}",
                template, e
            ))),
        }
    }

    /// Expand a rule for a specific parameter combination
    pub fn expand_rule(
        rule: &Rule,
        combination: &ParameterCombination,
        regular_vars: &HashMap<String, String>,
    ) -> Result<Rule> {
        let target = Self::expand_template(&rule.target, combination, regular_vars)?;

        let mut dependencies = Vec::new();
        for dep in &rule.dependencies {
            dependencies.push(Self::expand_template(dep, combination, regular_vars)?);
        }

        let mut commands = Vec::new();
        for cmd in &rule.commands {
            commands.push(Self::expand_template(cmd, combination, regular_vars)?);
        }

        Ok(Rule::new(target, dependencies, commands))
    }

    /// Extract all variable names from a template string (e.g., $(VAR) patterns)
    fn extract_variables_from_template(template: &str) -> Vec<String> {
        let mut vars = Vec::new();
        let mut chars = template.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '$' && chars.peek() == Some(&'(') {
                chars.next(); // consume '('

                // Extract variable name until ')'
                let mut var_name = String::new();
                for ch in chars.by_ref() {
                    if ch == ')' {
                        break;
                    }
                    var_name.push(ch);
                }
                vars.push(var_name);
            }
        }
        vars
    }

    /// Check if a template string contains any hyper variables
    pub fn contains_hyper_variables(template: &str, hyper_param_names: &[String]) -> bool {
        Self::extract_variables_from_template(template)
            .iter()
            .any(|var| hyper_param_names.contains(var))
    }

    /// Check if a rule uses any hyper variables
    pub fn rule_uses_hyper_variables(rule: &Rule, hyper_param_names: &[String]) -> bool {
        // Check target
        if Self::contains_hyper_variables(&rule.target, hyper_param_names) {
            return true;
        }

        // Check dependencies
        for dep in &rule.dependencies {
            if Self::contains_hyper_variables(dep, hyper_param_names) {
                return true;
            }
        }

        // Check commands
        for cmd in &rule.commands {
            if Self::contains_hyper_variables(cmd, hyper_param_names) {
                return true;
            }
        }

        false
    }

    /// Extract which hyper variables are used by a rule
    pub fn extract_used_hyper_variables(rule: &Rule, hyper_param_names: &[String]) -> Vec<String> {
        let mut used_vars = std::collections::HashSet::new();

        // Check target
        Self::collect_hyper_variables_in_template(&rule.target, hyper_param_names, &mut used_vars);

        // Check dependencies
        for dep in &rule.dependencies {
            Self::collect_hyper_variables_in_template(dep, hyper_param_names, &mut used_vars);
        }

        // Check commands
        for cmd in &rule.commands {
            Self::collect_hyper_variables_in_template(cmd, hyper_param_names, &mut used_vars);
        }

        used_vars.into_iter().collect()
    }

    /// Collect hyper variables found in a template string
    fn collect_hyper_variables_in_template(
        template: &str,
        hyper_param_names: &[String],
        used_vars: &mut std::collections::HashSet<String>,
    ) {
        for var_name in Self::extract_variables_from_template(template) {
            if hyper_param_names.contains(&var_name) {
                used_vars.insert(var_name);
            }
        }
    }

    /// Generate combinations for only the specified hyper parameters
    pub fn generate_combinations_for_params(
        hypermakefile: &Hypermakefile,
        used_param_names: &[String],
    ) -> Vec<ParameterCombination> {
        if used_param_names.is_empty() {
            return Self::empty_combination();
        }

        let mut sorted_param_names = used_param_names.to_vec();
        sorted_param_names.sort(); // Ensure deterministic ordering

        let hyper_params = hypermakefile.hyper_parameters();
        let param_values: Vec<Vec<String>> = sorted_param_names
            .iter()
            .map(|name| hyper_params[name].clone())
            .collect();

        Self::cartesian_product(&sorted_param_names, &param_values)
    }

    /// Generate rules that need expansion and template rules that don't
    pub fn categorize_and_expand_rules(
        hypermakefile: &Hypermakefile,
    ) -> Result<(Vec<Rule>, Vec<Rule>)> {
        let regular_vars = hypermakefile.regular_variables();
        let hyper_params = hypermakefile.hyper_parameters();
        let hyper_param_names: Vec<String> = hyper_params.keys().cloned().collect();

        let mut expanded_rules = Vec::new();
        let mut template_rules = Vec::new();

        for rule in &hypermakefile.rules {
            if Self::rule_uses_hyper_variables(rule, &hyper_param_names) {
                // This rule uses hyper variables - expand it only for the combinations
                // of the hyper parameters that are actually used by this rule
                let used_params = Self::extract_used_hyper_variables(rule, &hyper_param_names);
                let rule_combinations =
                    Self::generate_combinations_for_params(hypermakefile, &used_params);

                for combination in &rule_combinations {
                    let expanded_rule = Self::expand_rule(rule, combination, &regular_vars)?;
                    expanded_rules.push(expanded_rule);
                }
            } else {
                // This rule doesn't use hyper variables - keep as template with regular vars only
                let expanded_rule = Self::expand_rule(rule, &HashMap::new(), &regular_vars)?;
                template_rules.push(expanded_rule);
            }
        }

        Ok((expanded_rules, template_rules))
    }

    /// Generate all expanded rules for all parameter combinations (deprecated - use categorize_and_expand_rules)
    pub fn expand_all_rules(hypermakefile: &Hypermakefile) -> Result<Vec<Rule>> {
        let (expanded_rules, _) = Self::categorize_and_expand_rules(hypermakefile)?;
        Ok(expanded_rules)
    }

    /// Generate all final target names from hyper-targets
    pub fn expand_targets(hypermakefile: &Hypermakefile) -> Result<Vec<String>> {
        let regular_vars = hypermakefile.regular_variables();
        let hyper_params = hypermakefile.hyper_parameters();
        let hyper_param_names: Vec<String> = hyper_params.keys().cloned().collect();
        let mut final_targets = Vec::new();

        for target_type in &hypermakefile.targets {
            if target_type.is_hyper() {
                // Only expand for hyper-parameters actually used by this target
                let used_params = Self::collect_hyper_variables_in_template_string(
                    target_type.template(),
                    &hyper_param_names,
                );
                let target_combinations =
                    Self::generate_combinations_for_params(hypermakefile, &used_params);

                for combination in &target_combinations {
                    let expanded =
                        Self::expand_template(target_type.template(), combination, &regular_vars)?;
                    final_targets.push(expanded);
                }
            } else {
                let expanded =
                    Self::expand_template(target_type.template(), &HashMap::new(), &regular_vars)?;
                final_targets.push(expanded);
            }
        }

        Ok(final_targets)
    }

    /// Helper function to collect hyper variables from a single template string
    fn collect_hyper_variables_in_template_string(
        template: &str,
        hyper_param_names: &[String],
    ) -> Vec<String> {
        let mut used_vars = std::collections::HashSet::new();
        Self::collect_hyper_variables_in_template(template, hyper_param_names, &mut used_vars);
        used_vars.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TargetType, Variable};

    #[test]
    fn generate_simple_combinations() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "A".to_string(),
            Variable::Hyper(vec!["1".to_string(), "2".to_string()]),
        );
        hf.add_variable(
            "B".to_string(),
            Variable::Hyper(vec!["x".to_string(), "y".to_string()]),
        );

        let combinations = Expander::generate_combinations(&hf);
        assert_eq!(combinations.len(), 4);

        let mut found_combinations = Vec::new();
        for combo in combinations {
            found_combinations.push((combo["A"].clone(), combo["B"].clone()));
        }

        found_combinations.sort();
        assert_eq!(
            found_combinations,
            vec![
                ("1".to_string(), "x".to_string()),
                ("1".to_string(), "y".to_string()),
                ("2".to_string(), "x".to_string()),
                ("2".to_string(), "y".to_string()),
            ]
        );
    }

    #[test]
    fn expand_template_basic() {
        let mut combination = HashMap::new();
        combination.insert("TYPE".to_string(), "bool".to_string());
        combination.insert("NUM".to_string(), "3".to_string());

        let regular_vars = HashMap::new();
        let result =
            Expander::expand_template("file-$(TYPE)-$(NUM).txt", &combination, &regular_vars)
                .unwrap();
        assert_eq!(result, "file-bool-3.txt");
    }

    #[test]
    fn expand_rule_with_variables() {
        let rule = Rule::new(
            "output-$(TYPE).txt".to_string(),
            vec!["input-$(TYPE).txt".to_string()],
            vec!["process --type $(TYPE) $< > $@".to_string()],
        );

        let mut combination = HashMap::new();
        combination.insert("TYPE".to_string(), "string".to_string());

        let regular_vars = HashMap::new();
        let expanded = Expander::expand_rule(&rule, &combination, &regular_vars).unwrap();

        assert_eq!(expanded.target, "output-string.txt");
        assert_eq!(expanded.dependencies, vec!["input-string.txt"]);
        assert_eq!(expanded.commands, vec!["process --type string $< > $@"]);
    }

    #[test]
    fn expand_targets_hyper_and_regular() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec!["a".to_string(), "b".to_string()]),
        );
        hf.add_target(TargetType::Hyper("report-$(TYPE).txt".to_string()));
        hf.add_target(TargetType::Regular("summary.txt".to_string()));

        let targets = Expander::expand_targets(&hf).unwrap();
        assert_eq!(targets.len(), 3);
        assert!(targets.contains(&"report-a.txt".to_string()));
        assert!(targets.contains(&"report-b.txt".to_string()));
        assert!(targets.contains(&"summary.txt".to_string()));
    }

    #[test]
    fn no_hyper_params_single_combination() {
        let hf = Hypermakefile::new();
        let combinations = Expander::generate_combinations(&hf);
        assert_eq!(combinations.len(), 1);
        assert!(combinations[0].is_empty());
    }

    #[test]
    fn large_combination_count() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec![
                "bool".to_string(),
                "number".to_string(),
                "string".to_string(),
                "enum-field".to_string(),
                "array".to_string(),
            ]),
        );
        hf.add_variable(
            "MATCHING".to_string(),
            Variable::Hyper(vec![
                "0".to_string(),
                "1".to_string(),
                "2".to_string(),
                "3".to_string(),
                "4".to_string(),
                "5".to_string(),
            ]),
        );

        let combinations = Expander::generate_combinations(&hf);
        assert_eq!(combinations.len(), 5 * 6); // 30 combinations
    }

    #[test]
    fn expand_template_with_regular_vars() {
        let mut combination = HashMap::new();
        combination.insert("TYPE".to_string(), "string".to_string());

        let mut regular_vars = HashMap::new();
        regular_vars.insert("CC".to_string(), "gcc".to_string());
        regular_vars.insert("CFLAGS".to_string(), "-O2".to_string());

        let result = Expander::expand_template(
            "$(CC) $(CFLAGS) -DTYPE=$(TYPE) file.c",
            &combination,
            &regular_vars,
        )
        .unwrap();

        // Regular vars should be preserved as $(VAR) for Make to handle
        assert_eq!(result, "$(CC) $(CFLAGS) -DTYPE=string file.c");
    }

    #[test]
    fn expand_template_with_make_automatic_vars() {
        let mut combination = HashMap::new();
        combination.insert("EXT".to_string(), "cpp".to_string());

        let regular_vars = HashMap::new();
        let result = Expander::expand_template(
            "g++ -c $< -o $@ -DEXT=$(EXT) $^",
            &combination,
            &regular_vars,
        )
        .unwrap();

        // Automatic vars should be preserved
        assert_eq!(result, "g++ -c $< -o $@ -DEXT=cpp $^");
    }

    #[test]
    fn expand_template_no_variables() {
        let combination = HashMap::new();
        let regular_vars = HashMap::new();
        let result =
            Expander::expand_template("echo hello world", &combination, &regular_vars).unwrap();
        assert_eq!(result, "echo hello world");
    }

    #[test]
    fn expand_template_missing_variable() {
        let combination = HashMap::new();
        let regular_vars = HashMap::new();
        let result = Expander::expand_template("echo $(MISSING)", &combination, &regular_vars);
        // The shvar library doesn't error on missing variables - it just removes them
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "echo");
    }

    #[test]
    fn contains_hyper_variables_basic() {
        let hyper_params = vec!["TYPE".to_string(), "SIZE".to_string()];

        assert!(Expander::contains_hyper_variables(
            "file-$(TYPE).txt",
            &hyper_params
        ));
        assert!(Expander::contains_hyper_variables(
            "$(SIZE)x$(TYPE)",
            &hyper_params
        ));
        assert!(!Expander::contains_hyper_variables(
            "file-$(OTHER).txt",
            &hyper_params
        ));
        assert!(!Expander::contains_hyper_variables(
            "no variables here",
            &hyper_params
        ));
    }

    #[test]
    fn contains_hyper_variables_edge_cases() {
        let hyper_params = vec!["VAR".to_string()];

        assert!(Expander::contains_hyper_variables("$(VAR)", &hyper_params));
        assert!(!Expander::contains_hyper_variables(
            "$(VARX)",
            &hyper_params
        )); // Similar but different
        assert!(!Expander::contains_hyper_variables("$VAR", &hyper_params)); // Missing parens
        assert!(Expander::contains_hyper_variables("$(VAR", &hyper_params)); // Missing closing paren - still finds VAR
        assert!(!Expander::contains_hyper_variables("$(", &hyper_params)); // Incomplete - no variable name
    }

    #[test]
    fn rule_uses_hyper_variables_comprehensive() {
        let hyper_params = vec!["TYPE".to_string(), "NUM".to_string()];

        // Rule using hyper vars in target
        let rule1 = Rule::new(
            "output-$(TYPE).txt".to_string(),
            vec!["input.txt".to_string()],
            vec!["process $< > $@".to_string()],
        );
        assert!(Expander::rule_uses_hyper_variables(&rule1, &hyper_params));

        // Rule using hyper vars in dependencies
        let rule2 = Rule::new(
            "output.txt".to_string(),
            vec!["input-$(NUM).txt".to_string()],
            vec!["process $< > $@".to_string()],
        );
        assert!(Expander::rule_uses_hyper_variables(&rule2, &hyper_params));

        // Rule using hyper vars in commands
        let rule3 = Rule::new(
            "output.txt".to_string(),
            vec!["input.txt".to_string()],
            vec!["process --type $(TYPE) $< > $@".to_string()],
        );
        assert!(Expander::rule_uses_hyper_variables(&rule3, &hyper_params));

        // Rule not using hyper vars
        let rule4 = Rule::new("clean".to_string(), vec![], vec!["rm -f *.o".to_string()]);
        assert!(!Expander::rule_uses_hyper_variables(&rule4, &hyper_params));
    }

    #[test]
    fn extract_used_hyper_variables_comprehensive() {
        let hyper_params = vec!["TYPE".to_string(), "NUM".to_string(), "UNUSED".to_string()];

        let rule = Rule::new(
            "output-$(TYPE).txt".to_string(),
            vec!["input-$(NUM).txt".to_string()],
            vec!["process --type $(TYPE) --num $(NUM) $< > $@".to_string()],
        );

        let mut used_vars = Expander::extract_used_hyper_variables(&rule, &hyper_params);
        used_vars.sort(); // For consistent comparison

        assert_eq!(used_vars, vec!["NUM".to_string(), "TYPE".to_string()]);
    }

    #[test]
    fn generate_combinations_for_params_subset() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "A".to_string(),
            Variable::Hyper(vec!["1".to_string(), "2".to_string()]),
        );
        hf.add_variable(
            "B".to_string(),
            Variable::Hyper(vec!["x".to_string(), "y".to_string()]),
        );
        hf.add_variable(
            "C".to_string(),
            Variable::Hyper(vec!["red".to_string(), "blue".to_string()]),
        );

        // Only generate combinations for A and C
        let used_params = vec!["A".to_string(), "C".to_string()];
        let combinations = Expander::generate_combinations_for_params(&hf, &used_params);

        assert_eq!(combinations.len(), 4); // 2 * 2

        // Check that each combination has only A and C
        for combo in &combinations {
            assert!(combo.contains_key("A"));
            assert!(combo.contains_key("C"));
            assert!(!combo.contains_key("B"));
            assert_eq!(combo.len(), 2);
        }
    }

    #[test]
    fn generate_combinations_for_params_empty() {
        let hf = Hypermakefile::new();
        let combinations = Expander::generate_combinations_for_params(&hf, &[]);

        assert_eq!(combinations.len(), 1);
        assert!(combinations[0].is_empty());
    }

    #[test]
    fn categorize_and_expand_rules_mixed() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec!["int".to_string(), "float".to_string()]),
        );

        // Rule that uses hyper variable
        let hyper_rule = Rule::new(
            "test-$(TYPE).o".to_string(),
            vec!["test-$(TYPE).c".to_string()],
            vec!["$(CC) -c test-$(TYPE).c -o test-$(TYPE).o".to_string()],
        );
        hf.add_rule(hyper_rule);

        // Rule that doesn't use hyper variables
        let template_rule = Rule::new("clean".to_string(), vec![], vec!["rm -f *.o".to_string()]);
        hf.add_rule(template_rule);

        let (expanded_rules, template_rules) = Expander::categorize_and_expand_rules(&hf).unwrap();

        // Should have 2 expanded rules (one for each TYPE value)
        assert_eq!(expanded_rules.len(), 2);
        assert_eq!(template_rules.len(), 1);

        // Check expanded rules
        assert!(expanded_rules.iter().any(|r| r.target == "test-int.o"));
        assert!(expanded_rules.iter().any(|r| r.target == "test-float.o"));

        // Check template rule (should have regular variables expanded to $(VAR) form)
        assert_eq!(template_rules[0].target, "clean");
    }

    #[test]
    fn expand_rule_complex_template() {
        let rule = Rule::new(
            "output-$(TYPE)-v$(VERSION).$(EXT)".to_string(),
            vec![
                "input-$(TYPE).txt".to_string(),
                "config-$(VERSION).yaml".to_string(),
            ],
            vec![
                "process --type $(TYPE) --version $(VERSION) --input $< --output $@".to_string(),
                "validate output-$(TYPE)-v$(VERSION).$(EXT)".to_string(),
            ],
        );

        let mut combination = HashMap::new();
        combination.insert("TYPE".to_string(), "json".to_string());
        combination.insert("VERSION".to_string(), "2".to_string());
        combination.insert("EXT".to_string(), "out".to_string());

        let regular_vars = HashMap::new();
        let expanded = Expander::expand_rule(&rule, &combination, &regular_vars).unwrap();

        assert_eq!(expanded.target, "output-json-v2.out");
        assert_eq!(
            expanded.dependencies,
            vec!["input-json.txt", "config-2.yaml"]
        );
        assert_eq!(
            expanded.commands,
            vec![
                "process --type json --version 2 --input $< --output $@",
                "validate output-json-v2.out"
            ]
        );
    }

    #[test]
    fn expand_targets_mixed_types() {
        let mut hf = Hypermakefile::new();
        hf.add_variable("CC".to_string(), Variable::Regular("gcc".to_string()));
        hf.add_variable(
            "TYPE".to_string(),
            Variable::Hyper(vec!["debug".to_string(), "release".to_string()]),
        );

        // Regular target (no @)
        hf.add_target(TargetType::Regular("clean".to_string()));
        // Hyper target (starts with @)
        hf.add_target(TargetType::Hyper("build-$(TYPE)".to_string()));
        // Regular target using regular variable
        hf.add_target(TargetType::Regular("info-$(CC)".to_string()));

        let targets = Expander::expand_targets(&hf).unwrap();
        assert_eq!(targets.len(), 4);

        assert!(targets.contains(&"clean".to_string()));
        assert!(targets.contains(&"build-debug".to_string()));
        assert!(targets.contains(&"build-release".to_string()));
        assert!(targets.contains(&"info-$(CC)".to_string())); // Regular vars preserved
    }

    #[test]
    fn single_hyper_parameter() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "ONLY".to_string(),
            Variable::Hyper(vec!["single".to_string()]),
        );

        let combinations = Expander::generate_combinations(&hf);
        assert_eq!(combinations.len(), 1);
        assert_eq!(combinations[0]["ONLY"], "single");
    }

    #[test]
    fn three_way_combination() {
        let mut hf = Hypermakefile::new();
        hf.add_variable(
            "A".to_string(),
            Variable::Hyper(vec!["1".to_string(), "2".to_string()]),
        );
        hf.add_variable(
            "B".to_string(),
            Variable::Hyper(vec!["x".to_string(), "y".to_string()]),
        );
        hf.add_variable("C".to_string(), Variable::Hyper(vec!["red".to_string()]));

        let combinations = Expander::generate_combinations(&hf);
        assert_eq!(combinations.len(), 4); // 2 * 2 * 1

        // Each combination should have all three parameters
        for combo in &combinations {
            assert!(combo.contains_key("A"));
            assert!(combo.contains_key("B"));
            assert!(combo.contains_key("C"));
            assert_eq!(combo["C"], "red");
        }
    }
}
