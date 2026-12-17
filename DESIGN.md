---
version: alpha
name: DVD-Audio Maker Mobile & Adaptive Design System
description: >
  Material 3 Expressive (MD3E) design system for the DVD-Audio Maker Android,
  tablet, and foldable Flutter client backed by the shared Rust authoring core.
  Features live 5-seed Material You dynamic palette blending, editorial w800
  typography, spring-physics motion tokens, polygonal shape containers, and
  adaptive two-pane authoring layouts.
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
    fontSize: "12.5px"
    fontWeight: "400"
    lineHeight: "1.48"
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
  pressed-pill: "12px"
  input: "16px"
  button-pressed: "18px"
  fab: "20px"
  menu: "20px"
  group: "24px"
  pane: "28px"
  dialog: "28px"
  hero: "32px"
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
    rounded: "{rounded.fab}"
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
    backgroundColor: "{colors.light.surface-container-highest}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.xs}"
    height: "48px"
  expressive-navigation-bar:
    backgroundColor: "{colors.light.surface-bright}"
    textColor: "{colors.light.on-surface-variant}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.full}"
    padding: "{spacing.sm}"
    height: "72px"
  expressive-navigation-rail:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface-variant}"
    typography: "{typography.label-medium}"
    rounded: "{rounded.pane}"
    padding: "{spacing.md}"
    width: "92px"
  expressive-floating-toolbar:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface-variant}"
    typography: "{typography.label-large}"
    rounded: "{rounded.full}"
    padding: "{spacing.sm}"
    height: "64px"
  settings-group:
    backgroundColor: "{colors.light.surface-container-low}"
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
    backgroundColor: "{colors.light.surface-container-low}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.headline-small}"
    rounded: "{rounded.hero}"
    padding: "{spacing.xl}"
  stat-block:
    backgroundColor: "{colors.light.surface-container}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.stat-value}"
    rounded: "{rounded.fab}"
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

**Design Aesthetic**: *Tactile High-Precision Audio Mastering Studio* — pairing confident editorial weight, vibrant acoustic cyan-teal tonal depth, geometric Material 3 Expressive (MD3E 2026) containers, and calibrated underdamped spring physics with deterministic validation and mastering parity against the desktop engine.

This specification governs the Flutter UI client in `@apps/android/lib/src/theme/app_theme.dart`, `@apps/android/lib/src/ui/home_screen.dart`, and the shared widget primitives across phone, foldable, tablet, and desktop window classes, backed natively by Android 12–16+ host integration in `@apps/android/android/app/src/main/java/com/dvda/maker/MainActivity.kt` and `@apps/android/lib/bridge.dart`.

### Platform Scope & Implementation Architecture

- **Framework Stack**: Flutter `3.50.3` (Dart SDK `^3.13.0`), `material_ui: 1.13.0`, and `material_color_utilities: 0.13.0` (`@apps/android/pubspec.yaml`), compiled against `compileSdk = 37`, `targetSdk = 37`, and `minSdk = 24`.
- **Single-Codebase MD3E Vocabulary**: Because `material_ui: 1.13.0` supplies `Springs.expressive*`, `MaterialShapes`, and `DynamicSchemeVariant.vibrant`, the app renders a cohesive Material 3 Expressive design system natively on Flutter without duplicating components in Android Views or Jetpack Compose.
- **XR Scope Exclusion**: This codebase targets handheld phones, tablets, foldables, and ChromeOS/desktop windows (`adaptiveScaffold`). Optical see-through eyewear guidelines (such as Jetpack Compose Glimmer high-contrast wireframe frames) are intentionally out of scope for handheld disc authoring.

---

## Colors

Color generation operates in two modes controlled by the user's dynamic-color preference in `@apps/android/lib/src/app.dart` and implemented in `@apps/android/lib/src/theme/app_theme.dart`:

1. **Brand Fallback Palette (`DynamicSchemeVariant.vibrant`)**: When Material You dynamic colors are disabled or unavailable (`API < 31`), `AppTheme.light()` and `AppTheme.dark()` generate a high-chroma vibrant scheme from `AppTheme.brandSeed` (`#1B8DB4`). Using `DynamicSchemeVariant.vibrant` instead of `tonalSpot` amplifies chroma across primary buttons and containers while maintaining accessible contrast ratios (`>= 4.5:1` for text).
2. **Live 5-Seed Material You Extraction (`API 31+`)**: `MainActivity.kt` extracts five wallpaper system resources (`system_accent1_500`, `system_accent2_500`, `system_accent3_500`, `system_neutral1_500`, `system_neutral2_500`) on launch and pushes live updates via `MethodChannel('dvda/platform')` (`systemPaletteChanged`) whenever `onResume` or `onConfigurationChanged` fires. `@apps/android/lib/src/services/platform_service.dart` models this as `SystemDynamicPalette`. `AppTheme` anchors surfaces on a `SchemeFidelity` pass from `neutral` (`neutralVariant` blended at `12%`) and swaps in distinct primary, secondary, and tertiary palettes built independently so wallpaper accents never collapse to a single hue.

