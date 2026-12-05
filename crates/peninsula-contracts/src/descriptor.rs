use super::{ExtensionId, SettingSchema};
use crate::view::{RefreshHint, WidgetBounds};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ContributionKind {
    Widget,
    Capsule,
    Notification,
    BackgroundService,
    EventHandler,
    MascotExpression,
    Prompt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Capability {
    View,
    Action,
    Event,
    Schedule,
    Prompt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContributionDescriptor {
    pub id: ExtensionId,
    pub kind: ContributionKind,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Presentation hierarchy within the owning extension, independent of settings UI.
    #[serde(default)]
    pub group_path: Vec<String>,
    pub icon: String,
    pub default_enabled: bool,
    pub default_order: u32,
    pub size_hint: [f32; 2],
    #[serde(default)]
    pub widget_bounds: WidgetBounds,
    #[serde(default)]
    pub refresh_hint: RefreshHint,
    pub settings_version: u32,
    pub settings: Vec<SettingSchema>,
    pub capabilities: Vec<Capability>,
    pub schema_version: u32,
    pub version: String,
    pub requires_setup: bool,
    #[serde(default)]
    pub execution_policy: ExecutionPolicy,
    #[serde(default)]
    pub dependencies: Vec<ExtensionId>,
    #[serde(default)]
    pub events: Vec<super::Event>,
}

impl ContributionDescriptor {
    pub fn builtin(
        id: &'static str,
        kind: ContributionKind,
        title: &'static str,
        icon: &'static str,
        default_enabled: bool,
        default_order: u32,
    ) -> Self {
        Self::new(
            ExtensionId::builtin(id),
            kind,
            title,
            icon,
            default_enabled,
            default_order,
        )
    }

    pub fn new(
        id: ExtensionId,
        kind: ContributionKind,
        title: impl Into<String>,
        icon: impl Into<String>,
        default_enabled: bool,
        default_order: u32,
    ) -> Self {
        Self {
            id,
            kind,
            title: title.into(),
            description: String::new(),
            group_path: vec![],
            icon: icon.into(),
            default_enabled,
            default_order,
            size_hint: [0.0, 0.0],
            widget_bounds: WidgetBounds::default(),
            refresh_hint: RefreshHint::OnInvalidation,
            settings_version: 1,
            settings: vec![],
            capabilities: match kind {
                ContributionKind::Notification
                | ContributionKind::EventHandler
                | ContributionKind::MascotExpression => vec![Capability::Event],
                ContributionKind::Prompt => vec![Capability::Prompt],
                ContributionKind::BackgroundService => vec![Capability::Schedule],
                ContributionKind::Widget | ContributionKind::Capsule => {
                    vec![Capability::View, Capability::Action]
                }
            },
            schema_version: 1,
            version: env!("CARGO_PKG_VERSION").into(),
            requires_setup: false,
            execution_policy: ExecutionPolicy::EventDriven,
            dependencies: vec![],
            events: vec![],
        }
    }

    pub fn with_group(mut self, path: Vec<String>) -> Self {
        self.group_path = path;
        self
    }

    pub fn with_size_hint(mut self, width: f32, height: f32) -> Self {
        self.size_hint = [width, height];
        self
    }

    pub fn with_widget_bounds(mut self, bounds: WidgetBounds) -> Self {
        self.widget_bounds = bounds;
        self
    }

    pub fn with_settings(mut self, version: u32, settings: Vec<SettingSchema>) -> Self {
        self.settings_version = version;
        self.settings = settings;
        self
    }

    pub fn with_capabilities(mut self, capabilities: Vec<Capability>) -> Self {
        self.capabilities = capabilities;
        self
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn with_execution_policy(mut self, policy: ExecutionPolicy) -> Self {
        self.execution_policy = policy;
        self
    }

    pub fn with_dependency(mut self, resource: ExtensionId) -> Self {
        self.dependencies.push(resource);
        self
    }

    pub fn with_setup(mut self, requires_setup: bool) -> Self {
        self.requires_setup = requires_setup;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ExecutionPolicy {
    #[default]
    EventDriven,
    Interval(std::time::Duration),
    WhenVisible,
    OnEnable,
}

/// One business module owns every UI, task, notification and expression contribution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionDescriptor {
    pub id: ExtensionId,
    pub name: String,
    pub version: String,
    pub description: String,
    pub icon: String,
    pub category: String,
    pub default_enabled: bool,
    pub default_order: u32,
    pub contributions: Vec<ContributionDescriptor>,
    pub settings_version: u32,
    pub settings: Vec<SettingSchema>,
    pub execution_policy: ExecutionPolicy,
}
impl ExtensionDescriptor {
    pub fn with_runtime_contributions(
        mut self,
        service: bool,
        events: bool,
        expressions: &[crate::mascot::MascotExpression],
    ) -> Self {
        let service = service
            && !self
                .contributions
                .iter()
                .any(|c| c.kind == ContributionKind::BackgroundService);
        let mut add = |local: &str, kind: ContributionKind, name: &str| {
            self.contributions.push(ContributionDescriptor {
                id: ExtensionId::new(format!("{}/{}", self.id, local))
                    .unwrap_or_else(|_| self.id.clone()),
                kind,
                title: name.into(),
                description: String::new(),
                group_path: vec![],
                icon: self.icon.clone(),
                default_enabled: true,
                default_order: 0,
                size_hint: [0.0, 0.0],
                widget_bounds: Default::default(),
                refresh_hint: Default::default(),
                settings_version: 1,
                settings: vec![],
                capabilities: vec![],
                schema_version: 1,
                version: self.version.clone(),
                requires_setup: false,
                execution_policy: ExecutionPolicy::EventDriven,
                dependencies: vec![],
                events: vec![],
            });
        };
        if service {
            add(
                "service.background",
                ContributionKind::BackgroundService,
                "后台服务",
            );
        }
        if events {
            add("event.handler", ContributionKind::EventHandler, "事件订阅");
        }
        for expression in expressions {
            add(
                &format!("expression.{}", expression.id),
                ContributionKind::MascotExpression,
                &expression.name,
            );
        }
        self
    }
    pub fn builtin(
        id: &'static str,
        name: &str,
        description: &str,
        contributions: Vec<ContributionDescriptor>,
    ) -> Self {
        Self {
            id: ExtensionId::builtin(id),
            name: name.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: description.into(),
            icon: contributions
                .first()
                .map_or_else(|| "extension".into(), |c| c.icon.clone()),
            category: "内置".into(),
            default_enabled: contributions.iter().any(|c| c.default_enabled),
            default_order: contributions.first().map_or(0, |c| c.default_order),
            contributions,
            settings_version: 1,
            settings: vec![],
            execution_policy: ExecutionPolicy::Interval(std::time::Duration::from_millis(250)),
        }
    }
    pub fn with_settings(mut self, version: u32, settings: Vec<SettingSchema>) -> Self {
        self.settings_version = version;
        self.settings = settings;
        self
    }
}
