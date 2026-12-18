import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../services/platform_service.dart';

/// Material 3 Expressive theme shared by phone, foldable and tablet layouts.
///
/// * Color: 5-seed Material You palette when Android 12+ wallpaper roles are
///   available, otherwise vibrant cyan derived from the launcher waveform.
/// * Typography: high-contrast editorial weights (`w800` display/headline
///   with tight negative tracking vs. regular readable body text).
/// * Shape: large container radii, fully rounded buttons that morph to a
///   squarer shape while pressed.
/// * Motion: spring curves from the Expressive motion scheme and predictive
///   back page transitions.
class AppTheme {
  const AppTheme._();

  /// Cyan of the waveform in the launcher icon.
  static const Color brandSeed = Color(0xFF1B8DB4);

  /// Snappy state/shape transition duration for Flutter's Material buttons
  /// (which animate via Curves.fastOutSlowIn rather than a spring simulation).
  static const Duration buttonMorphDuration = Duration(milliseconds: 150);

  static ThemeData light({
    Color? seed,
    SystemDynamicPalette? palette,
    List<String>? fontFallback,
    bool disableAnimations = false,
  }) =>
      _build(Brightness.light, seed, palette, fontFallback, disableAnimations);

  static ThemeData dark({
    Color? seed,
    SystemDynamicPalette? palette,
    List<String>? fontFallback,
    bool disableAnimations = false,
  }) => _build(Brightness.dark, seed, palette, fontFallback, disableAnimations);

  static ColorScheme _buildColorScheme(
    Brightness brightness,
    Color? seed,
    SystemDynamicPalette? palette,
  ) {
    if (palette != null && palette.multiPalette) {
      // Android's own Material You engine derives every role from the
      // wallpaper source with the Tonal Spot variant: standard tones (T40
      // accents, T90 containers, T94-T98 neutral surfaces) and low-chroma
      // secondary / near-neutral surfaces. The previous per-seed `fidelity`
      // schemes pinned containers to the mid-tone seed itself, producing
      // saturated mid-tone blobs that no Google app shows.
      final base = ColorScheme.fromSeed(
        seedColor: palette.primary,
        brightness: brightness,
        dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
      );
      // Honor distinct wallpaper secondary / tertiary hues while keeping the
      // standard Tonal Spot tone mapping for each role.
      final s = ColorScheme.fromSeed(
        seedColor: palette.secondary,
        brightness: brightness,
        dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
      );
      final t = ColorScheme.fromSeed(
        seedColor: palette.tertiary,
        brightness: brightness,
        dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
      );
      final blended = base.copyWith(
        secondary: s.secondary,
        onSecondary: s.onSecondary,
        secondaryContainer: s.secondaryContainer,
        onSecondaryContainer: s.onSecondaryContainer,
        secondaryFixed: s.secondaryFixed,
        secondaryFixedDim: s.secondaryFixedDim,
        onSecondaryFixed: s.onSecondaryFixed,
        onSecondaryFixedVariant: s.onSecondaryFixedVariant,
        tertiary: t.primary,
        onTertiary: t.onPrimary,
        tertiaryContainer: t.primaryContainer,
        onTertiaryContainer: t.onPrimaryContainer,
        tertiaryFixed: t.primaryFixed,
        tertiaryFixedDim: t.primaryFixedDim,
        onTertiaryFixed: t.onPrimaryFixed,
        onTertiaryFixedVariant: t.onPrimaryFixedVariant,
      );
      // Android 14+ publishes the exact system role colors (the same ones
      // Gmail and Settings render). Prefer them whenever available.
      final roles = brightness == Brightness.dark
          ? palette.darkRoles
          : palette.lightRoles;
      return roles.isEmpty ? blended : _applySystemRoles(blended, roles);
    }
    return ColorScheme.fromSeed(
      seedColor: seed ?? palette?.primary ?? brandSeed,
      brightness: brightness,
      dynamicSchemeVariant: DynamicSchemeVariant.vibrant,
    );
  }

