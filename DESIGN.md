---
version: alpha
name: DVD-Audio Maker Mobile & Adaptive Design System
description: >
  Material 3 Expressive (MD3E) design system for the DVD-Audio Maker Android,
  tablet, and foldable Flutter client backed by the shared Rust authoring core.
  Aligns with official Google MD3E apps (Gmail, Google Messages, Android 16
  Settings) through high-contrast tonal container framing, docked 64dp flexible
  navigation bars, vibrant floating toolbars, 5-seed Material You dynamic color,
  editorial w800 typography, spring-physics motion tokens, polygonal shape
  containers, wavy progress indicators, and Google 4-color family branding.
colors:
  brand-seed: "#1B8DB4"
  light:
    primary: "#006685"
    on-primary: "#FFFFFF"
    primary-container: "#BFE9FF"
    on-primary-container: "#004D65"
    primary-fixed: "#BFE9FF"
    primary-fixed-dim: "#6BD2FF"
    on-primary-fixed: "#001F2A"
    on-primary-fixed-variant: "#004D65"
    secondary: "#46617A"
    on-secondary: "#FFFFFF"
    secondary-container: "#CDE5FF"
    on-secondary-container: "#2E4961"
    secondary-fixed: "#CDE5FF"
    secondary-fixed-dim: "#AEC9E6"
    on-secondary-fixed: "#001D32"
    on-secondary-fixed-variant: "#2E4961"
    tertiary: "#475E8A"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#D7E2FF"
    on-tertiary-container: "#2F4771"
    tertiary-fixed: "#D7E2FF"
    tertiary-fixed-dim: "#AFC7F8"
    on-tertiary-fixed: "#001A40"
    on-tertiary-fixed-variant: "#2F4771"
    error: "#BA1A1A"
    on-error: "#FFFFFF"
    error-container: "#FFDAD6"
    on-error-container: "#93000A"
    surface: "#F4FAFF"
    surface-dim: "#D1DCE3"
    surface-bright: "#F4FAFF"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#EAF5FC"
    surface-container: "#E5EFF7"
    surface-container-high: "#DFEAF1"
    surface-container-highest: "#D9E4EB"
    on-surface: "#131D22"
    on-surface-variant: "#3B4950"
    outline: "#6B7981"
    outline-variant: "#BAC9D1"
    shadow: "#000000"
    scrim: "#000000"
    inverse-surface: "#283237"
    on-inverse-surface: "#E7F2FA"
    inverse-primary: "#6BD2FF"
  dark:
    primary: "#6BD2FF"
    on-primary: "#003547"
    primary-container: "#004D65"
    on-primary-container: "#BFE9FF"
    primary-fixed: "#BFE9FF"
    primary-fixed-dim: "#6BD2FF"
    on-primary-fixed: "#001F2A"
    on-primary-fixed-variant: "#004D65"
    secondary: "#AEC9E6"
    on-secondary: "#163349"
    secondary-container: "#2E4961"
    on-secondary-container: "#CDE5FF"
    secondary-fixed: "#CDE5FF"
    secondary-fixed-dim: "#AEC9E6"
    on-secondary-fixed: "#001D32"
    on-secondary-fixed-variant: "#2E4961"
    tertiary: "#AFC7F8"
    on-tertiary: "#163059"
    tertiary-container: "#2F4771"
    on-tertiary-container: "#D7E2FF"
    tertiary-fixed: "#D7E2FF"
    tertiary-fixed-dim: "#AFC7F8"
    on-tertiary-fixed: "#001A40"
    on-tertiary-fixed-variant: "#2F4771"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    surface: "#0A151A"
    surface-dim: "#0A151A"
    surface-bright: "#303B40"
    surface-container-lowest: "#060F14"
    surface-container-low: "#131D22"
    surface-container: "#172126"
    surface-container-high: "#212B31"
    surface-container-highest: "#2C363C"
    on-surface: "#D9E4EB"
    on-surface-variant: "#BAC9D1"
    outline: "#85939B"
    outline-variant: "#3B4950"
    shadow: "#000000"
    scrim: "#000000"
    inverse-surface: "#D9E4EB"
    on-inverse-surface: "#283237"
    inverse-primary: "#006685"
typography:
  families:
    sans: "Roboto, system-ui, sans-serif"
    cjk-fallback: "Noto Sans SC, Noto Sans TC, Noto Sans JP, Noto Sans KR, sans-serif"
    mono: "JetBrains Mono, Noto Sans Mono, monospace"
  display-large:
    fontFamily: "{typography.families.sans}"
    fontSize: "57px"
    fontWeight: "800"
    lineHeight: "1.12"
    letterSpacing: "-0.8px"
  display-medium:
    fontFamily: "{typography.families.sans}"
    fontSize: "45px"
    fontWeight: "800"
    lineHeight: "1.16"
    letterSpacing: "-0.6px"
  display-small:
    fontFamily: "{typography.families.sans}"
    fontSize: "36px"
    fontWeight: "800"
    lineHeight: "1.22"
    letterSpacing: "-0.5px"
  headline-large:
    fontFamily: "{typography.families.sans}"
    fontSize: "32px"
    fontWeight: "800"
    lineHeight: "1.25"
    letterSpacing: "-0.5px"
  headline-medium:
    fontFamily: "{typography.families.sans}"
    fontSize: "28px"
    fontWeight: "700"
    lineHeight: "1.29"
    letterSpacing: "-0.3px"
  headline-small:
    fontFamily: "{typography.families.sans}"
    fontSize: "24px"
    fontWeight: "700"
    lineHeight: "1.33"
    letterSpacing: "-0.2px"
  stat-value:
    fontFamily: "{typography.families.sans}"
    fontSize: "24px"
    fontWeight: "800"
    lineHeight: "1.2"
    letterSpacing: "-0.4px"
  title-large:
    fontFamily: "{typography.families.sans}"
    fontSize: "22px"
    fontWeight: "700"
    lineHeight: "1.27"
    letterSpacing: "-0.2px"
  title-medium:
    fontFamily: "{typography.families.sans}"
    fontSize: "16px"
    fontWeight: "600"
    lineHeight: "1.5"
    letterSpacing: "0px"
  title-small:
    fontFamily: "{typography.families.sans}"
    fontSize: "14px"
    fontWeight: "700"
    lineHeight: "1.43"
    letterSpacing: "0.1px"
  body-large:
    fontFamily: "{typography.families.sans}"
    fontSize: "16px"
    fontWeight: "400"
    lineHeight: "1.5"
    letterSpacing: "0.5px"
  body-medium:
    fontFamily: "{typography.families.sans}"
    fontSize: "14px"
    fontWeight: "400"
    lineHeight: "1.43"
    letterSpacing: "0.25px"
  body-small:
    fontFamily: "{typography.families.sans}"
    fontSize: "12px"
    fontWeight: "400"
    lineHeight: "1.33"
    letterSpacing: "0.4px"
  label-large:
    fontFamily: "{typography.families.sans}"
    fontSize: "14px"
    fontWeight: "600"
    lineHeight: "1.43"
    letterSpacing: "0.1px"
  label-medium:
    fontFamily: "{typography.families.sans}"
    fontSize: "12px"
    fontWeight: "600"
    lineHeight: "1.33"
    letterSpacing: "0.5px"
  label-small:
    fontFamily: "{typography.families.sans}"
    fontSize: "11px"
    fontWeight: "500"
    lineHeight: "1.45"
    letterSpacing: "0.5px"
  code-log:
    fontFamily: "{typography.families.mono}"
    fontSize: "12px"
    fontWeight: "400"
    lineHeight: "1.5"
    letterSpacing: "0px"
