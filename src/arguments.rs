use crate::build::Sandbox;
use std::path::Path;

#[derive(Debug, clap::Parser)]
pub(crate) struct Arguments {
    #[clap(subcommand)]
    pub action: Action,
}

#[derive(Debug, clap::Subcommand)]
pub(crate) enum Action {
    Update {
        // TODO: Allow the use to specify multiple.
        #[arg(long)]
        manifest: Box<Path>,
        #[arg(long, default_value = "/")]
        root: Box<Path>,

        // TODO: Move this to the config.
        #[arg(long, default_value = "none")]
        sandbox: Sandbox,
    },
}
