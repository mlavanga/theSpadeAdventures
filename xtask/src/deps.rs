//! Dependency rules of plan section 6.2, checked against `cargo metadata` and the manifests, and the build groups.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, bail};
use cargo_metadata::{DependencyKind, Metadata, MetadataCommand};

use crate::proc;

const PURE: [&str; 14] = [
    "ts_ai",
    "ts_arsenal",
    "ts_collision",
    "ts_core",
    "ts_flora",
    "ts_i18n",
    "ts_nav",
    "ts_quality",
    "ts_quests",
    "ts_routes",
    "ts_rules",
    "ts_save",
    "ts_traversal",
    "ts_worldgen",
];
const ENGINE: [&str; 17] = [
    "ts_animation",
    "ts_app",
    "ts_audio",
    "ts_camera",
    "ts_combat",
    "ts_contracts",
    "ts_enemies",
    "ts_hud",
    "ts_input",
    "ts_materials",
    "ts_net",
    "ts_player",
    "ts_powers",
    "ts_render",
    "ts_story",
    "ts_ui",
    "ts_world",
];

/// They put the parts together: the program for computers and browsers, and the apps for phones and tablets.
const GAMES: [&str; 3] = ["thespade", "thespade-android", "thespade-ios"];

/// Lists the third-party crates of the game so that every engine crate resolves the same features.
const UNIFY: &str = "ts_unify";
const HOST: [&str; 3] = ["spike-s5-server", "thespade-server", "xtask"];

/// Packages that are always built together. Cargo unifies features across the packages selected on the command line, so
/// building the whole workspace at once would compile the engine a second time with the server's and the tools' features.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Pure,
    Engine,
    Host,
}

pub const GROUPS: [Group; 3] = [Group::Pure, Group::Engine, Group::Host];

fn group_of(package: &str) -> Group {
    if PURE.contains(&package) {
        Group::Pure
    } else if HOST.contains(&package) {
        Group::Host
    } else {
        Group::Engine
    }
}

/// `-p` arguments that select one group.
pub fn selection(group: Group) -> Result<Vec<String>> {
    let metadata = metadata(&proc::root())?;
    let names = metadata.packages.iter().map(|package| package.name.to_string());
    Ok(names
        .filter(|name| group_of(name) == group)
        .flat_map(|name| ["-p".to_string(), name])
        .collect())
}

/// One workspace package reduced to what the rules look at.
struct Package {
    name: String,
    /// Every dependency, whatever its kind.
    deps: BTreeSet<String>,
    /// Dependencies that take part in a build of the game: normal ones, and for engine crates those of their tests too.
    built: BTreeSet<String>,
}

pub fn check() -> Result<String> {
    check_workspace(&proc::root())
}

fn check_workspace(root: &Path) -> Result<String> {
    let metadata = metadata(root)?;
    let packages = packages(&metadata);
    let mut problems = rule_violations(&packages);
    for package in &metadata.packages {
        let text = std::fs::read_to_string(&package.manifest_path)?;
        problems.extend(undeclared_versions(package.name.as_ref(), &text)?);
    }
    if !problems.is_empty() {
        bail!("dependency rules broken:\n- {}", problems.join("\n- "));
    }
    Ok(format!("{} packages", packages.len()))
}

fn metadata(root: &Path) -> Result<Metadata> {
    MetadataCommand::new()
        .manifest_path(root.join("Cargo.toml"))
        .no_deps()
        .exec()
        .context("cargo metadata")
}

fn packages(metadata: &Metadata) -> Vec<Package> {
    metadata
        .packages
        .iter()
        .map(|package| Package {
            name: package.name.to_string(),
            deps: package
                .dependencies
                .iter()
                .map(|dependency| dependency.name.clone())
                .collect(),
            built: package
                .dependencies
                .iter()
                .filter(|dependency| takes_part(dependency.kind, group_of(package.name.as_ref())))
                .map(|dependency| dependency.name.clone())
                .collect(),
        })
        .collect()
}