spacing:
  hairline: "2px"
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  group-gap: "24px"
  xxl: "32px"
  fab-clearance: "112px"
rounded:
  pressed-inner: "4px"
  inner: "6px"
  segment-inner: "8px"
  pressed-pill: "12px"
  input: "16px"
  large-increased: "20px"
  group: "24px"
  pane: "28px"
  dialog: "28px"
  hero: "32px"
  status-hero: "36px"
  full: "9999px"
motion:
  default-spatial:
    duration: "500ms"
    timingFunction: "cubic-bezier(0.38, 1.21, 0.22, 1.00)"
  fast-spatial:
    duration: "350ms"
    timingFunction: "cubic-bezier(0.42, 1.67, 0.21, 0.90)"
  slow-spatial:
    duration: "650ms"
    timingFunction: "cubic-bezier(0.39, 1.29, 0.35, 0.98)"
  default-effects:
    duration: "200ms"
    timingFunction: "cubic-bezier(0.34, 0.80, 0.34, 1.00)"
  fast-effects:
    duration: "150ms"
    timingFunction: "cubic-bezier(0.31, 0.94, 0.34, 1.00)"
  slow-effects:
    duration: "300ms"
    timingFunction: "cubic-bezier(0.34, 0.88, 0.34, 1.00)"
components:
  filled-button:
    backgroundColor: "{colors.light.primary}"
    textColor: "{colors.light.on-primary}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.lg}"
    height: "48px"
  expressive-fab:
    backgroundColor: "{colors.light.primary}"
    textColor: "{colors.light.on-primary}"
    typography: "{typography.title-medium}"
    rounded: "{rounded.large-increased}"
    padding: "{spacing.xl}"
    height: "64px"
  expressive-split-button:
    backgroundColor: "{colors.light.primary}"
    textColor: "{colors.light.on-primary}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.xl}"
    height: "48px"
  connected-button-group:
    backgroundColor: "{colors.light.surface-container}"
    selectedBackgroundColor: "{colors.light.primary}"
    textColor: "{colors.light.on-surface-variant}"
    selectedTextColor: "{colors.light.on-primary}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.xs}"
    height: "48px"
  expressive-navigation-bar:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface-variant}"
    selectedTextColor: "{colors.light.on-secondary-container}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.full}"
    padding: "{spacing.sm}"
    height: "64px"
  expressive-navigation-rail:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface-variant}"
    selectedTextColor: "{colors.light.on-secondary-container}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.pane}"
    padding: "{spacing.md}"
    width: "92px"
  expressive-floating-toolbar:
    backgroundColor: "{colors.light.primary-container}"
    textColor: "{colors.light.on-primary-container}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.sm}"
    height: "64px"
  settings-group:
    backgroundColor: "{colors.light.surface-container-lowest}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.body-large}"
    rounded: "{rounded.group}"
    padding: "{spacing.lg}"
  readiness-hero:
    backgroundColor: "{colors.light.primary-container}"
    textColor: "{colors.light.on-primary-container}"
    typography: "{typography.title-large}"
    rounded: "{rounded.hero}"
    padding: "{spacing.xl}"
  task-status-hero:
    backgroundColor: "{colors.light.surface-container-lowest}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.headline-small}"
    rounded: "{rounded.status-hero}"
    padding: "{spacing.xl}"
  stat-block:
    backgroundColor: "{colors.light.surface-container}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.stat-value}"
    rounded: "{rounded.large-increased}"
    padding: "{spacing.lg}"
  dialog:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.body-medium}"
    rounded: "{rounded.dialog}"
    padding: "{spacing.xl}"
---

# DVD-Audio Maker — Material 3 Expressive Design System

## Overview

**Design Aesthetic**: *Tactile High-Precision Audio Mastering Studio* — uniting Google's official Material 3 Expressive (MD3E) component vocabulary and first-party app patterns (Gmail, Google Messages, Android 16 Settings) with studio-grade audio authoring ergonomics, crisp figure-ground container contrast, vibrant dynamic palettes, editorial `w800` display typography, and physical underdamped spring motion.

This specification governs the Flutter UI client in `@apps/android/lib/src/theme/app_theme.dart`, `@apps/android/lib/src/ui/home_screen.dart`, and the shared widget primitives across phone, foldable, tablet, and desktop window classes, backed natively by Android 12–16+ host integration in `@apps/android/android/app/src/main/java/com/dvda/maker/MainActivity.kt` and `@apps/android/lib/bridge.dart`. (The Windows desktop client in `@rust/crates/dvda-desktop/ui/theme.slint` follows Windows 11 Fluent 2 independently while sharing all Rust authoring and localization logic.)

### Platform Scope & Implementation Architecture

