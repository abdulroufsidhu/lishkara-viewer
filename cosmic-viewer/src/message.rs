// SPDX-License-Identifier: GPL-3.0-only

use cosmic::{
    iced::{
        Size,
        alignment::Horizontal,
        keyboard::{Key, Modifiers},
        widget::scrollable::Viewport,
    },
    widget::{ToastId, color_picker::ColorPickerUpdate, segmented_button},
};
use smol_str::SmolStr;
use std::{path::PathBuf, sync::Arc};
use trash::TrashItem;
use viewer_canvas::CanvasMessage;
use viewer_config::AppTheme;
use viewer_tools::{
    annotate::{AnnotateColor, AnnotateTool},
    crop::CropRatio,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMessage {
    About,
    ImageDetails,
    Settings,
}

#[derive(Debug, Clone)]
pub enum WallpaperTarget {
    All,
    Output(String),
}

/// A user's choice in the unsaved-edits prompt shown when leaving a dirty image.
#[derive(Debug, Clone, Copy)]
pub enum UnsavedChoice {
    Save,
    SaveAs,
    Discard,
    Cancel,
}

#[derive(Debug, Clone)]
pub enum ViewerMessage {
    AppTheme(AppTheme),
    LiveText(LiveTextMessage),
    Enhance(EnhanceMessage),
    Ai(AiMessage),
    Erase(EraseMessage),
    Copy,
    CopyToClipboard,
    CopyFilePath,
    Cut,
    HoverItem(Option<usize>),
    LaunchUrl(String),
    NavScroll(Viewport),
    Open(PathBuf),
    OpenFileDialog,
    OpenFolderDialog,
    OpenRecent(usize),
    OpenContaining,
    Paste,
    Save,
    SaveAs,
    SavedAs(PathBuf),
    SetWallpaper,
    SetWallpaperOn(PathBuf, WallpaperTarget),
    ShowNavbar(bool),
    CloseWallpaperDialog,
    WallpaperResult(Result<(), String>),
    CloseToast(ToastId),
    MoveToTrash,
    UndoTrash(ToastId, Arc<[PathBuf]>),
    UndoTrashStart(Vec<TrashItem>),
    TrashResult(Result<(), String>),
    Cancelled,
    Quit,
    CloseRequested,
    Unsaved(UnsavedChoice),
    Nav(NavMessage),
    WindowResized(Size),
    KeyPressed(Key, Modifiers, Option<SmolStr>),
    Image(ImageMessage),
    Context(ContextMessage),
    Canvas(CanvasMessage),
    Edit(EditMessage),
    Surface(cosmic::surface::Action<ViewerMessage>),
    WatcherEvent(crate::watcher::WatcherEvent),
    WatcherRescan,
    TextPaste(String),
}

#[derive(Debug, Clone)]
pub enum NavMessage {
    ScanComplete(PathBuf, Vec<PathBuf>, Option<PathBuf>),
    DirectoryRefreshed(Vec<PathBuf>),
    NavThumbnailShow(usize),
    NavThumbnailHide(usize),
    GridActivate(usize),
    GridFocus(usize),
    GridScroll(f32),
}

#[derive(Debug, Clone)]
pub enum ImageMessage {
    // path, width, height (handle is in cache)
    ThumbnailReady(PathBuf, u32, u32),
    ImageReady(PathBuf),
    LoadError(PathBuf),
}

#[derive(Debug, Clone)]
pub enum ViewportMessage {
    ZoomIn,
    ZoomOut,
    FitToView,
    Fullscreen,
}

/// Lishkara's AI features: turned on or off in Lishkara AI Settings.
#[derive(Debug, Clone, Copy)]
pub enum AiFeature {
    LiveText,
    Enhance,
}

#[derive(Debug, Clone, Copy)]
pub enum AiMessage {
    /// See whether a feature was turned on or off.
    Check,
    /// A feature that's off was pressed: say so.
    Off(AiFeature),
    /// Open Lishkara AI Settings.
    OpenSettings,
}

/// Enhance (Lishkara): improve the picture on this computer.
#[derive(Debug, Clone)]
pub enum EnhanceMessage {
    /// Open or close the Enhance menu.
    Popup,
    Run(EnhanceKind),
    /// How far request number .0 has got, 0–1.
    Progress(u64, f32),
    /// The result for request number .0.
    Done(u64, Result<image::DynamicImage, String>),
    /// The subject, cut out (a PNG), for request number .0: to the clipboard.
    Copied(u64, Result<Vec<u8>, String>),
    /// Show the picture as it was before the last enhance (while held).
    Compare(bool),
}

#[derive(Debug, Clone, Copy)]
pub enum EnhanceKind {
    /// Brighten and balance (no model).
    Auto,
    /// 2× or 4× bigger and sharper (AI).
    Upscale(u32),
    /// Same size, noise and JPEG blocks removed (AI).
    Clean,
    /// Blur everything but the main person or thing (AI).
    Blur,
    /// Copy the main person or thing without its background (AI).
    Cutout,
    /// Fill in the painted area (AI); the mask comes from the brush.
    Erase,
}

/// Object eraser (Lishkara): paint over what to remove.
#[derive(Debug, Clone, Copy)]
pub enum EraseMessage {
    /// Start painting (from the Enhance menu).
    Start,
    /// Brush size, as a share of the picture's long side.
    Size(f32),
    /// Take back the last stroke.
    UndoStroke,
    Cancel,
    /// Erase what is painted.
    Go,
}

/// Live Text (Lishkara): select and copy the text in the image.
#[derive(Debug, Clone)]
pub enum LiveTextMessage {
    /// Open the focused Live Text mode.
    Start,
    /// Read the image now, if request number .0 is still the latest.
    Begin(u64),
    /// The words found, for request number .0.
    Words(u64, Result<Vec<viewer_tools::live_text::Word>, String>),
    SelectAll,
    Copy,
    /// Leave the focused mode.
    Done,
    /// A press away from the text: clear the selection.
    Missed,
}

#[derive(Debug, Clone)]
pub enum EditMessage {
    Annotate,
    AnnotateCancel,
    AnnotateApply,
    AnnotateTool(AnnotateTool),
    AnnotateColor(AnnotateColor),
    AnnotateStroke(usize),
    CropRatioPopupToggle,
    Crop,
    CropApply,
    CropCancel,
    CropRatio(CropRatio),
    RotateLeft,
    RotateRight,
    ShapePopupOpen,
    ShapePopupClose,
    StrokePopupToggle,
    ColorPicker(ColorPickerUpdate),
    TextBold,
    TextItalic,
    TextUnderline,
    TextFontSize(usize),
    TextFontFamily(usize),
    TextAlignment(Horizontal),
    TextStyleActivated(segmented_button::Entity),
    TextAlignActivated(segmented_button::Entity),
    TextApply,
    TextCancel,
    ToggleTextFormatMenu,
    ToggleMoveMode,
    Undo,
    Redo,
    RevertAll,
}
