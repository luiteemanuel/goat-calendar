export type Provider = "google" | "microsoft" | "ics";

export type CalendarView = "day" | "week" | "month";

export interface Account {
  id: string;
  provider: Provider;
  email: string;
  displayName?: string | null;
  color: string;
  enabled: boolean;
  needsReauth: boolean;
}

export interface Calendar {
  id: string;
  accountId: string;
  remoteId: string;
  name: string;
  color?: string | null;
  enabled: boolean;
  isPrimary: boolean;
}

export interface CalendarEvent {
  id: string;
  accountId: string;
  calendarId: string;
  remoteId: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  location?: string | null;
  description?: string | null;
  color: string;
  reminderMinutes?: number | null;
  updatedAt?: string | null;
  hasConflict: boolean;
}

export interface ConflictPair {
  eventAId: string;
  eventBId: string;
  start: string;
  end: string;
}

export interface SyncResult {
  accountsSynced: number;
  eventsUpserted: number;
  errors: string[];
}

export interface AppConfig {
  googleClientId?: string | null;
  googleClientSecret?: string | null;
  microsoftClientId?: string | null;
  microsoftTenantId?: string | null;
  useMockData: boolean;
}