- **Framework Stack**: Flutter `3.50.3` (Dart SDK `^3.13.0`), `material_ui: 1.13.0`, and `material_color_utilities: 0.13.0` (`@apps/android/pubspec.yaml`), compiled against `compileSdk = 37`, `targetSdk = 37`, and `minSdk = 24`.
- **Native M3E Opt-In & Custom Expressive Primitives**: Standard Material buttons (`FilledButtonThemeData`, `ElevatedButtonThemeData`, `OutlinedButtonThemeData`, `IconButtonThemeData`) explicitly enable `StyleVariant.material3Expressive`, while `Springs.expressive*`, `MaterialShapes` (35-polygon library), and `DynamicSchemeVariant.vibrant` power custom M3E components (`ExpressiveNavigationBar`, `ExpressiveNavigationRail`, `ExpressiveFloatingToolbar`, `ExpressiveFab`, `ExpressiveSplitButton`, `ConnectedButtonGroup`, `SettingsGroup`, `WavyCircularProgress`, `WavyLinearProgress`, `ExpressiveLoadingIndicator`).
- **Google First-Party MD3E Alignment (Gmail & Android 16 Settings)**:
  - **Crisp Container-on-Canvas Framing**: Tinted outer chrome (`surfaceContainerHigh` / `surfaceContainer`) frames high-contrast content cards and sheets (`surfaceContainerLowest` `#FFFFFF` in light mode, `surfaceContainerHigh` `#212B31` in dark mode) without drop shadows or hairline `Divider` clutter.
  - **Calm Docked Navigation + Single Floating CTA**: Top-level phone navigation uses a docked `64dp` **Flexible Navigation Bar** (`elevation: 0`), preventing visual collision with the floating `64dp` primary `ExpressiveFab`, while detached stadium pills are reserved strictly for contextual `ExpressiveFloatingToolbar` overlays (`LogViewerPage`).
  - **Non-Competing Semantic Color Hierarchy**: `primary` marks primary actions and checked toggle segments, `secondaryContainer` marks selection states (navigation pills, `ChoiceCard`, tonal buttons), and `tertiary` is reserved for contrasting accents (task notices, update banners, success badges).

---

## Colors

Color generation operates in two modes controlled by the user's dynamic-color preference in `@apps/android/lib/src/app.dart` and implemented in `@apps/android/lib/src/theme/app_theme.dart`:

1. **Brand Fallback Palette (`DynamicSchemeVariant.vibrant`)**: When Material You dynamic colors are disabled or unavailable (`API < 31`), `AppTheme.light()` and `AppTheme.dark()` generate a high-chroma vibrant scheme from `AppTheme.brandSeed` (`#1B8DB4`), maintaining accessible contrast ratios (`>= 4.5:1` for body text and `>= 3:1` for large UI indicators).
2. **Live Material You Dynamic Color (`API 31+`)**: `MainActivity.kt` publishes the wallpaper accents (`system_accent1_500`, `system_accent2_500`, `system_accent3_500`, `system_neutral1_500`, `system_neutral2_500`) and, on Android 14+ (`API 34+`), the complete official system color roles (`system_primary_light`, `system_surface_container_dark`, `system_primary_fixed`, ...) via `MethodChannel('dvda/platform')`, refreshing on `onResume` / `onConfigurationChanged` (`systemPaletteChanged`). `@apps/android/lib/src/services/platform_service.dart` models this as `SystemDynamicPalette` (`lightRoles` / `darkRoles`). `AppTheme` mirrors the Android engine: a `DynamicSchemeVariant.tonalSpot` scheme from the primary accent (standard `T40` accents, `T90` containers, `T87–T100` low-chroma neutral surfaces), with secondary and tertiary hues taken from their own accents at the same standard tones, then overlays the exact Android 14+ system roles when present, so the app renders the identical palette that Gmail and Settings show. Containers are never pinned to mid-tone seeds (no `fidelity` / `content` variants), and UI code never fakes roles with alpha overlays.

### Brand Fallback Semantic Palette (`#1B8DB4` Vibrant)

| Color Role | Light Mode Hex | Dark Mode Hex | Primary Surface / Semantic Usage |
| --- | --- | --- | --- |
| `primary` | `#006685` | `#6BD2FF` | Primary `FilledButton`, `ExpressiveFab`, `ExpressiveSplitButton`, selected `ConnectedButtonGroup` segment (M3E filled toggle), selected `ChoiceCard` `ShapeIcon`, active `Switch` & `Slider` tracks, `WavyCircularProgress` / `WavyLinearProgress` active wave |
| `on-primary` | `#FFFFFF` | `#003547` | Icons and labels inside `primary` buttons, `ExpressiveFab`, selected `ConnectedButtonGroup` segments, and vibrant toolbar active pills |
| `primary-container` | `#BFE9FF` | `#004D65` | Ready-state `ReadinessCard`, running `TaskStatusHero`, `AuthorCreditsPage` hero card, vibrant `ExpressiveFloatingToolbar` (`LogViewerPage`) |
| `on-primary-container` | `#004D65` | `#BFE9FF` | Ready icon badge, hero titles, and unselected vibrant toolbar action ink on `primary-container` |
| `secondary` | `#46617A` | `#AEC9E6` | Cancelled `TaskStatusHero` status badge, `FilledButton.tonal` selected toggle role |
| `on-secondary` | `#FFFFFF` | `#163349` | Ink on `secondary` fills |
| `secondary-container` | `#CDE5FF` | `#2E4961` | Active destination indicator pill in `ExpressiveNavigationBar` & `ExpressiveNavigationRail`, selected `ChoiceCard` container, `HomeScreen` tonal header action pill (`IconButton.filledTonal`), `SettingTile` leading `ShapeIcon` badge, info `NoteCard`, `FilledButton.tonal`, slider/progress inactive track |
| `on-secondary-container` | `#2E4961` | `#CDE5FF` | Active navigation icon & bold active navigation label, selected `ChoiceCard` title/description, `ShapeIcon` leading glyph, `FilledButton.tonal` ink |
| `tertiary` | `#475E8A` | `#AFC7F8` | Contrasting accents only: task notice `Badge`, highlighted `StatBlock`, warning diagnostic icon, success `TaskStatusHero` badge |
| `tertiary-container` | `#D7E2FF` | `#2F4771` | Completed `TaskStatusHero`, `UpdateHost` in-app update banner, warning `NoteCard` |
| `on-tertiary-container` | `#2F4771` | `#D7E2FF` | `UpdateHost` banner copy, success `TaskStatusHero` ink, warning `NoteCard` ink |
| `error` | `#BA1A1A` | `#FFB4AB` | Validation failure text, missing required SAF path subtitle, destructive `SettingTile` / split menu item (`discardAndCleanup`), failed `TaskStatusHero` badge |
| `error-container` | `#FFDAD6` | `#93000A` | Failed `TaskStatusHero`, error `NoteCard`, error `SnackBar`, destructive `SettingTile` `ShapeIcon` |
| `surface` | `#F4FAFF` | `#0A151A` | Base `ThemeData` surface fallback |
| `surface-bright` | `#F4FAFF` | `#303B40` | Bright surface accent role |
| `surface-container-lowest` | `#FFFFFF` | `#060F14` | Light-mode `SettingsGroup` cards, idle `TaskStatusHero`, incomplete `ReadinessCard`, full-screen `LogPanel` sheet (`LogViewerPage`), dark-mode recessed `StatBlock` / inline `LogPanel` wells |
| `surface-container-low` | `#EAF5FC` | `#131D22` | `BottomSheetTheme` modal sheet background |
| `surface-container` | `#E5EFF7` | `#172126` | Compact phone `Scaffold` canvas, large-screen `_PageSurface` (`28dp` rounded pane), resting `PageHeader`, light-mode filled `TextField`, unselected `ConnectedButtonGroup` segment & `StatBlock` well |
| `surface-container-high` | `#DFEAF1` | `#212B31` | Docked `ExpressiveNavigationBar`, large-screen `ExpressiveNavigationRail` outer frame, scrolled-under pinned `PageHeader`, dark-mode `SettingsGroup` cards & sheets, `Dialog` and `MenuAnchor` surfaces |
| `surface-container-highest` | `#D9E4EB` | `#2C363C` | Dark-mode filled `TextField` and unselected `ConnectedButtonGroup` segment, unselected `ChoiceCard` icon badge, inactive `Switch` track |
| `on-surface` | `#131D22` | `#D9E4EB` | Primary page titles, setting row titles, active input values, stat numerals |
| `on-surface-variant` | `#3B4950` | `#BAC9D1` | Subtitles, inactive navigation icons & labels, unselected `ConnectedButtonGroup` ink, path readouts |
| `outline` | `#6B7981` | `#85939B` | `OutlinedButton` border, unselected `Switch` border & thumb, unchecked radio indicator |
| `outline-variant` | `#BAC9D1` | `#3B4950` | Docked `ExpressiveNavigationBar` top hairline (`alpha 90`), standard toolbar rim, `ExpressiveAppLogo` tile border |

