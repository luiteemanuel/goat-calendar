import type { CalendarEvent } from "../lib/types";
import {
  eventTopPx,
  format,
  hours,
  isToday,
  weekDays,
  weekdayShort,
} from "../lib/dates";
import { EventBlock } from "../components/EventBlock";
import "./TimeGrid.css";

interface Props {
  anchor: Date;
  events: CalendarEvent[];
  onSelect: (event: CalendarEvent) => void;
}

export function WeekView({ anchor, events, onSelect }: Props) {
  const days = weekDays(anchor);
  const allDay = events.filter((e) => e.allDay);
  const timed = events.filter((e) => !e.allDay);
  const nowTop = eventTopPx(new Date().toISOString());

  return (
    <div className="cg-grid-wrap">
      <div className="cg-allday">
        <div className="cg-gutter-label">Dia todo</div>
        {days.map((day) => {
          const dayEvents = allDay.filter((e) => {
            const s = new Date(e.start);
            return (
              s.getFullYear() === day.getFullYear() &&
              s.getMonth() === day.getMonth() &&
              s.getDate() === day.getDate()
            );
          });
          return (
            <div key={day.toISOString()} className="cg-allday-cell">
              {dayEvents.map((ev) => (
                <button
                  key={ev.id}
                  type="button"
                  className={`cg-allday-chip ${ev.hasConflict ? "conflict" : ""}`}
                  style={{ background: ev.color }}
                  onClick={() => onSelect(ev)}
                >
                  {ev.title}
                </button>
              ))}
            </div>
          );
        })}
      </div>

      <div className="cg-timegrid">
        <div className="cg-week-head">
          <div />
          {days.map((day) => (
            <div
              key={day.toISOString()}
              className={`cg-day-head ${isToday(day) ? "today" : ""}`}
            >
              <span>{weekdayShort(day)}</span>
              <strong>{format(day, "d")}</strong>
            </div>
          ))}
        </div>

        <div className="cg-week-body">
          <div className="cg-hours">
            {hours().map((h) => (
              <div key={h} className="cg-hour">
                {String(h).padStart(2, "0")}:00
              </div>
            ))}
          </div>
          {days.map((day) => {
            const dayEvents = timed.filter((e) => {
              const s = new Date(e.start);
              return (
                s.getFullYear() === day.getFullYear() &&
                s.getMonth() === day.getMonth() &&
                s.getDate() === day.getDate()
              );
            });
            return (
              <div key={day.toISOString()} className="cg-day-col">
                {hours().map((h) => (
                  <div key={h} className="cg-slot" />
                ))}
                {isToday(day) && (
                  <div className="cg-now" style={{ top: nowTop }} aria-hidden />
                )}
                {dayEvents.map((ev) => (
                  <EventBlock key={ev.id} event={ev} onClick={onSelect} />
                ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
