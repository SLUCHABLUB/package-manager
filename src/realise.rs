use crate::Dag;
use crate::Dependencies;
use crate::DownloadLock;
use crate::HostPaths;
use crate::Image;
use crate::ImageLedger;
use crate::Manifest;
use crate::Recipe;
use crate::RecipeStore;
use crate::Source;
use crate::SystemLedger;
use crate::TargetDirectories;
use crate::VersionRequirement;
use crate::build;
use crate::build::Sandbox;
use crate::check_image;
use crate::dag::AddEdgeError;
use crate::download;
use crate::find_cached_download_lock_or_create;
use crate::hash;
use crate::recipe::Build;
use crate::stage;
use anyhow::anyhow;
use fn_error_context::context;
use itertools::Itertools;
use petgraph::acyclic::AcyclicEdgeError;
use petgraph::graph::NodeIndex;
use std::collections::BTreeSet;
use tracing::info;

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
enum DependencyKind {
    Runtime,
    Build,
}

impl DependencyKind {
    fn into_build(self) -> Option<BuildDependency> {
        match self {
            DependencyKind::Runtime => None,
            DependencyKind::Build => Some(BuildDependency),
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct BuildDependency;

type DependencyGraph = Dag<&'static Recipe, DependencyKind>;

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
struct LockedRecipe {
    recipe: &'static Recipe,
    lock: DownloadLock,
}

type LockedDependencyGraph = Dag<LockedRecipe, DependencyKind>;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Debug)]
struct HashedRecipe {
    recipe: &'static Recipe,
    lock: DownloadLock,
    hash: u64,
}

type HashedDependencyGraph = Dag<HashedRecipe, DependencyKind>;

type BuildDependencyGraph = Dag<HashedRecipe, BuildDependency>;

#[derive(Eq, PartialEq, Ord, PartialOrd, Debug)]
struct DownloadedRecipe {
    recipe: &'static Recipe,
    source: Source,
}

#[derive(Debug)]
struct InstalledRecipe {
    // TODO: We need to reconstruct the image before marking the recipe as installed
    // since the files can be modified.
    ledger: ImageLedger,
}

type DownloadedDependencyGraph = Dag<DownloadedRecipe, BuildDependency>;

#[derive(Debug)]
struct BuiltRecipe {
    recipe: &'static Recipe,
    image: Image,
}

#[derive(Debug)]
struct CheckedRecipe {
    recipe: &'static Recipe,
    image: Image,
    ledger: ImageLedger,
}

fn make_dependency_graph(
    manifest: &Manifest,
    store: &'static RecipeStore,
) -> anyhow::Result<DependencyGraph> {
    let mut graph = Dag::new();

    for (name, version) in manifest.packages() {
        add_recipe_to_graph(&mut graph, name, version, store)?;
    }

    Ok(graph)
}

#[context("adding a recipe for `{name}` version {version} to the plan")]
fn add_recipe_to_graph(
    graph: &mut DependencyGraph,
    name: &str,
    version: &VersionRequirement,
    store: &'static RecipeStore,
) -> anyhow::Result<(NodeIndex, &'static Recipe)> {
    let recipe = store.find(name, version)?;

    let index = match graph.try_add_node(recipe) {
        Ok(index) => index,
        // It's dependencies should already be added.
        Err(index) => return Ok((index, recipe)),
    };

    add_recipe_dependencies_to_graph(
        graph,
        recipe,
        index,
        recipe.dependencies(),
        DependencyKind::Runtime,
        store,
    )?;

    add_recipe_dependencies_to_graph(
        graph,
        recipe,
        index,
        &recipe.build_data().dependencies,
        DependencyKind::Build,
        store,
    )?;

    info!("added {recipe}");

    Ok((index, recipe))
}

fn add_recipe_dependencies_to_graph(
    graph: &mut DependencyGraph,
    recipe: &'static Recipe,
    index: NodeIndex,
    dependencies: &Dependencies,
    dependency_kind: DependencyKind,
    store: &'static RecipeStore,
) -> anyhow::Result<()> {
    for (dependency, version) in &dependencies.versions {
        let (child_index, child) = add_recipe_to_graph(graph, dependency, version, store)?;
        graph
            .add_edge(index, child_index, dependency_kind)
            .map_err(|error| dependency_cycle_error(&error, recipe, child))?;
    }

    Ok(())
}

fn lock_recipes(
    recipes: DependencyGraph,
    host: &HostPaths,
) -> anyhow::Result<LockedDependencyGraph> {
    info!("generating recipe download locks");

    let locked_recipes = recipes.try_map(|recipe| {
        anyhow::Ok(LockedRecipe {
            recipe,
            lock: find_cached_download_lock_or_create(recipe, host)?,
        })
    })?;

    info!("generated all locks");

    Ok(locked_recipes)
}

fn dependency_cycle_error(
    error: &AcyclicEdgeError<NodeIndex>,
    parent: &Recipe,
    child: &Recipe,
) -> anyhow::Error {
    match error {
        // The index here is either the parent or the child.
        AcyclicEdgeError::Cycle(_) => anyhow!(
            "cyclic dependency found between `{}` version `{}` and `{}` version `{}`",
            parent.name(),
            parent.version(),
            child.name(),
            child.version()
        ),
        AcyclicEdgeError::SelfLoop => anyhow!(
            "dependency found from `{}` version `{}` to itself",
            parent.name(),
            parent.version(),
        ),
        AcyclicEdgeError::InvalidEdge => anyhow!(
            "unable to add dependency from `{}` version `{}` to `{}` version `{}`",
            parent.name(),
            parent.version(),
            child.name(),
            child.version()
        ),
    }
}

fn hash_recipes(locked: LockedDependencyGraph) -> HashedDependencyGraph {
    info!("generating recipe hashes");

    let hashed = locked.recursive_map(|locked, dependencies| {
        let hash = hash_recipe(&locked, dependencies);

        let LockedRecipe { recipe, lock } = locked;

        HashedRecipe { recipe, lock, hash }
    });

    info!("generated all recipe hashes");

    hashed
}

fn hash_recipe<'recipes>(
    locked: &LockedRecipe,
    dependencies: impl IntoIterator<Item = (&'recipes DependencyKind, &'recipes HashedRecipe)>,
) -> u64 {
    let dependencies = dependencies
        .into_iter()
        .map(|(kind, dependency)| (*kind, dependency.hash))
        .collect();

    let hash_input: (&Build, &DownloadLock, BTreeSet<(DependencyKind, u64)>) =
        (locked.recipe.build_data(), &locked.lock, dependencies);

    hash(hash_input)
}