### Brand Fallback Semantic Palette (`#1B8DB4` Vibrant)

| Color Role | Light Mode Hex | Dark Mode Hex | Primary Surface / Semantic Usage |
| --- | --- | --- | --- |
| `primary` | `#006685` | `#6BD2FF` | Primary `FilledButton`, `ExpressiveFab`, `ExpressiveSplitButton` (hero resume), active slider track |
| `on-primary` | `#FFFFFF` | `#003547` | Icons and labels inside `primary` buttons, FAB, and active pill triggers |
| `primary-container` | `#BFE9FF` | `#004D65` | Ready-state `ReadinessCard`, `SettingsPage` / `AuthorCreditsPage` hero highlight, prominent `ExpressiveFloatingToolbar` |
| `on-primary-container` | `#004D65` | `#BFE9FF` | Ready icon badge, headings, and toolbar glyph ink on `primary-container` |
| `secondary` | `#46617A` | `#AEC9E6` | Secondary status accents and running progress wave track |
| `secondary-container` | `#CDE5FF` | `#2E4961` | Selected indicator pill in `ExpressiveNavigationBar`, `ExpressiveNavigationRail`, selected `ConnectedButtonGroup` segment |
| `on-secondary-container` | `#2E4961` | `#CDE5FF` | Active navigation icon and active segmented-option label/icon ink |
| `tertiary` | `#475E8A` | `#AFC7F8` | Task badge counter, warning diagnostics banner |
| `tertiary-container` | `#D7E2FF` | `#2F4771` | Selected `ChoiceCard` fill (`audio_section.dart`), badge container accent |
| `on-tertiary-container` | `#2F4771` | `#D7E2FF` | Selected `ChoiceCard` polygonal `ShapeIcon` glyph & active mode title |
| `error` | `#BA1A1A` | `#FFB4AB` | Validation failure border, missing required SAF path subtitle, destructive menu item (`discardAndCleanup`), cancel/stop icon |
| `error-container` | `#FFDAD6` | `#93000A` | Failed `TaskStatusHero`, failed diagnostic banner, `SettingsPage` destructive card / icon |
| `surface` | `#F4FAFF` | `#0A151A` | Top-level theme base surface and `PageHeader` expanded gradient anchor |
| `surface-bright` | `#F4FAFF` | `#303B40` | Floating bottom `ExpressiveNavigationBar` capsule (Light mode) |
| `surface-container-lowest` | `#FFFFFF` | `#060F14` | Nested inset chip highlights and subtle light-mode contrast wells |
| `surface-container-low` | `#EAF5FC` | `#131D22` | `SettingsGroup` item tiles, `TaskStatusHero` idle shell, `LogPanel` viewport container |
| `surface-container` | `#E5EFF7` | `#172126` | Phone window background, compact `PageHeader` background, large-screen `_RoundedContent` pane canvas, `StatBlock` cards |
| `surface-container-high` | `#DFEAF1` | `#212B31` | Large-screen `Scaffold` + `ExpressiveNavigationRail` rail frame, `ExpressiveFloatingToolbar`, `Dialog` surface, `MenuTheme` popup fill, incomplete `ReadinessCard` |
| `surface-container-highest` | `#D9E4EB` | `#2C363C` | `InputDecorationTheme` text-field fill, unselected `ConnectedButtonGroup` pills, linear progress inactive track |
| `on-surface` | `#131D22` | `#D9E4EB` | Primary page titles, card titles, log metrics, active switch track contrast |
| `on-surface-variant` | `#3B4950` | `#BAC9D1` | Subtitles, inactive navigation icons, path readouts, license prose |
| `outline` | `#6B7981` | `#85939B` | `OutlinedButton` strokes and focus borders (`1.5px`) |
| `outline-variant` | `#BAC9D1` | `#3B4950` | Floating capsule bar hairline stroke (`alpha 110`), rail divider tint, toolbar subtle edge border |

### Tonal Surface Layering Order

Content hierarchy avoids drop shadows on cards by stepping continuously along the `surface-container` ramp:

