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
use std::ptr;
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

#[derive(Debug)]
struct LockPlan {
    /// A graph containing all the recipes and their dependencies.
    dependencies: Dag<&'static Recipe, DependencyKind>,
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
struct LockedRecipe {
    recipe: &'static Recipe,
    lock: DownloadLock,
}

#[derive(Debug)]
struct HashPlan {
    /// A graph containing all the recipes and edges for their runtime dependencies.
    dependencies: Dag<LockedRecipe, DependencyKind>,
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
struct HashedRecipe {
    recipe: &'static Recipe,
    lock: DownloadLock,
    hash: u64,
}

#[derive(Debug)]
struct DownloadPlan {
    recipes: Dag<HashedRecipe, BuildDependency>,
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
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

#[derive(Debug)]
struct BuildPlan {
    recipes: Dag<DownloadedRecipe, BuildDependency>,
    installed_recipes: Vec<InstalledRecipe>,
}

#[derive(Debug)]
struct BuiltRecipe {
    recipe: &'static Recipe,
    image: Image,
}

#[derive(Debug)]
struct CheckPlan {
    recipes: Vec<BuiltRecipe>,
    installed_recipes: Vec<InstalledRecipe>,
}

#[derive(Debug)]
struct CheckedRecipe {
    recipe: &'static Recipe,
    image: Image,
    ledger: ImageLedger,
}

#[derive(Debug)]
struct StagePlan {
    recipes: Vec<CheckedRecipe>,
    installed_recipes: Vec<InstalledRecipe>,
}

impl LockPlan {
    fn new() -> LockPlan {
        LockPlan {
            dependencies: Dag::new(),
        }
    }

    fn from_manifest(
        manifest: &Manifest,
        recipes: &'static RecipeStore,
    ) -> anyhow::Result<LockPlan> {
        let mut plan = LockPlan::new();

        for (name, version) in manifest.packages() {
            plan.add_recipe(name, version, recipes)?;
        }

        Ok(plan)
    }

    fn add_recipe(
        &mut self,
        name: &str,
        version: &VersionRequirement,
        recipes: &'static RecipeStore,
    ) -> anyhow::Result<()> {
        self.add_recipe_inner(name, version, recipes)?;
        Ok(())
    }

    #[context("adding a recipe for `{name}` version {version} to the plan")]
    fn add_recipe_inner(
        &mut self,
        name: &str,
        version: &VersionRequirement,
        recipes: &'static RecipeStore,
    ) -> anyhow::Result<(NodeIndex, &'static Recipe)> {
        let recipe = recipes.find(name, version)?;

        if let Some(recipe) = self.find_added_recipe(recipe) {
            return Ok(recipe);
        }

        let index = self.dependencies.add_node(recipe);

        // This should return the same value as `index`.
        self.dependencies.add_node(recipe);

        self.add_children(
            recipe,
            index,
            recipe.dependencies(),
            DependencyKind::Runtime,
            recipes,
        )?;

        self.add_children(
            recipe,
            index,
            &recipe.build_data().dependencies,
            DependencyKind::Build,
            recipes,
        )?;

        info!("added {recipe}");

        Ok((index, recipe))
    }

    #[allow(clippy::too_many_arguments)]
    fn add_children(
        &mut self,
        recipe: &'static Recipe,
        index: NodeIndex,
        dependencies: &Dependencies,
        dependency_kind: DependencyKind,
        recipes: &'static RecipeStore,
    ) -> anyhow::Result<()> {
        for (dependency, version) in &dependencies.versions {
            let (child_index, child) = self.add_recipe_inner(dependency, version, recipes)?;
            self.dependencies
                .add_edge(index, child_index, dependency_kind)
                .map_err(|error| dependency_cycle_error(&error, recipe, child))?;
        }

        Ok(())
    }

    fn find_added_recipe(&self, recipe: &'static Recipe) -> Option<(NodeIndex, &'static Recipe)> {
        // Since both graphs have the same nodes and indexes, it doesn't matter which one we use here.
        self.dependencies
            .indexed_nodes()
            .map(|(index, node)| (index, *node))
            .find(|(_, node)| ptr::eq(*node, recipe))
    }

