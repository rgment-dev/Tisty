use tisty_core::model::{RecordKind, RecordStage};

pub(super) fn stage_word(stage: RecordStage) -> &'static str {
    match stage {
        RecordStage::Open => "open",
        RecordStage::Failed => "failed",
        RecordStage::Fixed => "fixed",
        RecordStage::Merged => "merged",
        RecordStage::Solved => "solved",
        RecordStage::Discarded => "discarded",
    }
}

pub(super) fn kind_said(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Pr => "pull request",
        RecordKind::Issue => "issue",
        RecordKind::Pending => "pending item",
    }
}
