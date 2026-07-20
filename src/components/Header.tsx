import type { CalendarView } from "../lib/types";
import { formatHeader } from "../lib/dates";
import goatIcon from "../assets/goat-icon.png";
import "./Header.css";

interface Props {
  view: CalendarView;
  anchor: Date;
  syncing: boolean;
  onViewChange: (v: CalendarView) => void;
  onPrev: () => void;
  onNext: () => void;
  onToday: () => void;
  onSync: () => void;
  onOpenSettings: () => void;
}

export function Header({
  view,
  anchor,
  syncing,
  onViewChange,
  onPrev,
  onNext,
  onToday,
  onSync,
  onOpenSettings,
}: Props) {
  return (
    <header className="cg-header">
      <div className="cg-brand">
        <img className="cg-mark" src={goatIcon} alt="" width={42} height={42} />
        <div>
          <h1>Calendar Goat</h1>
          <p>Agenda unificada</p>
        </div>
      </div>

      <div className="cg-nav">
        <button type="button" className="cg-ghost" onClick={onToday}>
          Hoje
        </button>
        <div className="cg-arrows">
          <button type="button" aria-label="Anterior" onClick={onPrev}>
            ‹
          </button>
          <button type="button" aria-label="Próximo" onClick={onNext}>
            ›
          </button>
        </div>
        <h2>{formatHeader(view, anchor)}</h2>
      </div>

      <div className="cg-actions">
        <div className="cg-segment" role="tablist">
          {(
            [
              ["day", "Dia"],
              ["week", "Semana"],
              ["month", "Mês"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={view === id}
              className={view === id ? "active" : ""}
              onClick={() => onViewChange(id)}
            >
              {label}
            </button>
          ))}
        </div>
        <button type="button" className="cg-ghost" onClick={onOpenSettings}>
          Contas
        </button>
        <button type="button" className="cg-primary" onClick={onSync} disabled={syncing}>
          {syncing ? "Sincronizando…" : "Sync"}
        </button>
      </div>
    </header>
  );
}