/// Whether a dependency of this kind can change the features the engine is compiled with. The tests of engine crates are
/// built together with the engine, those of pure crates are not, and cargo resolves build scripts on their own.
fn takes_part(kind: DependencyKind, group: Group) -> bool {
    match kind {
        DependencyKind::Normal => true,
        DependencyKind::Development => group == Group::Engine,
        _ => false,
    }
}

fn rule_violations(packages: &[Package]) -> Vec<String> {
    let mut problems = Vec::new();
    let unified = packages
        .iter()
        .find(|package| package.name == UNIFY)
        .map(|package| &package.deps);
    for Package { name, deps, built } in packages {
        let pure = PURE.contains(&name.as_str());
        let engine = ENGINE.contains(&name.as_str());
        if name.starts_with("ts_") && !pure && !engine && name != UNIFY {
            problems.push(format!("{name} is not listed as pure or engine in xtask/src/deps.rs"));
        }
        for dep in deps {
            let own_engine = ENGINE.contains(&dep.as_str());
            if pure && (own_engine || dep == "bevy" || dep.starts_with("bevy_")) {
                problems.push(format!("pure crate {name} depends on engine crate {dep} (rule 1)"));
            }
            if engine && own_engine && dep != "ts_contracts" {
                problems.push(format!("engine crate {name} depends on its sibling {dep} (rule 2)"));
            }
            if name == "thespade-server" && dep.starts_with("ts_") && dep != "ts_core" && dep != "ts_save" {
                problems.push(format!(
                    "the server depends on {dep}; only ts_core and ts_save are allowed (rule 4)"
                ));
            }
        }
        if group_of(name) != Group::Host && name != UNIFY {
            for dep in built.iter().filter(|dep| !dep.starts_with("ts_")) {
                if !unified.is_some_and(|unified| unified.contains(dep)) {
                    problems.push(format!(
                        "{name} uses {dep}, which crates/unify does not list (keeps the engine cached)"
                    ));
                }
            }
        }
        let feature_crates = deps
            .iter()
            .filter(|dep| ENGINE.contains(&dep.as_str()) && *dep != "ts_contracts")
            .count();
        if feature_crates > 0 && !GAMES.contains(&name.as_str()) && !engine && !name.starts_with("spike-") {
            problems.push(format!(
                "{name} depends on engine feature crates; only {} may (rule 3)",
                GAMES.join(" and ")
            ));
        }
    }
    problems
}

