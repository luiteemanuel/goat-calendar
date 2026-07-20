import { invoke } from "@tauri-apps/api/core";
import type {
  Account,
  AppConfig,
  Calendar,
  CalendarEvent,
  ConflictPair,
  Provider,
  SyncResult,
} from "./types";

const isTauri = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function getConfig(): Promise<AppConfig> {
  if (!isTauri()) {
    return {
      useMockData: true,
      googleClientId: null,
      googleClientSecret: null,
      microsoftClientId: null,
      microsoftTenantId: null,
    };
  }
  return invoke("get_config");
}

export async function saveConfig(
  googleClientId: string,
  googleClientSecret: string,
  microsoftClientId: string,
  microsoftTenantId: string,
): Promise<AppConfig> {
  return invoke("save_config", {
    googleClientId: googleClientId || null,
    googleClientSecret: googleClientSecret || null,
    microsoftClientId: microsoftClientId || null,
    microsoftTenantId: microsoftTenantId || null,
  });
}

/** Importa client_secret_*.json do Google (Downloads / pasta do projeto). */
export async function importGoogleOauthJson(path?: string): Promise<AppConfig> {
  return invoke("import_google_oauth_json", { path: path ?? null });
}

export async function openExternal(url: string): Promise<void> {
  return invoke("open_external", { url });
}

export async function listAccounts(): Promise<Account[]> {
  if (!isTauri()) return [];
  return invoke("list_accounts");
}

export async function listCalendars(accountId?: string): Promise<Calendar[]> {
  if (!isTauri()) return [];
  return invoke("list_calendars", { accountId: accountId ?? null });
}

export async function listEvents(
  start: string,
  end: string,
): Promise<[CalendarEvent[], ConflictPair[]]> {
  if (!isTauri()) return [[], []];
  return invoke("list_events", { start, end });
}

export async function setAccountEnabled(id: string, enabled: boolean) {
  return invoke("set_account_enabled", { id, enabled });
}

export async function setAccountColor(id: string, color: string) {
  return invoke("set_account_color", { id, color });
}

export async function setCalendarEnabled(id: string, enabled: boolean) {
  return invoke("set_calendar_enabled", { id, enabled });
}

export async function removeAccount(id: string) {
  return invoke("remove_account", { id });
}

export async function syncNow(): Promise<SyncResult> {
  return invoke("sync_now");
}

export async function connectAccount(provider: Provider): Promise<Account> {
  return invoke("connect_account", { provider });
}

export async function addIcsFeed(url: string, name?: string): Promise<Account> {
  return invoke("add_ics_feed", { url, name: name || null });
}

export async function requestNotificationPermission(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke("request_notification_permission");
}

export async function seedDemo(): Promise<void> {
  return invoke("seed_demo");
}
