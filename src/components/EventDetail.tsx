import type { CalendarEvent } from "../lib/types";
import { formatTime } from "../lib/dates";
import { format } from "date-fns";
import { ptBR } from "date-fns/locale";
import "./EventDetail.css";

interface Props {
  event: CalendarEvent | null;
  onClose: () => void;
}

export function EventDetail({ event, onClose }: Props) {
  if (!event) return null;

  return (
    <div className="cg-detail-backdrop" onClick={onClose} role="presentation">
      <aside
        className="cg-detail"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Detalhe do evento"
      >
        <button type="button" className="cg-detail-close" onClick={onClose}>
          Fechar
        </button>
        <div className="cg-detail-bar" style={{ background: event.color }} />
        <h2>{event.title}</h2>
        {event.hasConflict && <p className="cg-detail-conflict">Conflito de horário</p>}
        <dl>
          <div>
            <dt>Quando</dt>
            <dd>
              {event.allDay
                ? format(new Date(event.start), "d 'de' MMMM yyyy", { locale: ptBR })
                : `${format(new Date(event.start), "d MMM", { locale: ptBR })} · ${formatTime(event.start)} – ${formatTime(event.end)}`}
            </dd>
          </div>
          {event.location && (
            <div>
              <dt>Local</dt>
              <dd>{event.location}</dd>
            </div>
          )}
          {event.description && (
            <div>
              <dt>Detalhes</dt>
              <dd>{event.description}</dd>
            </div>
          )}
        </dl>
        <p className="cg-detail-note">Somente leitura — edição não disponível no MVP.</p>
      </aside>
    </div>
  );
}