  /// Overlays Android 14+ system dynamic color roles onto [base].
  static ColorScheme _applySystemRoles(
    ColorScheme base,
    Map<String, Color> roles,
  ) {
    Color pick(String name, Color fallback) => roles[name] ?? fallback;
    return base.copyWith(
      primary: pick('primary', base.primary),
      onPrimary: pick('onPrimary', base.onPrimary),
      primaryContainer: pick('primaryContainer', base.primaryContainer),
      onPrimaryContainer: pick('onPrimaryContainer', base.onPrimaryContainer),
      primaryFixed: pick('primaryFixed', base.primaryFixed),
      primaryFixedDim: pick('primaryFixedDim', base.primaryFixedDim),
      onPrimaryFixed: pick('onPrimaryFixed', base.onPrimaryFixed),
      onPrimaryFixedVariant: pick(
        'onPrimaryFixedVariant',
        base.onPrimaryFixedVariant,
      ),
      secondary: pick('secondary', base.secondary),
      onSecondary: pick('onSecondary', base.onSecondary),
      secondaryContainer: pick('secondaryContainer', base.secondaryContainer),
      onSecondaryContainer: pick(
        'onSecondaryContainer',
        base.onSecondaryContainer,
      ),
      secondaryFixed: pick('secondaryFixed', base.secondaryFixed),
      secondaryFixedDim: pick('secondaryFixedDim', base.secondaryFixedDim),
      onSecondaryFixed: pick('onSecondaryFixed', base.onSecondaryFixed),
      onSecondaryFixedVariant: pick(
        'onSecondaryFixedVariant',
        base.onSecondaryFixedVariant,
      ),
      tertiary: pick('tertiary', base.tertiary),
      onTertiary: pick('onTertiary', base.onTertiary),
      tertiaryContainer: pick('tertiaryContainer', base.tertiaryContainer),
      onTertiaryContainer: pick(
        'onTertiaryContainer',
        base.onTertiaryContainer,
      ),
      tertiaryFixed: pick('tertiaryFixed', base.tertiaryFixed),
      tertiaryFixedDim: pick('tertiaryFixedDim', base.tertiaryFixedDim),
      onTertiaryFixed: pick('onTertiaryFixed', base.onTertiaryFixed),
      onTertiaryFixedVariant: pick(
        'onTertiaryFixedVariant',
        base.onTertiaryFixedVariant,
      ),
      error: pick('error', base.error),
      onError: pick('onError', base.onError),
      errorContainer: pick('errorContainer', base.errorContainer),
      onErrorContainer: pick('onErrorContainer', base.onErrorContainer),
      surface: pick('surface', base.surface),
      onSurface: pick('onSurface', base.onSurface),
      surfaceDim: pick('surfaceDim', base.surfaceDim),
      surfaceBright: pick('surfaceBright', base.surfaceBright),
      surfaceContainerLowest: pick(
        'surfaceContainerLowest',
        base.surfaceContainerLowest,
      ),
      surfaceContainerLow: pick('surfaceContainerLow', base.surfaceContainerLow),
      surfaceContainer: pick('surfaceContainer', base.surfaceContainer),
      surfaceContainerHigh: pick(
        'surfaceContainerHigh',
        base.surfaceContainerHigh,
      ),
      surfaceContainerHighest: pick(
        'surfaceContainerHighest',
        base.surfaceContainerHighest,
      ),
      onSurfaceVariant: pick('onSurfaceVariant', base.onSurfaceVariant),
      outline: pick('outline', base.outline),
      outlineVariant: pick('outlineVariant', base.outlineVariant),
      inverseSurface: pick('inverseSurface', base.inverseSurface),
      onInverseSurface: pick('onInverseSurface', base.onInverseSurface),
      inversePrimary: pick('inversePrimary', base.inversePrimary),
    );
  }