### Tonal Surface Layering Order (Gmail & Android 16 Container Model)

Content hierarchy avoids drop shadows on scrollable cards by stepping cleanly across tonal luminance tiers:

1. **Outer Navigation Chrome**: `surfaceContainerHigh` encloses the docked `64dp` `ExpressiveNavigationBar` on phones (`< 600dp`), the `ExpressiveNavigationRail` frame on tablets/foldables (`>= 600dp`), and the pinned `PageHeader` once content scrolls underneath.
2. **Page Canvas**: `surfaceContainer` paints the scrollable page backdrop (`28dp` rounded `_PageSurface` sheet inset `8dp` inside the rail frame on `>= 600dp`; full-bleed edge-to-edge canvas on `< 600dp` and pushed secondary routes).
3. **Elevated-by-Tone Content Cards (`groupItemColor`)**: `surfaceContainerLowest` (`#FFFFFF`) in light mode and `surfaceContainerHigh` (`#212B31`) in dark mode lift `SettingsGroup` tiles, idle `TaskStatusHero`, incomplete `ReadinessCard`, `_LogCard`, and full-screen `LogPanel` crisply off the `surfaceContainer` canvas.
4. **Recessed In-Card Wells & Controls**: `surfaceContainer` (light) / `surfaceContainerHighest` or `surfaceContainerLowest` (dark) recess filled `TextField` boxes, unselected `ConnectedButtonGroup` pills, `StatBlock` metrics, and inline `LogPanel` viewports inside cards.
5. **Floating Transient Chrome**: Real shadow elevation (`3–6dp`) is reserved strictly for `ExpressiveFab` (`3dp` rest / `1dp` pressed), `ExpressiveFloatingToolbar` (`4dp`), `MenuAnchor` popups (`4dp`), and `Dialog` modals (`6dp`).

---

## Typography

Typography implements the MD3E editorial voice in `@apps/android/lib/src/theme/app_theme.dart`: display and primary headline tiers carry extra-bold (`w800`) weight with tight negative tracking, whereas operational labels and subtitles use balanced `w700`–`w400` weights for scannability.

### Type Scale Tokens

| Style Role | Font Family | Size | Weight | Line Height | Letter Spacing | Architectural Usage |
| --- | --- | --- | --- | --- | --- | --- |
| `display-large` | Roboto + CJK fallback | `57px` | `800` | `1.12` | `-0.8px` | Expressive hero numbers & splash numerals |
| `display-medium` | Roboto + CJK fallback | `45px` | `800` | `1.16` | `-0.6px` | Promotional display statements |
| `display-small` | Roboto + CJK fallback | `36px` | `800` | `1.22` | `-0.5px` | `WavyCircularProgress` center percentage readout (`-1.0px` tracking) |
| `headline-large` | Roboto + CJK fallback | `32px` | `800` | `1.25` | `-0.5px` | Expanded `PageHeader` title across tabs & pushed pages |
| `headline-medium` | Roboto + CJK fallback | `28px` | `700` | `1.29` | `-0.3px` | `AuthorCreditsPage` hero application title |
| `headline-small` | Roboto + CJK fallback | `24px` | `700` | `1.33` | `-0.2px` | `TaskStatusHero` status headline & modal `AlertDialog` titles |
| `stat-value` | Roboto + `tnum` | `24px` | `800` | `1.20` | `-0.4px` | `StatBlock` elapsed timer & diagnostic counters (`@apps/android/lib/src/ui/widgets/expressive.dart`) |
| `title-large` | Roboto + CJK fallback | `22px` | `700` | `1.27` | `-0.2px` | Collapsed `PageHeader` pinned title, `ReadinessCard` status header |
| `title-medium` | Roboto + CJK fallback | `16px` | `600` | `1.50` | `0px` | Extended `ExpressiveFab` label (`w700`), `ChoiceCard` & `_LogCard` titles |
| `title-small` | Roboto + CJK fallback | `14px` | `700` | `1.43` | `0.1px` | `GroupHeader` chromatic section headings (`primary` ink) |
| `body-large` | Roboto + CJK fallback | `16px` | `400` | `1.50` | `0.5px` | `SettingTile` titles (`w500`; `w700` when selected in language list), bio copy |
| `body-medium` | Roboto + CJK fallback | `14px` | `400` | `1.43` | `0.25px` | `PageHeader` subtitles, tile supporting text, `NoteCard` copy, dialog bodies |
| `body-small` | Roboto + CJK fallback | `12px` | `400` | `1.33` | `0.4px` | Tooltips and dense metadata |
| `label-large` | Roboto + CJK fallback | `14px` | `600` | `1.43` | `0.1px` | Standard buttons (`15px`), `ConnectedButtonGroup` (`w700` selected), `ExpressiveFloatingToolbar`, extended rail items |
| `label-medium` | Roboto + CJK fallback | `12px` | `600` | `1.33` | `0.5px` | `ExpressiveNavigationBar` / collapsed rail labels (`w700` selected), `StatBlock` & `SettingTextField` captions |
| `label-small` | Roboto + CJK fallback | `11px` | `500` | `1.45` | `0.5px` | Auxiliary micro-badges |
| `code-log` | JetBrains Mono / CJK | `12px` | `400` | `1.50` | `0px` | `@apps/android/lib/src/ui/widgets/common.dart` `logTextStyle` & `LicenseTextPage` monospace body |

