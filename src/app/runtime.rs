use crate::{
    core::{
        actions::ActionDispatcher, datasource::DataSourceManager,
        extension_manager::ExtensionManager, mascot::MascotHost,
        notifications::NotificationManager, Scheduler,
    },
    sdk::secrets::SecretStore,
};

pub(super) struct ApplicationRuntime {
    pub(super) notifications: NotificationManager,
    pub(super) datasources: DataSourceManager,
    pub(super) secret_store: SecretStore,
    pub(super) scheduler: Scheduler,
    pub(super) action_dispatcher: ActionDispatcher,
    pub(super) extensions: ExtensionManager,
    pub(super) mascot: MascotHost,
}
