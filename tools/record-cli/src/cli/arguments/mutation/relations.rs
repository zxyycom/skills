use super::*;

pub(super) fn decision_kind(s: &str) -> Result<DecisionRelationKind, ArgumentError> {
    match s {
        "修订" => Ok(DecisionRelationKind::Revision),
        "替代" => Ok(DecisionRelationKind::Replacement),
        "判定无效" => Ok(DecisionRelationKind::Invalidation),
        "归并" => Ok(DecisionRelationKind::Merge),
        "拆分" => Ok(DecisionRelationKind::Split),
        "重划" => Ok(DecisionRelationKind::Reallocation),
        _ => Err(ArgumentError("invalid decision relation type".into())),
    }
}
pub(super) fn investigation_kind(s: &str) -> Result<InvestigationRelationKind, ArgumentError> {
    match s {
        "补充" => Ok(InvestigationRelationKind::Supplement),
        "复查" => Ok(InvestigationRelationKind::Reexamination),
        "修正" => Ok(InvestigationRelationKind::Correction),
        "推翻" => Ok(InvestigationRelationKind::Reversal),
        "归并" => Ok(InvestigationRelationKind::Merge),
        "拆分" => Ok(InvestigationRelationKind::Split),
        _ => Err(ArgumentError("invalid investigation relation type".into())),
    }
}