// This code is really spagetti but I'm going to reimplement Dag so this is just temporary.
fn flatten_runtime_dependencies(mut recipes: HashedDependencyGraph) -> BuildDependencyGraph {
    let mut needs_another_pass = true;

    while needs_another_pass {
        needs_another_pass = false;

        // We need to collect to mutate the graph.
        // The indexes won't be invalidated since all we do is add edges.
        let nodes = recipes.node_indexes().collect_vec();

        for build_dependant in nodes {
            let child_indexes = recipes.child_indexes(build_dependant).collect_vec();

            for (edge_index, build_dependency) in child_indexes {
                if recipes.edge(edge_index) != Some(&DependencyKind::Build) {
                    continue;
                }

                let child_indexes = recipes.child_indexes(build_dependency).collect_vec();

                for (edge_index, transitive_build_dependency) in child_indexes {
                    if recipes.edge(edge_index) != Some(&DependencyKind::Runtime) {
                        continue;
                    }

                    let result = recipes.try_add_edge(
                        build_dependant,
                        transitive_build_dependency,
                        DependencyKind::Build,
                    );

                    match result {
                        Ok(()) => needs_another_pass = true,
                        Err(AddEdgeError::AlredyAdded) => (),
                        Err(AddEdgeError::WouldCycle) => {
                            unreachable!("edge composition should not cause cycles")
                        }
                    }
                }
            }
        }
    }

    recipes.filter_map_edges(DependencyKind::into_build)
}

fn download_recipes(
    dependencies: BuildDependencyGraph,
    host: &HostPaths,
) -> anyhow::Result<DownloadedDependencyGraph> {
    info!("downloading the recipe sources");

    let downloaded = dependencies.try_map(|dependency| {
        let source = download(dependency.recipe, &dependency.lock, host)?;

        anyhow::Ok(DownloadedRecipe {
            recipe: dependency.recipe,
            source,
        })
    })?;

    info!("finished all downloads");

    Ok(downloaded)
}

fn find_installed_recipes() -> Vec<InstalledRecipe> {
    // TODO: Look at what is installed (and compare the hashes).
    Vec::new()
}

fn build_recipes(
    downloaded: DownloadedDependencyGraph,
    sandbox: Sandbox,
    target: &TargetDirectories,
    host: &HostPaths,
) -> anyhow::Result<Vec<BuiltRecipe>> {
    info!("building the packages");

    // TODO: Parallelise.
    let built = downloaded
        .try_reduce_leaves::<BuiltRecipe, _>(|downloaded, children| {
            // TODO: Make the child images available for the build command

            let image = build(
                downloaded.recipe,
                downloaded.source,
                // TODO: Why collect?
                children
                    .map(|(BuildDependency, built)| &built.image)
                    .collect_vec(),
                sandbox,
                target,
                host,
            )?;

            anyhow::Ok(BuiltRecipe {
                recipe: downloaded.recipe,
                image,
            })
        })?
        .collect();

    info!("built all packages");

    Ok(built)
}

fn check_recipes(built_recipes: Vec<BuiltRecipe>) -> anyhow::Result<Vec<CheckedRecipe>> {
    let mut checked_recipes = Vec::new();

    info!("checking and inventorying all package images");

    // TODO: Parallelise.
    for built in built_recipes {
        let ledger = check_image(built.recipe, &built.image)?;

        checked_recipes.push(CheckedRecipe {
            recipe: built.recipe,
            image: built.image,
            ledger,
        });
    }

    info!("all checks complete");

    Ok(checked_recipes)
}

fn stage_recipes(
    checked: Vec<CheckedRecipe>,
    already_installed: Vec<InstalledRecipe>,
    host: &HostPaths,
    target: &TargetDirectories,
) -> anyhow::Result<SystemLedger> {
    let mut ledger = stage(
        checked
            .into_iter()
            .map(|checked| (checked.recipe, checked.image, checked.ledger)),
        host,
        target,
    )?;

    for installed in already_installed {
        ledger.add_image(installed.ledger);
    }

    Ok(ledger)
}

pub(crate) fn realise(
    manifest: &Manifest,
    sandbox: Sandbox,
    host: &HostPaths,
    target: &TargetDirectories,
    recipes: &'static RecipeStore,
) -> anyhow::Result<SystemLedger> {
    let dependencies = make_dependency_graph(manifest, recipes)?;
    let locked = lock_recipes(dependencies, host)?;
    let hashed = hash_recipes(locked);
    let build_dependencies = flatten_runtime_dependencies(hashed);
    let downloaded = download_recipes(build_dependencies, host)?;
    let already_installed = find_installed_recipes();
    let built = build_recipes(downloaded, sandbox, target, host)?;
    let checked = check_recipes(built)?;
    let ledger = stage_recipes(checked, already_installed, host, target)?;

    Ok(ledger)
}
