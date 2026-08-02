import type { Exhibition } from "../../../shared/contracts/exhibition";
import { deriveStatus } from "../model/derivedStatus";

const labels = {
  date_unknown: "日期待补充",
  upcoming: "即将开始",
  ongoing: "展出中",
  ended: "已结束",
} as const;

export function ExhibitionStatusBadge({
  exhibition,
}: {
  exhibition: Exhibition;
}) {
  const status = deriveStatus(exhibition);
  return (
    <span className={`status-badge status-${status}`}>{labels[status]}</span>
  );
}
