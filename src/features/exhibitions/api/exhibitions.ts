import {
  deleteExhibitionResultSchema,
  exhibitionPageSchema,
  exhibitionSchema,
  type CalendarRangeQuery,
  type CreateConfirmedExhibitionRequest,
  type DeleteExhibitionRequest,
  type DeleteExhibitionResult,
  type Exhibition,
  type ExhibitionListQuery,
  type ExhibitionPage,
  type SetExhibitionArchivedRequest,
  type SetExhibitionLifecycleRequest,
  type UpdateExhibitionRequest,
} from "../../../shared/contracts/exhibition";
import { invokeCommand } from "../../../shared/lib/invoke";
import { z } from "zod";

export function createConfirmedExhibition(
  request: CreateConfirmedExhibitionRequest,
): Promise<Exhibition> {
  return invokeCommand(
    "create_confirmed_exhibition",
    { request },
    exhibitionSchema,
  );
}

export function getExhibition(id: string): Promise<Exhibition> {
  return invokeCommand("get_exhibition", { id }, exhibitionSchema);
}

export function listExhibitions(
  request: ExhibitionListQuery,
): Promise<ExhibitionPage> {
  return invokeCommand("list_exhibitions", { request }, exhibitionPageSchema);
}

export function listCalendarExhibitions(
  request: CalendarRangeQuery,
): Promise<Exhibition[]> {
  return invokeCommand(
    "list_calendar_exhibitions",
    { request },
    z.array(exhibitionSchema),
  );
}

export function updateExhibition(
  request: UpdateExhibitionRequest,
): Promise<Exhibition> {
  return invokeCommand("update_exhibition", { request }, exhibitionSchema);
}

export function setExhibitionLifecycle(
  request: SetExhibitionLifecycleRequest,
): Promise<Exhibition> {
  return invokeCommand(
    "set_exhibition_lifecycle",
    { request },
    exhibitionSchema,
  );
}

export function setExhibitionArchived(
  request: SetExhibitionArchivedRequest,
): Promise<Exhibition> {
  return invokeCommand(
    "set_exhibition_archived",
    { request },
    exhibitionSchema,
  );
}

export function deleteExhibition(
  request: DeleteExhibitionRequest,
): Promise<DeleteExhibitionResult> {
  return invokeCommand(
    "delete_exhibition",
    { request },
    deleteExhibitionResultSchema,
  );
}