    fn lock(self, host: &HostPaths) -> anyhow::Result<HashPlan> {
        let LockPlan { dependencies } = self;

        info!("generating recipe download locks");

        let dependencies = dependencies.try_map(|recipe| {
            anyhow::Ok(LockedRecipe {
                recipe,
                lock: find_cached_download_lock_or_create(recipe, host)?,
            })
        })?;

        info!("generated all locks");

        Ok(HashPlan { dependencies })
    }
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

impl HashPlan {
    fn hash(self) -> DownloadPlan {
        let HashPlan { dependencies } = self;

        info!("generating recipe hashes");

        let hashed_recipes = dependencies
            .recursive_map(|locked, dependencies| {
                let hash = hash_recipe(&locked, dependencies);

                let LockedRecipe { recipe, lock } = locked;

                HashedRecipe { recipe, lock, hash }
            })
            .filter_map_edges(DependencyKind::into_build);

        info!("generated all recipe hashes");

        DownloadPlan {
            recipes: hashed_recipes,
        }
    }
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

impl DownloadPlan {
    fn download(self, host: &HostPaths) -> anyhow::Result<BuildPlan> {
        let locked_recipes = self.recipes;

        info!("downloading the recipe sources");

        let downloaded_recipes = locked_recipes.try_map(|locked| {
            let source = download(locked.recipe, &locked.lock, host)?;

            anyhow::Ok(DownloadedRecipe {
                recipe: locked.recipe,
                source,
            })
        })?;

        info!("finished all downloads");

        Ok(BuildPlan {
            recipes: downloaded_recipes,
            // TODO: Look at what is installed (and compare the hashes).
            installed_recipes: Vec::new(),
        })
    }
}

impl BuildPlan {
    fn build(
        self,
        sandbox: Sandbox,
        target: &TargetDirectories,
        host: &HostPaths,
    ) -> anyhow::Result<CheckPlan> {
        let downloaded_recipes = self.recipes;

        info!("building the packages");

        // TODO: Parallelise.
        let built_recipes = downloaded_recipes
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

        Ok(CheckPlan {
            recipes: built_recipes,
            installed_recipes: self.installed_recipes,
        })
    }
}

impl CheckPlan {
    fn check(self) -> anyhow::Result<StagePlan> {
        let mut checked_recipes = Vec::new();

        info!("checking and inventorying all package images");

        // TODO: Parallelise.
        for built in self.recipes {
            let ledger = check_image(built.recipe, &built.image)?;

            checked_recipes.push(CheckedRecipe {
                recipe: built.recipe,
                image: built.image,
                ledger,
            });
        }

        info!("all checks complete");

        Ok(StagePlan {
            recipes: checked_recipes,
            installed_recipes: self.installed_recipes,
        })
    }
}

impl StagePlan {
    fn stage(self, host: &HostPaths, target: &TargetDirectories) -> anyhow::Result<SystemLedger> {
        let mut ledger = stage(
            self.recipes
                .into_iter()
                .map(|checked| (checked.recipe, checked.image, checked.ledger)),
            host,
            target,
        )?;

        for installed in self.installed_recipes {
            ledger.add_image(installed.ledger);
        }

        Ok(ledger)
    }
}

pub(crate) fn realise(
    manifest: &Manifest,
    sandbox: Sandbox,
    host: &HostPaths,
    target: &TargetDirectories,
    recipes: &'static RecipeStore,
) -> anyhow::Result<SystemLedger> {
    let lock_plan = LockPlan::from_manifest(manifest, recipes)?;
    let hash_plan = lock_plan.lock(host)?;
    let download_plan = hash_plan.hash();
    let build_plan = download_plan.download(host)?;
    let check_plan = build_plan.build(sandbox, target, host)?;
    let stage_plan = check_plan.check()?;
    let new_ledger = stage_plan.stage(host, target)?;

    Ok(new_ledger)
}
