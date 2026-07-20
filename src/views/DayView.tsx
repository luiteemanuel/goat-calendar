import type { CalendarEvent } from "../lib/types";
import { eventTopPx, hours, isToday } from "../lib/dates";
import { EventBlock } from "../components/EventBlock";
import "./TimeGrid.css";

interface Props {
  anchor: Date;
  events: CalendarEvent[];
  onSelect: (event: CalendarEvent) => void;
}

export function DayView({ anchor, events, onSelect }: Props) {
  const allDay = events.filter((e) => e.allDay);
  const timed = events.filter((e) => !e.allDay);
  const nowTop = eventTopPx(new Date().toISOString());

  return (
    <div className="cg-grid-wrap day">
      <div className="cg-allday single">
        <div className="cg-gutter-label">Dia todo</div>
        <div className="cg-allday-cell">
          {allDay.map((ev) => (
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
      </div>

      <div className="cg-timegrid">
        <div className="cg-week-body single">
          <div className="cg-hours">
            {hours().map((h) => (
              <div key={h} className="cg-hour">
                {String(h).padStart(2, "0")}:00
              </div>
            ))}
          </div>
          <div className="cg-day-col">
            {hours().map((h) => (
              <div key={h} className="cg-slot" />
            ))}
            {isToday(anchor) && (
              <div className="cg-now" style={{ top: nowTop }} aria-hidden />
            )}
            {timed.map((ev) => (
              <EventBlock key={ev.id} event={ev} onClick={onSelect} />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
