interface CalendarEventContentProps {
  title: string;
  cancelled: boolean;
}

export function CalendarEventContent({
  title,
  cancelled,
}: CalendarEventContentProps) {
  return (
    <span className="calendar-event-content">
      <span>{title}</span>
      {cancelled ? (
        <span className="calendar-cancelled-badge">已取消</span>
      ) : null}
    </span>
  );
}