1. **Frame Chrome (`>= 600dp` window)**: `surfaceContainerHigh` encloses the `ExpressiveNavigationRail`.
2. **Content Canvas (`_RoundedContent` / Phone `Scaffold`)**: `surfaceContainer` (`28dp` rounded window inset on tablets).
3. **Grouped Modules (`SettingsGroup` / `TaskStatusHero`)**: `surfaceContainerLow` (`24dp` outer corners, `2dp` internal dividers exposing canvas).
4. **Controls & Readouts (`TextField`, `ConnectedButtonGroup`)**: `surfaceContainerHighest` (`16dp` or pill corners).
5. **Floating Utility Chrome (`ExpressiveNavigationBar`, `ExpressiveFloatingToolbar`, `Dialog`, `MenuAnchor`)**: Elevated (`3–4dp`) `surfaceContainerHigh` or `surfaceBright`.

---

## Typography

Typography implements the 2026 MD3E editorial voice in `@apps/android/lib/src/theme/app_theme.dart`: display and primary headline tiers carry extra-bold (`w800`) weight with tight negative tracking, whereas operational labels and subtitles relax to balanced `w600`–`w400` rhythm for scannability.

### Type Scale Tokens

| Style Role | Font Family | Size | Weight | Line Height | Letter Spacing | Architectural Usage |
| --- | --- | --- | --- | --- | --- | --- |
| `display-large` | Roboto + CJK fallback | `57px` | `800` | `1.12` | `-0.8px` | Expressive hero numbers & splash numerals |
| `display-medium` | Roboto + CJK fallback | `45px` | `800` | `1.16` | `-0.6px` | Promotional display statements |
| `display-small` | Roboto + CJK fallback | `36px` | `800` | `1.22` | `-0.5px` | Large milestone readouts |
| `headline-large` | Roboto + CJK fallback | `32px` | `800` | `1.25` | `-0.5px` | Expanded `PageHeader` title across tabs & pushed pages |
| `headline-medium` | Roboto + CJK fallback | `28px` | `700` | `1.29` | `-0.3px` | Section hero sub-display headers |
| `headline-small` | Roboto + CJK fallback | `24px` | `700` | `1.33` | `-0.2px` | `TaskStatusHero` headline & modal titles |
| `stat-value` | Roboto + `tnum` | `24px` | `800` | `1.20` | `-0.4px` | `StatBlock` elapsed timer & diagnostic counters (`@apps/android/lib/src/ui/widgets/expressive.dart`) |
| `title-large` | Roboto + CJK fallback | `22px` | `700` | `1.27` | `-0.2px` | Collapsed `PageHeader` pinned title, `ReadinessCard` status header |
| `title-medium` | Roboto + CJK fallback | `16px` | `600` | `1.50` | `0px` | Extended `ExpressiveFab` label (`w700` override), group subheads |
| `title-small` | Roboto + CJK fallback | `14px` | `700` | `1.43` | `0.1px` | `GroupHeader` uppercase/section labels |
| `body-large` | Roboto + CJK fallback | `16px` | `400` | `1.50` | `0.5px` | Primary list tile titles & modal descriptions |
| `body-medium` | Roboto + CJK fallback | `14px` | `400` | `1.43` | `0.25px` | `PageHeader` subtitles, helper copy, legal/license prose |
| `body-small` | Roboto + CJK fallback | `12px` | `400` | `1.33` | `0.4px` | `StatBlock` labels, secondary hints |
| `label-large` | Roboto + CJK fallback | `14px` | `600` | `1.43` | `0.1px` | `FilledButton` (`15px` override), `ConnectedButtonGroup`, `ExpressiveFloatingToolbar` text |
| `label-medium` | Roboto + CJK fallback | `12px` | `600` | `1.33` | `0.5px` | `ExpressiveNavigationBar` / Rail item labels (`w700` when selected) |
| `label-small` | Roboto + CJK fallback | `11px` | `500` | `1.45` | `0.5px` | Dense capacity chips & diagnostic severity pills |
| `code-log` | JetBrains Mono / CJK | `12.5px` | `400` | `1.48` | `0px` | `@apps/android/lib/src/ui/widgets/common.dart` `logTextStyle` for build logs & filesystem paths |

### Dynamic Header & Tabular Numeral Rules

