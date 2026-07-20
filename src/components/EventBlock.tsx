import type { CalendarEvent } from "../lib/types";
import { eventHeightPx, eventTopPx, formatTime } from "../lib/dates";
import "./EventBlock.css";

interface Props {
  event: CalendarEvent;
  onClick: (event: CalendarEvent) => void;
}

export function EventBlock({ event, onClick }: Props) {
  if (event.allDay) return null;
  const top = eventTopPx(event.start);
  const height = eventHeightPx(event.start, event.end);

  return (
    <button
      type="button"
      className={`cg-event ${event.hasConflict ? "conflict" : ""}`}
      style={{
        top,
        height: Math.max(height, 22),
        background: event.color,
      }}
      onClick={() => onClick(event)}
      title={event.title}
    >
      <strong>{event.title}</strong>
      <span>
        {formatTime(event.start)} – {formatTime(event.end)}
      </span>
    </button>
  );
}
