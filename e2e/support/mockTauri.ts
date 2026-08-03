type TauriInternals = {
  invoke: (
    command: string,
    args?: unknown,
    options?: unknown,
  ) => Promise<unknown>;
};

export function installMockTauri() {
  type Exhibition = {
    id: string;
    name: string;
    dateKind: "unknown" | "single_day" | "range";
    startDate: string | null;
    endDateInclusive: string | null;
    timeZone: string;
    venueName: string | null;
    address: string | null;
    openingHoursText: string | null;
    ticketPriceText: string | null;
    originalText: string;
    sourceUrl: string | null;
    notes: string | null;
    lifecycleStatus: "active" | "cancelled";
    archivedAtMs: number | null;
    createdVia: "manual";
    extractionModel: null;
    extractionSchemaVersion: null;
    confirmedAtMs: number;
    createdAtMs: number;
    updatedAtMs: number;
    revision: number;
  };

  const records: Exhibition[] = [];
  let sequence = 0;
  let clock = 1_800_000_000_000;
  const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T;
  const fail = (code: string, message: string) =>
    Promise.reject({
      code,
      message,
      retryable: false,
      requestId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    });
  const find = (id: string) => records.find((record) => record.id === id);
  const change = (
    request: { id: string; expectedRevision: number },
    update: (record: Exhibition) => void,
  ) => {
    const record = find(request.id);
    if (!record) return fail("not_found", "展览不存在。");
    if (record.revision !== request.expectedRevision)
      return fail("revision_conflict", "展览已被更新。");
    update(record);
    record.revision += 1;
    record.updatedAtMs = ++clock;
    return Promise.resolve(copy(record));
  };

  const tauriWindow = window as typeof window & {
    __TAURI_INTERNALS__?: TauriInternals;
  };

  tauriWindow.__TAURI_INTERNALS__ = {
    invoke(command, args) {
      if (command === "get_app_info") {
        return Promise.resolve({
          appVersion: "0.1.0",
          platform: "windows",
        });
      }

      if (command === "get_startup_status") {
        return Promise.resolve({
          mode: "ready",
          generationId: "018f89f0-8904-7cc5-b824-2f540120f25f",
        });
      }

      if (command === "get_app_settings") {
        return Promise.resolve({
          defaultTimeZone: "Asia/Shanghai",
          deepseekModel: "deepseek-v4-flash",
          backupPolicy: {
            automaticIntervalHours: 24,
            dailyRetention: 7,
            weeklyRetention: 4,
            safetyRetention: 3,
          },
          deepseekNoticeAcknowledged: false,
          ocrBenchmarkResult: null,
        });
      }

      if (command === "get_deepseek_credential_status") {
        return Promise.resolve({ configured: false });
      }

      if (command === "set_deepseek_api_key") {
        return Promise.resolve({ configured: true });
      }

      if (command === "clear_deepseek_api_key") {
        return Promise.resolve({ configured: false });
      }

      const payload = (args ?? {}) as {
        id?: string;
        request?: Record<string, unknown>;
      };
      const request = payload.request ?? {};

      if (command === "create_confirmed_exhibition") {
        const now = ++clock;
        sequence += 1;
        const exhibition = request.exhibition as Omit<
          Exhibition,
          | "id"
          | "lifecycleStatus"
          | "archivedAtMs"
          | "createdVia"
          | "extractionModel"
          | "extractionSchemaVersion"
          | "confirmedAtMs"
          | "createdAtMs"
          | "updatedAtMs"
          | "revision"
        >;
        const record: Exhibition = {
          ...copy(exhibition),
          id: `018f89f0-8904-7cc5-b824-${sequence.toString(16).padStart(12, "0")}`,
          lifecycleStatus: "active",
          archivedAtMs: null,
          createdVia: "manual",
          extractionModel: null,
          extractionSchemaVersion: null,
          confirmedAtMs: now,
          createdAtMs: now,
          updatedAtMs: now,
          revision: 1,
        };
        records.push(record);
        return Promise.resolve(copy(record));
      }

      if (command === "get_exhibition") {
        const record = payload.id ? find(payload.id) : undefined;
        return record
          ? Promise.resolve(copy(record))
          : fail("not_found", "展览不存在。");
      }

      if (command === "list_exhibitions") {
        const archiveFilter = request.archiveFilter ?? "unarchived";
        const search = String(request.search ?? "")
          .trim()
          .toLocaleLowerCase();
        const dateKind = request.dateKind;
        const lifecycleStatus = request.lifecycleStatus;
        const limit = Number(request.limit ?? 20);
        const cursor = request.cursor as
          { updatedAtMs: number; id: string } | null | undefined;
        const filtered = records
          .filter((record) => {
            if (archiveFilter === "unarchived" && record.archivedAtMs !== null)
              return false;
            if (archiveFilter === "archived" && record.archivedAtMs === null)
              return false;
            if (dateKind && record.dateKind !== dateKind) return false;
            if (lifecycleStatus && record.lifecycleStatus !== lifecycleStatus)
              return false;
            if (
              search &&
              ![record.name, record.venueName, record.address].some((value) =>
                value?.toLocaleLowerCase().includes(search),
              )
            )
              return false;
            return true;
          })
          .sort(
            (left, right) =>
              right.updatedAtMs - left.updatedAtMs ||
              right.id.localeCompare(left.id),
          )
          .filter(
            (record) =>
              !cursor ||
              record.updatedAtMs < cursor.updatedAtMs ||
              (record.updatedAtMs === cursor.updatedAtMs &&
                record.id < cursor.id),
          );
        const items = filtered.slice(0, limit);
        const last = items.at(-1);
        return Promise.resolve({
          items: copy(items),
          nextCursor:
            filtered.length > items.length && last
              ? { updatedAtMs: last.updatedAtMs, id: last.id }
              : null,
        });
      }

      if (command === "list_calendar_exhibitions") {
        const startDate = String(request.startDate);
        const endDateExclusive = String(request.endDateExclusive);
        const includeArchived = Boolean(request.includeArchived);
        return Promise.resolve(
          copy(
            records.filter(
              (record) =>
                (includeArchived || record.archivedAtMs === null) &&
                record.startDate !== null &&
                record.endDateInclusive !== null &&
                record.startDate < endDateExclusive &&
                record.endDateInclusive >= startDate,
            ),
          ),
        );
      }

      if (command === "update_exhibition") {
        return change(
          request as unknown as { id: string; expectedRevision: number },
          (record) =>
            Object.assign(
              record,
              copy(request.exhibition as Record<string, unknown>),
            ),
        );
      }

      if (command === "set_exhibition_lifecycle") {
        return change(
          request as unknown as { id: string; expectedRevision: number },
          (record) => {
            record.lifecycleStatus = request.lifecycleStatus as
              "active" | "cancelled";
          },
        );
      }

      if (command === "set_exhibition_archived") {
        return change(
          request as unknown as { id: string; expectedRevision: number },
          (record) => {
            record.archivedAtMs = request.archived ? ++clock : null;
          },
        );
      }

      if (command === "delete_exhibition") {
        const id = String(request.id);
        const record = find(id);
        if (!record) return fail("not_found", "展览不存在。");
        if (record.revision !== request.expectedRevision)
          return fail("revision_conflict", "展览已被更新。");
        records.splice(records.indexOf(record), 1);
        return Promise.resolve({ cleanupWarningCount: 0 });
      }

      throw new Error(`Unexpected Tauri command: ${command}`);
    },
  };
}
