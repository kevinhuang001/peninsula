use crate::{ExtensionId, ViewNode};

/// Runtime visibility is evaluated separately from the user's Capsule preference.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CapsuleVisibility {
    #[default]
    Visible,
    Hidden,
}

/// A Widget with a hidden runtime state is omitted from both the carousel and dashboard.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WidgetVisibility {
    #[default]
    Visible,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CapsuleView {
    /// Preference key for a capsule component. One extension can provide
    /// multiple components under its own extension ID.
    pub id: ExtensionId,
    pub source_extension_id: ExtensionId,
    pub content: ViewNode,
    #[serde(default)]
    pub visibility: CapsuleVisibility,
    pub min_width: f32,
    pub preferred_width: f32,
    /// Grow to the measured content width instead of compressing this item.
    #[serde(default)]
    pub fit_width: bool,
    pub priority: i32,
    pub tooltip: Option<String>,
}

/// A one-shot, exclusive Capsule presentation. The host queues prompts in the
/// order it receives them and restores ordinary Capsule items when the queue
/// becomes empty.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prompt {
    pub source_extension_id: ExtensionId,
    pub contribution_id: ExtensionId,
    pub content: ViewNode,
    pub duration: std::time::Duration,
    pub min_width: f32,
    pub preferred_width: f32,
    /// Independently positioned content on the whole capsule surface. An empty
    /// list keeps the original centered `content` presentation.
    #[serde(default)]
    pub layers: Vec<PromptLayer>,
    /// Optional color for the host's animated ambient light and outline.
    #[serde(default)]
    pub accent: Option<[u8; 3]>,
}

/// A Prompt layer occupies a fractional rectangle of the capsule, including
/// its end caps. Motion on the layer's ViewNode is independent of its position.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PromptLayer {
    pub frame: [f32; 4], // left, top, width, height; each in 0..=1
    pub content: ViewNode,
}

impl PromptLayer {
    pub fn new(frame: [f32; 4], content: ViewNode) -> Self {
        Self { frame, content }
    }
}

impl Prompt {
    pub fn new(
        source_extension_id: ExtensionId,
        contribution_id: ExtensionId,
        content: ViewNode,
        duration: std::time::Duration,
    ) -> Self {
        Self {
            source_extension_id,
            contribution_id,
            content,
            duration,
            min_width: 112.0,
            preferred_width: 152.0,
            layers: Vec::new(),
            accent: None,
        }
    }

    pub fn with_width(mut self, min_width: f32, preferred_width: f32) -> Self {
        self.min_width = min_width.max(1.0);
        self.preferred_width = preferred_width.max(self.min_width);
        self
    }

    pub fn with_layers(mut self, layers: Vec<PromptLayer>) -> Self {
        self.layers = layers;
        self
    }

    pub fn with_accent(mut self, accent: [u8; 3]) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn capsule_view(&self) -> CapsuleView {
        CapsuleView {
            id: self.contribution_id.clone(),
            source_extension_id: self.source_extension_id.clone(),
            content: self.content.clone(),
            visibility: CapsuleVisibility::Visible,
            min_width: self.min_width,
            preferred_width: self.preferred_width,
            fit_width: false,
            priority: 0,
            tooltip: None,
        }
    }
}