- **Interpolated Header Morph (`@apps/android/lib/src/ui/widgets/page_header.dart`)**: Scrolling collapses `PageHeader` using `TextStyle.lerp` between `headlineLarge` (`32px`, `w800`, `-0.5px`) and `titleLarge` (`22px`, `w700`, `-0.2px`), gliding `titleLeft` from `20dp` to `60dp` when a leading `BackButton` is present on pushed routes (`SettingsPage`, `AuthorCreditsPage`).
- **Tabular Figures (`tnum`)**: `StatBlock`, `WavyCircularProgress` percentage indicators (`w800`, `-1.0px` tracking in `@apps/android/lib/src/ui/sections/task_section.dart`), and build duration timers enforce `FontFeature.tabularFigures()` so live `150ms` incremental updates (`@apps/android/lib/src/services/app_controller.dart`) never cause horizontal layout jitter.
- **5-Locale CJK Fallback**: Bundled or system Noto Sans CJK fallbacks in `AppTheme` ensure unified baseline alignment across Simplified Chinese (`zh-CN`), Traditional Chinese (`zh-TW`), English (`en`), Japanese (`ja`), and Korean (`ko`) configured in `@apps/android/lib/src/localization/app_strings.dart`.

---

## Layout

### Responsive Window Breakpoints

`@apps/android/lib/src/ui/home_screen.dart` adapts top-level chrome continuously across three Material 3 window classes without separate page hierarchies:

| Window Class | Width Range | Primary Navigation Chrome | Primary Build Trigger | Content Pane Treatment |
| --- | --- | --- | --- | --- |
| Compact (Phones) | `< 600dp` | `ExpressiveNavigationBar` (`72dp` floating stadium pill, `16dp` horizontal inset, `12dp` bottom margin) | Floating `ExpressiveFab` (splits when `hasUnfinishedProgress` is `true`), hides on downward scroll (`>= 24dp`) | Full-bleed `surfaceContainer` scroll view; `16dp` side padding; `112dp` bottom clearance |
| Medium (Foldables / Tablets) | `600dp – 1199dp` | `ExpressiveNavigationRail` collapsed (`92dp` wide vertical items) on `surfaceContainerHigh` | Compact icon `ExpressiveFab` + localized label pinned at rail top | `_RoundedContent` card (`28dp` radius on `surfaceContainer`) inset inside `SafeArea`, `24dp` horizontal padding |
| Expanded (Desktop / Landscape Tablet) | `>= 1200dp` | `ExpressiveNavigationRail` extended (`232dp` wide horizontal pill rows) on `surfaceContainerHigh` | Extended `ExpressiveFab` (with split menu when resumable) inside rail header | `_RoundedContent` (`28dp` radius), `24dp` horizontal padding, max content width capped at `1100–1200dp` |

### Section-Level Two-Pane Layouts & Page Header Unification

- **Setup Tab (`@apps/android/lib/src/ui/sections/basics_section.dart`)**: Switches at `constraints.maxWidth >= 860dp` from `PageColumn` (`maxWidth: 720dp`) to a centered `1200dp` two-pane `Row` (`flex: 5` left hosting `ReadinessCard` + compact advanced toggle when disabled; `flex: 6` right hosting Folders + Disc + Advanced Settings when enabled).
- **Audio Tab (`@apps/android/lib/src/ui/sections/audio_section.dart`)**: Uses `maxWidth >= 700dp` to lay out the three encoding modes (`LPCM`, `MLP`, `External MLP`) in an equal 3-column `ChoiceCard` grid instead of a stacked column.
- **Task Tab (`@apps/android/lib/src/ui/sections/task_section.dart`)**: Splits at `maxWidth >= 860dp` into a `380dp` left column (`TaskStatusHero` + `StatBlock` pair) and an expanded `1fr` right pane (`_DiagnosticTile` list + `_LogCard`), preventing excessive line lengths in wide terminal logs.
- **Credits & About (`@apps/android/lib/src/ui/author_credits_page.dart`)**: Adopts the same `>= 860dp` `5:6` two-pane layout (`_Hero` + App Version/Updates on the left; Developers + Bundled Licenses on the right).
- **Unified Pushed Headers**: Every secondary screen (`SettingsPage` `@apps/android/lib/src/ui/settings_page.dart`, `AuthorCreditsPage`) shares the collapsible `PageHeader(implyLeading: true)` sliver paired with `PageHeader.snapScrollEnd`, eliminating jarring `SliverAppBar` mismatches across navigation pushes.

---

## Elevation & Depth

Material 3 Expressive replaces drop shadows on scrollable cards with flat luminance steps (`elevation: 0`), reserving real shadow elevation exclusively for transient overlays and floating navigation anchors:

