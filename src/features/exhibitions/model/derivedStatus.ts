import type {
  DerivedStatus,
  ExhibitionDateSummary,
} from "../../../shared/contracts/exhibition";
import { localDateAt } from "../../../shared/lib/plainDate";

export function deriveStatus(
  exhibition: ExhibitionDateSummary,
  epochMs = Date.now(),
): DerivedStatus {
  if (
    exhibition.dateKind === "unknown" ||
    exhibition.startDate === null ||
    exhibition.endDateInclusive === null
  ) {
    return "date_unknown";
  }

  const today = localDateAt(epochMs, exhibition.timeZone);
  if (today < exhibition.startDate) return "upcoming";
  if (today > exhibition.endDateInclusive) return "ended";
  return "ongoing";
}