  static ThemeData _build(
    Brightness brightness,
    Color? seed,
    SystemDynamicPalette? palette,
    List<String>? fontFallback,
    bool disableAnimations,
  ) {
    final scheme = _buildColorScheme(brightness, seed, palette);
    final base = ThemeData(
      brightness: brightness,
      colorScheme: scheme,
      useMaterial3: true,
    );
    final text = _textTheme(
      fontFallback == null
          ? base.textTheme
          : base.textTheme.apply(fontFamilyFallback: fontFallback),
    );

    final buttonStyle = _buttonStyle(text, disableAnimations);
    return base.copyWith(
      textTheme: text,
      scaffoldBackgroundColor: scheme.surface,
      splashFactory: InkRipple.splashFactory,
      highlightColor: Colors.transparent,
      splashColor: scheme.onSurface.withAlpha(26),
      hoverColor: scheme.onSurface.withAlpha(20),
      focusColor: scheme.onSurface.withAlpha(26),
      pageTransitionsTheme: PageTransitionsTheme(
        builders: <TargetPlatform, PageTransitionsBuilder>{
          TargetPlatform.android: PredictiveBackPageTransitionsBuilder(
            // Pages sit on the container tone. Painting the same tone between
            // them keeps the hand-off from flashing the darker surface tone.
            fallbackColor: scheme.surfaceContainer,
          ),
        },
      ),
      appBarTheme: AppBarTheme(
        backgroundColor: scheme.surface,
        surfaceTintColor: Colors.transparent,
        foregroundColor: scheme.onSurface,
        scrolledUnderElevation: 0,
        elevation: 0,
        centerTitle: false,
      ),
      navigationBarTheme: NavigationBarThemeData(
        height: 64,
        elevation: 0,
        backgroundColor: scheme.surfaceContainerHigh,
        indicatorColor: scheme.secondaryContainer,
        indicatorShape: const StadiumBorder(),
        labelBehavior: NavigationDestinationLabelBehavior.alwaysShow,
        labelTextStyle: WidgetStateProperty.resolveWith(
          (states) => text.labelMedium?.copyWith(
            fontWeight: states.contains(WidgetState.selected)
                ? FontWeight.w700
                : FontWeight.w500,
            color: states.contains(WidgetState.disabled)
                ? scheme.onSurface.withAlpha(97)
                : states.contains(WidgetState.selected)
                ? scheme.onSecondaryContainer
                : scheme.onSurfaceVariant,
          ),
        ),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: scheme.surfaceContainerHigh,
        indicatorColor: scheme.secondaryContainer,
        indicatorShape: const StadiumBorder(),
        labelType: NavigationRailLabelType.all,
        selectedLabelTextStyle: text.labelMedium?.copyWith(
          fontWeight: FontWeight.w700,
          color: scheme.onSecondaryContainer,
        ),
        unselectedLabelTextStyle: text.labelMedium?.copyWith(
          color: scheme.onSurfaceVariant,
        ),
      ),
      floatingActionButtonTheme: FloatingActionButtonThemeData(
        backgroundColor: scheme.primary,
        foregroundColor: scheme.onPrimary,
        elevation: 3,
        focusElevation: 3,
        hoverElevation: 4,
        highlightElevation: 2,
        extendedPadding: const EdgeInsets.symmetric(horizontal: 24),
        extendedTextStyle: text.titleMedium?.copyWith(
          fontWeight: FontWeight.w700,
        ),
        extendedSizeConstraints: const BoxConstraints.tightFor(height: 64),
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(20)),
        ),
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: buttonStyle,
        variant: StyleVariant.material3Expressive,
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: buttonStyle,
        variant: StyleVariant.material3Expressive,
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: buttonStyle,
        variant: StyleVariant.material3Expressive,
      ),
      textButtonTheme: TextButtonThemeData(style: buttonStyle),
      iconButtonTheme: IconButtonThemeData(
        style: ButtonStyle(
          animationDuration: disableAnimations
              ? Duration.zero
              : buttonMorphDuration,
        ),
        variant: StyleVariant.material3Expressive,
      ),
      menuTheme: MenuThemeData(
        style: MenuStyle(
          backgroundColor: WidgetStatePropertyAll<Color>(
            scheme.surfaceContainerHigh,
          ),
          elevation: const WidgetStatePropertyAll<double>(4),
          shape: const WidgetStatePropertyAll<OutlinedBorder>(
            RoundedRectangleBorder(
              borderRadius: BorderRadius.all(Radius.circular(20)),
            ),
          ),
        ),
      ),
      segmentedButtonTheme: SegmentedButtonThemeData(
        style: ButtonStyle(
          minimumSize: const WidgetStatePropertyAll<Size>(Size(0, 44)),
          textStyle: WidgetStatePropertyAll<TextStyle?>(
            text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
          ),
          animationDuration: disableAnimations
              ? Duration.zero
              : buttonMorphDuration,
        ),
      ),
      cardTheme: CardThemeData(
        elevation: 0,
        margin: EdgeInsets.zero,
        color: brightness == Brightness.dark
            ? scheme.surfaceContainerHigh
            : scheme.surfaceContainerLowest,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(28)),
        ),
        clipBehavior: Clip.antiAlias,
      ),
      listTileTheme: ListTileThemeData(
        contentPadding: const EdgeInsets.symmetric(horizontal: 16),
        minVerticalPadding: 12,
        iconColor: scheme.onSurfaceVariant,
        titleTextStyle: text.bodyLarge?.copyWith(color: scheme.onSurface),
        subtitleTextStyle: text.bodyMedium?.copyWith(
          color: scheme.onSurfaceVariant,
        ),
      ),
      switchTheme: SwitchThemeData(
        thumbIcon: WidgetStateProperty.resolveWith(
          (states) => Icon(
            states.contains(WidgetState.selected)
                ? Icons.check_rounded
                : Icons.close_rounded,
          ),
        ),
      ),
      sliderTheme: SliderThemeData(
        // ignore: deprecated_member_use
        year2023: false,
        showValueIndicator: ShowValueIndicator.onDrag,
        tickMarkShape: SliderTickMarkShape.noTickMark,
      ),
      progressIndicatorTheme: const ProgressIndicatorThemeData(
        // ignore: deprecated_member_use
        year2023: false,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: brightness == Brightness.dark
            ? scheme.surfaceContainerHighest
            : scheme.surfaceContainer,
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 16,
          vertical: 16,
        ),
        border: const OutlineInputBorder(
          borderRadius: BorderRadius.all(Radius.circular(16)),
          borderSide: BorderSide.none,
        ),
        enabledBorder: const OutlineInputBorder(
          borderRadius: BorderRadius.all(Radius.circular(16)),
          borderSide: BorderSide.none,
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: const BorderRadius.all(Radius.circular(16)),
          borderSide: BorderSide(color: scheme.primary, width: 2),
        ),
        disabledBorder: const OutlineInputBorder(
          borderRadius: BorderRadius.all(Radius.circular(16)),
          borderSide: BorderSide.none,
        ),
      ),
      chipTheme: ChipThemeData(
        shape: const StadiumBorder(),
        side: BorderSide(color: scheme.outlineVariant),
        labelStyle: text.labelLarge,
      ),
      dialogTheme: DialogThemeData(
        backgroundColor: scheme.surfaceContainerHigh,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(28)),
        ),
        titleTextStyle: text.headlineSmall?.copyWith(color: scheme.onSurface),
      ),
      bottomSheetTheme: BottomSheetThemeData(
        backgroundColor: scheme.surfaceContainerLow,
        showDragHandle: true,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        behavior: SnackBarBehavior.floating,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(16)),
        ),
        insetPadding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
        contentTextStyle: text.bodyMedium?.copyWith(
          color: scheme.onInverseSurface,
        ),
      ),
      tooltipTheme: TooltipThemeData(
        decoration: BoxDecoration(
          color: scheme.inverseSurface,
          borderRadius: BorderRadius.circular(8),
        ),
        textStyle: text.bodySmall?.copyWith(color: scheme.onInverseSurface),
      ),
      dividerTheme: DividerThemeData(
        color: scheme.outlineVariant,
        thickness: 1,
        space: 1,
      ),
    );
  }

  /// Expressive type: emphasized editorial weights and tight tracking for
  /// display, headline and large titles while body text keeps regular weight.
  static TextTheme _textTheme(TextTheme base) {
    return base.copyWith(
      displayLarge: base.displayLarge?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.8,
      ),
      displayMedium: base.displayMedium?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.6,
      ),
      displaySmall: base.displaySmall?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.5,
      ),
      headlineLarge: base.headlineLarge?.copyWith(
        fontWeight: FontWeight.w800,
        letterSpacing: -0.5,
      ),
      headlineMedium: base.headlineMedium?.copyWith(
        fontWeight: FontWeight.w700,
        letterSpacing: -0.3,
      ),
      headlineSmall: base.headlineSmall?.copyWith(
        fontWeight: FontWeight.w700,
        letterSpacing: -0.2,
      ),
      titleLarge: base.titleLarge?.copyWith(
        fontWeight: FontWeight.w700,
        letterSpacing: -0.2,
      ),
      titleMedium: base.titleMedium?.copyWith(
        fontWeight: FontWeight.w600,
        letterSpacing: 0.0,
      ),
      titleSmall: base.titleSmall?.copyWith(
        fontWeight: FontWeight.w700,
        letterSpacing: 0.1,
      ),
      labelLarge: base.labelLarge?.copyWith(
        fontWeight: FontWeight.w600,
        letterSpacing: 0.1,
      ),
      labelMedium: base.labelMedium?.copyWith(fontWeight: FontWeight.w600),
    );
  }

  /// SpringButton scales the material and its contents as one surface.
  static ButtonStyle _buttonStyle(TextTheme text, bool disableAnimations) {
    return ButtonStyle(
      minimumSize: const WidgetStatePropertyAll<Size>(Size(64, 48)),
      padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
        EdgeInsets.symmetric(horizontal: 22),
      ),
      textStyle: WidgetStatePropertyAll<TextStyle?>(
        text.labelLarge?.copyWith(fontWeight: FontWeight.w600, fontSize: 15),
      ),
      shape: WidgetStateProperty.resolveWith(
        (states) => states.contains(WidgetState.pressed)
            ? const RoundedRectangleBorder(
                borderRadius: BorderRadius.all(Radius.circular(12)),
              )
            : const StadiumBorder(),
      ),
      animationDuration: disableAnimations
          ? Duration.zero
          : buttonMorphDuration,
    );
  }
}

