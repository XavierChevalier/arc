//! The roles of Chromium in the vocabulary of `accesskit`, which comes from there.

use accesskit::Role;

/// What the name of a role means. What has none of ours is a container: its content still counts.
pub(super) fn role(name: &str) -> Role {
    controls(name)
        .or_else(|| text(name))
        .or_else(|| structure(name))
        .or_else(|| data(name))
        .unwrap_or(Role::GenericContainer)
}

fn controls(name: &str) -> Option<Role> {
    Some(match name {
        "button" | "toggleButton" | "popUpButton" => Role::Button,
        "checkBox" => Role::CheckBox,
        "colorWell" => Role::ColorWell,
        "comboBoxGrouping" | "textFieldWithComboBox" => Role::EditableComboBox,
        "comboBoxMenuButton" | "comboBoxSelect" => Role::ComboBox,
        "date" => Role::DateInput,
        "dateTime" => Role::DateTimeInput,
        "disclosureTriangle" | "disclosureTriangleGrouped" => Role::DisclosureTriangle,
        "inputTime" => Role::TimeInput,
        "link" => Role::Link,
        "listBox" => Role::ListBox,
        "listBoxOption" => Role::ListBoxOption,
        "menu" => Role::Menu,
        "menuBar" => Role::MenuBar,
        "menuItem" => Role::MenuItem,
        "menuItemCheckBox" => Role::MenuItemCheckBox,
        "menuItemRadio" => Role::MenuItemRadio,
        "menuListOption" => Role::MenuListOption,
        "menuListPopup" => Role::MenuListPopup,
        "meter" => Role::Meter,
        "progressIndicator" => Role::ProgressIndicator,
        "radioButton" => Role::RadioButton,
        "radioGroup" => Role::RadioGroup,
        "scrollBar" => Role::ScrollBar,
        "searchBox" => Role::SearchInput,
        "slider" => Role::Slider,
        "spinButton" => Role::SpinButton,
        "splitter" => Role::Splitter,
        "switch" => Role::Switch,
        "tab" => Role::Tab,
        "tabList" => Role::TabList,
        "tabPanel" => Role::TabPanel,
        "textField" => Role::TextInput,
        "toolbar" => Role::Toolbar,
        "tooltip" => Role::Tooltip,
        "tree" => Role::Tree,
        "treeItem" => Role::TreeItem,
        _ => return None,
    })
}

fn text(name: &str) -> Option<Role> {
    Some(match name {
        "abbr" => Role::Abbr,
        "blockquote" => Role::Blockquote,
        "code" => Role::Code,
        "contentDeletion" => Role::ContentDeletion,
        "contentInsertion" => Role::ContentInsertion,
        "emphasis" => Role::Emphasis,
        "heading" => Role::Heading,
        "labelText" | "staticText" => Role::Label,
        "legend" => Role::Legend,
        "lineBreak" => Role::LineBreak,
        "mark" => Role::Mark,
        "math" | "mathMLMath" => Role::Math,
        "paragraph" => Role::Paragraph,
        "strong" => Role::Strong,
        "suggestion" => Role::Suggestion,
        "time" => Role::Time,
        _ => return None,
    })
}

fn structure(name: &str) -> Option<Role> {
    Some(match name {
        "alert" => Role::Alert,
        "alertDialog" => Role::AlertDialog,
        "application" => Role::Application,
        "article" => Role::Article,
        "audio" => Role::Audio,
        "banner" | "header" => Role::Banner,
        "canvas" => Role::Canvas,
        "comment" => Role::Comment,
        "complementary" => Role::Complementary,
        "contentInfo" | "footer" => Role::ContentInfo,
        "details" => Role::Details,
        "dialog" => Role::Dialog,
        "document" => Role::Document,
        "embeddedObject" => Role::EmbeddedObject,
        "feed" => Role::Feed,
        "figcaption" => Role::FigureCaption,
        "figure" => Role::Figure,
        "form" => Role::Form,
        "graphicsDocument" => Role::GraphicsDocument,
        "graphicsObject" => Role::GraphicsObject,
        "graphicsSymbol" => Role::GraphicsSymbol,
        "group" => Role::Group,
        "iframe" => Role::Iframe,
        "iframePresentational" => Role::IframePresentational,
        "image" => Role::Image,
        "log" => Role::Log,
        "main" => Role::Main,
        "marquee" => Role::Marquee,
        "navigation" => Role::Navigation,
        "note" | "footnote" => Role::Note,
        "pdfRoot" => Role::PdfRoot,
        "pluginObject" => Role::PluginObject,
        "region" => Role::Region,
        "rootWebArea" => Role::RootWebArea,
        "search" => Role::Search,
        "section" => Role::Section,
        "sectionFooter" => Role::SectionFooter,
        "sectionHeader" => Role::SectionHeader,
        "status" => Role::Status,
        "svgRoot" => Role::SvgRoot,
        "timer" => Role::Timer,
        "video" => Role::Video,
        _ => return None,
    })
}

fn data(name: &str) -> Option<Role> {
    Some(match name {
        "caption" => Role::Caption,
        "cell" => Role::Cell,
        "columnHeader" => Role::ColumnHeader,
        "definition" | "descriptionListDetail" => Role::Definition,
        "descriptionList" => Role::DescriptionList,
        "grid" => Role::Grid,
        "gridCell" => Role::GridCell,
        "layoutTable" => Role::LayoutTable,
        "layoutTableCell" => Role::LayoutTableCell,
        "layoutTableRow" => Role::LayoutTableRow,
        "list" => Role::List,
        "listItem" => Role::ListItem,
        "listMarker" => Role::ListMarker,
        "row" => Role::Row,
        "rowGroup" => Role::RowGroup,
        "rowHeader" => Role::RowHeader,
        "table" => Role::Table,
        "term" | "descriptionListTerm" => Role::Term,
        "treeGrid" => Role::TreeGrid,
        _ => return None,
    })
}
