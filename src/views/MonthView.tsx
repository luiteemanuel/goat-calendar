import type { CalendarEvent } from "../lib/types";
import {
  format,
  formatTime,
  isSameMonth,
  isToday,
  monthGrid,
  weekdayShort,
} from "../lib/dates";
import "./MonthView.css";

interface Props {
  anchor: Date;
  events: CalendarEvent[];
  onSelect: (event: CalendarEvent) => void;
  onSelectDay: (day: Date) => void;
}

export function MonthView({ anchor, events, onSelect, onSelectDay }: Props) {
  const days = monthGrid(anchor);
  const labels = days.slice(0, 7);

  return (
    <div className="cg-month">
      <div className="cg-month-head">
        {labels.map((d) => (
          <div key={d.toISOString()}>{weekdayShort(d)}</div>
        ))}
      </div>
      <div className="cg-month-grid">
        {days.map((day) => {
          const dayEvents = events
            .filter((e) => {
              const s = new Date(e.start);
              return (
                s.getFullYear() === day.getFullYear() &&
                s.getMonth() === day.getMonth() &&
                s.getDate() === day.getDate()
              );
            })
            .slice(0, 4);

          return (
            <button
              type="button"
              key={day.toISOString()}
              className={`cg-month-cell ${isToday(day) ? "today" : ""} ${
                isSameMonth(day, anchor) ? "" : "muted"
              }`}
              onClick={() => onSelectDay(day)}
            >
              <span className="cg-month-date">{format(day, "d")}</span>
              <div className="cg-month-events">
                {dayEvents.map((ev) => (
                  <span
                    key={ev.id}
                    className={`cg-month-pill ${ev.hasConflict ? "conflict" : ""}`}
                    style={{ background: ev.color }}
                    onClick={(e) => {
                      e.stopPropagation();
                      onSelect(ev);
                    }}
                    title={
                      ev.allDay
                        ? ev.title
                        : `${formatTime(ev.start)} ${ev.title}`
                    }
                  >
                    {ev.allDay ? ev.title : `${formatTime(ev.start)} ${ev.title}`}
                  </span>
                ))}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
