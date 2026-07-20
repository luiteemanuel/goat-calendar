import {
  addDays,
  addMonths,
  eachDayOfInterval,
  endOfDay,
  endOfMonth,
  endOfWeek,
  format,
  isSameDay,
  isSameMonth,
  isToday,
  startOfDay,
  startOfMonth,
  startOfWeek,
  subMonths,
} from "date-fns";
import { ptBR } from "date-fns/locale";

export { addDays, addMonths, format, isSameDay, isSameMonth, isToday, subMonths };

export function weekDays(anchor: Date): Date[] {
  const start = startOfWeek(anchor, { weekStartsOn: 0 });
  const end = endOfWeek(anchor, { weekStartsOn: 0 });
  return eachDayOfInterval({ start, end });
}

export function monthGrid(anchor: Date): Date[] {
  const start = startOfWeek(startOfMonth(anchor), { weekStartsOn: 0 });
  const end = endOfWeek(endOfMonth(anchor), { weekStartsOn: 0 });
  return eachDayOfInterval({ start, end });
}

export function rangeForView(
  view: "day" | "week" | "month",
  anchor: Date,
): { start: string; end: string } {
  if (view === "day") {
    return {
      start: startOfDay(anchor).toISOString(),
      end: endOfDay(anchor).toISOString(),
    };
  }
  if (view === "week") {
    const start = startOfWeek(anchor, { weekStartsOn: 0 });
    const end = endOfWeek(anchor, { weekStartsOn: 0 });
    return { start: startOfDay(start).toISOString(), end: endOfDay(end).toISOString() };
  }
  const start = startOfWeek(startOfMonth(anchor), { weekStartsOn: 0 });
  const end = endOfWeek(endOfMonth(anchor), { weekStartsOn: 0 });
  return { start: startOfDay(start).toISOString(), end: endOfDay(end).toISOString() };
}

export function formatHeader(view: "day" | "week" | "month", anchor: Date): string {
  if (view === "day") {
    return format(anchor, "EEEE, d 'de' MMMM yyyy", { locale: ptBR });
  }
  if (view === "week") {
    const days = weekDays(anchor);
    const a = days[0];
    const b = days[6];
    if (a.getMonth() === b.getMonth()) {
      return format(a, "MMMM yyyy", { locale: ptBR });
    }
    return `${format(a, "MMM", { locale: ptBR })} – ${format(b, "MMM yyyy", { locale: ptBR })}`;
  }
  return format(anchor, "MMMM yyyy", { locale: ptBR });
}

export function hours(): number[] {
  return Array.from({ length: 24 }, (_, i) => i);
}

export function eventTopPx(iso: string, hourHeight = 56): number {
  const d = new Date(iso);
  return (d.getHours() + d.getMinutes() / 60) * hourHeight;
}

export function eventHeightPx(startIso: string, endIso: string, hourHeight = 56): number {
  const start = new Date(startIso).getTime();
  const end = new Date(endIso).getTime();
  const hoursSpan = Math.max((end - start) / 3_600_000, 0.25);
  return hoursSpan * hourHeight;
}

export function formatTime(iso: string): string {
  return format(new Date(iso), "HH:mm");
}

export function weekdayShort(d: Date): string {
  return format(d, "EEE", { locale: ptBR });
}