### Dynamic Header & Tabular Numeral Rules

- **Interpolated Flexible Header Morph (`@apps/android/lib/src/ui/widgets/page_header.dart`)**: Scrolling collapses `PageHeader` continuously between `headlineLarge` (`32px`, `w800`, `-0.5px`) and `titleLarge` (`22px`, `w700`, `-0.2px`), gliding `titleLeft` from `20dp` to `60dp` around any leading `BackButton` while fading out the `bodyMedium` subtitle over the first `45%` of travel and subtly shifting the pinned bar surface from `surfaceContainer` to `surfaceContainerHigh`.
- **Tabular Figures (`tnum`)**: `StatBlock`, `WavyCircularProgress` percentage indicators, and `MenuSection` cover-dimming percentages enforce `FontFeature.tabularFigures()` so live `150ms` incremental updates (`@apps/android/lib/src/services/app_controller.dart`) never cause horizontal jitter.
- **5-Locale CJK Fallback**: Bundled or system Noto Sans CJK fallbacks in `AppTheme` preserve unified baseline alignment across Simplified Chinese (`zh-CN`), Traditional Chinese (`zh-TW`), English (`en`), Japanese (`ja`), and Korean (`ko`) configured in `@apps/android/lib/src/localization/app_strings.dart`.

---

## Layout

### Responsive Window Breakpoints

`@apps/android/lib/src/ui/home_screen.dart` adapts top-level chrome continuously across three Material 3 window classes while keeping mounted editor state and scroll positions intact:

| Window Class | Width Range | Primary Navigation Chrome | Primary Build Trigger | Content Pane Treatment |
| --- | --- | --- | --- | --- |
| Compact (Phones) | `< 600dp` | Docked `ExpressiveNavigationBar` (`64dp` flexible bar height + bottom `SafeArea` on `surfaceContainerHigh`, `elevation: 0`) | Floating `ExpressiveFab` (`64dp` tall; splits when `hasUnfinishedProgress` is `true`), hides on downward scroll (`>= 24dp`) and returns on `>= 8dp` upward scroll or scroll edges | Full-bleed `surfaceContainer` scroll view with crisp `#FFFFFF` / `surfaceContainerHigh` cards; `16dp` side padding; `112dp` bottom clearance |
| Medium (Foldables / Tablets) | `600dp – 1199dp` | `ExpressiveNavigationRail` collapsed (`92dp` wide vertical items) on `surfaceContainerHigh` | Compact `64dp` icon `ExpressiveFab` + interactive two-line caption pinned at rail top | `_PageSurface` rounded container sheet (`28dp` radius on `surfaceContainer`) inset `8dp` from top/end/bottom, `24dp` horizontal padding |
| Expanded (Desktop / Landscape Tablet) | `>= 1200dp` | `ExpressiveNavigationRail` extended (`232dp` wide horizontal stadium rows) on `surfaceContainerHigh` | Extended `ExpressiveFab` (with split menu when resumable) aligned inside rail header | `_PageSurface` (`28dp` radius), `24dp` horizontal padding, max content width capped at `760dp` (single column) or `1200dp` (two-pane) |

### Section-Level Two-Pane Layouts & Page Header Unification

- **Setup Tab (`@apps/android/lib/src/ui/sections/basics_section.dart`)**: Switches via `AdaptivePageColumns` (`@apps/android/lib/src/ui/widgets/adaptive_page_columns.dart`) at `constraints.maxWidth >= 860dp` from `760dp` single-column stack to a centered `1200dp` `5:6` two-pane `Flex` (`ReadinessCard` + advanced group/hint in the leading column; Folders + Disc groups in the trailing column).
- **Audio Tab (`@apps/android/lib/src/ui/sections/audio_section.dart`)**: Switches at `maxWidth >= 700dp` to an equal-height 3-column `ChoiceCard` row (`LPCM`, `MLP`, `External MLP`) above format groups.
- **Task Tab (`@apps/android/lib/src/ui/sections/task_section.dart`)**: Splits at `maxWidth >= 860dp` into a `5:6` two-pane layout (`TaskStatusHero` + status notes + live diagnostics group on the left; `_LogCard` with stadium search bar and `ConnectedButtonGroup` filter on the right).
- **Credits & About (`@apps/android/lib/src/ui/author_credits_page.dart`)**: Uses the same `>= 860dp` `5:6` two-pane layout (`_Hero` + App Info/Update check on the left; Developer + Bundled Licenses on the right).
- **Unified Secondary Routes**: `SettingsPage` (`@apps/android/lib/src/ui/settings_page.dart`), `AuthorCreditsPage`, and `LicenseTextPage` share `PageHeader(implyLeading: true)` with `PageHeader.snapScrollEnd` and `allowSnapshotting: false` so pushed pages play their live `StaggeredEntrance` smoothly during predictive-back route transitions.

---

## Elevation & Depth

Material 3 Expressive replaces drop shadows on cards and bottom navigation bars with tonal surface contrast (`elevation: 0`), reserving shadow elevation strictly for floating action overlays and popups:

| Surface / Layer | Elevation | Shadow Tint | Tonal / Rim Treatment |
| --- | --- | --- | --- |
| `SettingsGroup`, `ChoiceCard`, `TaskStatusHero`, `ReadinessCard`, `_LogCard` | `0dp` | None | Separated from `surfaceContainer` canvas by crisp tonal contrast (`surfaceContainerLowest` `#FFFFFF` light / `surfaceContainerHigh` `#212B31` dark) and `2dp` hairline gaps |
| `ExpressiveNavigationBar` (Docked Flexible Bar) | `0dp` | None | Full-width `surfaceContainerHigh` tonal chrome with subtle `1dp` top hairline (`outlineVariant.withAlpha(90)`) |
| `PageHeader` (Resting -> Scrolled Under) | `0dp` | None | Interpolates smoothly from `surfaceContainer` to `surfaceContainerHigh` as content scrolls beneath the pinned toolbar |
| `ExpressiveFab` (rest / pressed) | `3dp` / `1dp` | `scheme.shadow` | Smoothly lowers elevation via `SpringCurve.fastEffects` on press to convey physical depression |
| `ExpressiveFloatingToolbar` (`@apps/android/lib/src/ui/widgets/log_panel.dart`) | `4dp` | `scheme.shadow` | Detached `64dp` vibrant `primaryContainer` stadium pill floating above the `28dp` rounded `LogPanel` sheet |
| `MenuAnchor` / `ExpressiveSplitButton` popup (`menuTheme`) | `4dp` | `scheme.shadow` | `surfaceContainerHigh` fill with `20dp` (`rounded.large-increased`) outer corners |
| `Dialog` / Modal overlays (`showExpressiveDialog`) | `6dp` | `scheme.scrim` (`32%`) | `28dp` corner radius on `surfaceContainerHigh` with spring scale-and-fade transitions |
| System Chrome & Predictive Back | Edge-to-edge | Transparent | Transparent status/nav bars (`SystemUiMode.edgeToEdge`) in `MainActivity.kt` + `app.dart`, plus `android:enableOnBackInvokedCallback="true"` in `@apps/android/android/app/src/main/AndroidManifest.xml` |