| Surface / Layer | Elevation | Shadow Tint | Scrim / Rim Treatment |
| --- | --- | --- | --- |
| `SettingsGroup`, `ChoiceCard`, `TaskStatusHero`, `ReadinessCard` | `0dp` | None | Separated from `surfaceContainer` by tonal brightness contrast (`surfaceContainerLow`) and `2dp` hairline gaps |
| `ExpressiveNavigationBar` | `3dp` | `scheme.shadow` | `StadiumBorder` outline `outlineVariant.withAlpha(110)` over `surfaceBright` (light) or `surfaceContainerHigh` (dark) |
| `ExpressiveFab` (rest / pressed) | `3dp` / `1dp` | `scheme.shadow` | Drops elevation on press to communicate physical depression into the canvas |
| `ExpressiveFloatingToolbar` (`@apps/android/lib/src/ui/widgets/log_panel.dart`) | `4dp` | `scheme.shadow` | Floating `StadiumBorder` pill (`outlineVariant.withAlpha(110)`) hovering `96dp`-cleared bottom zone of `LogViewerPage` |
| `MenuAnchor` / `ExpressiveSplitButton` popup (`menuTheme`) | `4dp` | `scheme.shadow` | `surfaceContainerHigh` fill with `20dp` outer corners |
| `Dialog` / Modal overlays | `6dp` (M3 default) | `scheme.scrim` | `28dp` corner radius on `surfaceContainerHigh` |
| System Chrome & Predictive Back | Edge-to-edge | Transparent | Transparent status/nav bars (`SystemUiMode.edgeToEdge`) in `MainActivity.kt` + `app.dart`, plus `android:enableOnBackInvokedCallback="true"` in `@apps/android/android/app/src/main/AndroidManifest.xml` |

---

## Shapes

### Corner Radius Scale & Grouped Container Asymmetry

Grouped lists follow MD3E segmented geometry (`@apps/android/lib/src/ui/widgets/expressive.dart`): a group's outer boundary adopts a generous **`24dp`** radius while adjacent internal rows meet across a **`6dp`** inner radius separated by a **`2dp`** (`spacing.hairline`) transparent gap—creating visual softness around groups while signaling tight functional kinship within them.

Interactive controls morph their corners on pointer down and active selection:
- **`FilledButton` / `OutlinedButton`**: Stadium (`9999px`) resting -> `18dp` while pressed.
- **`ExpressiveFab`**: `20dp` outer / `20dp` inner resting -> `12dp` outer / `4dp` inner (when split) on press.
- **`ExpressiveSplitButton`**: `9999px` outer / `6dp` inner resting -> `12dp` outer / `4dp` inner on press; opening its `MenuAnchor` springs the inner trigger corners to a balanced `20dp` capsule (`MenuOpen`).
- **`ConnectedButtonGroup`**: Outer caps keep pill/stadium corners (`height / 2`), whereas interior dividers morph from `6dp` (unselected) to **`height / 2` (full pill)** when selected.

### Polygonal `MaterialShapes` Vocabulary

Instead of generic circular avatars, key visual milestones wrap `ShapeIcon` (`@apps/android/lib/src/ui/widgets/expressive.dart`) around rounded polygons from `material_ui`'s 35-shape library:

| Surface Context | Assigned `MaterialShapes` Polygon | Visual Meaning |
| --- | --- | --- |
| `ReadinessCard` (Incomplete vs Ready) | `clover4Leaf` -> `cookie12Sided` | Morphs via `SpringBounce` once all mandatory SAF source & output directories are configured |
| `AudioSection` `ChoiceCard` (LPCM / MLP / External) | `sunny` / `clover4Leaf` / `cookie9Sided` | Distinguishes lossless uncompressed, compressed MLP authoring, and external stream passthrough at a glance |
| `AudioSection` Mode Explanatory Note | `gem` | Anchors validation / bit-depth guidance (such as preserving external 20-bit LPCM warnings) |
| `TaskStatusHero` Outcomes | `softBurst` (running), `cookie12Sided` (success), `pentagon` (warning/cancel), `cookie4Sided` (failure) | Communicates authoring completion state before a single word is read |
| `ExpressiveLoadingIndicator` | Rotating Material 3 Expressive polygon sequence | Non-monotonous organic progress feedback during initial SAF indexing or unfinished-task lookup |
| `ExpressiveAppLogo` & Launcher Icon | Rounded square (`26%` tile) + centered circular optical disc with Windows-matched optical reflections, track ring, and clamping hub + 4-bar equalizer badge | Flat tonal rounded-square tile with a centered smooth circular optical disc featuring Windows-matched 3-lobe specular reflections, subtle data track ring, translucent clamping hub, single center spindle cutout, `2.0dp` moat, Android `108dp` adaptive (`android.R.color.system_accent*` on API 31+), Android 13+ `<monochrome>`, and live `ColorScheme` parity |

