//! Serializable extension UI contract. All dimensions are in logical points.
mod layout;
pub use layout::{
    Align, AutoFlow, Columns, ContextMenuAction, Flow, Grid, Justify, Placement, Size, SizeSpec,
    Table, TableColumn, TableRowMenu, Track,
};
mod style;
pub use style::{
    AccentShade, ChartKind, ColorSpec, ControlKind, FillDirection, FontSize, FontWeight, IconStyle,
    ImageFit, LineChartPoint, Paint, RasterImage, RingStyle, Shadow, Style, SvgStyle, TextStyle,
};

use crate::Action;
use serde::{Deserialize, Serialize};

mod animation;
mod capsule;
pub use animation::{
    Easing, Keyframe, Motion, MotionProperty, MotionTrack, Playback, Repeat, SpriteFrame,
    SpriteSequence, Trigger, ValueMapping, ValueTransition,
};
pub use capsule::{Capsule, CapsuleLayout};

/// Generous host width for content-fitted, single-line surfaces (logical points).
pub const MAX_CONTENT_WIDTH: f32 = 4096.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidgetView {
    pub root: ViewNode,
    pub preferred_size: [f32; 2],
    #[serde(default)]
    pub bounds: WidgetBounds,
    #[serde(default)]
    pub refresh_hint: RefreshHint,
}

