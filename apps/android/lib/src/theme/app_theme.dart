import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

/// Material 3 Expressive theme shared by phone, foldable and tablet layouts.
///
/// * Color: Material You when the wallpaper accent is available, otherwise
///   the brand cyan from the launcher icon's waveform.
/// * Shape: large container radii, fully rounded buttons that morph to a
///   squarer shape while pressed.
/// * Motion: spring curves from the Expressive motion scheme and predictive
///   back page transitions.
class AppTheme {
  const AppTheme._();

  /// Cyan of the waveform in the launcher icon.
  static const Color brandSeed = Color(0xFF1B8DB4);

  static ThemeData light({Color? seed, List<String>? fontFallback}) =>
      _build(Brightness.light, seed, fontFallback);

  static ThemeData dark({Color? seed, List<String>? fontFallback}) =>
      _build(Brightness.dark, seed, fontFallback);

  static ThemeData _build(
    Brightness brightness,
    Color? seed,
    List<String>? fontFallback,
  ) {
    final scheme = ColorScheme.fromSeed(
      seedColor: seed ?? brandSeed,
      brightness: brightness,
    );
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

    return base.copyWith(
      textTheme: text,
      scaffoldBackgroundColor: scheme.surface,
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
        height: 76,
        elevation: 0,
        backgroundColor: scheme.surfaceContainer,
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
                ? scheme.onSurface
                : scheme.onSurfaceVariant,
          ),
        ),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: scheme.surface,
        indicatorColor: scheme.secondaryContainer,
        indicatorShape: const StadiumBorder(),
        labelType: NavigationRailLabelType.all,
        selectedLabelTextStyle: text.labelMedium?.copyWith(
          fontWeight: FontWeight.w700,
          color: scheme.onSurface,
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
      filledButtonTheme: FilledButtonThemeData(style: _buttonStyle(text)),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: _buttonStyle(text),
        variant: StyleVariant.material3Expressive,
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(style: _buttonStyle(text)),
      textButtonTheme: TextButtonThemeData(style: _buttonStyle(text)),
      iconButtonTheme: const IconButtonThemeData(
        variant: StyleVariant.material3Expressive,
      ),
      segmentedButtonTheme: SegmentedButtonThemeData(
        style: ButtonStyle(
          minimumSize: const WidgetStatePropertyAll<Size>(Size(0, 44)),
          textStyle: WidgetStatePropertyAll<TextStyle?>(
            text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
          ),
        ),
      ),
      cardTheme: CardThemeData(
        elevation: 0,
        margin: EdgeInsets.zero,
        color: scheme.surfaceContainerLow,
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
          (states) => states.contains(WidgetState.selected)
              ? const Icon(Icons.check_rounded)
              : null,
        ),
      ),
      sliderTheme: const SliderThemeData(
        // ignore: deprecated_member_use
        year2023: false,
        showValueIndicator: ShowValueIndicator.onDrag,
      ),
      progressIndicatorTheme: const ProgressIndicatorThemeData(
        // ignore: deprecated_member_use
        year2023: false,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: scheme.surfaceContainerHighest,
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

  /// Expressive type: emphasized weights for titles and labels while body
  /// text keeps the regular weight for long help copy.
  static TextTheme _textTheme(TextTheme base) {
    return base.copyWith(
      displaySmall: base.displaySmall?.copyWith(fontWeight: FontWeight.w600),
      headlineLarge: base.headlineLarge?.copyWith(fontWeight: FontWeight.w600),
      headlineMedium: base.headlineMedium?.copyWith(
        fontWeight: FontWeight.w600,
      ),
      headlineSmall: base.headlineSmall?.copyWith(fontWeight: FontWeight.w600),
      titleLarge: base.titleLarge?.copyWith(fontWeight: FontWeight.w600),
      titleMedium: base.titleMedium?.copyWith(fontWeight: FontWeight.w600),
      titleSmall: base.titleSmall?.copyWith(fontWeight: FontWeight.w700),
      labelLarge: base.labelLarge?.copyWith(fontWeight: FontWeight.w600),
    );
  }

  /// Fully rounded at rest; squarer while pressed. `Material` animates shape
  /// changes, which produces the Expressive press morph.
  static ButtonStyle _buttonStyle(TextTheme text) {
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
      animationDuration: const Duration(milliseconds: 220),
    );
  }
}

/// Curve backed by a Material 3 Expressive spring, normalized so the spring's
/// settle time maps to the animation duration. Overshoot is preserved.
class SpringCurve extends Curve {
  SpringCurve(SpringDescription spring) : _simulation = _normalized(spring);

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
