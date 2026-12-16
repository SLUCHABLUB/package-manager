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
        // TODO: Make this a group --manifest then --system then --all then
        #[arg(long)]
        manifest: Option<Box<Path>>,

        #[arg(long, default_value = "/")]
        root: Box<Path>,

        // TODO: Move this to the config.
        #[arg(long, default_value = "none")]
        sandbox: Sandbox,
    },
}