impl WidgetView {
    pub fn new(root: ViewNode, preferred_size: [f32; 2]) -> Self {
        Self {
            root,
            preferred_size,
            bounds: WidgetBounds::default(),
            refresh_hint: RefreshHint::OnInvalidation,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum RefreshHint {
    #[default]
    OnInvalidation,
    EverySecond,
    Static,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetBounds {
    pub min: [f32; 2],
    pub max: [Option<f32>; 2],
    pub resizable: bool,
    /// Measure the root and use its natural width, up to the host limit.
    pub fit_width: bool,
    /// Measure the root at the resolved widget width and use its natural height.
    pub fit_height: bool,
    pub overflow: Overflow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Overflow {
    #[default]
    Clip,
    Scroll(ScrollAxes),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ScrollAxes {
    Horizontal,
    Vertical,
    Both,
}

impl ScrollAxes {
    pub fn axes(self) -> [bool; 2] {
        [self != Self::Vertical, self != Self::Horizontal]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewNode {
    pub kind: Node,
    #[serde(default)]
    pub size: SizeSpec,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub placement: Placement,
    #[serde(default)]
    pub clip: bool,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_fit: Option<ImageFit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    #[serde(skip)]
    CoreMascot(crate::mascot::MascotPose),
    Capsule(Box<Capsule>),
    Motion {
        motion: Box<Motion>,
        child: Box<ViewNode>,
    },
    Row(Flow, Vec<ViewNode>),
    Column(Flow, Vec<ViewNode>),
    Wrap(Flow, Vec<ViewNode>),
    Grid(Grid, Vec<ViewNode>),
    Table(Table),
    /// Children are painted in declaration order, back to front.
    Stack([Align; 2], Vec<ViewNode>),
    Container(Box<ViewNode>),
    Scroll(ScrollAxes, Box<ViewNode>),
    Text {
        text: String,
        text_style: TextStyle,
    },
    Icon {
        name: String,
        icon_style: IconStyle,
    },
    /// Key of a host-registered texture.
    Image {
        asset: String,
    },
    Svg {
        /// Key of a host-registered SVG resource.
        asset: String,
        #[serde(default)]
        svg_style: SvgStyle,
    },
    RasterImage(RasterImage),
    SpriteSequence(SpriteSequence),
    SegmentedIndicator {
        segments: u8,
        fraction: f32,
        gap: f32,
        direction: FillDirection,
        inactive: ColorSpec,
    },
    Sprite {
        frames: Vec<String>,
        frame_ms: u32,
    },
    Metric {
        label: String,
        value: String,
        unit: String,
    },
    Badge(String),
    Divider {
        vertical: bool,
    },
    Spacer,
    TextInput {
        key: String,
        value: String,
        hint: String,
    },
    PasswordInput {
        key: String,
        value: String,
        hint: String,
    },
    Slider {
        fraction: f32,
        label: String,
        action: String,
        enabled: bool,
    },
    ProgressBar {
        fraction: f32,
        label: String,
        #[serde(default)]
        marker: bool,
    },
    ProgressRing {
        fraction: f32,
        label: String,
        stroke: f32,
        text_style: TextStyle,
        #[serde(default)]
        ring_style: RingStyle,
    },
    Sparkline(Vec<f32>),
    RangeChart {
        labels: Vec<String>,
        high: Vec<f32>,
        low: Vec<f32>,
        unit: String,
    },
    LineChart {
        points: Vec<LineChartPoint>,
        unit: String,
    },
    Chart {
        kind: ChartKind,
        values: Vec<f32>,
    },
    Gauge {
        fraction: f32,
        label: String,
    },
    Control {
        kind: ControlKind,
        label: String,
        action: Action,
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<String>,
    },
    /// Interactive wrapper for a composed action, e.g. a notification body.
    ActionArea {
        action: Action,
        label: String,
        content: Box<ViewNode>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context_menu: Option<ContextMenuAction>,
    },
}

impl ViewNode {
    pub fn new(kind: Node) -> Self {
        Self {
            kind,
            size: SizeSpec::default(),
            style: Style::default(),
            placement: Placement::default(),
            clip: false,
            key: None,
            image_fit: None,
        }
    }
    pub fn capsule(leading: Self, content: Self, layout: CapsuleLayout) -> Self {
        Self::new(Node::Capsule(Box::new(Capsule {
            leading,
            content,
            layout,
        })))
    }
    pub fn motion(self, motion: Motion) -> Self {
        Self::new(Node::Motion {
            motion: Box::new(motion),
            child: Box::new(self),
        })
    }
    pub fn svg(asset: impl Into<String>, size: f32) -> Self {
        Self::new(Node::Svg {
            asset: asset.into(),
            svg_style: SvgStyle::default(),
        })
        .sized(Size::Fixed(size), Size::Fixed(size))
    }
    pub fn row(children: Vec<Self>, flow: Flow) -> Self {
        Self::new(Node::Row(flow, children))
    }
    pub fn column(children: Vec<Self>, flow: Flow) -> Self {
        Self::new(Node::Column(flow, children))
    }
    pub fn text(text: impl Into<String>, text_style: TextStyle) -> Self {
        Self::new(Node::Text {
            text: text.into(),
            text_style,
        })
    }
    pub fn icon(name: impl Into<String>, size: f32) -> Self {
        Self::new(Node::Icon {
            name: name.into(),
            icon_style: IconStyle {
                size,
                ..Default::default()
            },
        })
    }
    pub fn button(label: impl Into<String>, action: Action) -> Self {
        Self::new(Node::Control {
            kind: ControlKind::Button,
            label: label.into(),
            action,
            enabled: true,
            icon: None,
        })
    }
    /// Core-owned primary action appearance; keeps buttons in sync with accent settings.
    pub fn primary_button(label: impl Into<String>, action: Action) -> Self {
        Self::button(label, action).styled(Style {
            normal: Paint {
                foreground: Some(ColorSpec::OnAccent),
                background: Some(ColorSpec::Accent),
                ..Default::default()
            },
            hovered: Paint {
                foreground: Some(ColorSpec::OnAccent),
                background: Some(ColorSpec::Accent),
                ..Default::default()
            },
            pressed: Paint {
                foreground: Some(ColorSpec::OnAccent),
                background: Some(ColorSpec::Accent),
                opacity: Some(0.85),
                ..Default::default()
            },
            ..Default::default()
        })
    }
    pub fn subtle_button(label: impl Into<String>, action: Action) -> Self {
        Self::button(label, action).styled(Style {
            normal: Paint {
                foreground: Some(ColorSpec::OnAccentSubtle),
                background: Some(ColorSpec::AccentSubtle),
                ..Default::default()
            },
            hovered: Paint {
                foreground: Some(ColorSpec::OnAccent),
                background: Some(ColorSpec::Accent),
                ..Default::default()
            },
            pressed: Paint {
                foreground: Some(ColorSpec::OnAccent),
                background: Some(ColorSpec::Accent),
                opacity: Some(0.82),
                ..Default::default()
            },
            ..Default::default()
        })
    }
    pub fn ring(
        fraction: f32,
        label: impl Into<String>,
        diameter: f32,
        stroke: f32,
        font_scale: f32,
    ) -> Self {
        Self::new(Node::ProgressRing {
            fraction,
            label: label.into(),
            stroke,
            ring_style: RingStyle::default(),
            text_style: TextStyle {
                font_size: FontSize::Relative(font_scale),
                ..Default::default()
            },
        })
        .sized(Size::Fixed(diameter), Size::Fixed(diameter))
    }
    pub fn sized(mut self, width: Size, height: Size) -> Self {
        self.size.width = width;
        self.size.height = height;
        self
    }
    pub fn color(mut self, color: ColorSpec) -> Self {
        self.style.normal.foreground = Some(color);
        self
    }
    pub fn styled(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

#[cfg(test)]
mod accent_contract_tests;
