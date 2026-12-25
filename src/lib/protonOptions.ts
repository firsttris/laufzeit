import type { Fsr4Model } from "#lib/types.ts";

// The Proton switches worth showing up front. Which switches a runner offers
// at all comes from its own `proton` script (see `list_proton_options`);
// this list only decides how the familiar ones are presented, in this order.
// Keyed by Proton's internal config name rather than the variable, since
// that stays put when a variable gets an alias or is renamed. Anything a
// runner offers that isn't listed here still shows up, under "Erweitert".
//
// Labels/descriptions live in the i18n dictionaries under protonOptions.<key>
// (descriptions say what switching *on* does: for the `PROTON_NO_*` ones
// that means turning something off).
export const PROTON_OPTION_ORDER: string[] = [
  "hdr",
  "forcehdr",
  "wayland",
  "wined3d",
  "dlss",
  "ngxupdater",
  "fsr4",
  "fsr4rdna3",
  "mlfg",
  "xess",
  "optiscaler",
  "lowlatencylayer",
  "disablenvapi",
  "forcenvapi",
  "nontsync",
  "nofsync",
  "localshadercache",
  "forcelgadd",
  "sdlinput",
  "steaminputfallback",
  "sonyxinput",
  "dualsenseasdualshock4",
  "pipewire",
];

// The variants of FSR 4's model, in the order the picker shows them; "auto"
// leaves the choice to Proton.
export const FSR4_MODELS: Fsr4Model[] = ["auto", "fp8", "int8", "int8_lite", "int8_rdna2"];
