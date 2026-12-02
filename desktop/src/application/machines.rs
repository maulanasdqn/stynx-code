use stynx_remote::{InstallReport, MachineStatus};

use crate::runtime;

pub async fn fetch_status(alias: String) -> Result<MachineStatus, String> {
    runtime::run(async move { stynx_remote::fetch_machine_status(&alias).await.map_err(|err| err.to_string()) }).await
}

pub async fn install(alias: String) -> Result<InstallReport, String> {
    runtime::run(async move { stynx_remote::install_stynx(&alias).await.map_err(|err| err.to_string()) }).await
}
