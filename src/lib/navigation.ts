import Archive from "@lucide/svelte/icons/archive";
import Atom from "@lucide/svelte/icons/atom";
import BookOpen from "@lucide/svelte/icons/book-open";
import Box from "@lucide/svelte/icons/box";
import ChartColumn from "@lucide/svelte/icons/chart-column";
import ChartLine from "@lucide/svelte/icons/chart-line";
import Download from "@lucide/svelte/icons/download";
import Gauge from "@lucide/svelte/icons/gauge";
import Image from "@lucide/svelte/icons/image";
import Layers from "@lucide/svelte/icons/layers";
import Library from "@lucide/svelte/icons/library";
import Monitor from "@lucide/svelte/icons/monitor";
import Store from "@lucide/svelte/icons/store";
import * as m from "#lib/paraglide/messages.js";

// The window's pages, as the sidebar lists them.

export type View =
  | "library"
  | "downloads"
  | "statistics"
  | "prefixes"
  | "runners"
  | "performance"
  | "graphics"
  | "overlay"
  | "proton"
  | "stores"
  | "steamgriddb"
  | "gameSources"
  | "backup";

export interface NavItem {
  view: View;
  label: () => string;
  icon: typeof Library;
}

export interface NavGroup {
  label: () => string;
  title?: () => string;
  items: NavItem[];
}

/** Games and what's needed to run them. */
export const PAGES: NavItem[] = [
  { view: "library", label: () => m.nav_library(), icon: Library },
  { view: "downloads", label: () => m.nav_downloads(), icon: Download },
  { view: "statistics", label: () => m.nav_statistics(), icon: ChartColumn },
  { view: "prefixes", label: () => m.nav_prefixes(), icon: Box },
  { view: "runners", label: () => m.nav_runners(), icon: Layers },
];

/**
 * The pages behind "Settings": Laufzeit's own, and what every game starts with
 * (overridable in the game dialog's tabs of the same names).
 */
export const SETTINGS: NavGroup[] = [
  {
    label: () => m.nav_perGameGroupLabel(),
    title: () => m.nav_perGameGroupTitle(),
    items: [
      { view: "performance", label: () => m.nav_performance(), icon: Gauge },
      { view: "graphics", label: () => m.nav_graphics(), icon: Monitor },
      { view: "overlay", label: () => m.nav_overlay(), icon: ChartLine },
      { view: "proton", label: () => m.nav_proton(), icon: Atom },
    ],
  },
  {
    label: () => m.nav_appGroupLabel(),
    items: [
      { view: "stores", label: () => m.nav_stores(), icon: Store },
      { view: "steamgriddb", label: () => m.nav_steamgriddb(), icon: Image },
      { view: "gameSources", label: () => m.nav_gameSources(), icon: BookOpen },
      { view: "backup", label: () => m.nav_backup(), icon: Archive },
    ],
  },
];

const SETTINGS_VIEWS = SETTINGS.flatMap((group) => group.items.map((item) => item.view));

export const isSettingsView = (view: View) => SETTINGS_VIEWS.includes(view);

/** The page a step further in the sidebar, around its ends. Closed, the settings are one stop: the page last open there. */
export function neighborView(view: View, step: 1 | -1, lastSettings: View): View {
  const views = [...PAGES.map((item) => item.view), ...(isSettingsView(view) ? SETTINGS_VIEWS : [lastSettings])];
  return views[(views.indexOf(view) + step + views.length) % views.length]!;
}