---

## Motion & Micro-interaction

All choreography obeys the dual-channel **MD3E Motion Physics** scheme in `@apps/android/lib/src/theme/app_theme.dart` (`SpringCurve`) and `@apps/android/lib/src/ui/widgets/motion.dart`:

### Spring Curve Catalog

| Token | Backing `SpringDescription` | Approx. Settling Window | CSS Bezier Equivalent | Strict Usage Rule |
| --- | --- | --- | --- | --- |
| `default-spatial` | `stiffness: 380.0`, `dampingRatio: 0.8` | `500ms` | `cubic-bezier(0.38, 1.21, 0.22, 1.00)` | Translation, `StaggeredEntrance`, FAB extend/collapse, `ChoiceCard` size reveal |
| `fast-spatial` | `stiffness: 800.0`, `dampingRatio: 0.6` | `350ms` | `cubic-bezier(0.42, 1.67, 0.21, 0.90)` | High-overshoot tactile response: button press squish (`0.94–0.96`), corner-radius morphing, pill indicator growth, `0.15` segment flex widening, `SpringBounce` |
| `slow-spatial` | `stiffness: 200.0`, `dampingRatio: 0.8` | `650ms` | `cubic-bezier(0.39, 1.29, 0.35, 0.98)` | Continuous scroll-away exits (`ExpressiveFab` traveling out across `>= 8` visible frames instead of blinking) |
| `default-effects` | `stiffness: 1600.0`, `dampingRatio: 1.0` | `200ms` | `cubic-bezier(0.34, 0.80, 0.34, 1.00)` | Critically damped color fills, label weight transitions, `FadeThroughSwitcher` incoming/outgoing pages |
| `fast-effects` | `stiffness: 3800.0`, `dampingRatio: 1.0` | `150ms` | `cubic-bezier(0.31, 0.94, 0.34, 1.00)` | Immediate opacity reveals, highlight fade-ins, crisp state snaps |
| `slow-effects` | `stiffness: 800.0`, `dampingRatio: 1.0` | `300ms` | `cubic-bezier(0.34, 0.88, 0.34, 1.00)` | Backdrop scrims and large hero tonal background transitions |

### Core Motion Invariants

1. **Spatial Overshoots, Effects Clamp**: Never attach an underdamped spatial spring (`dampingRatio < 1.0`) directly to `Opacity` or `ColorTween` — overshoot beyond `[0, 1]` throws Flutter assertions or flashes hues. Every `Opacity` inside `SpringValue` must be strictly clamped or driven by an `Effects` curve.
2. **Single-`Opacity` FAB Tree**: `ExpressiveFab` wraps its entire subtree (including split triggers) inside one top-level `Opacity` fade transition so exit fades are unified and verifiable.
3. **Neighbor Flex Reactivity**: Pressing any segment in `ConnectedButtonGroup` triggers `_pressGrowth = 0.15` on `SpringCurve.fastSpatial`, causing the touched pill to swell laterally while siblings gently yield.
4. **Wavy Progress Telemetry (`@apps/android/lib/src/ui/widgets/wavy_progress.dart`)**: `WavyCircularProgress` draws a custom sinusoidal active arc (`size: 168dp`, `strokeWidth: 12dp`, `amplitude: 3.2dp`, `waves: 11`) synced to build phase completion.
5. **Accessibility & Hardware Refresh**:
   - `reduceMotion(context)` in `motion.dart` checks `MediaQuery.disableAnimationsOf(context)`, bypassing scale bounce, translate offsets, and non-essential staggers when reduced motion is enabled on Android.
   - `MainActivity.kt` requests high refresh rates on LTPO panels during active animations and running builds so `120Hz` devices showcase spring settle tails smoothly.
   - Haptic choreography (`HapticFeedback.selectionClick`, `mediumImpact`, `heavyImpact`, `vibrate`) pairs physical ticks to tab changes, build starts, success completion, and error alerts.

---

## Voice & Content Strategy

Every user-facing string lives in `@apps/android/lib/src/localization/app_strings.dart` (supporting Simplified Chinese, Traditional Chinese, English, Japanese, and Korean) and shares diagnostic phrasing and profile validation semantics directly with the Rust engine (`@apps/android/lib/bridge.dart`).

