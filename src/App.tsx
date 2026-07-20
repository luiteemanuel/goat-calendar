import { useCallback, useEffect, useState } from "react";
import { Header } from "./components/Header";
import { Sidebar } from "./components/Sidebar";
import { EventDetail } from "./components/EventDetail";
import { Settings } from "./components/Settings";
import { WeekView } from "./views/WeekView";
import { DayView } from "./views/DayView";
import { MonthView } from "./views/MonthView";
import {
  addDays,
  addMonths,
  rangeForView,
  subMonths,
} from "./lib/dates";
import * as api from "./lib/api";
import type {
  Account,
  AppConfig,
  Calendar,
  CalendarEvent,
  CalendarView,
  ConflictPair,
  Provider,
} from "./lib/types";
import "./App.css";

function App() {
  const [view, setView] = useState<CalendarView>("week");
  const [anchor, setAnchor] = useState(() => new Date());
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [calendars, setCalendars] = useState<Calendar[]>([]);
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const [conflicts, setConflicts] = useState<ConflictPair[]>([]);
  const [selected, setSelected] = useState<CalendarEvent | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const refresh = useCallback(async () => {
    const [accs, cals, cfg] = await Promise.all([
      api.listAccounts(),
      api.listCalendars(),
      api.getConfig(),
    ]);
    setAccounts(accs);
    setCalendars(cals);
    setConfig(cfg);
    const { start, end } = rangeForView(view, anchor);
    const [evts, confs] = await api.listEvents(start, end);
    setEvents(evts);
    setConflicts(confs);
  }, [view, anchor]);

  useEffect(() => {
    (async () => {
      try {
        await api.requestNotificationPermission();
      } catch {
        /* ignore */
      }
      await refresh();
      const cfg = await api.getConfig();
      // First-run hint: open settings if no real client ids
      if (!cfg.googleClientId && !cfg.microsoftClientId) {
        setSettingsOpen(true);
      }
    })();
  }, []);

  useEffect(() => {
    refresh().catch((e) => setStatus(String(e)));
  }, [refresh]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowLeft") {
        setAnchor((d) => (view === "month" ? subMonths(d, 1) : addDays(d, view === "day" ? -1 : -7)));
      } else if (e.key === "ArrowRight") {
        setAnchor((d) => (view === "month" ? addMonths(d, 1) : addDays(d, view === "day" ? 1 : 7)));
      } else if (e.key === "t" || e.key === "T") {
        setAnchor(new Date());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [view]);

  useEffect(() => {
    let lastSync = 0;
    const onFocus = () => {
      // Não sync automático com Contas aberto / login em andamento —
      // sync_now é pesado e congela a UI.
      if (settingsOpen || connecting || syncing) return;
      const now = Date.now();
      if (now - lastSync < 60_000) return;
      lastSync = now;
      setSyncing(true);
      api
        .syncNow()
        .then(() => refresh())
        .catch(() => undefined)
        .finally(() => setSyncing(false));
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [refresh, settingsOpen, connecting, syncing]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen("account-connected", () => {
        refresh().catch(() => undefined);
      }).then((fn) => {
        unlisten = fn;
      });
    });
    return () => unlisten?.();
  }, [refresh]);

  async function handleSync() {
    setSyncing(true);
    setStatus(null);
    try {
      const result = await api.syncNow();
      await refresh();
      if (result.errors.length) {
        setStatus(result.errors.join(" · "));
      } else {
        setStatus(
          `Sync: ${result.accountsSynced} contas, ${result.eventsUpserted} eventos`,
        );
      }
    } catch (e) {
      setStatus(String(e));
    } finally {
      setSyncing(false);
    }
  }

  async function handleConnect(provider: Provider) {
    setStatus("Autorize no navegador…");
    setConnecting(true);
    try {
      const account = await api.connectAccount(provider);
      setStatus(`Conta conectada: ${account.email}`);
      await refresh();
    } catch (e) {
      setStatus(String(e));
      setSettingsOpen(true);
    } finally {
      setConnecting(false);
    }
  }

  return (
    <div className="cg-app">
      <Header
        view={view}
        anchor={anchor}
        syncing={syncing}
        onViewChange={setView}
        onPrev={() =>
          setAnchor((d) =>
            view === "month" ? subMonths(d, 1) : addDays(d, view === "day" ? -1 : -7),
          )
        }
        onNext={() =>
          setAnchor((d) =>
            view === "month" ? addMonths(d, 1) : addDays(d, view === "day" ? 1 : 7),
          )
        }
        onToday={() => setAnchor(new Date())}
        onSync={handleSync}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <div className="cg-body">
        <Sidebar
          accounts={accounts}
          calendars={calendars}
          conflicts={conflicts}
          events={events}
          mockMode={config?.useMockData ?? true}
          onToggleAccount={async (id, enabled) => {
            await api.setAccountEnabled(id, enabled);
            await refresh();
          }}
          onColorChange={async (id, color) => {
            await api.setAccountColor(id, color);
            await refresh();
          }}
          onToggleCalendar={async (id, enabled) => {
            await api.setCalendarEnabled(id, enabled);
            await refresh();
          }}
          onOpenSettings={() => setSettingsOpen(true)}
          onSelectEvent={setSelected}
        />

        <main className="cg-main">
          {view === "week" && (
            <WeekView anchor={anchor} events={events} onSelect={setSelected} />
          )}
          {view === "day" && (
            <DayView anchor={anchor} events={events} onSelect={setSelected} />
          )}
          {view === "month" && (
            <MonthView
              anchor={anchor}
              events={events}
              onSelect={setSelected}
              onSelectDay={(day) => {
                setAnchor(day);
                setView("day");
              }}
            />
          )}
        </main>
      </div>

      {status && (
        <div className="cg-toast" role="status">
          {status}
          <button type="button" onClick={() => setStatus(null)}>
            ×
          </button>
        </div>
      )}

      <EventDetail event={selected} onClose={() => setSelected(null)} />

      <Settings
        open={settingsOpen}
        config={config}
        accounts={accounts}
        connecting={connecting}
        onClose={() => setSettingsOpen(false)}
        onSave={async (google, googleSecret, microsoft, microsoftTenant) => {
          const cfg = await api.saveConfig(
            google,
            googleSecret,
            microsoft,
            microsoftTenant,
          );
          setConfig(cfg);
          setStatus("Credenciais salvas — agora pode Entrar com Google/Microsoft");
        }}
        onImportGoogleJson={async () => {
          const cfg = await api.importGoogleOauthJson();
          setConfig(cfg);
          setStatus(
            "JSON Google importado (ID + secret). Pode Entrar com Google.",
          );
        }}
        onConnect={handleConnect}
        onAddIcs={async (url, name) => {
          setStatus("Baixando calendário ICS…");
          try {
            const account = await api.addIcsFeed(url, name);
            setStatus(`ICS conectado: ${account.displayName ?? "calendário"}`);
            await refresh();
          } catch (e) {
            setStatus(String(e));
            throw e;
          }
        }}
        onRemove={async (id) => {
          await api.removeAccount(id);
          await refresh();
        }}
        onOpenUrl={(url) => api.openExternal(url)}
      />
    </div>
  );
}

export default App;
