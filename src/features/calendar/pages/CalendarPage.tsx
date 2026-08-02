import FullCalendar, { type EventInput } from "@fullcalendar/react";
import dayGridPlugin from "@fullcalendar/react/daygrid";
import zhCnLocale from "@fullcalendar/react/locales/zh-cn";
import classicThemePlugin from "@fullcalendar/react/themes/classic";
import "@fullcalendar/react/skeleton.css";
import "@fullcalendar/react/themes/classic/theme.css";
import "@fullcalendar/react/themes/classic/palette.css";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import {
  listCalendarExhibitions,
  listExhibitions,
} from "../../exhibitions/api/exhibitions";
import { exhibitionToCalendarEvent } from "../calendarAdapter";
import { CalendarEventContent } from "../components/CalendarEventContent";
import { UndatedExhibitions } from "../components/UndatedExhibitions";

export function CalendarPage() {
  const navigate = useNavigate();
  const latestRequest = useRef(0);
  const [events, setEvents] = useState<EventInput[]>([]);
  const [undated, setUndated] = useState<Array<{ id: string; name: string }>>(
    [],
  );
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    void listExhibitions({
      search: null,
      archiveFilter: "unarchived",
      lifecycleStatus: null,
      dateKind: "unknown",
      limit: 100,
      cursor: null,
    })
      .then((page) => {
        if (active)
          setUndated(page.items.map(({ id, name }) => ({ id, name })));
      })
      .catch(() => {
        if (active) setError("未能加载日期待补充的展览。");
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <section className="calendar-layout">
      <div className="content-panel calendar-panel">
        <div className="page-heading">
          <p className="eyebrow">展期总览</p>
          <h1>日历</h1>
          <p>同一天的多个展览会分别显示；点击展览可查看详情。</p>
        </div>
        {error ? <p role="alert">{error}</p> : null}
        <FullCalendar
          datesSet={(range) => {
            const sequence = ++latestRequest.current;
            void listCalendarExhibitions({
              startDate: range.startStr.slice(0, 10),
              endDateExclusive: range.endStr.slice(0, 10),
              includeArchived: false,
            })
              .then((records) => {
                if (sequence !== latestRequest.current) return;
                setEvents(
                  records
                    .map(exhibitionToCalendarEvent)
                    .filter((event): event is EventInput => event !== null),
                );
                setError(undefined);
              })
              .catch(() => {
                if (sequence === latestRequest.current) {
                  setError("当前月份的展览加载失败。");
                }
              });
          }}
          eventClick={({ event }) => navigate(`/exhibitions/${event.id}`)}
          eventContent={({ event }) => (
            <CalendarEventContent
              cancelled={event.extendedProps.cancelled === true}
              title={event.title}
            />
          )}
          events={events}
          firstDay={1}
          headerToolbar={{
            left: "prev,next today",
            center: "title",
            right: "",
          }}
          initialView="dayGridMonth"
          locale={zhCnLocale}
          plugins={[dayGridPlugin, classicThemePlugin]}
        />
      </div>
      <UndatedExhibitions items={undated} />
    </section>
  );
}