- **Precision Without Jargon**: Surface hardware and disc limits clearly (e.g., `DVD-5 (4.7 GB)`, `DVD-9 (8.5 GB)`, `24 bit / 96 kHz`), never truncating fractional capacities or sample rates cleanly used by audio engineers.
- **Transparent Non-Mutating Validation**: Like the Windows host, Android never silently alters an imported external profile. If an unsupported option (such as LPCM `20 bit`) is loaded from a shared JSON profile, the selector hides `20 bit` for new manual picks while explicitly surfacing the preserved validation warning rather than silently overwriting the field.
- **Contextual Recovery & Cleanup**: When unfinished build checkpoints remain on device (`checkUnfinished` -> `hasUnfinishedProgress`), actions distinguish immediately between **Continue Build** (`buildContinue`), **Restart Clean** (`buildRestart`), and **Discard & Clean Cache** (`discardAndCleanup`), keeping destructive wording (`error` tint) unambiguous.
- **Structured Log Parity**: Incremental polling (`150ms` intervals) formats Rust lines once and caches translations cleanly; **All Logs** vs **Issues Only** toggles inside `TaskSection` and `LogViewerPage` never filter what is written out during log export.

---

## Components

| Component | Source File | Anatomy & Expressive Behavior | Token Bindings |
| --- | --- | --- | --- |
| `ExpressiveNavigationBar` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Floating stadium capsule (`minHeight: 72dp`, `elevation: 3dp`), `16dp` side inset, expanding secondary-container pill (`SpringCurve.fastSpatial`), `SpringBounce` icon swap, live task `Badge` | `surface-bright` / `surface-container-high`, `secondary-container`, `on-secondary-container`, `label-medium` |
| `ExpressiveNavigationRail` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Vertical collapsed rail (`92dp`) `< 1200dp` scaling to horizontal extended rail (`232dp`) `>= 1200dp`, sharing identical pill springs, `Badge`, and top-mounted `ExpressiveFab` | `surface-container-high`, `secondary-container`, `on-surface-variant`, `label-medium` |
| `ExpressiveFab` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Morphs seamlessly between standard extended button (`ActionBuild`), compact icon rail button, or two-segment split FAB (`buildContinue` + chevron menu opening `buildRestart` & `discardAndCleanup`) with unified exit travel (`slowSpatial`) | `primary`, `on-primary`, `rounded.fab` (`20px`), `rounded.pressed-pill` (`12px`), `title-medium` |
| `ExpressiveSplitButton` | `@apps/android/lib/src/ui/widgets/expressive.dart` | Connected primary capsule + morphing `MenuAnchor` chevron (`0` to `0.5` turns on press/open, inner radius `6dp -> 20dp`), used in `TaskStatusHero` when unfinished build data exists | `primary`, `on-primary`, `rounded.full`, `rounded.inner`, `label-large` |
| `ExpressiveFloatingToolbar` | `@apps/android/lib/src/ui/widgets/expressive_navigation.dart` | Pill-shaped elevated floating bar (`64dp` slot, `elevation: 4dp`) docked at bottom-center of `LogViewerPage` holding filter toggle, copy, and export actions | `surface-container-high`, `primary`, `secondary-container`, `rounded.full` |
| `ConnectedButtonGroup` | `@apps/android/lib/src/ui/widgets/expressive.dart` | Single-select connected pills supporting optional leading icons, smooth enter/exit `AnimatedSize` transitions (e.g., LPCM vs MLP bit-depths), and `0.15` press flex; wraps cleanly into multi-row connected pill rows when horizontal space is tight while preserving shape morphing and press flex | `surface-container-highest`, `secondary-container`, `on-secondary-container`, `rounded.inner` (`6px`), `label-large` |
| `SettingsGroup` & Tiles | `@apps/android/lib/src/ui/widgets/expressive.dart` | Rounded container (`24dp` outer, `6dp` inner, `2dp` hairline gaps) composing `SettingTile`, `SwitchTile`, `PathTile`, and inline `SettingTextField` with optional `HighlightPulse` scroll-to feedback | `surface-container-low`, `on-surface`, `on-surface-variant`, `rounded.group` (`24px`) |
| `PageHeader` | `@apps/android/lib/src/ui/widgets/page_header.dart` | Collapsible sliver header across all 4 tabs + `SettingsPage` + `AuthorCreditsPage`; interpolates `headlineLarge -> titleLarge`, glided `titleLeft` (`20 -> 60dp`) around optional leading `BackButton`, with `snapScrollEnd` settling | `headline-large`, `title-large`, `body-medium`, `surface-container` |
| `ReadinessCard` & `ChoiceCard` | `@apps/android/lib/src/ui/sections/basics_section.dart`, `@apps/android/lib/src/ui/sections/audio_section.dart` | `ReadinessCard` (`32dp` hero) summarizes missing SAF folders and jumps directly to fixes via readiness chips; `ChoiceCard` combines `MaterialShapes` polygons with `AnimatedReveal` sub-notes | `primary-container`, `surface-container-high`, `tertiary-container`, `rounded.hero` (`32px`) |
| `TaskStatusHero`, `StatBlock`, `WavyCircularProgress` | `@apps/android/lib/src/ui/sections/task_section.dart`, `@apps/android/lib/src/ui/widgets/wavy_progress.dart` | Live build status hero featuring sinusoidal wave arc progress, `w800` `tnum` metrics, `ConnectedButtonGroup` issue/all filter, and `LogViewerPage` full-screen inspection | `surface-container-low`, `surface-container`, `stat-value`, `code-log` |
| `ExpressiveAppLogo` & Dynamic Launcher Icon | `@apps/android/lib/src/ui/widgets/app_logo.dart`, `@apps/android/android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml` | Google-style rounded-square icon pairing a smooth circular optical disc (with Windows-matched 3-lobe specular reflections, subtle data track ring, and translucent clamping hub) and a rounded-square 4-bar equalizer badge; recolors live with `ColorScheme` in-app, binds `android.R.color.system_accent*` via `values-v31` adaptive vectors on Android 12+, and provides an Android 13+ `<monochrome>` cutout silhouette | `surface-container-low`, `primary`, `tertiary`, `on-tertiary` |

