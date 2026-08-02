import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { expect, it, vi } from "vitest";
import type { Exhibition } from "../../../shared/contracts/exhibition";
import { CalendarPage } from "./CalendarPage";

const { listCalendarExhibitions, listExhibitions } = vi.hoisted(() => ({
  listCalendarExhibitions: vi.fn(),
  listExhibitions: vi.fn(),
}));
vi.mock("../../exhibitions/api/exhibitions", () => ({
  listCalendarExhibitions,
  listExhibitions,
}));
vi.mock("@fullcalendar/react", () => ({
  default: (props: {
    datesSet: (range: { startStr: string; endStr: string }) => void;
    events: Array<{ title: string }>;
  }) => (
    <div>
      <button
        onClick={() =>
          props.datesSet({ startStr: "2026-01-01", endStr: "2026-02-01" })
        }
      >
        一月
      </button>
      <button
        onClick={() =>
          props.datesSet({ startStr: "2026-02-01", endStr: "2026-03-01" })
        }
      >
        二月
      </button>
      {props.events.map((event) => (
        <span key={event.title}>{event.title}</span>
      ))}
    </div>
  ),
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

const base = {
  id: "018f89f0-8904-7cc5-b824-2f540120f25f",
  dateKind: "single_day",
  startDate: "2026-02-10",
  endDateInclusive: "2026-02-10",
  timeZone: "Asia/Shanghai",
  venueName: null,
  address: null,
  openingHoursText: null,
  ticketPriceText: null,
  originalText: "",
  sourceUrl: null,
  notes: null,
  createdVia: "manual",
  lifecycleStatus: "active",
  archivedAtMs: null,
  extractionModel: null,
  extractionSchemaVersion: null,
  confirmedAtMs: 1,
  revision: 1,
  createdAtMs: 1,
  updatedAtMs: 1,
} as const;

it("keeps the newest visible-range response when an older request finishes later", async () => {
  const january = deferred<Exhibition[]>();
  const february = deferred<Exhibition[]>();
  listCalendarExhibitions.mockImplementation(
    (request: { startDate: string }) =>
      request.startDate === "2026-01-01" ? january.promise : february.promise,
  );
  listExhibitions.mockResolvedValue({ items: [], nextCursor: null });
  const user = userEvent.setup();
  render(
    <MemoryRouter>
      <CalendarPage />
    </MemoryRouter>,
  );
  await user.click(screen.getByRole("button", { name: "一月" }));
  await user.click(screen.getByRole("button", { name: "二月" }));
  february.resolve([{ ...base, name: "二月展览" }]);
  expect(await screen.findByText("二月展览")).toBeInTheDocument();
  january.resolve([{ ...base, name: "迟到的一月展览" }]);
  await Promise.resolve();
  expect(screen.queryByText("迟到的一月展览")).not.toBeInTheDocument();
});