---

## Shapes

### Corner Radius Scale & Asymmetric Grouped Containers

The corner scale incorporates official MD3E steps (`4dp` pressed-inner, `6dp`–`8dp` connected inner, `12dp` medium/pressed-pill, `16dp` filled input, **`20dp` `largeIncreased`**, `24dp` grouped list outer, `28dp` sheet/pane/dialog/search-pill, `32dp`–`36dp` hero containers, and `9999px` full stadium).

Grouped lists follow Android 16 & Gmail Settings MD3E segmented geometry (`@apps/android/lib/src/ui/widgets/expressive.dart`): a group's outer boundary adopts a **`24dp`** radius while internal rows meet across a **`6dp`** inner radius separated by a **`2dp`** (`spacing.hairline`) canvas gap—with zero `Divider` lines. When a conditional row reveals at the bottom of a group (such as 16-bit dithering in `AudioSection` or expanded menu options in `MenuSection`), the former last row animates its bottom corners from `24dp` to `6dp` on `SpringCurve.fastSpatial`.

Interactive controls morph between round and squarer corners on pointer contact and active selection:
- **Standard Buttons (`FilledButton`, `FilledButton.tonal`, `ElevatedButton`, `OutlinedButton`, `TextButton`)**: Stadium (`9999px`) resting -> **`12dp`** while pressed (`StyleVariant.material3Expressive` + `SpringButton` `0.96` scale squish).
- **`IconButton` / `IconButton.filledTonal`**: Circle/pill resting -> rounded square on press via `StyleVariant.material3Expressive` + `SpringButton.icon` (`0.94` scale squish).
- **`ExpressiveFab`**: `20dp` (`largeIncreased`) outer resting (`6dp` inner when split) -> `12dp` outer / `4dp` inner on press; opening the split menu morphs the trailing trigger into a `20dp` symmetric capsule.
- **`ExpressiveSplitButton`**: `height / 2` (`24dp`) outer / `6dp` inner resting -> `12dp` outer / `4dp` inner on press; opening its `MenuAnchor` springs the trailing trigger's inner corners to `24dp` (full circle/pill) while rotating the chevron `180°`.
- **`ConnectedButtonGroup`**: Outer caps hold stadium corners (`24dp`), unselected interior neighbors meet at `8dp` (`4dp` while pressed), and the **selected segment morphs its inner corners to `24dp` (full stadium pill)**.
- **`ChoiceCard`**: `18dp` unselected -> `12dp` while pressed -> **`28dp`** once selected.

### Polygonal `MaterialShapes` & Google 4-Color Brand Vocabulary

Key status milestones wrap `ShapeIcon` (`@apps/android/lib/src/ui/widgets/expressive.dart`) around polygons from `material_ui`'s 35-shape library, while application branding uses Google's four-color white-tile icon system:

| Surface Context | Assigned Shape / Geometry | Visual Meaning |
| --- | --- | --- |
| `ReadinessCard` (Incomplete vs Ready) | `clover4Leaf` -> `cookie12Sided` | Morphs with `SpringBounce` (`from: 0.7`) once mandatory SAF folders and audio parameters are valid |
| `AudioSection` `ChoiceCard` (`LPCM` / `MLP` / `External`) | `circle` (idle) -> `sunny` / `clover4Leaf` / `cookie9Sided` (selected) | Distinguishes uncompressed LPCM, lossless MLP encoding, and external stream passthrough at a glance |
| `TaskStatusHero` Outcomes | `cookie9Sided` (idle), `cookie12Sided` (success), `pentagon` (cancelled), `cookie4Sided` (failure) | Communicates authoring completion state before a single word is read |
| `ExpressiveLoadingIndicator` | 7-polygon morphing cycle (`softBurst` -> `cookie9Sided` -> `pentagon` -> `pill` -> `sunny` -> `cookie4Sided` -> `oval`) | Organic non-monotonous loading feedback (`38/48` active scale when contained) during SAF checks or indeterminate task startup |
| `ExpressiveAppLogo` & Adaptive Launcher Icon | Pure-white (`#FFFFFF`) rounded-square tile (`26%` radius) + Google 4-color sweep-gradient optical disc (`#EA4335`, `#FBBC05`, `#34A853`, `#2D96D8`/`#4285F4`) + `2.0dp` moat + Google Blue (`#5394FF`–`#1B6EF3`) 4-bar equalizer badge | Unified Google first-party 4-color white-background brand identity across Android `108dp` adaptive XML (`@apps/android/android/app/src/main/res/drawable/ic_launcher_foreground.xml`), Android 13+ `<monochrome>` themed silhouette, and interactive in-app `ExpressiveAppLogo` (`@apps/android/lib/src/ui/widgets/app_logo.dart`) with theme-adaptive hairline border |

---

## Motion & Micro-interaction

All choreography obeys the dual-channel **MD3E Motion Physics** scheme in `@apps/android/lib/src/theme/app_theme.dart` (`SpringCurve`) and `@apps/android/lib/src/ui/widgets/motion.dart`:

### Spring Curve Catalog