/// Curve backed by a Material 3 Expressive spring, normalized so the spring's
/// settle time maps to the animation duration. Overshoot is preserved.
class SpringCurve extends Curve {
  SpringCurve(this.description) : _simulation = _normalized(description);

  final SpringDescription description;

  /// Fast spatial spring for small components (selection, toggles).
  static final SpringCurve fastSpatial = SpringCurve(
    Springs.expressiveFastSpatial,
  );

  /// Default spatial spring for containers and shape morphs.
  static final SpringCurve defaultSpatial = SpringCurve(
    Springs.expressiveDefaultSpatial,
  );

  /// Slow spatial spring for large surfaces and page-level movement.
  static final SpringCurve slowSpatial = SpringCurve(
    Springs.expressiveSlowSpatial,
  );

  /// Fast effects spring (no overshoot) for small color and opacity changes.
  static final SpringCurve fastEffects = SpringCurve(
    Springs.expressiveFastEffects,
  );

  /// Default effects spring (no overshoot) for color and opacity.
  static final SpringCurve defaultEffects = SpringCurve(
    Springs.expressiveDefaultEffects,
  );

  /// Slow effects spring (no overshoot) for large fades that must stay
  /// readable, such as a surface leaving the screen.
  static final SpringCurve slowEffects = SpringCurve(
    Springs.expressiveSlowEffects,
  );

  /// Natural length of the spring: the time until it settles.
  Duration get duration =>
      Duration(microseconds: (_simulation.duration * 1000000).round());

  final _NormalizedSpring _simulation;

  static _NormalizedSpring _normalized(SpringDescription spring) {
    final simulation = SpringSimulation(spring, 0, 1, 0);
    var settle = 0.05;
    while (settle < 3 && !simulation.isDone(settle)) {
      settle += 0.01;
    }
    return _NormalizedSpring(simulation, settle);
  }

  @override
  double transformInternal(double t) => _simulation.x(t);
}

class _NormalizedSpring {
  const _NormalizedSpring(this.simulation, this.duration);

  final SpringSimulation simulation;
  final double duration;

  double x(double t) => t >= 1 ? 1 : simulation.x(t * duration);
}
