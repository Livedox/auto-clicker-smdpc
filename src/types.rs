use std::time::Duration;
use monio::{Button, Key};

#[derive(Clone, Debug)]
pub enum Action {
    KeyDown(Key),
    KeyUp(Key),
    MouseMove { x: f64, y: f64, dragging: bool },
    MouseDown { button: Button, x: f64, y: f64 },
    MouseUp { button: Button, x: f64, y: f64 },
}


#[derive(Clone, Debug)]
pub struct RecordedStep {
    pub delay: Duration,
    pub action: Action,
}


#[derive(Copy, Clone, PartialEq, Eq)]
pub enum ActiveScreen {
    MainForm,
    RecordPreview,
}


#[derive(Copy, Clone, PartialEq, Eq)]
pub enum ClickActionType {
    Single,
    Double,
    Hold,
}

impl ClickActionType {
    pub fn next(self) -> Self {
        match self {
            Self::Single => Self::Double,
            Self::Double => Self::Hold,
            Self::Hold => Self::Single,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Single => "Single ▼",
            Self::Double => "Double ▼",
            Self::Hold => "Hold ▼",
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum HotkeySlot {
    None,
    StartStopMain,
    RecordToggle,
    PlayLive,
    PreviewToggle,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum TargetAction {
    Hours,
    Mins,
    Secs,
    Millis,
    RandomIntervalCheck,
    RandomIntervalMs,
    InputDevice,
    MouseButton,
    ClickType,
    RepeatModeCount,
    RepeatCount,
    RepeatModeUntilStopped,
    CursorCurrent,
    CursorPick,
    PickLocationBtn,
    CursorX,
    CursorY,
    RandomPosCheck,
    RandomPosPx,
    WindowGuardCheck,
    StartBtn,
    StopBtn,
    SelectHotkeyMain,
    SelectHotkeyRec,
    SelectHotkeyPlay,
    SelectHotkeyPrev,
    OpenRecorderBtn,
    VirtualKey(usize),
    ToggleRecordBtn,
    StartPreviewBtn,
    PausePreviewBtn,
    StepBackBtn,
    StepForwardBtn,
    PlayLiveBtn,
    MacroLoopModeRadio,
    MacroLoopCountInput,
    FilterMouseCheck,
    FilterKeyCheck,
    ClearMacroBtn,
    BackToMainBtn,
}


pub enum GlobalHotkeyCmd {
    ToggleMainClicker,
    ToggleRecord,
    ToggleLivePlayback,
    TogglePreview,
}


pub enum RunnerMsg {
    GlobalCmd(GlobalHotkeyCmd),
    LocationPicked(f64, f64),
    Recorded(RecordedStep),
    PreviewStep { index: usize, action: Action },
    PreviewFinished,
    LiveFinished,
    MainClickerFinished,
    TargetWindowCaptured(String),
    WindowPausedState(bool),
}

