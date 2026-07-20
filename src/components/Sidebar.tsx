import type { Account, Calendar, CalendarEvent, ConflictPair } from "../lib/types";
import { formatTime } from "../lib/dates";
import "./Sidebar.css";

interface Props {
  accounts: Account[];
  calendars: Calendar[];
  conflicts: ConflictPair[];
  events: CalendarEvent[];
  mockMode: boolean;
  onToggleAccount: (id: string, enabled: boolean) => void;
  onColorChange: (id: string, color: string) => void;
  onToggleCalendar: (id: string, enabled: boolean) => void;
  onOpenSettings: () => void;
  onSelectEvent: (event: CalendarEvent) => void;
}

export function Sidebar({
  accounts,
  calendars,
  conflicts,
  events,
  mockMode,
  onToggleAccount,
  onColorChange,
  onToggleCalendar,
  onOpenSettings,
  onSelectEvent,
}: Props) {
  const eventMap = new Map(events.map((e) => [e.id, e]));
  const conflictEvents = Array.from(
    new Set(conflicts.flatMap((c) => [c.eventAId, c.eventBId])),
  )
    .map((id) => eventMap.get(id))
    .filter(Boolean) as CalendarEvent[];

  return (
    <aside className="cg-sidebar">
      <section>
        <div className="cg-section-head">
          <h3>Contas</h3>
          <button type="button" className="cg-linkish" onClick={onOpenSettings}>
            Gerenciar
          </button>
        </div>
        {mockMode && (
          <div className="cg-demo-banner">
            <strong>Modo demo</strong>
            <p>Para ver sua agenda real, conecte Google e Microsoft.</p>
            <button type="button" className="cg-demo-cta" onClick={onOpenSettings}>
              Conectar contas
            </button>
          </div>
        )}
        {accounts.length === 0 && !mockMode && (
          <p className="cg-empty">
            Nenhuma conta.{" "}
            <button type="button" className="cg-linkish inline" onClick={onOpenSettings}>
              Conectar emails
            </button>
          </p>
        )}
        <ul className="cg-account-list">
          {accounts.map((account) => (
            <li key={account.id}>
              <label className="cg-account">
                <input
                  type="checkbox"
                  checked={account.enabled}
                  onChange={(e) => onToggleAccount(account.id, e.target.checked)}
                />
                <input
                  type="color"
                  className="cg-swatch"
                  value={account.color}
                  onChange={(e) => onColorChange(account.id, e.target.value)}
                  title="Cor da conta"
                />
                <div className="cg-account-meta">
                  <strong>{account.displayName || account.email}</strong>
                  <span>
                    {account.provider === "google"
                      ? "Google"
                      : account.provider === "ics"
                        ? "ICS"
                        : "Microsoft"}{" "}
                    ·{" "}
                    {account.email}
                  </span>
                  {account.needsReauth && (
                    <em className="cg-warn">Reconectar necessário</em>
                  )}
                </div>
              </label>
              <ul className="cg-cal-list">
                {calendars
                  .filter((c) => c.accountId === account.id)
                  .map((cal) => (
                    <li key={cal.id}>
                      <label>
                        <input
                          type="checkbox"
                          checked={cal.enabled}
                          onChange={(e) =>
                            onToggleCalendar(cal.id, e.target.checked)
                          }
                        />
                        <span>{cal.name}</span>
                      </label>
                    </li>
                  ))}
              </ul>
            </li>
          ))}
        </ul>
      </section>

      <section className="cg-conflicts">
        <h3>Conflitos</h3>
        {conflictEvents.length === 0 ? (
          <p className="cg-empty">Nenhum conflito na janela atual.</p>
        ) : (
          <ul>
            {conflictEvents.map((ev) => (
              <li key={ev.id}>
                <button type="button" onClick={() => onSelectEvent(ev)}>
                  <span
                    className="cg-dot"
                    style={{ background: ev.color }}
                    aria-hidden
                  />
                  <div>
                    <strong>{ev.title}</strong>
                    <span>
                      {ev.allDay
                        ? "Dia inteiro"
                        : `${formatTime(ev.start)} – ${formatTime(ev.end)}`}
                    </span>
                  </div>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </aside>
  );
}