| Token | Backing `SpringDescription` | Approx. Settling Window | CSS Bezier Equivalent | Strict Usage Rule |
| --- | --- | --- | --- | --- |
| `default-spatial` | `stiffness: 380.0`, `dampingRatio: 0.8` | `500ms` | `cubic-bezier(0.38, 1.21, 0.22, 1.00)` | Layout expansion, `AnimatedReveal` height, FAB extend/collapse & split-trigger reveal, `_ActionLabel` width resize |
| `fast-spatial` | `stiffness: 800.0`, `dampingRatio: 0.6` | `350ms` | `cubic-bezier(0.42, 1.67, 0.21, 0.90)` | High-overshoot tactile response: button press squish (`0.94–0.97`), corner-radius morphing, nav pill expansion, `0.15` segment flex widening, `SpringBounce`, dialog scale-in |
| `slow-spatial` | `stiffness: 200.0`, `dampingRatio: 0.8` | `650ms` | `cubic-bezier(0.39, 1.29, 0.35, 0.98)` | `StaggeredEntrance` vertical cascade and continuous scroll-away `ExpressiveFab` exit travel |
| `default-effects` | `stiffness: 1600.0`, `dampingRatio: 1.0` | `200ms` | `cubic-bezier(0.34, 0.80, 0.34, 1.00)` | Critically damped container color transitions, progress value interpolation, `FadeThroughSwitcher` incoming page opacity |
| `fast-effects` | `stiffness: 3800.0`, `dampingRatio: 1.0` | `150ms` | `cubic-bezier(0.31, 0.94, 0.34, 1.00)` | Immediate opacity exits, `AnimatedTones` control fills, `FadeScaleSwitch` glyph fades, FAB press elevation |
| `slow-effects` | `stiffness: 800.0`, `dampingRatio: 1.0` | `300ms` | `cubic-bezier(0.34, 0.88, 0.34, 1.00)` | App-wide light/dark and live Material You `MaterialApp` theme interpolation |

### Core Motion Invariants

1. **Spatial Overshoots, Effects Clamp**: Never attach an underdamped spatial spring (`dampingRatio < 1.0`) directly to unclamped `Opacity` or `Color.lerp` — overshoot beyond `[0, 1]` asserts or flashes hues. Every opacity or color channel must be driven by an `Effects` spring or explicitly clamped to `[0.0, 1.0]`.
2. **Single-`Opacity` FAB Tree**: `ExpressiveFab` wraps its entire subtree (including split menu triggers and rail captions) inside strictly **one** `Opacity` widget (using `FadeTransition` for inner label swaps) so visibility exits are unified and testable.
3. **Neighbor Flex Reactivity**: Pressing any segment in `ConnectedButtonGroup` triggers `_pressGrowth = 0.15` on `SpringCurve.fastSpatial`, causing the touched pill to swell laterally while same-row neighbors yield smoothly without affecting other grid rows.
4. **Wavy Progress Telemetry (`@apps/android/lib/src/ui/widgets/wavy_progress.dart`)**:
   - `WavyCircularProgress` draws a sinusoidal active arc (`size: 176dp` in `TaskStatusHero`, `strokeWidth: 12dp`, `amplitude: 3.2dp`, `waves: 11`) with rounded end gaps.
   - `WavyLinearProgress` draws the matching horizontal M3E sinusoidal wave (`height: 10dp`, `strokeWidth: 4dp`, `amplitude: 2.5dp`, `wavelength: 24dp`, `trackGap: 6dp`, plus a `4dp` trailing stop-indicator dot) inside `UpdateHost` during background APK downloads. Both flatten smoothly at `0%`/`100%`, when paused/cancelling, or under reduced motion.
5. **Accessibility & High-Refresh Choreography**:
   - `reduceMotion(context)` checks `MediaQuery.maybeDisableAnimationsOf(context)`, snapping spatial springs, bypassing scale bounces, halting wave/polygon loops, and setting button `animationDuration` to `Duration.zero`.
   - `MainActivity.kt` requests high refresh rates on LTPO panels during active animations and builds, while `HapticFeedback` (`selectionClick`, `mediumImpact`, `heavyImpact`, `vibrate`) pairs tactile ticks to navigation, toggles, build starts, and terminal outcomes.

---

## Voice & Content Strategy

Every user-facing string lives in `@apps/android/lib/src/localization/app_strings.dart` (supporting Simplified Chinese, Traditional Chinese, English, Japanese, and Korean) and shares diagnostic phrasing and profile validation semantics directly with the Rust engine (`@apps/android/lib/bridge.dart`).

- **Precision Without Jargon**: Surface hardware and disc limits clearly (e.g., `DVD5`, `DVD9`, `4.7 GB`, `24-bit`, `96 kHz`), never truncating fractional capacities or sample rates used by mastering engineers.
- **Transparent Non-Mutating Validation**: Like the Windows host, Android never silently mutates an imported external profile. If an unsupported option (such as LPCM `20-bit` or an out-of-set sample rate) is loaded from a shared JSON profile, the UI preserves the setting, highlights the affected readiness chip in `errorContainer`, and surfaces the exact Rust validation warning.
- **Contextual Recovery & In-App Updates**: Unfinished build checkpoints (`hasUnfinishedProgress`) distinguish clearly between **Continue** (`FilledButton` / primary Split-FAB), **Restart** (`FilledButton.tonal` / split menu), and **Discard & Clean Up** (`error` destructive styling). Background update downloads report real-time verification and installation states inside `UpdateHost` and `AuthorCreditsPage`.
- **Structured Log Parity**: Incremental polling (`150ms` intervals) formats Rust lines once; **All** vs **Issues Only** toggles and search queries inside `TaskSection` and `LogViewerPage` stay synchronized bidirectionally while `Export Log` always writes the complete unfiltered diagnostic transcript.

---

## Components