/// Rule 5: a member manifest never states a version itself, it says `workspace = true`.
fn undeclared_versions(package: &str, manifest: &str) -> Result<Vec<String>> {
    let table: toml::Table = manifest.parse().with_context(|| format!("manifest of {package}"))?;
    let mut problems = Vec::new();
    let mut visit = |section: &toml::Table| {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let Some(deps) = section.get(kind).and_then(toml::Value::as_table) else {
                continue;
            };
            for (name, value) in deps {
                if value.get("workspace").and_then(toml::Value::as_bool) != Some(true) {
                    problems.push(format!(
                        "{package}: declare {name} in [workspace.dependencies] (rule 5)"
                    ));
                }
            }
        }
    };
    visit(&table);
    for target in table
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flatten()
    {
        if let Some(section) = target.1.as_table() {
            visit(section);
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, deps: &[&str]) -> Package {
        let deps: BTreeSet<String> = deps.iter().map(|dep| dep.to_string()).collect();
        Package {
            name: name.into(),
            built: deps.clone(),
            deps,
        }
    }

    /// A workspace on disk with the given members (name, dependency sections), so that cargo itself reports the kinds.
    fn workspace(members: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let shared = "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n\
                      [workspace.dependencies]\nproptest = \"1\"\nserde = \"1\"\ntoml = \"0.9\"\n";
        std::fs::write(root.path().join("Cargo.toml"), shared).unwrap();
        for (name, dependencies) in members {
            let folder = root.path().join("crates").join(name);
            std::fs::create_dir_all(folder.join("src")).unwrap();
            std::fs::write(folder.join("src/lib.rs"), "").unwrap();
            let manifest = format!("[package]\nname = \"{name}\"\nedition = \"2024\"\n{dependencies}");
            std::fs::write(folder.join("Cargo.toml"), manifest).unwrap();
        }
        root
    }

    #[test]
    fn the_workspace_obeys_the_rules() {
        check().unwrap();
    }

    #[test]
    fn dev_dependencies_count_only_where_tests_are_built_with_the_engine() {
        let sections = "[dependencies]\nserde.workspace = true\n[dev-dependencies]\nproptest.workspace = true\n\
                        [build-dependencies]\ntoml.workspace = true\n";
        let root = workspace(&[
            ("ts_hud", sections),
            ("ts_rules", sections),
            ("ts_unify", "[dependencies]\nserde.workspace = true\n"),
        ]);
        let error = check_workspace(root.path()).unwrap_err().to_string();
        let problems: Vec<_> = error.lines().skip(1).collect();
        assert_eq!(
            problems,
            ["- ts_hud uses proptest, which crates/unify does not list (keeps the engine cached)"]
        );
    }

    #[test]
    fn every_package_belongs_to_exactly_one_group() {
        let metadata = metadata(&proc::root()).unwrap();
        let mut packages: Vec<_> = metadata
            .packages
            .iter()
            .map(|package| package.name.to_string())
            .collect();
        let mut selected: Vec<_> = GROUPS.iter().flat_map(|group| selection(*group).unwrap()).collect();
        selected.retain(|argument| argument != "-p");
        packages.sort();
        selected.sort();
        assert_eq!(selected, packages);
        let listed = [&PURE[..], &ENGINE, &HOST, &[UNIFY]].concat();
        assert_eq!(
            BTreeSet::from_iter(&listed).len(),
            listed.len(),
            "a name is in two lists"
        );
        for name in listed {
            assert!(
                packages.iter().any(|package| package == name),
                "{name} is listed but does not exist"
            );
        }
    }

    #[test]
    fn violations_are_found() {
        let packages = [
            package("ts_rules", &["bevy"]),
            package("ts_ai", &["ts_player"]),
            package("ts_hud", &["ts_contracts", "ts_ui"]),
            package("thespade-server", &["ts_core", "ts_rules"]),
            package("xtask", &["ts_world"]),
            package("ts_unknown", &[]),
            package("ts_nav", &["pathfinding"]),
            package("ts_unify", &["bevy"]),
        ];
        let problems = rule_violations(&packages);
        for (package, reason) in [
            ("ts_rules", "(rule 1)"),
            ("ts_ai", "(rule 1)"),
            ("ts_hud", "(rule 2)"),
            ("the server", "(rule 4)"),
            ("xtask", "(rule 3)"),
            ("ts_unknown", "not listed as pure or engine"),
            ("ts_nav", "crates/unify does not list"),
        ] {
            let reported = problems
                .iter()
                .any(|problem| problem.contains(package) && problem.contains(reason));
            assert!(reported, "{package} should break {reason}: {problems:#?}");
        }
    }

    #[test]
    fn allowed_shapes_pass() {
        let good = [
            package("ts_rules", &["ts_core", "serde"]),
            package("ts_hud", &["bevy", "ts_contracts", "ts_i18n"]),
            package("thespade", &["ts_hud", "ts_ui", "bevy"]),
            package("thespade-android", &["ts_app", "ts_hud", "bevy"]),
            package("thespade-ios", &["ts_app", "ts_hud", "bevy"]),
            package("thespade-server", &["ts_core", "ts_save", "axum"]),
            package("ts_unify", &["bevy", "serde"]),
        ];
        assert_eq!(rule_violations(&good), Vec::<String>::new());
    }

    #[test]
    fn versions_outside_the_workspace_table_are_found() {
        let manifest = "[dependencies]\nserde.workspace = true\nrand = \"0.9\"\n\
                        [target.'cfg(windows)'.dependencies]\nwinapi = { version = \"0.3\" }\n";
        assert_eq!(undeclared_versions("x", manifest).unwrap().len(), 2);
    }
}
