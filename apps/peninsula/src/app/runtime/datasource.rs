use super::ApplicationRuntime;
use peninsula_contracts::CapsuleView;
use peninsula_core::datasource::{Definition, IconSpec, SourceSnapshot};
use serde_json::Value;
use std::time::Duration;

pub(in crate::app) enum SourceCommand<'a> {
    Import(&'a Definition, bool),
    Delete(&'a str),
    Refresh(&'a str),
    SetInput(&'a str, &'a str, Value),
    SetInterval(&'a str, Duration),
}

impl ApplicationRuntime {
    pub(in crate::app) fn source_snapshots(&self) -> Vec<SourceSnapshot> {
        self.datasources.snapshots()
    }

    pub(in crate::app) fn source_storage_error(&self) -> Option<&str> {
        self.datasources.storage_error()
    }

    pub(in crate::app) fn source_capsules(&self) -> Vec<CapsuleView> {
        self.datasources.capsule_views()
    }

    pub(in crate::app) fn edit_source(&mut self, command: SourceCommand<'_>) -> Result<(), String> {
        match command {
            SourceCommand::Import(definition, allow_private) => self
                .datasources
                .import(definition.clone(), allow_private)
                .map(drop),
            SourceCommand::Delete(id) => self.datasources.delete(id),
            SourceCommand::Refresh(id) => self.datasources.refresh_now(id),
            SourceCommand::SetInput(id, key, value) => self.datasources.set_input(id, key, value),
            SourceCommand::SetInterval(id, duration) => {
                self.datasources.set_refresh_interval(id, duration)
            }
        }
    }

    pub(in crate::app) fn source_definition_revision(&self) -> u64 {
        self.datasources.definition_revision()
    }

    pub(in crate::app) fn source_icons(&self) -> impl Iterator<Item = (&str, &IconSpec)> {
        self.datasources.icon_specs()
    }

    pub(in crate::app) fn report_source_icons(
        &mut self,
        results: Vec<(String, Result<(), String>)>,
    ) {
        for (id, result) in results {
            self.datasources.report_icon_result(&id, result);
        }
    }
}