| Component | Source File | Anatomy & Expressive Behavior | Token Bindings |
| --- | --- | --- | --- |
| `ExpressiveNavigationBar` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Official MD3E docked Flexible Navigation Bar (`minHeight: 64dp` + bottom `SafeArea`, `elevation: 0`), `56×32dp` `secondaryContainer` pill expanding on `SpringCurve.fastSpatial`, `SpringBounce` icon swap, `w700` `onSecondaryContainer` active label, live task `Badge` | `surface-container-high`, `secondary-container`, `on-secondary-container`, `label-medium` |
| `ExpressiveNavigationRail` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Collapsed vertical rail (`92dp`) `< 1200dp` morphing continuously to extended horizontal stadium rail (`232dp`) `>= 1200dp`, sharing identical pill springs, chromatic active labels, `Badge`, and top-mounted `ExpressiveFab` | `surface-container-high`, `secondary-container`, `on-secondary-container`, `label-medium`, `label-large` |
| `ExpressiveFab` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Primary `64dp` authoring CTA morphing between extended pill (`actionBuild`), compact rail button with interactive caption, or two-segment Split FAB (`buildContinue` + `48×64dp` chevron trigger) with single-`Opacity` `slowSpatial` scroll exit | `primary`, `on-primary`, `rounded.large-increased` (`20px`), `rounded.pressed-pill` (`12px`), `title-medium` |
| `ExpressiveSplitButton` | `@apps/android/lib/src/ui/widgets/expressive.dart` | Primary `48dp` capsule + `2dp` gap + `48×48dp` morphing `MenuAnchor` trigger (`180°` rotating chevron, inner radius `6dp -> 24dp` when open), used in `TaskStatusHero` for resumable builds | `primary`, `on-primary`, `rounded.full`, `rounded.inner`, `label-large` |
| `ExpressiveFloatingToolbar` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Detached `64dp` stadium floating toolbar (`elevation: 4dp`, `8dp` padding around `48dp` morphing action targets) in vibrant (`primaryContainer`) or standard (`surfaceContainerHigh`) scheme at the bottom of `LogViewerPage` | `primary-container`, `primary`, `on-primary`, `on-primary-container`, `rounded.full` |
| `ConnectedButtonGroup` | `@apps/android/lib/src/ui/widgets/expressive.dart` | Official M3E single-select connected button group with filled toggle colors (`48dp` height, `2dp` gap, `0.15` neighbor press flex, `8dp -> 24dp` inner corner selection morph, automatic multi-row grid reflow under narrow widths or `2.0x` text scale) | `surface-container` / `surface-container-highest`, `primary`, `on-primary`, `rounded.segment-inner` (`8px`), `label-large` |
| `SettingsGroup` & Tiles | `@apps/android/lib/src/ui/widgets/expressive.dart` | High-contrast segmented card list (`24dp` outer, `6dp` inner, `2dp` gaps) composing `SettingTile`, `SwitchTile` (`24dp` check/close M3E switch), `PathTile`, `NumberStepper`, and `SettingTextField` with `HighlightPulse` scroll-to feedback | `surface-container-lowest` (light) / `surface-container-high` (dark), `secondary-container`, `rounded.group` (`24px`) |
| `PageHeader` | `@apps/android/lib/src/ui/widgets/page_header.dart` | Flexible collapsing sliver header across all 4 tabs and secondary pages; interpolates `headlineLarge -> titleLarge`, glides `titleLeft` (`20 -> 60dp`), tints toward `surfaceContainerHigh` when scrolled under, and pairs with tonal pill header actions | `headline-large`, `title-large`, `body-medium`, `surface-container`, `surface-container-high` |
| `ReadinessCard` & `ChoiceCard` | `@apps/android/lib/src/ui/sections/basics_section.dart`, `@apps/android/lib/src/ui/sections/audio_section.dart` | `ReadinessCard` (`32dp` hero) elevates on `#FFFFFF` / `surfaceContainerHigh` when incomplete and morphs to `primaryContainer` when ready; `ChoiceCard` pairs `MaterialShapes` polygons with `18 -> 28dp` corner morphing and `secondaryContainer` selection | `surface-container-lowest`, `primary-container`, `secondary-container`, `rounded.hero` (`32px`) |
| `TaskStatusHero`, `WavyCircularProgress`, `WavyLinearProgress` | `@apps/android/lib/src/ui/sections/task_section.dart`, `@apps/android/lib/src/ui/widgets/wavy_progress.dart`, `@apps/android/lib/src/ui/update_host.dart` | Phase-tinted `36dp` status hero with `176dp` sinusoidal circular wave progress, `ExpressiveLoadingIndicator`, `w800` `tnum` `StatBlock` wells, stadium `LogSearchField`, `28dp` full-screen `LogPanel` sheet, and wavy linear update download bar | `surface-container-lowest`, `primary-container`, `tertiary-container`, `stat-value`, `code-log` |
| `ExpressiveAppLogo` & Launcher Icon | `@apps/android/lib/src/ui/widgets/app_logo.dart`, `@apps/android/android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` | Google 4-color gradient white-background rounded-square brand mark (`#FFFFFF` tile + flowing 4-color optical disc with specular sheen, track ring, hub, `2.0dp` moat, and Google Blue 4-bar equalizer badge) plus Android 13+ `<monochrome>` layer | `outline-variant` border over canonical Google 4-color white-tile palette |

---

## Do's and Don'ts

### Do

- **Do use `package:material_ui/material_ui.dart` with `StyleVariant.material3Expressive`**: Opt standard button themes (`FilledButtonThemeData`, `ElevatedButtonThemeData`, `OutlinedButtonThemeData`, `IconButtonThemeData`) into `StyleVariant.material3Expressive` and derive all UI colors from `Theme.of(context).colorScheme`.
- **Do maintain Gmail-style container-on-canvas tonal separation**: Keep scrollable canvases on `surfaceContainer`, outer navigation chrome on `surfaceContainerHigh`, and grouped cards/sheets on `groupItemColor(scheme)` (`surfaceContainerLowest` `#FFFFFF` in light mode, `surfaceContainerHigh` in dark mode).
- **Do keep semantic roles honest**: `primary` for primary actions and checked toggles, `secondaryContainer` for selection, `tertiary` for contrasting accents; never simulate a role with `withAlpha` overlays on surfaces.
- **Do pair physical interactions with `SpringCurve.fastSpatial` / `defaultSpatial`**: Use `SpringValue` and `SpringBounce` for press squish (`0.94–0.97`), corner morphing, nav pill expansion, and segment flex widening while clamping all opacities under `Effects` springs.
- **Do respect `reduceMotion(context)`, `>= 48dp` touch targets, and `tabularFigures`**: Honor `MediaQuery.maybeDisableAnimationsOf(context)` across every animated primitive and keep live counters aligned with `FontFeature.tabularFigures()`.
- **Do delegate profile rules and log formatting to `@apps/android/lib/bridge.dart`**: Keep Rust `dvda_core` authoritative for capacity math, validation codes, and localized log output.

### Don't

- **Don't mix `package:flutter/material.dart` imports**: Resolve all Material primitives exclusively through `package:material_ui/material_ui.dart` to avoid symbol collisions.
- **Don't float the bottom `NavigationBar` as a shadowed pill beneath a floating `FAB`**: Keep `ExpressiveNavigationBar` docked edge-to-edge (`64dp`, `elevation: 0`) and reserve detached floating stadium capsules for `ExpressiveFloatingToolbar`.
- **Don't replace `ConnectedButtonGroup`, `WavyCircularProgress`, or `WavyLinearProgress` with legacy controls**: Never reintroduce deprecated `SegmentedButton`, dense 100-dot slider tick marks, or hairline `Divider` lines inside `SettingsGroup`.
- **Don't collapse 5-seed Material You accents or recolor the Google 4-color brand mark**: Keep `SystemDynamicPalette`'s 5 independent wallpaper roles for UI surfaces while preserving the canonical white-tile Google 4-color palette on `ExpressiveAppLogo` and launcher icons.
- **Don't swallow SAF errors or silently rewrite imported profile values**: Surface platform SAF errors clearly and preserve out-of-set imported values behind shared validation warnings.