---

## Do's and Don'ts

### Do

- **Do use `package:material_ui/material_ui.dart` and `AppTheme` semantic roles**: Derive all foreground/background pairings from `Theme.of(context).colorScheme` and `AppTheme.light` / `AppTheme.dark` so both vibrant fallback (`#1B8DB4`) and live 5-seed Material You palettes automatically adapt.
- **Do pair physical interactions with `SpringCurve.fastSpatial` / `defaultSpatial`**: Use `SpringValue` and `SpringBounce` for size, scale squish (`0.94–0.96`), rotation, and corner morphing so controls respond with tactile elasticity.
- **Do clamp or isolate opacity animations under `Effects` curves**: Drive visibility fades using `SpringCurve.fastEffects` / `defaultEffects` (or `slowSpatial` with clamped `[0.0, 1.0]` inside `ExpressiveFab`), preserving strictly one `Opacity` wrapper in `ExpressiveFab`.
- **Do unify headers and two-pane thresholds**: Use `PageHeader` with `snapScrollEnd` on every primary tab and pushed route (`SettingsPage`, `AuthorCreditsPage`), and engage side-by-side layout at `>= 860dp` (and 3-column audio choices at `>= 700dp`).
- **Do respect `reduceMotion(context)` and `tabularFigures`**: Check `MediaQuery.disableAnimationsOf(context)` in every custom animated widget and keep dynamic counters aligned with `FontFeature.tabularFigures()`.
- **Do delegate profile rules and log formatting to `@apps/android/lib/bridge.dart`**: Keep Rust `dvda_core` authoritative for capacity calculations, profile validation issues, and localized log messages.

### Don't

- **Don't mix `package:flutter/material.dart` imports**: This project resolves Material 3 Expressive primitives through `package:material_ui/material_ui.dart`; importing raw `flutter/material.dart` creates ambiguous symbol collisions on `ColorScheme` and `TextTheme`.
- **Don't replace custom MD3E controls with legacy Material 2 or stock Material 3 widgets**: Never substitute `SegmentedButton`, `BottomNavigationBar`, stock `NavigationRail`, or un-squishable buttons for `ConnectedButtonGroup`, `ExpressiveNavigationBar`, `ExpressiveNavigationRail`, or `ExpressiveSplitButton`.
- **Don't reintroduce static card drop shadows or hairline `Divider` widgets inside `SettingsGroup`**: Separate sibling rows exclusively through `2dp` canvas gaps and asymmetric `24dp` / `6dp` corner geometry.
- **Don't collapse 5-seed Material You accents into a single primary hue**: Preserve distinct `secondary` and `tertiary` wallpaper seeds extracted by `MainActivity.kt` through `SystemDynamicPalette`.
- **Don't swallow SAF errors or silently rewrite imported profile values**: Display platform SAF errors verbatim and keep invalid imported values visible behind shared validation warnings.
- **Don't gate UI layout or scroll clearance on hardcoded pixel offsets that collide with floating chrome**: Maintain `112dp` bottom clearance beneath compact scroll views (`extendBody: false`) so scrollable controls never trap taps behind the floating `ExpressiveFab` or `ExpressiveNavigationBar`.
