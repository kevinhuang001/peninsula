use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Size {
    #[default]
    Auto,
    Fixed(f32),
    Fill(f32),
    /// 0.0–1.0, relative to the parent's inner area.
    Percent(f32),
    MinMax {
        min: f32,
        max: f32,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SizeSpec {
    pub width: Size,
    pub height: Size,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub aspect_ratio: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Align {
    Start,
    #[default]
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow {
    pub gap: Option<f32>,
    pub line_gap: Option<f32>,
    pub align: Align,
    pub justify: Justify,
    pub wrap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Track {
    Auto,
    Fixed(f32),
    Fraction(f32),
    MinMax { min: f32, max: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Columns {
    Tracks(Vec<Track>),
    AutoFit {
        min_item_width: f32,
        max_columns: usize,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum AutoFlow {
    #[default]
    Row,
    Column,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub columns: Columns,
    pub rows: Vec<Track>,
    pub column_gap: Option<f32>,
    pub row_gap: Option<f32>,
    pub auto_flow: AutoFlow,
}

impl Grid {
    pub fn new(columns: Columns) -> Self {
        Self {
            columns,
            rows: vec![],
            column_gap: None,
            row_gap: None,
            auto_flow: AutoFlow::Row,
        }
    }
}

/// A table has one shared set of columns for its header and all rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub columns: Vec<TableColumn>,
    /// Cells follow column order. An omitted cell is empty.
    pub rows: Vec<Vec<ViewNode>>,
    /// Optional right-click action for each row, in the same order as the cells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_menus: Vec<Option<TableRowMenu>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableRowMenu {
    pub title: String,
    pub label: String,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContextMenuAction {
    pub title: String,
    pub label: String,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableColumn {
    pub title: String,
    /// Relative share of the width available for cells.
    pub weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_align: Option<Align>,
}

impl TableColumn {
    pub fn new(title: impl Into<String>, weight: f32) -> Self {
        Self {
            title: title.into(),
            weight,
            header_align: None,
        }
    }

    pub fn with_header_align(mut self, align: Align) -> Self {
        self.header_align = Some(align);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub column: Option<usize>,
    pub row: Option<usize>,
    /// Zero is treated as one.
    pub column_span: usize,
    pub row_span: usize,
}
