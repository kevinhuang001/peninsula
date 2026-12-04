use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum AccentShade {
    S50,
    S100,
    S200,
    S300,
    S400,
    S500,
    S600,
    S700,
    S800,
    S900,
    S950,
}

impl AccentShade {
    pub const fn index(self) -> usize {
        match self {
            Self::S50 => 0,
            Self::S100 => 1,
            Self::S200 => 2,
            Self::S300 => 3,
            Self::S400 => 4,
            Self::S500 => 5,
            Self::S600 => 6,
            Self::S700 => 7,
            Self::S800 => 8,
            Self::S900 => 9,
            Self::S950 => 10,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ColorSpec {
    #[default]
    PrimaryText,
    SecondaryText,
    MutedText,
    DisabledText,
    PlaceholderText,
    Surface,
    DisabledSurface,
    SurfaceVariant,
    Accent,
    OnAccent,
    AccentSubtle,
    OnAccentSubtle,
    AccentShade(AccentShade),
    Border,
    Success,
    Warning,
    Danger,
    Info,
    Cyan,
    Violet,
    Transparent,
    Rgba {
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    },
}

impl ColorSpec {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::Rgba { r, g, b, a: 255 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub color: ColorSpec,
    pub offset: [i8; 2],
    pub blur: u8,
    pub spread: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paint {
    pub foreground: Option<ColorSpec>,
    pub background: Option<ColorSpec>,
    pub border_color: Option<ColorSpec>,
    pub border_width: Option<f32>,
    pub corner_radius: Option<f32>,
    pub opacity: Option<f32>,
    pub shadow: Option<Shadow>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub normal: Paint,
    pub hovered: Paint,
    pub pressed: Paint,
    pub disabled: Paint,
    /// Left, top, right, bottom.
    pub padding: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FontSize {
    Small,
    #[default]
    Body,
    Title,
    Heading,
    /// Proportional to Body text (1.0 = Body, 1.5 = 150%).
    Relative(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FontWeight {
    #[default]
    Normal,
    Bold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub font_size: FontSize,
    pub font_weight: FontWeight,
    pub align: Align,
    pub line_height: Option<f32>,
    pub wrap: bool,
    /// Maximum visible rows when wrapping, with an ellipsis on the final row.
    pub max_lines: Option<usize>,
    pub monospace: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct IconStyle {
    pub size: f32,
    pub color: Option<ColorSpec>,
    pub alignment: [Align; 2],
}

impl Default for IconStyle {
    fn default() -> Self {
        Self {
            size: 16.0,
            color: None,
            alignment: [Align::Center; 2],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ControlKind {
    Button,
    Toggle { checked: bool },
    Link,
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChartKind {
    Line,
    Bar,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineChartPoint {
    pub label: String,
    pub value: Option<f32>,
    pub image: Option<String>,
    pub tooltip: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RasterImage {
    pub size: [u16; 2],
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SvgStyle {
    pub fit: ImageFit,
    pub fill: Option<ColorSpec>,
    pub stroke: Option<ColorSpec>,
    pub stroke_width: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FillDirection {
    #[default]
    LeftToRight,
    RightToLeft,
    BottomToTop,
    TopToBottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RingStyle {
    pub track: ColorSpec,
    /// Radians measured clockwise from the positive x-axis.
    pub start_angle: f32,
    pub clockwise: bool,
}

impl Default for RingStyle {
    fn default() -> Self {
        Self {
            track: ColorSpec::Border,
            start_angle: -std::f32::consts::FRAC_PI_2,
            clockwise: true,
        }
    }
}
