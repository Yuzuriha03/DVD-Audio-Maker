import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'services/app_controller.dart';
import 'services/update_service.dart';
import 'theme/app_theme.dart';
import 'ui/home_screen.dart';
import 'ui/update_host.dart';
import 'ui/widgets/motion.dart';

/// Application root: Material 3 Expressive light/dark theme, live Material You
/// palette tracking when enabled, and the adaptive shell.
class DvdaMakerApp extends StatefulWidget {
  const DvdaMakerApp({super.key, required this.controller, this.updateService});

  final AppController controller;
  final UpdateService? updateService;

  @override
  State<DvdaMakerApp> createState() => _DvdaMakerAppState();
}

class _DvdaMakerAppState extends State<DvdaMakerApp>
    with WidgetsBindingObserver {
  String _lastTheme = '';
  bool _lastDynamicColor = true;
  Object? _lastSystemPalette;
  String _lastLanguage = '';
  bool _disableAnimations = false;
  ThemeData? _lightTheme;
  ThemeData? _darkTheme;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.controller.addListener(_onControllerChanged);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final disabled = reduceMotion(context);
    if (_lightTheme == null || disabled != _disableAnimations) {
      _disableAnimations = disabled;
      _syncSnapshots(forceThemes: true);
    }
  }

  @override
  void didUpdateWidget(covariant DvdaMakerApp oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.controller, widget.controller)) {
      oldWidget.controller.removeListener(_onControllerChanged);
      widget.controller.addListener(_onControllerChanged);
      _syncSnapshots(forceThemes: true);
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onControllerChanged);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  void _syncSnapshots({bool forceThemes = false}) {
    final controller = widget.controller;
    final settings = controller.settings;
    final palette = settings.dynamicColor ? controller.systemPalette : null;
    _lastTheme = settings.theme;
    _lastDynamicColor = settings.dynamicColor;
    _lastLanguage = settings.language;
    if (forceThemes ||
        _lightTheme == null ||
        _darkTheme == null ||
        palette != _lastSystemPalette) {
      _lastSystemPalette = palette;
      _lightTheme = AppTheme.light(
        palette: palette,
        disableAnimations: _disableAnimations,
      );
      _darkTheme = AppTheme.dark(
        palette: palette,
        disableAnimations: _disableAnimations,
      );
    }
  }

  void _onControllerChanged() {
    final controller = widget.controller;
    final settings = controller.settings;
    final palette = settings.dynamicColor ? controller.systemPalette : null;
    if (settings.theme == _lastTheme &&
        settings.dynamicColor == _lastDynamicColor &&
        palette == _lastSystemPalette &&
        settings.language == _lastLanguage) {
      return;
    }
    setState(_syncSnapshots);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      unawaited(widget.controller.refreshSystemPalette());
    }
  }

  Widget _home() {
    final controller = widget.controller;
    final updateService = widget.updateService;
    final screen = HomeScreen(
      controller: controller,
      updateService: updateService,
    );
    if (updateService == null) {
      return screen;
    }
    return UpdateHost(
      service: updateService,
      strings: controller.strings,
      child: screen,
    );
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'DVD-Audio Maker',
      debugShowCheckedModeBanner: false,
      themeAnimationDuration: _disableAnimations
          ? Duration.zero
          : SpringCurve.slowEffects.duration,
      themeAnimationCurve: SpringCurve.slowEffects,
      theme: _lightTheme,
      darkTheme: _darkTheme,
      themeMode: switch (_lastTheme) {
        'light' => ThemeMode.light,
        'dark' => ThemeMode.dark,
        _ => ThemeMode.system,
      },
      // Edge-to-edge: transparent system bars whose icons follow the
      // active brightness.
      builder: (context, child) {
        final dark = Theme.of(context).brightness == Brightness.dark;
        return AnnotatedRegion<SystemUiOverlayStyle>(
          value: (dark ? SystemUiOverlayStyle.light : SystemUiOverlayStyle.dark)
              .copyWith(
                statusBarColor: Colors.transparent,
                systemNavigationBarColor: Colors.transparent,
                systemNavigationBarContrastEnforced: false,
              ),
          child: child ?? const SizedBox.shrink(),
        );
      },
      home: _home(),
    );
  }
}
